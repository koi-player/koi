//! Koi's design system: what every screen is built from (features/0008,
//! ADR-0009) — tokens, motion (ADR-0008), the Liquid Glass material and its
//! shader (ADR-0010), fonts, icons and the components. It knows nothing about
//! Jellyfin, the player or the app's screens: those build on it.
//!
//! - [`ui`]: tokens, motion, material, layout, popups and the components.
//! - [`widgets`]: the glass shader, continuous corners, icons.

// Tests (and the test helpers) may unwrap and read files directly.
#![cfg_attr(
    any(test, feature = "testing"),
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::disallowed_methods,
        clippy::new_without_default
    )
)]
// An internal library of one app, not a published API: its items are `pub`
// so the app can use them, and the lints written for published APIs would
// only add noise here.
#![allow(
    clippy::must_use_candidate,
    clippy::return_self_not_must_use,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    missing_debug_implementations,
    reason = "an internal library of the Koi app, not a published API"
)]

pub mod ui;
pub mod widgets;
