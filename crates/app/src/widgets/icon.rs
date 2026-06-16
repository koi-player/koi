//! Lucide icons for egui.
//!
//! The bundled `lucide.ttf` is registered as the "icons" font family
//! (`theme::install_fonts`); [`lucide`]'s generated constants give a `char` per
//! icon. Render inline with [`text`], or as a tappable [`IconButton`]. Icons are
//! tinted via the text colour (docs/15 §15.5).

use eframe::egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Rect, Response, RichText, Sense,
    Ui, Vec2, Widget,
};

use crate::motion;
use crate::theme;

pub(crate) mod lucide;

/// The egui family the icon font is registered under (see `theme::install_fonts`).
const ICON_FAMILY: &str = "icons";

/// A [`FontId`] for the Lucide icon font at `size` px.
pub(crate) fn font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(ICON_FAMILY.into()))
}

/// `icon` as coloured `RichText`, for inline use inside a label or row.
pub(crate) fn text(icon: char, size: f32, color: Color32) -> RichText {
    RichText::new(icon.to_string())
        .font(font(size))
        .color(color)
}

/// A square, ghost-style icon button with the jelly hover/press feel: the surface
/// fades in on hover, the glyph brightens, and it shrinks on press.
pub(crate) struct IconButton {
    icon: char,
    size: f32,
}

impl IconButton {
    pub(crate) fn new(icon: char) -> Self {
        Self { icon, size: 18.0 }
    }

    pub(crate) fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }
}

impl Widget for IconButton {
    fn ui(self, ui: &mut Ui) -> Response {
        let side = self.size + 16.0;
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
        if ui.is_rect_visible(rect) {
            let id = response.id;
            let down = response.is_pointer_button_down_on();
            let scale = motion::spring(ui.ctx(), id.with("scale"), if down { 0.90 } else { 1.0 });
            let t = motion::ease_out(ui.ctx().animate_bool_with_time(
                id.with("color"),
                response.hovered(),
                motion::DUR_FAST,
            ));
            let bg = theme::mix(Color32::TRANSPARENT, theme::SURFACE_1, t);
            let fg = theme::mix(theme::TEXT_MUTED, theme::TEXT_STRONG, t);

            let face = Rect::from_center_size(rect.center(), rect.size() * scale);
            let painter = ui.painter();
            painter.rect_filled(face, CornerRadius::same(theme::R_MD), bg);
            painter.text(
                face.center(),
                Align2::CENTER_CENTER,
                self.icon,
                font(self.size),
                fg,
            );
        }
        response.on_hover_cursor(CursorIcon::PointingHand)
    }
}
