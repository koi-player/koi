//! Lucide icons for egui.
//!
//! Lucide (ISC-licensed, generous coverage, already vetted for this project —
//! see `assets/fonts/README.md`) bundled as `lucide.ttf`, registered as the
//! "icons" font family (`install_icon_font` in `main.rs`). [`lucide`] gives a
//! `char` per icon; render inline with [`text`].

use eframe::egui::{Color32, FontFamily, FontId, RichText};

pub(crate) mod lucide;

/// The egui family the icon font is registered under.
const ICON_FAMILY: &str = "icons";

/// A [`FontId`] for the Lucide icon font at `size` px.
pub(crate) fn font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(ICON_FAMILY.into()))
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
