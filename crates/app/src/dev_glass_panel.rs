//! Debug-only live glass tuning (2026-11-24): one Clear↔Frosted override
//! for the card grid's control glass, so "is the glass clear enough yet"
//! doesn't need a rebuild per guess. Set from the dev menu (F1,
//! `dev_menu`); read by `library::control_glass`. Compiles to nothing in
//! release.

#![cfg(debug_assertions)]

use std::cell::RefCell;

use crate::widgets::glass::{self, GlassStyle};

thread_local! {
    /// The live override, when the dev menu's "Override control glass" is
    /// on. `None` ⇒ callers use the real `glass::control_style()`. A
    /// `thread_local` (not a field threaded through every `control_glass`
    /// call site) because this is a dev tool read from one place that has
    /// no reason to carry extra plumbing into release builds.
    static OVERRIDE: RefCell<Option<GlassStyle>> = const { RefCell::new(None) };
}

/// The current override, if the dev menu has one on.
pub(crate) fn override_style() -> Option<GlassStyle> {
    OVERRIDE.with(|cell| *cell.borrow())
}

/// Sets the override: `frostedness` 0 is [`glass::clear_style`], 1
/// [`glass::regular_style`]; `None` takes it off.
pub(crate) fn set_override(frostedness: Option<f32>) {
    OVERRIDE.with(|cell| *cell.borrow_mut() = frostedness.map(glass::style_from_intensity));
}
