//! Koi as a cast target (features/0030): what another session, the
//! server's dashboard or a phone, sends this window over the server's
//! socket — play this, pause, seek, set the volume — done as if its own
//! controls had been used.

use api::remote::{PlayCommand, PlaystateCommand, RemoteCommand};
use eframe::egui;

use super::{KoiApp, Screen, detail};
use crate::player_screen::Act;

/// How far Rewind and Fast forward go, in seconds.
const JUMP: f64 = 10.0;

impl KoiApp {
    /// Does what another session asked of this one.
    pub(super) fn on_remote(&mut self, command: RemoteCommand) {
        tracing::info!(?command, "remote: asked by another session");
        match command {
            RemoteCommand::Play {
                item_ids,
                command,
                start_ms,
                audio,
                subtitle,
            } => self.remote_play(&item_ids, command, start_ms, (audio, subtitle)),
            RemoteCommand::Playstate { command, seek_ms } => {
                self.remote_playstate(command, seek_ms);
            }
            RemoteCommand::General { name, arguments } => self.remote_general(&name, &arguments),
            // (The enum may grow: what Koi doesn't know it leaves alone.)
            _ => tracing::debug!("remote: a kind of command Koi doesn't do"),
        }
    }

    fn remote_play(
        &mut self,
        item_ids: &[String],
        command: PlayCommand,
        start_ms: Option<i64>,
        (audio, subtitle): (Option<i32>, Option<i32>),
    ) {
        let Some(first) = item_ids.first().cloned() else {
            return;
        };
        let playing = matches!(&self.screen, Screen::Connected(view) if view.playing.is_some());
        if command != PlayCommand::PlayNow && playing {
            // There is no queue here yet: only what plays now is played.
            tracing::info!(?command, "remote: no queue; left what is playing alone");
            return;
        }
        if item_ids.len() > 1 {
            tracing::info!(
                count = item_ids.len(),
                "remote: only the first of them plays"
            );
        }
        #[allow(clippy::cast_precision_loss, reason = "a position in ms")]
        if let Some(ms) = start_ms.filter(|ms| *ms > 0) {
            crate::about::play_from(&self.egui_ctx, &first, ms as f64 / 1_000.0);
        }
        // The streams it asked for, once the item's details say which they
        // are (`tracks::choose`).
        self.remote_tracks = Some((first.clone(), audio, subtitle));
        // The window comes forward: it was asked, from another device.
        self.egui_ctx
            .send_viewport_cmd(egui::ViewportCommand::Focus);
        self.play(first, String::new());
    }

    fn remote_playstate(&mut self, command: PlaystateCommand, seek_ms: Option<i64>) {
        let position = crate::player::playback().map(|(playback, _)| playback.position);
        match command {
            PlaystateCommand::Pause => crate::player::set_paused(true),
            PlaystateCommand::Unpause => crate::player::set_paused(false),
            PlaystateCommand::PlayPause => crate::player::toggle_pause(),
            PlaystateCommand::Stop => self.player_act(Act::Close),
            #[allow(clippy::cast_precision_loss, reason = "a position in ms")]
            PlaystateCommand::Seek => {
                if let Some(ms) = seek_ms {
                    crate::player::seek(ms as f64 / 1_000.0, true);
                }
            }
            PlaystateCommand::Rewind => {
                if let Some(position) = position {
                    crate::player::seek(position - JUMP, true);
                }
            }
            PlaystateCommand::FastForward => {
                if let Some(position) = position {
                    crate::player::seek(position + JUMP, true);
                }
            }
            PlaystateCommand::NextTrack => self.step_episode(1),
            PlaystateCommand::PreviousTrack => self.step_episode(-1),
        }
    }

    fn remote_general(
        &mut self,
        name: &str,
        arguments: &std::collections::HashMap<String, String>,
    ) {
        let number = |key: &str| arguments.get(key).and_then(|v| v.parse::<f64>().ok());
        match name {
            "SetVolume" => {
                if let Some(volume) = number("Volume") {
                    self.player_act(Act::Volume(volume));
                }
            }
            "Mute" => crate::player::set_mute(true),
            "Unmute" => crate::player::set_mute(false),
            "ToggleMute" => {
                if let Some((playback, _)) = crate::player::playback() {
                    crate::player::set_mute(!playback.muted);
                }
            }
            "ToggleFullscreen" => {
                let on = crate::player::fullscreen::is_on(&self.egui_ctx);
                crate::player::fullscreen::set(&self.egui_ctx, !on);
            }
            "GoHome" | "GoBack" => self.player_act(Act::Close),
            "SetAudioStreamIndex" | "SetSubtitleStreamIndex" => {
                let audio = name == "SetAudioStreamIndex";
                if let Some(index) = number("Index") {
                    #[allow(clippy::cast_possible_truncation, reason = "a stream number")]
                    self.remote_choose(audio, index as i32);
                }
            }
            other => tracing::debug!(name = other, "remote: a command Koi doesn't do"),
        }
    }

    /// Switches the audio or the subtitles of what plays to the stream the
    /// server numbers `index`.
    fn remote_choose(&mut self, audio: bool, index: i32) {
        let Screen::Connected(view) = &self.screen else {
            return;
        };
        let Some(item_id) = view.playing.as_ref().map(|p| p.item_id.clone()) else {
            return;
        };
        let Some(detail::State::Ready(found)) = self.details.get(&item_id) else {
            return;
        };
        let Some(streams) = &found.streams else {
            return;
        };
        let mut choice = streams.chosen(&self.egui_ctx, &item_id);
        if audio {
            if let Some(at) = streams.audio_place(index) {
                choice.audio = at;
            }
        } else if let Some(at) = streams.subtitle_place(index) {
            choice.subtitle = at;
        }
        self.player_act(Act::Tracks(choice));
    }

