//! Motion: closed-form springs, named presets, and one policy (ADR-0008).
//!
//! Everything that animates goes through three calls — [`animate`],
//! [`presence`] and [`release`] — with a named [`Preset`]. Those are where
//! the full / reduced / off policy is applied, so no component checks a flag.
//!
//! - [`spring`] — the maths: a damped spring solved exactly.
//! - [`preset`] — the eight named motions and where their numbers come from.
//! - [`policy`] — what each preset becomes under each policy; the OS default.
//! - [`driver`] — the clock and the egui-memory-backed entry points.

pub mod driver;
pub mod policy;
pub mod preset;
pub mod spring;

pub use driver::{
    Presence, animate, animate_from, elasticity, now, policy, presence, set, settings,
    update_settings,
};
// The rest of the entry points ADR-0008 lists. Their first callers are the
// card zoom, when it moves off its own spring (features/0008 §5): `release`
// hands a drag's speed to a spring and `current` reads one mid-flight — and
// the test harness (features/0007), which waits on `is_animating`.
#[allow(unused_imports, reason = "see the comment above")]
pub use driver::{current, is_animating, release};
pub use policy::{Policy, Setting};
pub use preset::{Preset, Timing};
