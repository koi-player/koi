//! Debug-only live glass-tuning panel (2026-11-24): a floating egui window
//! with one Clear↔Frosted slider, so the "is the control glass clear enough
//! yet" feedback loop doesn't need a full rebuild per guess. Debug builds
//! only — the whole module compiles to nothing in release, and every call
//! site in `library.rs` is itself `#[cfg(debug_assertions)]`-gated.

// Its `thread_local!` is already `const`; Clippy 1.96's
// `missing_const_for_thread_local` fires on it anyway (docs/16 §16.3).
#![allow(
    clippy::missing_const_for_thread_local,
    reason = "already const; a false positive in Clippy 1.96"
)]
#![cfg(debug_assertions)]

use std::cell::RefCell;

use eframe::egui;

use crate::widgets::glass::{self, GlassStyle};

thread_local! {
    /// The live override, when the panel's "Override control glass" box is
    /// checked. `None` ⇒ callers should use the real `glass::control_style()`
    /// unmodified. A `thread_local` (not a field threaded through every
    /// `control_glass` call site) because this is a dev tool read from one
    /// place (`library::control_glass`) that has no reason to carry extra
    /// plumbing into release builds.
    static OVERRIDE: RefCell<Option<GlassStyle>> = const { RefCell::new(None) };
}

/// The current override, if the panel's checkbox is enabled.
pub(crate) fn override_style() -> Option<GlassStyle> {
    OVERRIDE.with(|cell| *cell.borrow())
}

/// Owns the panel's slider state.
pub(crate) struct DebugPanel {
    enabled: bool,
    /// `0.0` = [`glass::clear_style`], `1.0` = [`glass::regular_style`] (same
    /// blend [`glass::style_from_intensity`] already does).
    frostedness: f32,
}

impl Default for DebugPanel {
    fn default() -> Self {
        Self {
            enabled: false,
            frostedness: 0.0,
        }
    }
}

impl DebugPanel {
    /// Draw the panel and publish its current style as the live override
    /// (or clear the override, if unchecked). Call once per frame.
    pub(crate) fn show(&mut self, ctx: &egui::Context) {
        if crate::dev_chrome::hidden() {
            OVERRIDE.with(|cell| *cell.borrow_mut() = None);
            return;
        }
        egui::Window::new("Glass debug (dev only)")
            .default_pos([16.0, 70.0])
            .show(ctx, |ui| {
                ui.checkbox(&mut self.enabled, "Override control glass");
                ui.add_enabled(
                    self.enabled,
                    egui::Slider::new(&mut self.frostedness, 0.0..=1.0)
                        .text("Clear ↔ Frosted")
                        .show_value(false),
                );
            });
        OVERRIDE.with(|cell| {
            *cell.borrow_mut() = self
                .enabled
                .then(|| glass::style_from_intensity(self.frostedness));
        });
    }
}
