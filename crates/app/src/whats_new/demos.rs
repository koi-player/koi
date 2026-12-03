//! The examples at the top of What's new's steps: small mock-ups of what
//! changed, built from the design system's own components so they look as
//! the real thing does, and that can be tried — a section chosen, a menu
//! opened, a colour picked. Not the real screens: those need a server and
//! a signed-in session, and a mock-up shows only the part that changed.
//!
//! Empty until the next release's notes are written: each release adds its
//! own examples here and the old ones go (`.claude/skills/whats-new/SKILL.md`).

use eframe::egui::{self, Rect};

/// Which example a highlight shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Demo {}

/// What has been tried in the examples, while the card is open. Braced,
/// not a unit struct, so the card's `State::default()` stays as it is when
/// the next examples give it fields.
#[derive(Clone, Debug, Default)]
pub(crate) struct State {}

/// Draws `demo` in `rect`.
pub(crate) fn show(_ui: &mut egui::Ui, _rect: Rect, demo: Demo, _state: &mut State) {
    match demo {}
}
