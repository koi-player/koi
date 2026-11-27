//! The named motion presets. A component names a preset; it never writes a
//! duration or a spring constant of its own (ADR-0008, ADR-0009 rule 3).
//!
//! Every number here is labelled with where it comes from. "Apple" means the
//! value is on Apple's `SwiftUI` reference pages (fetched 2026-11-23, see
//! features/0008 §3); "ours" means Apple publishes nothing for it and the
//! value is this project's own.

use super::spring::Spring;

/// One of the named motions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Preset {
    /// Press-down and release on a control; anything following the pointer.
    /// Apple: `interactiveSpring(response: 0.15, dampingFraction: 0.86)`.
    Press,
    /// Hover highlight, glass "waking up". Ours — Apple publishes no hover
    /// timing; `duration 0.35, bounce 0` reaches 63% in 0.12s.
    Hover,
    /// Small state changes that should feel alive: a toggle, a sliding pill.
    /// Apple: `.snappy` (`duration 0.5`, bounce `0.15`).
    Snappy,
    /// The default when unsure: larger things that must not bounce.
    /// Apple: `.smooth` (`duration 0.5`, bounce `0`).
    Smooth,
    /// Glass materialising and morphing — and nothing else.
    /// Apple: `.bouncy` (`duration 0.5`, bounce `0.3`).
    Bouncy,
    /// The squash and stretch of a knob being dragged: it widens with speed
    /// and, when the drag stops, swings past round — taller than wide — before
    /// it settles. Ours: Apple shows the behaviour (its slider thumb "keeps
    /// its momentum and stretches") but gives no numbers; `duration 0.32,
    /// bounce 0.5` was matched by eye to Apple's adoption-guide video.
    Wobble,
    /// Something small popping up over the page: a popover, a dialog. Ours
    /// — Apple publishes no timing for these, and its `.snappy` (half a
    /// second) felt slow on them.
    /// It is for arriving only: what pops up leaves on [`Self::FadeQuick`],
    /// because something dismissed should be gone at once. (A list that
    /// comes out of a button is not this: it is the button changing shape,
    /// and moves on [`Self::Snappy`] both ways — `ui::popup::morph`.)
    Pop,
    /// A menu opening where the pointer is — a right-click menu. Quicker
    /// than [`Self::Pop`]: it grows from a point, under the hand that asked
    /// for it, and `pop` felt slow there.
    /// Ours. It leaves on [`Self::FadeQuick`], as `pop` does.
    PopQuick,
    /// A control changing into another and back — the search button growing
    /// into its field: quick, with one short bounce at each end. Ours:
    /// `bouncy` (half a second) was too slow there and bounced too long.
    Morph,
    /// Card → detail → fullscreen. Ours: exactly the zoom the app shipped
    /// with (`2π / 0.42`, damping ratio `0.9`).
    Expand,
    /// Content cross-fades, and what large movements become under the
    /// reduced policy. Curve Apple's (`UnitCurve.easeInOut`); 0.30s ours.
    Fade,
    /// Small reveals, and what small movements become when reduced. Ours.
    FadeQuick,
}

/// How a preset moves a value from one place to another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Timing {
    /// A spring: keeps its velocity when retargeted.
    Spring(Spring),
    /// A fixed duration with Apple's ease-in-out curve.
    Ease { duration: f32 },
}

impl Preset {
    /// Every preset, in the order the gallery shows them.
    pub(crate) const ALL: [Self; 12] = [
        Self::Press,
        Self::Hover,
        Self::Snappy,
        Self::Smooth,
        Self::Bouncy,
        Self::Wobble,
        Self::Pop,
        Self::PopQuick,
        Self::Morph,
        Self::Expand,
        Self::Fade,
        Self::FadeQuick,
    ];

    /// The preset's timing under the full policy.
    #[must_use]
    pub(crate) fn timing(self) -> Timing {
        match self {
            Self::Press => Timing::Spring(Spring::from_response_damping(0.15, 0.86)),
            Self::Hover => Timing::Spring(Spring::from_duration_bounce(0.35, 0.0)),
            Self::Snappy => Timing::Spring(Spring::from_duration_bounce(0.5, 0.15)),
            Self::Smooth => Timing::Spring(Spring::from_duration_bounce(0.5, 0.0)),
            Self::Bouncy => Timing::Spring(Spring::from_duration_bounce(0.5, 0.3)),
            Self::Wobble => Timing::Spring(Spring::from_duration_bounce(0.32, 0.5)),
            Self::Pop => Timing::Spring(Spring::from_duration_bounce(0.26, 0.12)),
            Self::PopQuick => Timing::Spring(Spring::from_duration_bounce(0.16, 0.1)),
            Self::Morph => Timing::Spring(Spring::from_duration_bounce(0.3, 0.22)),
            Self::Expand => Timing::Spring(Spring::from_duration_bounce(0.42, 0.10)),
            Self::Fade => Timing::Ease { duration: 0.30 },
            Self::FadeQuick => Timing::Ease { duration: 0.15 },
        }
    }