    /// Plays the episode `delta` places from the one playing, if there is
    /// one.
    fn step_episode(&mut self, delta: isize) {
        let Screen::Connected(view) = &self.screen else {
            return;
        };
        let Some(item_id) = view.playing.as_ref().map(|p| p.item_id.clone()) else {
            return;
        };
        let Some(detail::State::Ready(found)) = self.details.get(&item_id) else {
            return;
        };
        let Some(series) = found
            .card
            .series_id
            .as_ref()
            .and_then(|id| self.series.get(id))
            .and_then(Option::as_ref)
        else {
            return;
        };
        let Some(at) = series.episodes.iter().position(|e| e.id == item_id) else {
            return;
        };
        let target = at.checked_add_signed(delta).filter(|n| {
            series
                .episodes
                .get(*n)
                .is_some_and(|episode| !episode.upcoming)
        });
        if let Some(n) = target {
            self.play_episode(n);
        }
    }

    /// Asks for the sessions this user may drive, now and then while a film
    /// plays here, for the player's Cast button.
    pub(super) fn refresh_cast_devices(&mut self) {
        const EVERY: std::time::Duration = std::time::Duration::from_secs(10);
        let playing = matches!(&self.screen, Screen::Connected(view) if view.playing.is_some());
        if !playing || self.cast_asked.is_some_and(|at| at.elapsed() < EVERY) {
            return;
        }
        let (Some(client), Some(account)) = (self.client.clone(), self.config.active_account())
        else {
            return;
        };
        self.cast_asked = Some(std::time::Instant::now());
        let user_id = account.user_id.clone();
        self.spawn(crate::tasks::load_sessions(client, user_id));
    }

    /// The sessions came: those this one can send a film to.
    pub(super) fn on_sessions(&mut self, sessions: &[api::remote::SessionDto]) {
        let own = self
            .client
            .as_ref()
            .map(|client| client.auth().device_id().to_owned());
        // Only the user's own devices: another person's sessions on the
        // server are theirs to drive, even where the server would allow it.
        let user = self
            .config
            .active_account()
            .map(|account| account.user_id.clone());
        self.cast_devices = sessions
            .iter()
            .filter(|s| {
                s.supports_remote_control
                    && own.as_deref() != Some(s.device_id.as_str())
                    && user.is_some()
                    && s.user_id == user
            })
            .map(|s| (s.id.clone(), format!("{} ({})", s.device_name, s.client)))
            .collect();
        // The one cast to went away: nothing to control any more.
        if let Some((id, _)) = &self.casting
            && !self.cast_devices.iter().any(|(device, _)| device == id)
        {
            self.casting = None;
        }
    }

    /// What was done with the Cast button: send what plays here to another
    /// device, or drive the one it was sent to.
    pub(super) fn cast_act(&mut self, act: crate::player_screen::Cast) {
        use crate::player_screen::Cast;
        let Some(client) = self.client.clone() else {
            return;
        };
        match act {
            Cast::To(session) => {
                let Screen::Connected(view) = &self.screen else {
                    return;
                };
                let Some(item_id) = view.playing.as_ref().map(|p| p.item_id.clone()) else {
                    return;
                };
                let name = self
                    .cast_devices
                    .iter()
                    .find(|(id, _)| *id == session)
                    .map_or_else(String::new, |(_, name)| name.clone());
                #[allow(clippy::cast_possible_truncation, reason = "a position in ms")]
                let start = crate::player::playback()
                    .map(|(playback, _)| (playback.position * 1_000.0).round() as i64);
                // Here it waits, paused: the film is there, not here.
                crate::player::set_paused(true);
                self.casting = Some((session.clone(), name.clone()));
                self.message = Some((
                    format!("Playing on {name}"),
                    String::new(),
                    std::time::Instant::now() + std::time::Duration::from_secs(4),
                ));
                self.spawn_quietly(async move {
                    if let Err(error) = client.session_play(&session, &[item_id], start).await {
                        tracing::warn!(%error, "remote: couldn't play it on that device");
                    }
                });
            }
            Cast::Command(command) => {
                let Some((session, _)) = self.casting.clone() else {
                    return;
                };
                if command == api::remote::PlaystateCommand::Stop {
                    self.casting = None;
                }
                self.spawn_quietly(async move {
                    if let Err(error) = client.session_playstate(&session, command, None).await {
                        tracing::warn!(%error, "remote: couldn't drive that device");
                    }
                });
            }
        }
    }

    /// Runs `work` on the runtime, nothing to tell the UI after.
    fn spawn_quietly(&self, work: impl Future<Output = ()> + Send + 'static) {
        drop(self.runtime.spawn(work));
    }

    /// Picks the streams a remote `Play` asked for, once the item's details
    /// are here and it is the item that plays.
    pub(super) fn apply_remote_tracks(&mut self) {
        let Some((item_id, audio, subtitle)) = self.remote_tracks.clone() else {
            return;
        };
        let Some(detail::State::Ready(found)) = self.details.get(&item_id) else {
            return;
        };
        self.remote_tracks = None;
        let Some(streams) = &found.streams else {
            return;
        };
        let mut choice = streams.chosen(&self.egui_ctx, &item_id);
        if let Some(at) = audio.and_then(|i| streams.audio_place(i)) {
            choice.audio = at;
        }
        if let Some(at) = subtitle.and_then(|i| streams.subtitle_place(i)) {
            choice.subtitle = at;
        }
        crate::tracks::choose(&self.egui_ctx, &item_id, choice);
    }
}
