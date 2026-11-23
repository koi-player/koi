//! The pre-foundation motion helpers — now a thin layer over
//! [`crate::ui::motion`] (features/0008, ADR-0008).
//!
//! The screens that have not moved onto the foundation yet (`library.rs`,
//! the interaction code in `widgets::glass`) still call these with their own
//! spring constants. Routing them through the new driver means they already
//! get what the driver gives everything else: springs that do not depend on
//! the frame rate, and the full / reduced / off policy. This file goes away
//! when its last caller has migrated (features/0008 §5, step 5).
//!
//! The old frame-stepped spring, and the "jelly" easing curves nothing
//! called any more, are gone.

use eframe::egui::{self, Id};

use crate::ui::motion::{self, Preset, spring::Spring};

/// The short duration the grid's card-hover fade uses, in seconds.
pub(crate) const DUR_FAST: f32 = 0.15;

/// Linear interpolation from `a` to `b` by `t` (unclamped).
#[must_use]
pub(crate) fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Eases the value stored under `id` toward `target` on a spring with
/// angular frequency `omega` and damping ratio `zeta`. The first time `id`
/// is seen the value starts on `target`; use [`reset_spring`] first to make
/// it animate from somewhere else.
pub(crate) fn spring_with(ctx: &egui::Context, id: Id, target: f32, omega: f32, zeta: f32) -> f32 {
    motion::animate_spring(ctx, id, target, Spring { omega, zeta })
}

/// Puts the spring stored under `id` at `pos`, at rest.
pub(crate) fn reset_spring(ctx: &egui::Context, id: Id, pos: f32) {
    motion::set(ctx, id, pos);
}

/// Glides the value stored under `id` toward `target` without overshoot.
///
/// This used to be an exponential approach with time constant `tau`; its one
/// caller passes `0.12`, which is what the `hover` preset was matched to
/// (both reach 63% in 0.12s), so the preset is used and `tau` is ignored.
pub(crate) fn smooth_approach(ctx: &egui::Context, id: Id, target: f32, _tau: f32) -> f32 {
    motion::animate(ctx, id, target, Preset::Hover)
}
