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

    let dt = ctx.input(|i| i.stable_dt).clamp(0.0, 1.0 / 30.0);
    let mut s = ctx
        .data_mut(|d| d.get_temp::<SpringState>(id))
        .unwrap_or(SpringState {
            pos: target,
            vel: 0.0,
        });
    if dt > 0.0 {
        let accel = OMEGA * OMEGA * (target - s.pos) - 2.0 * ZETA * OMEGA * s.vel;
        s.vel += accel * dt;
        s.pos += s.vel * dt;
        ctx.data_mut(|d| d.insert_temp(id, s));
        if (s.pos - target).abs() > 1e-3 || s.vel.abs() > 1e-3 {
            ctx.request_repaint();
        }
    }
    s.pos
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
