//! Drawing and measuring text for components.

use eframe::egui::{self, Align2, Color32, FontId, Painter, Pos2, Rect, Vec2};

/// The size `text` takes on one line in `font`.
#[must_use]
pub(crate) fn measure(ui: &egui::Ui, text: &str, font: FontId) -> Vec2 {
    ui.painter()
        .layout_no_wrap(text.to_owned(), font, Color32::WHITE)
        .size()
}

/// Draws one line of text, in one plain colour. Text on glass gets no
/// outline or halo: it made everything busy (owner's feedback, 2026-11-23).
/// The glass behind a label is what keeps it readable.
pub(crate) fn draw(
    painter: &Painter,
    pos: Pos2,
    anchor: Align2,
    text: &str,
    font: FontId,
    color: Color32,
) -> Rect {
    painter.text(pos, anchor, text, font, color)
}

/// A line of text in the layout flow.
pub(crate) fn show(
    ui: &mut egui::Ui,
    text: impl Into<String>,
    font: FontId,
    color: Color32,
) -> egui::Response {
    ui.add(egui::Label::new(
        egui::RichText::new(text).font(font).color(color),
    ))
}