    /// `true` for presets that move, scale or reshape something; `false` for
    /// highlights and fades. The reduced policy treats the two differently.
    #[must_use]
    pub(crate) fn is_movement(self) -> bool {
        matches!(
            self,
            Self::Press
                | Self::Snappy
                | Self::Smooth
                | Self::Bouncy
                | Self::Wobble
                | Self::Pop
                | Self::PopQuick
                | Self::Morph
                | Self::Expand
        )
    }

    /// The fade that stands in for this movement under the reduced policy:
    /// the long one for large movements, the quick one for small ones.
    #[must_use]
    pub(crate) fn reduced_fade(self) -> Self {
        match self {
            Self::Expand | Self::Smooth | Self::Fade => Self::Fade,
            _ => Self::FadeQuick,
        }
    }

    /// The name used in code and in the gallery.
    #[must_use]
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Press => "press",
            Self::Hover => "hover",
            Self::Snappy => "snappy",
            Self::Smooth => "smooth",
            Self::Bouncy => "bouncy",
            Self::Wobble => "wobble",
            Self::Pop => "pop",
            Self::PopQuick => "pop_quick",
            Self::Morph => "morph",
            Self::Expand => "expand",
            Self::Fade => "fade",
            Self::FadeQuick => "fade_quick",
        }
    }

    /// The parameters as the gallery prints them.
    #[must_use]
    pub(crate) fn parameters(self) -> &'static str {
        match self {
            Self::Press => "spring · response 0.15 · damping 0.86",
            Self::Hover => "spring · duration 0.35 · bounce 0",
            Self::Snappy => "spring · duration 0.5 · bounce 0.15",
            Self::Smooth => "spring · duration 0.5 · bounce 0",
            Self::Bouncy => "spring · duration 0.5 · bounce 0.3",
            Self::Wobble => "spring · duration 0.32 · bounce 0.5",
            Self::Pop => "spring · duration 0.26 · bounce 0.12",
            Self::PopQuick => "spring · duration 0.16 · bounce 0.1",
            Self::Morph => "spring · duration 0.3 · bounce 0.22",
            Self::Expand => "spring · duration 0.42 · bounce 0.10",
            Self::Fade => "ease-in-out · 0.30 s",
            Self::FadeQuick => "ease-in-out · 0.15 s",
        }
    }

    /// Where the numbers come from, as the gallery prints it.
    #[must_use]
    pub(crate) fn source(self) -> &'static str {
        match self {
            Self::Press => "Apple · interactiveSpring",
            Self::Snappy => "Apple · .snappy",
            Self::Smooth => "Apple · .smooth",
            Self::Bouncy => "Apple · .bouncy",
            Self::Wobble => "ours · matched by eye to Apple's slider video",
            Self::Pop => "ours · Apple publishes no menu timing",
            Self::PopQuick => "ours · pop, quicker, for a menu at the pointer",
            Self::Morph => "ours · bouncy, quicker and with a shorter bounce",
            Self::Hover => "ours · Apple publishes no hover timing",
            Self::Expand => "ours · the card zoom as shipped",
            Self::Fade => "curve Apple, duration ours",
            Self::FadeQuick => "ours",
        }
    }

    /// What the preset is for, as the gallery prints it.
    #[must_use]
    pub(crate) fn purpose(self) -> &'static str {
        match self {
            Self::Press => "press and release; anything following the pointer",
            Self::Hover => "hover highlight, glass waking up",
            Self::Snappy => "toggles, sliding pills",
            Self::Smooth => "the default: larger things that must not bounce",
            Self::Bouncy => "glass appearing and morphing only",
            Self::Wobble => "a dragged knob's squash and stretch",
            Self::Pop => "menus, popovers and dialogs arriving (they leave on fade_quick)",
            Self::PopQuick => {
                "right-click menus arriving at the pointer (they leave on fade_quick)"
            }
            Self::Morph => "the search button growing into its field, and back",
            Self::Expand => "card → detail → fullscreen",
            Self::Fade => "content cross-fades; large movement when reduced",
            Self::FadeQuick => "small reveals; small movement when reduced",
        }
    }
}

