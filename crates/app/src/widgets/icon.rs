//! Lucide icons for egui.
//!
//! Lucide (ISC-licensed, generous coverage, already vetted for this project —
//! see `assets/fonts/README.md`) bundled as `lucide.ttf`, registered as the
//! "icons" font family by `ui::fonts::install`. [`lucide`] gives a `char` per
//! icon; render inline with [`text`].

use std::sync::OnceLock;

use eframe::egui::{Color32, FontFamily, FontId, RichText};

pub(crate) mod lucide;

/// The egui family the icon font is registered under.
const ICON_FAMILY: &str = "icons";

/// A [`FontId`] for the Lucide icon font at `size` px.
pub(crate) fn font(size: f32) -> FontId {
    // The family's name is a shared string: made once, not for every icon
    // on every frame.
    static FAMILY: OnceLock<FontFamily> = OnceLock::new();
    let family = FAMILY.get_or_init(|| FontFamily::Name(ICON_FAMILY.into()));
    FontId::new(size, family.clone())
}

/// `icon` as coloured `RichText`, for inline use inside a `ui.label` call
/// (the detail view uses `font`/`painter.text` directly instead, since it's
/// not laying icons out through egui's normal widget flow).
#[allow(
    dead_code,
    reason = "general-purpose inline-icon helper for a future ui.label caller"
)]
pub(crate) fn text(icon: char, size: f32, color: Color32) -> RichText {
    RichText::new(icon.to_string())
        .font(font(size))
        .color(color)
}
