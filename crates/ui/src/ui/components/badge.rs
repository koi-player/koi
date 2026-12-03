//! Badge: a short fact about something, in a small rounded box — `4K`,
//! `HDR`, `New`, an unwatched count. It says something; it does nothing —
//! a badge cannot be pressed. For a thing to press, use a button.
//!
//! Not glass: a quiet translucent fill, or a solid colour for the one fact
//! that has to stand out.

use eframe::egui::{self, Align2, Color32, Response, Role, Sense, Vec2, Widget, WidgetInfo};

use crate::ui::label;
use crate::ui::tokens::{badge, color, radius, text};

/// A badge. `ui.add(Badge::new("4K"))`.
#[must_use = "a Badge does nothing until it is added to a Ui"]
pub struct Badge<'a> {
    label: &'a str,
    fill: Option<Color32>,
}

impl<'a> Badge<'a> {
    /// A quiet badge.
    pub fn new(label: &'a str) -> Self {
        Self { label, fill: None }
    }

    /// A solid badge in `fill` — for the one fact that has to stand out
    /// (`New`, a count).
    pub fn solid(mut self, fill: Color32) -> Self {
        self.fill = Some(fill);
        self
    }
}

impl Widget for Badge<'_> {
    fn ui(self, ui: &mut egui::Ui) -> Response {
        let font = text::micro();
        let label_size = label::measure(ui, self.label, font.clone());
        let size = Vec2::new(
            (label_size.x + 2.0 * badge::PAD_X).max(badge::HEIGHT),
            badge::HEIGHT,
        );
        let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
        let enabled = ui.is_enabled();
        response.widget_info(|| WidgetInfo::labeled(Role::Label, enabled, self.label));
        if ui.is_rect_visible(rect) {
            let opacity = if enabled { 1.0 } else { badge::DISABLED };
            let fill = self
                .fill
                .unwrap_or_else(|| color::wash(badge::FILL))
                .gamma_multiply(opacity);
            let painter = ui.painter();
            painter.rect_filled(rect, radius::CHIP, fill);
            label::draw(
                painter,
                rect.center(),
                Align2::CENTER_CENTER,
                self.label,
                font,
                color::primary().gamma_multiply(opacity),
            );
        }
        response
    }
}
