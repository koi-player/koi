//! A damped spring, solved exactly.
//!
//! The value of a spring at time `t` is a pure function of where it started,
//! how fast it was moving, and `t` — nothing is stepped frame by frame, so the
//! same animation is the same curve at 30, 60 or 144 Hz, and a test can ask for
//! the value at any instant (ADR-0008).
//!
//! Parameters follow Apple's `Spring`: a perceptual `duration` and a `bounce`
//! (0 = no overshoot). The conversion is Apple's own — mass 1, stiffness
//! `(2π / duration)²`, damping `(1 − bounce) · 4π / duration` — which is the
//! same as an angular frequency `ω = 2π / duration` and a damping ratio
//! `ζ = 1 − bounce`. It reproduces the worked example on Apple's `Spring`
//! page (`duration 0.5, bounce 0.3` → stiffness 157.9, damping 17.6); see the
//! tests.

use std::f32::consts::TAU;

/// How close to the target counts as "arrived", in the animated value's own
/// units. Apple's `Spring.settlingDuration` uses the same 0.001.
pub(crate) const SETTLE_EPSILON: f32 = 0.001;

/// Damping ratios this close to 1 are treated as exactly critical: the
/// under- and over-damped formulas both divide by `√|1 − ζ²|`.
const CRITICAL_BAND: f32 = 1e-3;

/// A spring described by its angular frequency and damping ratio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Spring {
    /// Undamped angular frequency, radians per second.
    pub(crate) omega: f32,
    /// Damping ratio: `1.0` never overshoots, below `1.0` bounces.
    pub(crate) zeta: f32,
}

impl Spring {
    /// Apple's `Spring(duration:bounce:)`. `bounce` is clamped to `0.0..=0.95`
    /// (negative bounce — over-damping — is not used by any preset, and
    /// Apple's formula for it could not be confirmed).
    #[must_use]
    pub(crate) fn from_duration_bounce(duration: f32, bounce: f32) -> Self {
        Self {
            omega: TAU / duration.max(1e-3),
            zeta: 1.0 - bounce.clamp(0.0, 0.95),
        }
    }

    /// Apple's older `spring(response:dampingFraction:)` form — the same
    /// numbers under different names.
    #[must_use]
    pub(crate) fn from_response_damping(response: f32, damping_fraction: f32) -> Self {
        Self {
            omega: TAU / response.max(1e-3),
            zeta: damping_fraction.clamp(0.05, 4.0),
        }
    }

    /// Stiffness for a mass of 1 (for display next to Apple's numbers).
    #[must_use]
    pub(crate) fn stiffness(self) -> f32 {
        self.omega * self.omega
    }

    /// Damping coefficient for a mass of 1.
    #[must_use]
    pub(crate) fn damping(self) -> f32 {
        2.0 * self.zeta * self.omega
    }

