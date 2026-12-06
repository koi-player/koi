//! What the operating system shows and sends of what plays: on Windows, the
//! system media controls (the media card in the volume flyout and on the
//! lock screen, and the play, pause, next and previous keys of a keyboard or
//! headset) and the progress bar on the taskbar button.
//!
//! [`OsMedia::update`] is told once a frame what plays ([`Info`], or
//! nothing); [`OsMedia::keys`] says what the system asked for since then.
//! The system is talked to on a thread of its own: its calls go to another
//! process and may wait, which the UI thread never does. Other platforms
//! have no implementation yet, and both calls do nothing there.

#[cfg(windows)]
mod win;

#[cfg(windows)]
use win as imp;

#[cfg(not(windows))]
mod imp {
    use super::{Info, Key};

    pub(super) struct Imp;

    impl Imp {
        pub(super) fn new(_frame: &eframe::Frame, _ctx: &eframe::egui::Context) -> Option<Self> {
            None
        }
        pub(super) fn show(&mut self, _info: Option<Info>) {}
        pub(super) fn keys(&mut self) -> Vec<Key> {
            Vec::new()
        }
    }
}

/// Gives this process Koi's application id, by which Windows finds the name
/// and icon for its media card: those of the installed Start menu shortcut
/// that carries the same id. Call before the window is made, which takes
/// the process's id. Nothing on other systems.
pub(crate) fn set_app_id() {
    #[cfg(windows)]
    win::set_app_id();
}

/// What plays, for the system to show.
#[derive(Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent facts of one moment"
)]
pub(crate) struct Info {
    pub(crate) title: String,
    /// The line under it: an episode's series and number, a film's year.
    pub(crate) subtitle: String,
    /// A picture for the system to fetch itself, so with no token in it.
    pub(crate) art_url: Option<String>,
    pub(crate) playing: bool,
    /// Waiting for data: neither playing nor paused.
    pub(crate) waiting: bool,
    pub(crate) position_ms: i64,
    /// 0 until it is known.
    pub(crate) duration_ms: i64,
    /// How fast it plays (1 is normal), so the system moves its place along
    /// at the same pace.
    pub(crate) speed: f64,
    pub(crate) can_previous: bool,
    pub(crate) can_next: bool,
}

impl Info {
    /// Whether the system needs to hear of `self` when it was last told
    /// `before`: anything but the place, which it moves along by itself,
    /// changed, or the place moved a second or more.
    fn differs(&self, before: &Self) -> bool {
        let place = |info: &Self| Self {
            position_ms: 0,
            ..info.clone()
        };
        place(self) != place(before) || (self.position_ms - before.position_ms).abs() >= 1_000
    }
}

/// What the system asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Key {
    Play,
    Pause,
    Next,
    Previous,
    Stop,
    /// Jump to this place, in ms.
    Seek(i64),
}

/// The system's media controls and the taskbar button for this window.
#[derive(Default)]
pub(crate) struct OsMedia {
    imp: Option<imp::Imp>,
    /// Set up once the window exists; not tried again after it failed.
    tried: bool,
    /// Whether the system was sent anything yet, and what it was last sent
    /// (`None`: nothing plays).
    told: bool,
    sent: Option<Info>,
}

impl OsMedia {
    /// Shows `info` (what plays, or nothing) to the system. Call once a
    /// frame; only what the system needs to hear is sent.
    pub(crate) fn update(
        &mut self,
        frame: &eframe::Frame,
        ctx: &eframe::egui::Context,
        info: Option<Info>,
    ) {
        if !self.tried {
            self.tried = true;
            self.imp = imp::Imp::new(frame, ctx);
        }
        let Some(imp) = &mut self.imp else {
            return;
        };
        let send = match (&self.sent, &info) {
            _ if !self.told => true,
            (Some(before), Some(now)) => now.differs(before),
            (before, now) => before.is_some() != now.is_some(),
        };
        if send {
            imp.show(info.clone());
            self.told = true;
            self.sent = info;
        }
    }

    /// What the system asked for since this was last called.
    pub(crate) fn keys(&mut self) -> Vec<Key> {
        self.imp.as_mut().map_or_else(Vec::new, imp::Imp::keys)
    }
}

#[cfg(test)]
mod tests {
    use super::Info;

    fn info(position_ms: i64) -> Info {
        Info {
            title: "Film".to_owned(),
            subtitle: String::new(),
            art_url: None,
            playing: true,
            waiting: false,
            position_ms,
            duration_ms: 60_000,
            speed: 1.0,
            can_previous: false,
            can_next: false,
        }
    }

    #[test]
    fn the_place_alone_is_sent_once_a_second() {
        assert!(!info(10_400).differs(&info(10_000)));
        assert!(info(11_000).differs(&info(10_000)));
        assert!(info(2_000).differs(&info(10_000)));
        let paused = Info {
            playing: false,
            ..info(10_000)
        };
        assert!(paused.differs(&info(10_000)));
    }
}
