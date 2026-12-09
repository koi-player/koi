//! Koi's logo, drawn live: **KOI**, the K a projector, the O a lens of the
//! app's clearest glass with a play on it, the I the screen.
//!
//! The drawing is `koi-brand`'s, from Koi's logo repository, which renders
//! the logo's pictures (the app icon in `koi-brand-icons` among them) from
//! the same code: the logo on screen and the one in the taskbar are one
//! drawing.
//! This module only fits it to the app: the play on the lens, and the ink of
//! the letters.

use eframe::egui::{self, Color32, Rect};
use koi_brand::Glyph;

/// Paints the KOI wordmark centred in `rect`, its letters white: most of
/// `rect`'s height, or less if that would be wider than `rect`. It fades
/// with `ui`'s opacity, its glass too.
pub(crate) fn koi(ui: &egui::Ui, rect: Rect) {
    koi_brand::wordmark(ui, rect, Color32::WHITE, Glyph::Play);
}

/// The wordmark on the page rather than on a dark wall: its letters follow
/// the mode, since white ones vanish on the light page.
pub(crate) fn koi_on_page(ui: &egui::Ui, rect: Rect) {
    koi_brand::wordmark(ui, rect, crate::ui::tokens::color::primary(), Glyph::Play);
}

/// Where the wordmark drawn in `rect` has its O, the lens.
pub(crate) fn lens_in(ui: &egui::Ui, rect: Rect) -> Rect {
    koi_brand::lens_in(ui, rect)
}

/// The wordmark being built, `progress` of the way (`0.0..=1.0`): the
/// setup's progress. Without `with_lens` the O is left out: the setup's
/// finale draws it itself, growing into the drop that opens onto Home.
pub(crate) fn koi_building(ui: &mut egui::Ui, rect: Rect, progress: f32, with_lens: bool) {
    koi_brand::building(ui, rect, Glyph::Play, progress, with_lens);
}

/// The logo where anyone can fetch it — for the server's device list
/// and Discord. It is the `koi` art asset
/// of Koi's Discord application, served by Discord's CDN: the repository
/// is private, so there is no other public copy. Re-uploading the asset
/// gives it a new id; update it here.
pub(crate) const LOGO_URL: &str =
    "https://cdn.discordapp.com/app-assets/1575144366723309588/1575965433612206213.png";
