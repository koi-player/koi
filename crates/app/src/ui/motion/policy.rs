//! The motion policy: full, reduced or off — decided in one place.
//!
//! Components never look at the policy. They ask the driver for a preset and
//! get numbers back; this module is where a preset is turned into "spring",
//! "fade instead" or "jump" (ADR-0008).

use std::sync::atomic::{AtomicU8, Ordering};

use serde::{Deserialize, Serialize};

use super::preset::{Preset, Timing};

/// How much the app animates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum Policy {
    /// Presets as specified.
    #[default]
    Full,
    /// Nothing moves: movement is replaced by a short cross-fade, bounce and
    /// the material's elastic give are switched off, highlights and fades
    /// stay. This follows Apple's reduce-motion guidance, which replaces
    /// movement with fades rather than removing animation.
    Reduced,
    /// No animation at all: every value jumps to its target and no frames
    /// are requested. One rendered frame is the final picture.
    Off,
}

/// What the user (or the config file) asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Setting {
    /// Follow the operating system's animation setting.
    #[default]
    System,
    Full,
    Reduced,
    Off,
}

impl Setting {
    /// Every choice, in the order a picker shows them.
    pub(crate) const ALL: [Self; 4] = [Self::System, Self::Full, Self::Reduced, Self::Off];

    /// The label a picker shows.
    #[must_use]
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Full => "Full",
            Self::Reduced => "Reduced",
            Self::Off => "Off",
        }
    }

    /// Parses the `JELLYRS_MOTION` environment variable's value.
    #[must_use]
    pub(crate) fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "system" => Some(Self::System),
            "full" => Some(Self::Full),
            "reduced" => Some(Self::Reduced),
            "off" => Some(Self::Off),
            _ => None,
        }
    }

    /// The policy this setting means right now.
    #[must_use]
    pub(crate) fn resolve(self) -> Policy {
        match self {
            Self::System => system_policy(),
            Self::Full => Policy::Full,
            Self::Reduced => Policy::Reduced,
            Self::Off => Policy::Off,
        }
    }
}

const SYSTEM_ANIMATIONS_ON: u8 = 1;
const SYSTEM_ANIMATIONS_OFF: u8 = 0;

/// The operating system's answer, as last read. Starts as "on": that is also
/// what we assume if the question cannot be asked (as Chromium does).
static SYSTEM_ANIMATIONS: AtomicU8 = AtomicU8::new(SYSTEM_ANIMATIONS_ON);

/// The policy the operating system's setting maps to: animations on → full,
/// animations off → **off** (the owner's decision, features/0008 §6 answer 2).
/// Reduced is only ever chosen explicitly.
#[must_use]
pub(crate) fn system_policy() -> Policy {
    if SYSTEM_ANIMATIONS.load(Ordering::Relaxed) == SYSTEM_ANIMATIONS_ON {
        Policy::Full
    } else {
        Policy::Off
    }
}

/// Reads the operating system's animation setting and remembers it.
///
/// A cheap query (measured at a few microseconds), but still a call into the
/// OS: make it before the first frame or from a background thread, never
/// from the UI thread mid-frame (ADR-0006).
pub(crate) fn refresh_system_setting() {
    let on = os::animations_enabled().unwrap_or(true);
    let value = if on {
        SYSTEM_ANIMATIONS_ON
    } else {
        SYSTEM_ANIMATIONS_OFF
    };
    SYSTEM_ANIMATIONS.store(value, Ordering::Relaxed);
}

/// What `animate` does with a preset under a policy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Follow {
    /// Move toward the target with this timing.
    Animate(Timing),
    /// Be at the target now.
    Jump,
}

/// What `presence` does with a preset under a policy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Appear {
    /// Animate the geometry; the thing is fully opaque while it moves.
    Move(Timing),
    /// Do not move: sit at the final geometry and cross-fade in or out.
    Fade(Timing),
    /// Appear or vanish at once.
    Jump,
}

/// How a value that follows a target behaves.
#[must_use]
pub(crate) fn follow(preset: Preset, policy: Policy) -> Follow {
    match policy {
        Policy::Off => Follow::Jump,
        Policy::Full => Follow::Animate(preset.timing()),
        Policy::Reduced => match preset {
            // The press amount also drives a highlight, so it still eases;
            // the scaling it would cause is removed by `elasticity`.
            Preset::Press => Follow::Animate(Preset::FadeQuick.timing()),
            preset if preset.is_movement() => Follow::Jump,
            preset => Follow::Animate(preset.timing()),
        },
    }
}

