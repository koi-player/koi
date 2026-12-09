//! The demo player: the welcome tour's player steps show
//! the real player screen (`player_screen`), full screen, on Big Buck Bunny
//! muted, its controls kept up — what the tour points at. A film from the
//! internet rather than the server: nothing is reported to the server or
//! to Discord. Its opening titles are a made-up intro, so the real Skip
//! intro button is there to point at.

use eframe::egui;

use crate::images::ImageStore;
use crate::player_screen::Act;
use crate::segments::{Segment, SkipMode};
use crate::session::NowPlaying;

/// Big Buck Bunny (Blender Foundation, CC BY 3.0): Wikimedia Commons'
/// 1080p VP9, about 3.8 Mbit/s (720p at 0.8 Mbit/s was too
/// soft).
pub(crate) const FILM_URL: &str = "https://upload.wikimedia.org/wikipedia/commons/transcoded/c/c0/Big_Buck_Bunny_4K.webm/Big_Buck_Bunny_4K.webm.1080p.vp9.webm";
const FILM_TITLE: &str = "Big Buck Bunny";
/// Not a server item: the player screen only needs a name for it.
const FILM_ID: &str = "koi-demo-big-buck-bunny";
/// The film's opening titles, offered as an intro to skip.
const INTRO: (f64, f64) = (0.0, 26.0);

/// The demo player's state.
#[derive(Debug, Default)]
pub(crate) struct Demo {
    open: bool,
    /// How full screen the window was before.
    was_fullscreen: bool,
}

impl Demo {
    /// Starts it: full screen, the film playing from its start, muted.
    pub(crate) fn open(&mut self, ctx: &egui::Context) {
        if self.open {
            return;
        }
        self.open = true;
        self.was_fullscreen = crate::player::fullscreen::is_on(ctx);
        crate::player::fullscreen::set(ctx, true);
        crate::player::load(FILM_URL, &crate::player::PlayOptions::default());
        crate::player::commit_playback();
        crate::player::set_mute(true);
    }

    /// Stops it, and puts the window back as it was.
    pub(crate) fn close(&mut self, ctx: &egui::Context) {
        if !self.open {
            return;
        }
        self.open = false;
        crate::player::stop();
        crate::player::fullscreen::set(ctx, self.was_fullscreen);
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    /// Draws the player over `ui`, and does what its controls ask (play,
    /// pause, seek, volume, speed; nothing that leaves it).
    pub(crate) fn show(
        &self,
        ui: &mut egui::Ui,
        images: &ImageStore,
        group: &crate::together_ui::GroupView,
    ) {
        if !self.open {
            return;
        }
        let intro = [Segment {
            kind: api::SegmentKind::Intro,
            start: INTRO.0,
            end: INTRO.1,
        }];
        let extras = crate::player_screen::Extras {
            segments: &intro,
            series: None,
            // A button to point at, whatever the setting.
            skip: SkipMode::Ask,
            autoplay_next: false,
            play_on: false,
            autoplay_secs: 10.0,
            show_ends_at: false,
            devices: &[],
            casting: None,
            quality: crate::player_screen::QualityState::default(),
            group,
            keep_controls: true,
            max_volume: 100.0,
            picks: &[],
            credits_view: false,
        };
        let playing = NowPlaying {
            item_id: FILM_ID.to_owned(),
            title: FILM_TITLE.to_owned(),
        };
        for act in crate::player_screen::show(ui, &playing, None, images, extras) {
            match act {
                Act::Pause => crate::player::toggle_pause(),
                Act::Seek { to, exact } => {
                    let _ = crate::player::seek(to, exact);
                }
                Act::Volume(volume) => crate::player::set_volume(volume.clamp(0.0, 100.0)),
                Act::Mute(mute) => crate::player::set_mute(mute),
                Act::Speed(speed) => crate::player::set_speed(speed),
                // Full screen it stays; no tracks, episodes, picks, group,
                // and the tour decides when it closes.
                Act::Close
                | Act::Fullscreen(_)
                | Act::Tracks(_)
                | Act::SubDelay(_)
                | Act::Cast(_)
                | Act::Quality(_)
                | Act::SpeedTest
                | Act::Episode(_)
                | Act::Group(_)
                | Act::Play(..) => {}
            }
        }
    }
}
