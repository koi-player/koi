//! Koi Enhanced on this server: whether the companion
//! plugin is installed, which of its features are on, and whether the
//! signed-in user administers the server. Asked once per server, after
//! signing in, and kept for the session; Settings → Koi Enhanced can ask
//! again (an admin who just installed it shouldn't need a restart). The plugin and its features are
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
            Self::On | Self::Unknown => None,
        }
    }
}

impl Enhanced {
    /// How feature `id` stands on this server.
    pub(crate) fn status(&self, id: &str) -> Status {
        match &self.answer {
            Answer::Asking | Answer::Unreachable => Status::Unknown,
            Answer::NotInstalled => Status::NotInstalled,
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
            features: vec![("watchlist".to_owned(), FeatureState::On)],
        });
        assert!(enhanced.is_on("watchlist"));
        // Not listed: off.
        assert_eq!(enhanced.status("trakt"), Status::Off);
    }
}
