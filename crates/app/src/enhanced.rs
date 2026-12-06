//! Koi Enhanced on this server: whether the companion plugin is installed,
//! which of its features are on, and whether the signed-in user administers
//! the server. Asked once per server, after signing in, and kept for the
//! session; Settings → Koi Enhanced can ask again (an admin who just
//! installed it shouldn't need a restart). The plugin and its features are
//! described in its own repository (`koi-enhanced-plugin/docs/api.md`);
//! the words here follow that doc.

use api::koi_enhanced::{FeatureState, Info};

use crate::widgets::icon::lucide;

/// What the plugin has answered.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum Answer {
    /// Not answered yet.
    #[default]
    Asking,
    /// `404`: the plugin is not installed.
    NotInstalled,
    /// The server could not be asked (network, or an unexpected answer).
    Unreachable,
    Installed(Info),
}

/// The plugin on this server, and whether the user administers it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Enhanced {
    pub(crate) answer: Answer,
    pub(crate) admin: bool,
    /// When the answer came, to say how old it is.
    pub(crate) checked: Option<std::time::Instant>,
    /// Asked again while the last answer stands: the page keeps showing
    /// that answer, so it doesn't empty and refill while the server is
    /// asked.
    pub(crate) asking: bool,
    /// Whether this Koi and the plugin work together.
    pub(crate) fit: Fit,
}

/// The oldest plugin this Koi works with.
pub(crate) const MIN_PLUGIN: (u32, u32, u32) = (0, 0, 1);

/// Whether this Koi and the server's plugin work together. When they
/// don't, every feature is off and Settings says which one to update.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum Fit {
    #[default]
    Fits,
    /// The plugin wants another Koi: the range, in words.
    KoiOutside(String),
    /// The plugin is older than [`MIN_PLUGIN`].
    PluginTooOld,
}

impl Fit {
    /// Whether Koi `koi` and plugin `info` work together. The published
    /// list's range for this plugin wins over the one the plugin reports;
    /// with neither, or a range that doesn't read, they fit. A dev build
    /// (`official` false) is never held to a range.
    pub(crate) fn of(
        info: &Info,
        listed: Option<&str>,
        koi: &api::releases::Version,
        official: bool,
    ) -> Self {
        if api::koi_enhanced::plugin_version(&info.version).is_some_and(|v| v < MIN_PLUGIN) {
            return Self::PluginTooOld;
        }
        let range = listed
            .or(info.koi.as_deref())
            .and_then(api::koi_enhanced::Range::parse);
        match range {
            Some(range) if official && !range.allows(koi) => Self::KoiOutside(
                range
                    .words()
                    .unwrap_or_else(|| "another version".to_owned()),
            ),
            _ => Self::Fits,
        }
    }

    /// What Settings says when they don't fit.
    pub(crate) fn explained(&self) -> Option<String> {
        match self {
            Self::Fits => None,
            Self::KoiOutside(range) => Some(format!(
                "This server's Koi Enhanced works with Koi {range}. Update Koi to use it."
            )),
            Self::PluginTooOld => Some(
                "This server's Koi Enhanced is too old for this Koi. Ask your server's admin to update it."
                    .to_owned(),
            ),
        }
    }
}

/// One feature, as Settings lists it: its id in the plugin, its name, its
/// icon and what it does, in a line.
pub(crate) struct Feature {
    pub(crate) id: &'static str,
    pub(crate) name: &'static str,
    pub(crate) icon: char,
    pub(crate) what: &'static str,
}

/// The spec's features, in its order.
pub(crate) const FEATURES: [Feature; 7] = [
    Feature {
        id: "syncplay-members",
        name: "Group status",
        icon: lucide::USERS_ROUND,
        what: "See who in your group is ready and who is still watching",
    },
    Feature {
        id: "watchlist",
        name: "Watchlist",
        icon: lucide::BOOKMARK_CHECK,
        what: "Take things off your watchlist as soon as you watch them",
    },
    Feature {
        id: "trakt",
        name: "Trakt",
        icon: lucide::ACTIVITY,
        what: "Link your Trakt account to track what you watch",
    },
    Feature {
        id: "letterboxd",
        name: "Letterboxd",
        icon: lucide::CLAPPERBOARD,
        what: "Link your Letterboxd account to log what you watch",
    },
    Feature {
        id: "ratings",
        name: "More ratings",
        icon: lucide::STAR,
        what: "See Rotten Tomatoes audience scores and more",
    },
    Feature {
        id: "requests",
        name: "Requests",
        icon: lucide::TICKET_PLUS,
        what: "Request films and shows that aren't on the server, and follow their download",
    },
    Feature {
        id: "upcoming",
        name: "Upcoming episodes",
        icon: lucide::CALENDAR_CLOCK,
        what: "See episodes that haven't aired yet, with their dates",
    },
];

