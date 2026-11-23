//! The UI foundation (features/0008, ADR-0009): everything a screen is built
//! from. Screens compose what is in here; they do not paint, animate or
//! reach for the glass material themselves.
//!
//! - [`tokens`] — every colour, size, spacing step and interaction amount.
//! - [`motion`] — springs, presets and the full / reduced / off policy.
//! - [`state`] — what a control knows about the pointer and its neighbours.
//! - [`material`] — the liquid body of a control and how it answers.
//! - [`layout`] — pages, sections, rows and grids.
//! - [`components`] — the shared components, one file each.
//!
//! This module is the seed of the `ui` crate planned for M2 (docs/02).
//!
//! Only the dev gallery uses this so far: the existing screens move onto it
//! one at a time (features/0008 §5).
#![allow(
    dead_code,
    unused_imports,
    reason = "the foundation is built ahead of the screens that will use it: today \
              only the dev gallery (dev builds) does. Each migration step in \
              features/0008 §5 gives more of it a caller; the last step removes this."
)]

pub(crate) mod components;
pub(crate) mod fonts;
pub(crate) mod label;
pub(crate) mod layout;
pub(crate) mod material;
pub(crate) mod motion;
pub(crate) mod popup;
pub(crate) mod state;
#[cfg(test)]
pub(crate) mod testing;
pub(crate) mod tokens;