/// How something that appears and disappears behaves.
#[must_use]
pub(crate) fn appear(preset: Preset, policy: Policy) -> Appear {
    match policy {
        Policy::Off => Appear::Jump,
        Policy::Full => Appear::Move(preset.timing()),
        Policy::Reduced => Appear::Fade(preset.reduced_fade().timing()),
    }
}

/// How much the material may deform — press scaling, leaning toward the
/// pointer, stretching while dragged. `1.0` under the full policy, `0.0`
/// otherwise: Apple's reduce-motion switches off Liquid Glass's elastic
/// behaviour, and with animation off a shape that jumps between sizes is
/// worse than one that stays put.
#[must_use]
pub(crate) fn elasticity(policy: Policy) -> f32 {
    match policy {
        Policy::Full => 1.0,
        Policy::Reduced | Policy::Off => 0.0,
    }
}

#[cfg(windows)]
mod os {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };

    /// Windows' "Animation effects" switch (Settings → Accessibility →
    /// Visual effects), the same parameter Chromium and Firefox read to
    /// answer `prefers-reduced-motion`. `None` if the call fails.
    #[allow(
        unsafe_code,
        reason = "one Win32 query with no safe wrapper in our dependency set; \
                  recorded in ADR-0008 alongside ADR-0005's scoped exception"
    )]
    pub(super) fn animations_enabled() -> Option<bool> {
        let mut enabled: i32 = 1;
        // SAFETY: `SPI_GETCLIENTAREAANIMATION` writes one `BOOL` through
        // `pvParam`; `enabled` is a live, correctly sized and aligned `i32`
        // for the duration of the call, and the call keeps no pointer.
        let ok = unsafe {
            SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut enabled).cast(), 0)
        };
        (ok != 0).then_some(enabled != 0)
    }
}

#[cfg(not(windows))]
mod os {
    /// Other platforms get their own reader at M4; until then, "on".
    pub(super) fn animations_enabled() -> Option<bool> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_jumps_everything() {
        for preset in Preset::ALL {
            assert_eq!(follow(preset, Policy::Off), Follow::Jump);
            assert_eq!(appear(preset, Policy::Off), Appear::Jump);
        }
        assert!(elasticity(Policy::Off).abs() < f32::EPSILON);
    }

    #[test]
    fn full_uses_each_presets_own_timing() {
        for preset in Preset::ALL {
            assert_eq!(
                follow(preset, Policy::Full),
                Follow::Animate(preset.timing())
            );
            assert_eq!(appear(preset, Policy::Full), Appear::Move(preset.timing()));
        }
    }

    #[test]
    fn reduced_replaces_movement_with_fades_and_keeps_highlights() {
        // Movement does not move…
        for preset in [
            Preset::Snappy,
            Preset::Smooth,
            Preset::Bouncy,
            Preset::Expand,
        ] {
            assert_eq!(follow(preset, Policy::Reduced), Follow::Jump, "{preset:?}");
            assert!(
                matches!(
                    appear(preset, Policy::Reduced),
                    Appear::Fade(Timing::Ease { .. })
                ),
                "{preset:?} should cross-fade"
            );
        }
        // …large things take the long fade, small things the quick one…
        assert_eq!(
            appear(Preset::Expand, Policy::Reduced),
            Appear::Fade(Preset::Fade.timing())
        );
        assert_eq!(
            appear(Preset::Snappy, Policy::Reduced),
            Appear::Fade(Preset::FadeQuick.timing())
        );
        // …highlights and fades are untouched…
        for preset in [Preset::Hover, Preset::Fade, Preset::FadeQuick] {
            assert_eq!(
                follow(preset, Policy::Reduced),
                Follow::Animate(preset.timing())
            );
        }
        // …and nothing deforms.
        assert!(elasticity(Policy::Reduced).abs() < f32::EPSILON);
        assert!((elasticity(Policy::Full) - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn settings_parse_and_explicit_ones_ignore_the_system() {
        assert_eq!(Setting::parse(" Reduced "), Some(Setting::Reduced));
        assert_eq!(Setting::parse("off"), Some(Setting::Off));
        assert_eq!(Setting::parse("nonsense"), None);
        assert_eq!(Setting::Full.resolve(), Policy::Full);
        assert_eq!(Setting::Reduced.resolve(), Policy::Reduced);
        assert_eq!(Setting::Off.resolve(), Policy::Off);
    }
}
