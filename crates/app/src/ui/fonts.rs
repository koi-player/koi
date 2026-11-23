//! Registers the app's fonts: the UI typeface under the family names in
//! [`tokens::family`](crate::ui::tokens::family), and the Lucide icon font.
//!
//! Added *alongside* egui's defaults, not in place of them: screens that have
//! not been moved onto the foundation yet keep their current look. The face
//! is Inter for now — the choice is still open (features/0008 Appendix C).

use eframe::egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
use eframe::egui::{self, FontData, FontFamily};

use super::tokens::family;

/// The family the Lucide icon font is registered under — never a text
/// fallback, so ordinary strings cannot pick up icon glyphs by accident.
/// `widgets::icon` builds its `FontId`s from the same name.
const ICONS: &str = "icons";

/// Registers the fonts. Call once, before the first frame.
pub(crate) fn install(ctx: &egui::Context) {
    let faces: [(&str, &str, &'static [u8]); 4] = [
        (
            "Lucide",
            ICONS,
            include_bytes!("../../assets/fonts/lucide.ttf"),
        ),
        (
            "Inter-Regular",
            family::REGULAR,
            include_bytes!("../../assets/fonts/Inter-Regular.ttf"),
        ),
        (
            "Inter-SemiBold",
            family::SEMIBOLD,
            include_bytes!("../../assets/fonts/Inter-SemiBold.ttf"),
        ),
        (
            "Inter-Bold",
            family::BOLD,
            include_bytes!("../../assets/fonts/Inter-Bold.ttf"),
        ),
    ];
    for (name, family, bytes) in faces {
        ctx.add_font(FontInsert {
            name: name.to_owned(),
            data: FontData::from_static(bytes),
            families: vec![InsertFontFamily {
                family: FontFamily::Name(family.into()),
                priority: FontPriority::Highest,
            }],
        });
    }
}
