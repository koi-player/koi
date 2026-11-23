//! Drawing and measuring text for components.

use eframe::egui::{self, Align2, Color32, FontId, Painter, Pos2, Rect, Vec2};

use super::tokens::color;

/// The size `text` takes on one line in `font`.
#[must_use]
pub(crate) fn measure(ui: &egui::Ui, text: &str, font: FontId) -> Vec2 {
    ui.painter()
        .layout_no_wrap(text.to_owned(), font, Color32::WHITE)
        .size()
}

/// Draws one line of text.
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

/// Draws one line of text on glass: the text, over a soft dark halo so it
/// stays readable whatever is behind the glass. Labels on glass are a fixed
/// colour — they do not flip with the backdrop (owner's decision,
/// features/0006 Session 3).
pub(crate) fn draw_on_glass(
    painter: &Painter,
    pos: Pos2,
    anchor: Align2,
    text: &str,
    font: &FontId,
    color: Color32,
) -> Rect {
    let halo = color::HALO.gamma_multiply(f32::from(color.a()) / 255.0);
    for offset in [
        Vec2::new(0.0, 1.2),
        Vec2::new(1.0, 0.0),
        Vec2::new(-1.0, 0.0),
        Vec2::new(0.0, -1.0),
    ] {
        painter.text(pos + offset, anchor, text, font.clone(), halo);
    }
    painter.text(pos, anchor, text, font.clone(), color)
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
