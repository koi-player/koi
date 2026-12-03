//! Code field: a short code of digits typed into a row of boxes, one digit
//! each — as a sign-in code is entered on Apple's devices. Typing moves on
//! to the next box and Backspace goes back; a code pasted whole fills them
//! all. Only digits are taken.
//!
//! Underneath it is one text field, unseen, that holds the whole code: the
//! boxes only draw it. So typing, deleting and pasting behave as they do
//! in any field, and the caller reads one string. Check `text.len()`
//! against the length to know when it is complete.

use eframe::egui::{
    self, Align2, Color32, CursorIcon, Rect, Response, Stroke, StrokeKind, TextEdit, Vec2, Widget,
    WidgetInfo, pos2,
};

use crate::ui::label;
use crate::ui::tokens::{code_field, color, radius, text};

/// `ui.add(CodeField::new(&mut code, 6, "Quick Connect code"))`. The label
/// names it for accessibility and tests; it is not drawn.
#[must_use = "a CodeField does nothing until it is added to a Ui"]
pub struct CodeField<'a> {
    text: &'a mut String,
    length: usize,
    label: &'a str,
    focus: bool,
}

impl<'a> CodeField<'a> {
    pub fn new(text: &'a mut String, length: usize, label: &'a str) -> Self {
        Self {
            text,
            length: length.max(1),
            label,
            focus: false,
        }
    }

    /// Takes the keyboard when shown: for a field that is all a dialog
    /// asks for.
    pub fn focus(mut self, focus: bool) -> Self {
        self.focus = focus;
        self
    }

    /// How wide the boxes are together.
    #[must_use]
    pub fn width(length: usize) -> f32 {
        #[allow(clippy::cast_precision_loss, reason = "a handful of boxes")]
        let count = length.max(1) as f32;
        count * code_field::BOX.x + (count - 1.0) * code_field::GAP
    }
}

impl Widget for CodeField<'_> {
    fn ui(self, ui: &mut egui::Ui) -> Response {
        let size = Vec2::new(Self::width(self.length), code_field::BOX.y);
        // Placed as the layout places things, so a centred one centres it.
        let rect = ui
            .layout()
            .align_size_within_rect(size, ui.available_rect_before_wrap());
        // The field that holds the code, unseen: its words, caret and
        // selection drawn in no colour at all, under the boxes.
        let response = ui
            .scope(|ui| {
                let visuals = ui.visuals_mut();
                visuals.text_cursor.stroke = Stroke::NONE;
                visuals.selection.bg_fill = Color32::TRANSPARENT;
                visuals.selection.stroke = Stroke::NONE;
                ui.put(
                    rect,
                    TextEdit::singleline(self.text)
                        .frame(egui::Frame::NONE)
                        .text_color(Color32::TRANSPARENT)
                        // No limit here: a code pasted with spaces or
                        // dashes would be cut before they are taken out.
                        .desired_width(size.x),
                )
            })
            .inner;
        // Digits only, and never more than fit.
        let before = self.text.clone();
        self.text.retain(|c| c.is_ascii_digit());
        self.text.truncate(self.length);
        let mut response = response;
        if *self.text != before {
            response.mark_changed();
        }
        if self.focus && !response.has_focus() && !ui.memory(|m| m.focused().is_some()) {
            response.request_focus();
        }
        let filled = self.text.len();
        response.widget_info(|| {
            WidgetInfo::text_edit(
                ui.is_enabled(),
                String::new(),
                self.text.clone(),
                self.label,
            )
        });
        if response.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::Text);
        }

        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            let focused = response.has_focus();
            // The box the next digit goes into; the last once all are in.
            let at = filled.min(self.length - 1);
            let blink = (ui.input(|i| i.time) * 2.0).fract() < 0.6;
            for (index, digit) in
                (0..self.length).zip(self.text.chars().map(Some).chain(std::iter::repeat(None)))
            {
                #[allow(clippy::cast_precision_loss, reason = "a handful of boxes")]
                let left = rect.left() + index as f32 * (code_field::BOX.x + code_field::GAP);
                let cell = Rect::from_min_size(pos2(left, rect.top()), code_field::BOX);
                painter.rect_filled(cell, radius::FIELD, color::wash(code_field::FILL));
                let current = focused && index == at;
                let stroke = if current {
                    Stroke::new(code_field::RING, color::ACCENT)
                } else {
                    Stroke::new(1.0, color::separator())
                };
                painter.rect_stroke(cell, radius::FIELD, stroke, StrokeKind::Inside);
                if let Some(digit) = digit {
                    label::draw(
                        painter,
                        cell.center(),
                        Align2::CENTER_CENTER,
                        &digit.to_string(),
                        text::title(),
                        color::primary(),
                    );
                } else if current && blink {
                    // The caret, in the box that is next.
                    painter.vline(
                        cell.center().x,
                        cell.shrink2(Vec2::new(0.0, code_field::CARET_INSET))
                            .y_range(),
                        Stroke::new(2.0, color::ACCENT),
                    );
                }
            }
            if focused {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(250));
            }
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::testing::Stage;

    /// Typed or pasted, it keeps digits only, and no more than fit.
    #[test]
    fn it_keeps_digits_only_and_no_more_than_fit() {
        let mut stage = Stage::new();
        let mut code = String::new();
        for events in [
            vec![],
            vec![egui::Event::Text("12a3".to_owned())],
            vec![egui::Event::Paste("4 5-6789".to_owned())],
        ] {
            stage.frame(events, |ui| {
                ui.add(CodeField::new(&mut code, 6, "Code").focus(true))
            });
        }
        assert_eq!(code, "123456");
    }
}
