//! Reusable JellyRS widgets.
//!
//! What survived the design reset (2026-11-23, see AGENTS.md §7): the real
//! Liquid Glass material, continuous ("squircle") corner rendering, and
//! `motion.rs`'s spring/easing helpers. Everything brand-specific (the old
//! "jelly" theme, its buttons/inputs/icon set) was dropped along with
//! `shell.rs`/`home.rs`/`theme.rs` — the new UI is being rebuilt from here up.

pub(crate) mod glass;
pub(crate) mod icon;
pub(crate) mod shapes;
