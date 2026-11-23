//! Radio button: one of a few options that exclude each other, each with
//! its label, listed one under another.
//!
//! Use a [`Segmented`](super::Segmented) control when the options are short
//! and switch a view, a [`Select`](super::Select) when there are many, and
//! radio buttons when each option needs its own line of words. Like the
//! checkbox it is not glass, and its label is part of it.

use eframe::egui::{self, Align2, CursorIcon, Rect, Response, Role, Vec2, Widget, WidgetInfo};

use super::checkbox::paint_box;
use crate::ui::label;
use crate::ui::motion::{self, Preset};
use crate::ui::state::{self, Interaction};
use crate::ui::tokens::{choice, color, text};

/// One option of a group: it is on when `selected` equals its `value`, and
/// choosing it sets `selected` to that.
///
/// ```ignore
/// ui.add(Radio::new(&mut quality, 0, "Automatic"));
/// ui.add(Radio::new(&mut quality, 1, "Always original"));
/// ```
#[must_use = "a Radio does nothing until it is added to a Ui"]
pub(crate) struct Radio<'a> {
    selected: &'a mut usize,
    value: usize,
    label: &'a str,
}

impl<'a> Radio<'a> {
    pub(crate) fn new(selected: &'a mut usize, value: usize, label: &'a str) -> Self {
        Self {
            selected,
            value,
            label,
        }
    }
}

impl Widget for Radio<'_> {
    fn ui(self, ui: &mut egui::Ui) -> Response {
        let font = text::body();
        let label_size = label::measure(ui, self.label, font.clone());
        let size = Vec2::new(
            choice::BOX + choice::GAP + label_size.x,
            choice::BOX.max(text::line_height(font.size)),
        );
        let (rect, mut response) = state::pressable(ui, size);
        let enabled = ui.is_enabled();
        if response.clicked() && *self.selected != self.value {
            *self.selected = self.value;
            response.mark_changed();
        }
        let on = *self.selected == self.value;
        response.widget_info(|| WidgetInfo::selected(Role::RadioButton, enabled, on, self.label));
        let id = response.id;
        let ix = Interaction::track_pressable(ui, id, rect, &response);
        let chosen = motion::animate(
            ui.ctx(),
            id.with("chosen"),
            if on { 1.0 } else { 0.0 },
            Preset::Snappy,
        );

        if ui.is_rect_visible(rect) {
            let ring = Rect::from_center_size(
                egui::pos2(rect.left() + choice::BOX * 0.5, rect.center().y),
                Vec2::splat(choice::BOX),
            );
            let body = paint_box(ui, ring, choice::BOX * 0.5, chosen, &ix);
            if chosen > 0.01 {
                ui.painter().circle_filled(
                    body.rect.center(),
                    choice::DOT * 0.5 * chosen.clamp(0.0, 1.15),
                    color::TEXT.gamma_multiply(chosen.clamp(0.0, 1.0) * ix.opacity()),
                );
            }
            label::draw(
                ui.painter(),
                egui::pos2(ring.right() + choice::GAP, rect.center().y),
                Align2::LEFT_CENTER,
                self.label,
                font,
                color::TEXT.gamma_multiply(ix.opacity()),
            );
        }

        state::cursor(ui, response, CursorIcon::PointingHand)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::testing::{Stage, button, moved};

    #[test]
    fn choosing_one_option_leaves_the_others() {
        let mut stage = Stage::new();
        let mut selected = 0_usize;
        let mut show = |stage: &mut Stage, events: Vec<egui::Event>| {
            stage.frame(events, |ui| {
                let _ = ui.add(Radio::new(&mut selected, 0, "Automatic"));
                let second = ui.add(Radio::new(&mut selected, 1, "Always original"));
                (second.rect, second.changed(), selected)
            })
        };
        let (rect, ..) = show(&mut stage, vec![]);
        let at = rect.center();
        show(&mut stage, vec![moved(at)]);
        show(&mut stage, vec![button(at, true)]);
        let (_, changed, chosen) = show(&mut stage, vec![button(at, false)]);
        assert_eq!(chosen, 1);
        assert!(changed);
        // Pressing the one that is already on changes nothing.
        show(&mut stage, vec![button(at, true)]);
        let (_, changed, chosen) = show(&mut stage, vec![button(at, false)]);
        assert_eq!(chosen, 1);
        assert!(!changed);
    }
}