/// What a feature is on this server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Status {
    On,
    NotInstalled,
    Off,
    NeedsSetup,
    Unavailable,
    /// This Koi and the plugin don't work together ([`Fit`]).
    Mismatch,
    /// Not known yet, or the server couldn't be asked.
    Unknown,
}

impl Status {
    /// The short word beside the feature.
    pub(crate) fn short(self) -> &'static str {
        match self {
            Self::On => "On",
            Self::NotInstalled => "Not installed",
            Self::Off => "Off",
            Self::NeedsSetup => "Needs setup",
            Self::Unavailable => "Unavailable",
            Self::Mismatch => "Needs update",
            Self::Unknown => "…",
        }
    }

    /// What it means, after the spec's words, said actively as the
    /// rest of Settings is; `None` when On or unknown.
    pub(crate) fn explained(self) -> Option<&'static str> {
        match self {
            Self::NotInstalled => {
                Some("The plugin isn't installed. Ask your server's admin to install it.")
            }
            Self::Off => Some("Your server's admin turned this off."),
            Self::NeedsSetup => Some("Your server's admin has to set this up."),
            Self::Unavailable => Some("This server's Jellyfin version doesn't support it yet."),
            // Said once for the plugin, by [`Fit::explained`].
            Self::On | Self::Mismatch | Self::Unknown => None,
        }
    }
}

impl Enhanced {
    /// How feature `id` stands on this server.
    pub(crate) fn status(&self, id: &str) -> Status {
        match &self.answer {
            Answer::Asking | Answer::Unreachable => Status::Unknown,
            Answer::NotInstalled => Status::NotInstalled,
            Answer::Installed(_) if self.fit != Fit::Fits => Status::Mismatch,
            Answer::Installed(info) => match info.state(id) {
                FeatureState::On => Status::On,
                FeatureState::Off => Status::Off,
                FeatureState::NeedsSetup => Status::NeedsSetup,
                FeatureState::Unavailable => Status::Unavailable,
            },
        }
    }

    /// Whether feature `id` is on, for the parts of the app that use it.
    pub(crate) fn is_on(&self, id: &str) -> bool {
        self.status(id) == Status::On
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_feature_is_on_only_when_the_plugin_says_so() {
        let mut enhanced = Enhanced::default();
        assert_eq!(enhanced.status("watchlist"), Status::Unknown);
        enhanced.answer = Answer::NotInstalled;
        assert_eq!(enhanced.status("watchlist"), Status::NotInstalled);
        enhanced.answer = Answer::Installed(Info {
            version: "0.2".to_owned(),
            koi: None,
            features: vec![("watchlist".to_owned(), FeatureState::On)],
        });
        assert!(enhanced.is_on("watchlist"));
        // Not listed: off.
        assert_eq!(enhanced.status("trakt"), Status::Off);
        enhanced.fit = Fit::PluginTooOld;
        assert!(!enhanced.is_on("watchlist"));
    }

    #[test]
    fn the_published_range_wins_and_dev_builds_always_fit() {
        let koi = api::releases::Version::parse("0.0.3").expect("a version");
        let info = |koi: Option<&str>| Info {
            version: "0.0.1.0".to_owned(),
            koi: koi.map(str::to_owned),
            features: Vec::new(),
        };
        assert_eq!(Fit::of(&info(None), None, &koi, true), Fit::Fits);
        assert_eq!(Fit::of(&info(Some(">=0.0.3")), None, &koi, true), Fit::Fits);
        assert_eq!(
            Fit::of(&info(Some(">=0.0.3")), Some(">=0.0.4"), &koi, true),
            Fit::KoiOutside("0.0.4 and newer".to_owned())
        );
        assert_eq!(
            Fit::of(&info(Some(">=0.0.4")), None, &koi, false),
            Fit::Fits
        );
        let old = Info {
            version: "0.0.0.0".to_owned(),
            ..info(None)
        };
        assert_eq!(Fit::of(&old, None, &koi, false), Fit::PluginTooOld);
    }
}
