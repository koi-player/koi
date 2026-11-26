//! Drawing and measuring text for components.

use eframe::egui::{self, Align2, Color32, FontId, Painter, Pos2, Rect, Vec2};

use super::tokens::text;

/// The size `text` takes on one line in `font`.
#[must_use]
pub(crate) fn measure(ui: &egui::Ui, text: &str, font: FontId) -> Vec2 {
    ui.painter()
        .layout_no_wrap(text.to_owned(), font, Color32::PLACEHOLDER)
        .size()
}

/// `text` as it fits on one line `width` wide in `font`: whole, or cut short
/// with "…" (for a control or a list row, never running text).
#[must_use]
pub(crate) fn fit(ui: &egui::Ui, text: &str, font: &FontId, width: f32) -> String {
    if measure(ui, text, font.clone()).x <= width {
        return text.to_owned();
    }
    // The longest start of it that fits with the "…": found by halving.
    let ends: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
    let (mut fits, mut too_long) = (0, ends.len());
    while too_long - fits > 1 {
        let middle = fits.midpoint(too_long);
        let tried = format!("{}…", text[..ends[middle]].trim_end());
        if measure(ui, &tried, font.clone()).x <= width {
            fits = middle;
        } else {
            too_long = middle;
        }
    }
    let kept = ends.get(fits).map_or("", |&end| &text[..end]);
    format!("{}…", kept.trim_end())
}

/// Draws one line of text, in one plain colour. Text on glass gets no
/// outline or halo: it made everything busy.
/// The glass behind a label is what keeps it readable.
pub(crate) fn draw(
    painter: &Painter,
    pos: Pos2,
    anchor: Align2,
    text: &str,
    font: FontId,
    color: Color32,
) -> Rect {
    // Laid out without a colour, and coloured when painted: egui keeps
    // laid-out text by its content *and* its colour, so a label that is
    // fading — a new colour every frame — would otherwise be laid out
    // again on each frame of the fade. This way measuring it and drawing it
    // in any colour all find the same one.
    let galley = painter.layout_no_wrap(text.to_owned(), font, Color32::PLACEHOLDER);
    let rect = anchor.anchor_size(pos, galley.size());
    painter.galley(rect.min, galley, color);
    rect
}

/// Text in the layout flow, each line in a line box of the height the
/// tokens give its size ([`text::line_height`]).
pub(crate) fn show(
    ui: &mut egui::Ui,
    text: impl Into<String>,
    font: FontId,
    color: Color32,
) -> egui::Response {
    let line_height = text::line_height(font.size);
    ui.add(egui::Label::new(
        egui::RichText::new(text)
            .font(font)
            .color(color)
            .line_height(Some(line_height)),
    ))
}
