//! Koi's settings and saved accounts: what is in the files
//! ([`Config`], [`accounts`]), where they are ([`AppPaths`]), how they are
//! written so none is ever half-written ([`store`]), and how a file an
//! older Koi wrote is brought up to date ([`migrations`]).
//!
//! What a setting *does* (the type it scales, the theme it resolves to) is
//! the app's. This crate knows nothing of the UI, the player or the server.

// Tests may unwrap and read files directly.
#![cfg_attr(
    test,
    allow(clippy::unwrap_used, clippy::expect_used, clippy::disallowed_methods)
)]
#![allow(
    clippy::must_use_candidate,
    clippy::missing_errors_doc,
    reason = "an internal library of the Koi app, not a published API"
)]

use std::path::PathBuf;

pub mod accounts;
pub mod migrations;
mod paths;
pub mod quality;
mod repair;
mod schema;
mod settings;
pub mod store;

pub use accounts::{Account, Change};
pub use paths::{
    ACCOUNT_VAR, APP_NAME, AppPaths, OFFICIAL, PORTABLE_MARKER, WINDOW_VAR, credential_service,
    next_window,
};
pub use schema::sections::{
    AUTOPLAY_DEFAULT, AccountDiscord, AccountPrefs, AccountRatings, Appearance, Audio, Autoplay,
    Browsing, Connection, Device, Discord, DiscordPrefs, EQ_BANDS, Edge, Glass, Libraries,
    Playback, Ratings, Seen, Subtitles, Updates,
};
pub use schema::{AUTOPLAY_MAX, AUTOPLAY_STEP, Config};
pub use settings::{
    Equalizer, ItemView, Motion, NextEpisode, PosterSize, RatingSource, SearchButton, SkipMode,
    Speakers, SubtitleColour, SubtitleEdge, SubtitleMode, SubtitleSize, TextSize, Theme,
    UpdateChannel,
};

/// Which of Koi's files: each has its own fields, so its own migrations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A window's `config.toml`.
    Config,
    /// The shared `accounts.toml`.
    Accounts,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{what} {}: {source}", path.display())]
    Io {
        what: &'static str,
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("couldn't write the settings as TOML: {0}")]
    Serialize(#[from] toml::ser::Error),
    #[error("couldn't find a home folder for Koi's settings")]
    NoHome,
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// The time now, in Unix seconds.
pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

#[cfg(test)]
mod testing {
    /// An empty folder of its own for one test.
    pub(crate) fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("koi-config-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
}
