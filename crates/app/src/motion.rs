//! Motion tokens + easing for the "jelly" design language (docs/15 §15.6).
//!
//! egui has no CSS transitions, so we interpolate a 0→1 progress against frame
//! time (`ctx.animate_bool_with_time`) and *shape* it with these curves, calling
//! `ctx.request_repaint()` while animating. Honour reduced motion by snapping the
//! progress straight to its target (skip the easing).
#![allow(
    dead_code,
    reason = "motion helpers are the foundation for the M1 widget layer (features/0002); \
              not every curve is wired into a caller yet."
)]

use eframe::egui::{self, Id};

/// Animation durations in seconds — the design tokens `fast / base / slow`.
pub(crate) const DUR_FAST: f32 = 0.15;
pub(crate) const DUR_BASE: f32 = 0.24;
pub(crate) const DUR_SLOW: f32 = 0.40;

/// Smooth glide — approximates `cubic-bezier(0.16, 1, 0.30, 1)` (ease-out-quint).
/// Use for scrolls, fades, and colour transitions.
#[must_use]
pub(crate) fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(5)
}

/// The signature **jelly overshoot** — a back-ease-out that rises past `1.0`
/// (~1.07) before settling. Matches the feel of `cubic-bezier(0.34, 1.56, 0.64, 1)`.
/// Use for hover lifts, poster focus, dialog/toggle entrances, and grab blooms.
#[must_use]
pub(crate) fn ease_jelly(t: f32) -> f32 {
    const C1: f32 = 1.701_58;
    const C3: f32 = C1 + 1.0;
    let t = t.clamp(0.0, 1.0);
    1.0 + C3 * (t - 1.0).powi(3) + C1 * (t - 1.0).powi(2)
}

/// Linear interpolation from `a` to `b` by `t` (unclamped).
#[must_use]
pub(crate) fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[derive(Clone, Copy)]
struct SpringState {
    pos: f32,
    vel: f32,
}

/// Step an underdamped spring one frame with explicit simple-harmonic-motion
/// parameters: angular frequency `omega` (`2π / response_seconds`) and damping
/// ratio `zeta` (`1.0` critically damped, `< 1.0` overshoots). State lives in
/// egui memory keyed by `id`, like [`spring`]; a repaint is requested until it
/// settles.
///
/// Use this directly (instead of [`spring`]) when a caller needs a *specific*
/// documented curve rather than the house "jelly" feel — e.g. matching
/// `SwiftUI`'s `Animation.interactiveSpring()` (`response: 0.15,
/// dampingFraction: 0.86` per Apple's `SwiftUI` API reference ⇒ `omega =
/// 2π/0.15 ≈ 41.89, zeta = 0.86`) for the glass material's press feedback
/// (`widgets::glass`).
pub(crate) fn spring_with(ctx: &egui::Context, id: Id, target: f32, omega: f32, zeta: f32) -> f32 {
    let dt = ctx.input(|i| i.stable_dt).clamp(0.0, 1.0 / 30.0);
    let mut s = ctx
        .data_mut(|d| d.get_temp::<SpringState>(id))
        .unwrap_or(SpringState {
            pos: target,
            vel: 0.0,
        });
    if dt > 0.0 {
        let accel = omega * omega * (target - s.pos) - 2.0 * zeta * omega * s.vel;
        s.vel += accel * dt;
        s.pos += s.vel * dt;
        ctx.data_mut(|d| d.insert_temp(id, s));
        if (s.pos - target).abs() > 1e-3 || s.vel.abs() > 1e-3 {
            ctx.request_repaint();
        }
    }
    s.pos
}

/// Force the spring stored under `id` to start at `pos` (zero velocity) —
/// for a spring whose very first use must visibly animate *from* a known
/// rest value, not snap straight to whatever `target` it's first called
/// with. [`spring_with`]/[`spring`] seed an unseen `id` at `target` itself
/// (reasonable for "is this hovered/pressed right now", wrong for "play an
/// opening animation the first time ever this id is used" — the exact bug
/// this fixes: a card's very first expand never animated, since nothing had
/// ever called the spring before to leave it resting at `0.0`).
pub(crate) fn reset_spring(ctx: &egui::Context, id: Id, pos: f32) {
    ctx.data_mut(|d| d.insert_temp(id, SpringState { pos, vel: 0.0 }));
}

/// Step an underdamped spring one frame (the signature "jelly" feel): eases the
/// value stored under `id` toward `target`, overshooting slightly before it
/// settles. State lives in egui memory keyed by `id`; a repaint is requested
/// until it settles, so callers just read the returned value each frame.
///
/// Reusable for hover-lift, press-shrink, poster focus, toggle thumbs, and the
/// scrubber bloom. Reduced-motion is the caller's job (skip the spring, use the
/// target directly).
pub(crate) fn spring(ctx: &egui::Context, id: Id, target: f32) -> f32 {
    // Angular frequency (stiffness) and damping ratio (< 1 ⇒ overshoot). Tuned
    // snappy but calm: a small (~2%) overshoot that settles cleanly, so motion
    // reads as "buttery" rather than bouncy.
    const OMEGA: f32 = 30.0;
    const ZETA: f32 = 0.82;
    spring_with(ctx, id, target, OMEGA, ZETA)
}

/// Exponential approach toward `target` with time constant `tau` seconds —
/// for state that should glide smoothly but never overshoot (e.g. a hover
/// intensity waking up), unlike [`spring`]/[`spring_with`] which can.
/// State lives in egui memory keyed by `id`, same convention as the springs.
pub(crate) fn smooth_approach(ctx: &egui::Context, id: Id, target: f32, tau: f32) -> f32 {
    let dt = ctx.input(|i| i.stable_dt).clamp(0.0, 1.0 / 30.0);
    let mut v = ctx.data_mut(|d| d.get_temp::<f32>(id)).unwrap_or(target);
    if dt > 0.0 && tau > 0.0 {
        let k = 1.0 - (-dt / tau).exp();
        v += (target - v) * k;
        ctx.data_mut(|d| d.insert_temp(id, v));
        if (v - target).abs() > 1e-3 {
            ctx.request_repaint();
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easings_pin_their_endpoints() {
        for f in [ease_out as fn(f32) -> f32, ease_jelly] {
            assert!(f(0.0).abs() < 1e-4, "f(0) must be 0");
            assert!((f(1.0) - 1.0).abs() < 1e-4, "f(1) must be 1");
        }
    }

    #[test]
    fn jelly_overshoots_past_one() {
        let peak = [0.5_f32, 0.6, 0.7, 0.8, 0.9]
            .into_iter()
            .map(ease_jelly)
            .fold(0.0_f32, f32::max);
        assert!(
            peak > 1.0,
            "jelly easing should overshoot past 1.0, got {peak}"
        );
    }

    #[test]
    fn ease_out_clamps_out_of_range_input() {
        assert!((ease_out(-1.0) - 0.0).abs() < f32::EPSILON);
        assert!((ease_out(2.0) - 1.0).abs() < f32::EPSILON);
    }
}
