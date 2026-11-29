//! Koi's video player: libmpv driven through its render API into the app's
//! own OpenGL context (docs/05, features/0005). Commands go to a control
//! thread and mpv's events come back from an events thread, so the UI thread
//! never calls mpv's client API (ADR-0006, docs/13 L-0010). All of mpv's
//! `unsafe` lives here.
//!
//! The player's screen — its controls, chapters, episodes — is the app's
//! (`player_screen`); this crate is only the engine.

// Tests (and the test helpers) may unwrap and read files directly.
#![cfg_attr(
    test,
    allow(clippy::unwrap_used, clippy::expect_used, clippy::disallowed_methods)
)]
#![allow(
    clippy::must_use_candidate,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    missing_debug_implementations,
    reason = "an internal library of the Koi app, not a published API"
)]

pub mod player;