impl Timing {
    /// The value at `t` seconds of a move that started at `from` with
    /// `velocity` and is heading for `target`. Returns `(value, velocity)`.
    #[must_use]
    pub(crate) fn sample(self, from: f32, velocity: f32, target: f32, t: f32) -> (f32, f32) {
        match self {
            Self::Spring(spring) => {
                let (offset, velocity) = spring.eval(from - target, velocity, t);
                (target + offset, velocity)
            }
            Self::Ease { duration } => {
                if t >= duration {
                    (target, 0.0)
                } else {
                    let p = ease_in_out((t / duration.max(1e-4)).max(0.0));
                    (from + (target - from) * p, 0.0)
                }
            }
        }
    }

    /// How long until a move from `from` (at `velocity`) to `target` is over.
    #[must_use]
    pub(crate) fn settle_time(self, from: f32, velocity: f32, target: f32) -> f32 {
        match self {
            Self::Spring(spring) => spring.settle_time(from - target, velocity),
            Self::Ease { duration } => duration,
        }
    }
}

/// Apple's `UnitCurve.easeInOut`: a cubic Bézier with control points
/// `(0.42, 0)` and `(0.58, 1)`. Maps progress in time (`0..=1`) to progress
/// in value.
#[must_use]
pub(crate) fn ease_in_out(x: f32) -> f32 {
    const X1: f32 = 0.42;
    const X2: f32 = 0.58;
    const Y1: f32 = 0.0;
    const Y2: f32 = 1.0;
    let x = x.clamp(0.0, 1.0);
    // Solve the curve's x(s) = x for the parameter s (Newton, then a few
    // bisection steps as a guard), and read off y(s).
    let bezier = |s: f32, p1: f32, p2: f32| {
        let inv = 1.0 - s;
        3.0 * inv * inv * s * p1 + 3.0 * inv * s * s * p2 + s * s * s
    };
    let slope = |s: f32, p1: f32, p2: f32| {
        let inv = 1.0 - s;
        3.0 * inv * inv * p1 + 6.0 * inv * s * (p2 - p1) + 3.0 * s * s * (1.0 - p2)
    };
    let mut s = x;
    for _ in 0..6 {
        let dx = slope(s, X1, X2);
        if dx.abs() < 1e-5 {
            break;
        }
        s = (s - (bezier(s, X1, X2) - x) / dx).clamp(0.0, 1.0);
    }
    if (bezier(s, X1, X2) - x).abs() > 1e-4 {
        let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
        for _ in 0..20 {
            s = f32::midpoint(lo, hi);
            if bezier(s, X1, X2) < x {
                lo = s;
            } else {
                hi = s;
            }
        }
    }
    bezier(s, Y1, Y2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ease_in_out_hits_its_ends_and_is_symmetric() {
        assert!(ease_in_out(0.0).abs() < 1e-4);
        assert!((ease_in_out(1.0) - 1.0).abs() < 1e-4);
        assert!((ease_in_out(0.5) - 0.5).abs() < 1e-3);
        for x in [0.1, 0.25, 0.4] {
            let sum = ease_in_out(x) + ease_in_out(1.0 - x);
            assert!((sum - 1.0).abs() < 2e-3, "asymmetric at {x}: {sum}");
        }
        // Slow start: well below the straight line early on.
        assert!(ease_in_out(0.2) < 0.12);
    }

    #[test]
    fn every_preset_arrives_and_stays() {
        for preset in Preset::ALL {
            let timing = preset.timing();
            let settle = timing.settle_time(0.0, 0.0, 1.0);
            assert!(settle > 0.05 && settle < 1.5, "{preset:?}: {settle}");
            let (value, _) = timing.sample(0.0, 0.0, 1.0, settle);
            assert!((value - 1.0).abs() < 0.002, "{preset:?} ends at {value}");
            let (start, _) = timing.sample(0.0, 0.0, 1.0, 0.0);
            assert!(start.abs() < 1e-6, "{preset:?} starts at {start}");
        }
    }

    #[test]
    fn the_card_zoom_keeps_the_numbers_it_shipped_with() {
        // The old card grid's EXPAND_OMEGA = 2π / 0.42 = 14.95997, EXPAND_ZETA = 0.9.
        let Timing::Spring(spring) = Preset::Expand.timing() else {
            panic!("expand must be a spring");
        };
        assert!((spring.omega - 14.959_97).abs() < 1e-3);
        assert!((spring.zeta - 0.9).abs() < 1e-6);
    }

    #[test]
    fn press_is_apples_interactive_spring() {
        let Timing::Spring(spring) = Preset::Press.timing() else {
            panic!("press must be a spring");
        };
        assert!((spring.omega - 41.888).abs() < 1e-2);
        assert!((spring.zeta - 0.86).abs() < 1e-6);
    }
}