    /// The spring's state `t` seconds after it was at `offset` from its
    /// target, moving at `velocity`. Returns `(offset, velocity)` at `t`.
    ///
    /// `offset` is `value − target`, so a spring at rest on its target is
    /// `(0, 0)`.
    #[allow(
        clippy::many_single_char_names,
        reason = "the textbook symbols of the spring equation"
    )]
    #[must_use]
    pub(crate) fn eval(self, offset: f32, velocity: f32, t: f32) -> (f32, f32) {
        if t <= 0.0 {
            return (offset, velocity);
        }
        let (w, z) = (self.omega, self.zeta);
        if z < 1.0 - CRITICAL_BAND {
            let wd = w * (1.0 - z * z).sqrt();
            let decay = (-z * w * t).exp();
            let (sin, cos) = (wd * t).sin_cos();
            let b = (velocity + z * w * offset) / wd;
            let y = decay * (offset * cos + b * sin);
            let v = decay * (velocity * cos - ((z * w * velocity + w * w * offset) / wd) * sin);
            (y, v)
        } else if z > 1.0 + CRITICAL_BAND {
            let root = (z * z - 1.0).sqrt();
            let r1 = -w * (z - root);
            let r2 = -w * (z + root);
            let c1 = (velocity - r2 * offset) / (r1 - r2);
            let c2 = offset - c1;
            let (e1, e2) = ((r1 * t).exp(), (r2 * t).exp());
            (c1 * e1 + c2 * e2, c1 * r1 * e1 + c2 * r2 * e2)
        } else {
            let decay = (-w * t).exp();
            let k = velocity + w * offset;
            (decay * (offset + k * t), decay * (velocity - w * k * t))
        }
    }

    /// An upper bound on how long the spring takes to stay within
    /// [`SETTLE_EPSILON`] of its target, from `offset` at `velocity`.
    ///
    /// A bound, not the exact moment: it comes from the decay envelope, so it
    /// is never early. After this long the animation is treated as finished
    /// and stops asking for frames.
    #[allow(
        clippy::many_single_char_names,
        reason = "the textbook symbols of the spring equation"
    )]
    #[must_use]
    pub(crate) fn settle_time(self, offset: f32, velocity: f32) -> f32 {
        let (w, z) = (self.omega, self.zeta);
        if z < 1.0 - CRITICAL_BAND {
            let wd = w * (1.0 - z * z).sqrt();
            let amplitude = offset.hypot((velocity + z * w * offset) / wd);
            if amplitude <= SETTLE_EPSILON {
                return 0.0;
            }
            (amplitude / SETTLE_EPSILON).ln() / (z * w)
        } else {
            // Critical and over-damped: |y(t)| ≤ e^(−λt)·(a + b·t), with λ the
            // slower decay rate. Solved by bisection — the bound is monotone
            // once past its single hump.
            let (lambda, a, b) = if z > 1.0 + CRITICAL_BAND {
                let root = (z * z - 1.0).sqrt();
                let r1 = -w * (z - root);
                let r2 = -w * (z + root);
                let c1 = (velocity - r2 * offset) / (r1 - r2);
                (-r1, c1.abs() + (offset - c1).abs(), 0.0)
            } else {
                (w, offset.abs(), (velocity + w * offset).abs())
            };
            if a + b <= SETTLE_EPSILON * 1e-3 {
                return 0.0;
            }
            let bound = |t: f32| (-lambda * t).exp() * (a + b * t);
            let mut hi = 1.0 / lambda;
            while bound(hi) > SETTLE_EPSILON && hi < 600.0 {
                hi *= 2.0;
            }
            let mut lo = 0.0;
            for _ in 0..24 {
                let mid = 0.5 * (lo + hi);
                if bound(mid) > SETTLE_EPSILON {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            hi
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Integrates the spring equation with a very small step, as an
    /// independent check on the closed form.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::many_single_char_names,
        reason = "f64 only for the reference integration; textbook symbols"
    )]
    fn integrate(spring: Spring, y: f32, v: f32, t: f32) -> (f32, f32) {
        let steps = 200_000_u32;
        let dt = f64::from(t) / f64::from(steps);
        let (w, z) = (f64::from(spring.omega), f64::from(spring.zeta));
        let (mut y, mut v) = (f64::from(y), f64::from(v));
        for _ in 0..steps {
            let a = -w * w * y - 2.0 * z * w * v;
            v += a * dt;
            y += v * dt;
        }
        (y as f32, v as f32)
    }

    #[test]
    fn apple_example_parameters_reproduce() {
        // Apple's `Spring` overview: Spring(duration: 0.5, bounce: 0.3) is
        // (mass 1.0, stiffness 157.9, damping 17.6).
        let spring = Spring::from_duration_bounce(0.5, 0.3);
        assert!(
            (spring.stiffness() - 157.9).abs() < 0.1,
            "{}",
            spring.stiffness()
        );
        assert!(
            (spring.damping() - 17.6).abs() < 0.1,
            "{}",
            spring.damping()
        );
    }

    #[test]
    fn closed_form_matches_fine_integration_in_every_regime() {
        for zeta in [0.3, 0.7, 0.9, 1.0, 1.6] {
            let spring = Spring { omega: 14.0, zeta };
            for t in [0.05, 0.2, 0.6] {
                let (y, v) = spring.eval(-1.0, 3.0, t);
                let (ey, ev) = integrate(spring, -1.0, 3.0, t);
                assert!((y - ey).abs() < 2e-3, "zeta {zeta} t {t}: y {y} vs {ey}");
                assert!((v - ev).abs() < 2e-2, "zeta {zeta} t {t}: v {v} vs {ev}");
            }
        }
    }

    #[test]
    fn splitting_the_time_in_two_gives_the_same_answer() {
        // The property frame-rate independence rests on: evaluating to 0.3s
        // directly equals evaluating to 0.1s and continuing from there.
        let spring = Spring::from_duration_bounce(0.42, 0.10);
        let direct = spring.eval(-1.0, 0.0, 0.3);
        let (y, v) = spring.eval(-1.0, 0.0, 0.1);
        let stepped = spring.eval(y, v, 0.2);
        assert!((direct.0 - stepped.0).abs() < 1e-5);
        assert!((direct.1 - stepped.1).abs() < 1e-4);
    }

    #[test]
    fn critically_damped_never_overshoots_and_bouncy_does() {
        let smooth = Spring::from_duration_bounce(0.5, 0.0);
        let bouncy = Spring::from_duration_bounce(0.5, 0.3);
        let mut smooth_max = f32::MIN;
        let mut bouncy_max = f32::MIN;
        for i in 0..400_u16 {
            let t = f32::from(i) * 0.005;
            smooth_max = smooth_max.max(smooth.eval(-1.0, 0.0, t).0);
            bouncy_max = bouncy_max.max(bouncy.eval(-1.0, 0.0, t).0);
        }
        assert!(smooth_max <= 1e-4, "smooth overshot by {smooth_max}");
        assert!(
            bouncy_max > 0.03,
            "bouncy should overshoot, peak {bouncy_max}"
        );
    }

    #[test]
    fn settle_time_is_never_early() {
        for spring in [
            Spring::from_response_damping(0.15, 0.86),
            Spring::from_duration_bounce(0.5, 0.0),
            Spring::from_duration_bounce(0.5, 0.15),
            Spring::from_duration_bounce(0.5, 0.3),
            Spring {
                omega: 10.0,
                zeta: 1.8,
            },
        ] {
            let settle = spring.settle_time(-1.0, 0.0);
            assert!(settle > 0.0 && settle < 3.0, "{spring:?}: {settle}");
            for i in 0..200_u16 {
                let t = settle + f32::from(i) * 0.01;
                let (y, _) = spring.eval(-1.0, 0.0, t);
                assert!(y.abs() <= SETTLE_EPSILON * 1.01, "{spring:?} at {t}: {y}");
            }
        }
    }
}
