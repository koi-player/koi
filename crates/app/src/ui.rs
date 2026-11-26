//! The UI foundation (features/0008, ADR-0009): everything a screen is built
//! from. Screens compose what is in here; they do not paint, animate or
//! reach for the glass material themselves.
//!
//! - [`tokens`] — every colour, size, spacing step and interaction amount.
//! - [`motion`] — springs, presets and the full / reduced / off policy.
//! - [`fonts`] — the typefaces, and which one draws what.
//! - [`label`] — drawing and measuring text.
//! - [`state`] — what a control knows about the pointer and its neighbours.
//! - [`material`] — the liquid body of a control and how it answers.
//! - [`popup`] — what floats over the page: its panel, its place, its list.
//! - [`layout`] — pages, sections, rows and grids.
//! - [`components`] — the shared components, one file each.
//! - `testing` — test builds only: plays pointer and key events at a component.
//!
//! This module is the seed of the `ui` crate planned for M2 (docs/02).
//!
//! Only the dev gallery uses this so far: the existing screens move onto it
//! one at a time (features/0008 §5).
#![cfg_attr(
    not(debug_assertions),
    allow(
        dead_code,
        unused_imports,
        reason = "a release build has no dev gallery, so nothing in it calls the \
                  foundation until the screens move onto it (features/0008 §5). Dev \
                  builds check it in full: there, anything unused is an error."
    )
)]

pub(crate) mod components;
pub(crate) mod debounce;
pub(crate) mod fonts;
pub(crate) mod grid_keys;
pub(crate) mod label;
pub(crate) mod layout;
pub(crate) mod marks;
pub(crate) mod material;
pub(crate) mod motion;
pub(crate) mod popup;
pub(crate) mod state;
#[cfg(test)]
pub(crate) mod testing;
pub(crate) mod tokens;
