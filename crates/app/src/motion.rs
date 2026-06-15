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
