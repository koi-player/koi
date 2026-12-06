//! The film in the player, as the system's media controls see it: what
//! they show (`os_media::Info`) and what their keys and buttons do.

use super::{KoiApp, Screen, detail};
use crate::os_media::{Info, Key};
use crate::player_screen::Act;

/// How wide a picture the system is given: its card shows it small.
const ART_PX: u32 = 512;

impl KoiApp {
    /// Shows what plays to the system and does what its keys ask. Runs from
    /// `logic`, which eframe calls while the window is hidden or minimised
    /// too, as long as something woke it: a key wakes it.
    pub(super) fn os_media_frame(&mut self, frame: &eframe::Frame) {
        let info = self.os_media_info();
        self.os_media.update(frame, &self.egui_ctx, info);
        let keys = self.os_media.keys();
        if !keys.is_empty() {
            for key in keys {
                self.os_media_key(key);
            }
            // The next pass tells the system what the keys changed.
            self.egui_ctx.request_repaint();
        }
    }

    /// The film or episode in the player, once its first picture is there.
    fn os_media_info(&self) -> Option<Info> {
        let Screen::Connected(view) = &self.screen else {
            return None;
        };
        let playing = view.playing.as_ref()?;
        if !crate::player::video_ready() {
            return None;
        }
        let (playback, paused) = crate::player::playback()?;
        let card = match self.details.get(&playing.item_id) {
            Some(detail::State::Ready(found)) => Some(&found.card),
            _ => None,
        };
        let (title, subtitle) = card.map_or_else(
            || (playing.title.clone(), String::new()),
            |card| (card.title.clone(), card.subtitle.clone()),
        );
        let art_url = card.zip(self.client.as_ref()).and_then(|(card, client)| {
            let tag = card.image_tag.as_deref()?;
            Some(client.public_image_url(&card.art_id, api::ImageType::Primary, Some(tag), ART_PX))
        });
        let (previous, next) = self.episode_steps();
        #[allow(clippy::cast_possible_truncation, reason = "a place in ms")]
        let ms = |seconds: f64| (seconds * 1_000.0).round() as i64;
        Some(Info {
            title,
            subtitle,
            art_url,
            playing: !paused && !playback.ended,
            waiting: playback.waiting && !paused,
            position_ms: ms(playback.position),
            duration_ms: ms(playback.duration),
            speed: if playback.speed > 0.0 {
                playback.speed
            } else {
                1.0
            },
            can_previous: previous.is_some(),
            can_next: next.is_some(),
        })
    }

    /// A media key, or a button on the system's card. Each goes through
    /// the player's own controls, so a watch-together group hears it.
    fn os_media_key(&mut self, key: Key) {
        let Some((_, paused)) = crate::player::playback() else {
            return;
        };
        if !matches!(&self.screen, Screen::Connected(view) if view.playing.is_some()) {
            return;
        }
        tracing::debug!(?key, "media keys: pressed");
        match key {
            // The player's pause toggles: only when it changes something,
            // so Play on a film that plays leaves it playing.
            Key::Play if paused => self.player_act(Act::Pause),
            Key::Pause | Key::Stop if !paused => self.player_act(Act::Pause),
            Key::Play | Key::Pause | Key::Stop => {}
            #[allow(clippy::cast_precision_loss, reason = "a place in ms")]
            Key::Seek(ms) => self.player_act(Act::Seek {
                to: ms as f64 / 1_000.0,
                exact: true,
            }),
            Key::Next => {
                if let (_, Some(n)) = self.episode_steps() {
                    self.player_act(Act::Episode(n));
                }
            }
            Key::Previous => {
                if let (Some(n), _) = self.episode_steps() {
                    self.player_act(Act::Episode(n));
                }
            }
        }
    }
}
