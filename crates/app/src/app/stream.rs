//! What the player is given to play: the file as it is, or — by the quality
//! chosen (`quality.rs`) — a transcode the server makes;
//! and the measuring of the line to the server that Auto goes by.

use api::transcode::{Transcode, TranscodeRequest};

use super::{KoiApp, Screen, detail};
use crate::config::ConfigPrefs as _;
use crate::player::PlayOptions;
use crate::quality::{Quality, Target};
use crate::session::AppEvent;

/// How old a measurement may be before it is made again, in seconds.
const STALE_AFTER: u64 = 12 * 3600;
/// The sizes of the test downloads, bytes: the test stops at the first that
/// takes longer than [`TEST_ENOUGH`].
const TEST_SIZES: [u32; 3] = [1_000_000, 4_000_000, 16_000_000];
const TEST_ENOUGH: std::time::Duration = std::time::Duration::from_secs(3);

/// A transcode in use: which film, the server's name for it, what it is.
#[derive(Debug, Clone)]
pub(super) struct ActiveTranscode {
    pub(super) item_id: String,
    pub(super) play_session_id: String,
    pub(super) target: Target,
}

/// What to ask the server for, and how to play what it gives.
pub(super) struct Plan {
    request: TranscodeRequest,
    pick: PlayOptions,
    target: Target,
    start: Option<f64>,
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl KoiApp {
    /// The measured speed of the line, bits per second, if it was.
    pub(super) fn measured(&self) -> Option<i64> {
        Some(self.config.connection.bitrate).filter(|bps| *bps > 0)
    }

    /// What transcode, if any, `item_id` should be played with: what the
    /// chosen quality means for its file. Everything the request needs is
    /// copied out, so the caller is free to use the app.
    pub(super) fn transcode_plan(&self, item_id: &str, start: Option<f64>) -> Option<Plan> {
        if self.force_direct.as_deref() == Some(item_id) {
            return None;
        }
        let account = self.config.active_account()?;
        let Some(detail::State::Ready(found)) = self.details.get(item_id) else {
            return None;
        };
        let streams = found.streams.as_ref()?;
        let source = streams.quality_source()?;
        let target =
            crate::quality::target_for(self.config.playback.quality, source, self.measured())?;
        let choice = streams.chosen(&self.egui_ctx, item_id);
        // Image subtitles (PGS, DVD) can't come beside a transcoded video:
        // the server would burn them in, where they can't be moved, sized
        // or turned off. Playing the original is preferred to that.
        if streams.burn_in(choice).is_some() {
            return None;
        }
        let client = self.client.as_ref()?;
        let mut pick = streams.pick_transcoded(choice, |source, index, format| {
            client.subtitle_url(item_id, source, index, format)
        });
        pick.start = start.filter(|s| *s > 0.0).map(|s| format!("{s:.3}"));
        let (max_height, max_width) = target.resolution.limits();
        #[allow(clippy::cast_possible_truncation, reason = "a position in ms")]
        let start_ms = (start.unwrap_or(0.0) * 1_000.0).round() as i64;
        Some(Plan {
            request: TranscodeRequest {
                item_id: item_id.to_owned(),
                media_source_id: streams.source_id().to_owned(),
                user_id: account.user_id.clone(),
                start_ms,
                audio_index: streams.server_indices(choice).0,
                bitrate: target.bitrate(),
                max_height,
                max_width,
            },
            pick,
            target,
            start,
        })
    }

    /// Asks the server for the transcode; the player loads it when it comes
    /// ([`Self::on_transcoded`]).
    pub(super) fn begin_transcode(&mut self, plan: Plan) {
        let Some(client) = self.client.clone() else {
            return;
        };
        // (The stream playing goes on until the new one is loaded.)
        tracing::info!(
            item = plan.request.item_id,
            quality = plan.target.name(),
            bitrate = plan.target.bitrate(),
            "stream: asking the server to transcode"
        );
        let Plan {
            request,
            pick,
            target,
            start,
        } = plan;
        self.transcode_serial += 1;
        let serial = self.transcode_serial;
        self.spawn(async move {
            let transcode = match client.transcode(&request).await {
                Ok(transcode) => Some(transcode),
                Err(error) => {
                    tracing::warn!(%error, "stream: the server would not transcode");
                    None
                }
            };
            AppEvent::Transcoded {
                item_id: request.item_id,
                serial,
                transcode,
                pick,
                target,
                start,
            }
        });
    }

    /// The server's answer: play the transcode, or — it would not — the
    /// original, and say so.
    pub(super) fn on_transcoded(
        &mut self,
        item_id: &str,
        transcode: Option<Transcode>,
        (mut pick, target, start): (PlayOptions, Target, Option<f64>),
    ) {
        let playing = matches!(&self.screen, Screen::Connected(view)
            if view.playing.as_ref().is_some_and(|p| p.item_id == item_id));
        let Some(transcode) = transcode.filter(|_| playing) else {
            if playing {
                self.message = Some(super::Message {
                    icon: crate::widgets::icon::lucide::CIRCLE_ALERT,
                    title: "Couldn't transcode".to_owned(),
                    text: "Playing the original instead".to_owned(),
                    until: std::time::Instant::now() + std::time::Duration::from_secs(4),
                });
                // The same start, the file as it is.
                if let Some(start) = start {
                    crate::about::play_from(&self.egui_ctx, item_id, start);
                }
                self.force_direct = Some(item_id.to_owned());
                self.start_playing(item_id);
            }
            return;
        };
        pick.start = start.filter(|s| *s > 0.0).map(|s| format!("{s:.3}"));
        let before = self.transcode.replace(super::stream::ActiveTranscode {
            item_id: item_id.to_owned(),
            play_session_id: transcode.play_session_id.clone(),
            target,
        });
        crate::player::load(&transcode.url, &pick);
        self.after_load(item_id);
        // Only now: the stream before it was playing until it was replaced.
        self.stop_encoding_of(before);
        tracing::info!(
            item_id,
            quality = target.name(),
            "player: starting a transcode"
        );
    }

    /// What follows a load, direct or transcoded: the subtitle size, a
    /// group's hold, the volume.
    pub(super) fn after_load(&mut self, item_id: &str) {
        // An "ended" now may be the replaced stream's (`forget_playing`).
        crate::player_screen::forget_playing(&self.egui_ctx, item_id);
        crate::player::set_sub_scale(self.config.subtitles.size.scale());
        crate::player::set_sub_style(self.config.subtitle_look().player());
        crate::player::set_audio(self.config.prefs().audio_setup());
        // The player only reopens the output when this differs from the
        // last one, so only the first video after a start pays for it.
        crate::player::set_audio_device(&self.config.audio.device);
        if std::mem::take(&mut self.hold_paused) {
            // A group's item: heard, but paused until the group starts.
            crate::player::unmute_paused();
        } else {
            crate::player::commit_playback();
        }
        // The volume it was last left at: 100 at most, as only that is
        // kept, so a boost for a quiet film doesn't blast the next one.
        crate::player::set_volume(self.config.playback.volume.min(100.0));
    }

    /// Stops the server's encoding for what played, if it was a transcode
    /// (the stop report does it when the film ends or closes; this is for a
    /// stream replaced by another of the same film).
    pub(super) fn stop_encoding_of(&self, old: Option<ActiveTranscode>) {
        let Some(old) = old else {
            return;
        };
        let Some(client) = self.client.clone() else {
            return;
        };
        drop(self.runtime.spawn(async move {
            if let Err(error) = client.stop_encoding(&old.play_session_id).await {
                tracing::debug!(%error, "stream: couldn't stop the old encoding");
            }
        }));
    }

    /// Plays the film again from where it is, with the quality, the audio
    /// or the subtitles as they are now: a transcoded stream is made for one
    /// of each, so a change means a new one.
    pub(super) fn restart_playing(&mut self) {
        let Screen::Connected(view) = &self.screen else {
            return;
        };
        let Some(item_id) = view.playing.as_ref().map(|p| p.item_id.clone()) else {
            return;
        };
        if let Some((playback, _)) = crate::player::playback() {
            crate::about::play_from(&self.egui_ctx, &item_id, playback.position);
        }
        self.force_direct = None;
        self.start_playing(&item_id);
    }

    /// Takes `quality` for this and the next films, and plays on with it.
    pub(super) fn set_quality(&mut self, quality: Quality) {
        if self.config.playback.quality == quality {
            return;
        }
        let item = match &self.screen {
            Screen::Connected(view) => view.playing.as_ref().map(|p| p.item_id.clone()),
            _ => None,
        };
        // What plays now, as a transcode (none: the original).
        let now = item.as_ref().and_then(|id| {
            self.transcode
                .as_ref()
                .filter(|t| t.item_id == *id)
                .map(|t| t.target)
        });
        self.config.playback.quality = quality;
        // Settings → Playback shows the same choice.
        self.shell.set_prefs(self.config.prefs());
        self.persist
            .save_config(&self.config, &self.paths.config_file);
        let Some(item) = item else {
            return;
        };
        // The choice makes the same stream as the one playing (Auto when
        // the original fits, and Original): nothing to reload, only any
        // transcode still being made is no longer wanted.
        if self.wanted_target(&item, quality) == now {
            self.transcode_serial += 1;
            return;
        }
        self.restart_playing();
    }

    /// The transcode `quality` makes of `item_id`: none for the original
    /// (chosen, or what Auto gives, or what image subtitles force).
    fn wanted_target(&self, item_id: &str, quality: Quality) -> Option<Target> {
        if self.force_direct.as_deref() == Some(item_id) {
            return None;
        }
        let Some(detail::State::Ready(found)) = self.details.get(item_id) else {
            return None;
        };
        let streams = found.streams.as_ref()?;
        let choice = streams.chosen(&self.egui_ctx, item_id);
        if streams.burn_in(choice).is_some() {
            return None;
        }
        crate::quality::target_for(quality, streams.quality_source()?, self.measured())
    }

    /// What the quality panel shows.
    pub(super) fn quality_view(&self, item_id: &str) -> crate::player_screen::QualityState {
        let (source, held) = match self.details.get(item_id) {
            Some(detail::State::Ready(found)) => {
                found.streams.as_ref().map_or((None, false), |s| {
                    // An image subtitle holds the original (`transcode_plan`).
                    let held = self.config.playback.quality != Quality::Original
                        && s.burn_in(s.chosen(&self.egui_ctx, item_id)).is_some();
                    (s.quality_source(), held)
                })
            }
            _ => (None, false),
        };
        crate::player_screen::QualityState {
            quality: self.config.playback.quality,
            source,
            held,
            measured: self.measured(),
            measured_at: self.config.connection.measured_at,
            testing: self.speed_testing,
            now: self
                .transcode
                .as_ref()
                .filter(|t| t.item_id == item_id)
                .map(|t| t.target),
        }
    }

    /// Measures the line now and then, when nothing plays: at the start and
    /// once the last measurement is old.
    pub(super) fn maybe_speed_test(&mut self) {
        if self.speed_testing || self.speed_asked {
            return;
        }
        let playing = matches!(&self.screen, Screen::Connected(view) if view.playing.is_some());
        if playing || self.client.is_none() || !matches!(self.screen, Screen::Connected(_)) {
            return;
        }
        let stale = self.measured().is_none()
            || now_secs().saturating_sub(self.config.connection.measured_at) > STALE_AFTER;
        self.speed_asked = true;
        if stale {
            self.start_speed_test();
        }
    }

    /// Downloads from the server, bigger and bigger, until a download takes
    /// long enough to say how fast the line is.
    pub(super) fn start_speed_test(&mut self) {
        let Some(client) = self.client.clone() else {
            return;
        };
        if self.speed_testing {
            return;
        }
        self.speed_testing = true;
        self.speed_asked = true;
        self.spawn(async move {
            let mut speed = None;
            for size in TEST_SIZES {
                let started = std::time::Instant::now();
                match client.bitrate_test(size).await {
                    Ok(bps) => speed = Some(bps),
                    Err(error) => {
                        tracing::warn!(%error, "stream: the speed test failed");
                        break;
                    }
                }
                if started.elapsed() > TEST_ENOUGH {
                    break;
                }
            }
            AppEvent::Speed(speed)
        });
    }

    /// A measurement came: kept, and what Auto goes by from now on.
    pub(super) fn on_speed(&mut self, speed: Option<i64>) {
        self.speed_testing = false;
        let Some(speed) = speed else {
            return;
        };
        tracing::info!(
            mbps = speed / 1_000_000,
            "stream: measured the line to the server"
        );
        self.config.connection.bitrate = speed;
        self.config.connection.measured_at = now_secs();
        self.persist
            .save_config(&self.config, &self.paths.config_file);
    }
}
