//! Checkbox: an on/off choice in a list or a form, with its label.
//!
//! Use a [`Toggle`](super::Toggle) for a setting that takes effect at once,
//! a checkbox in dense lists and in forms that are confirmed afterwards
//! (Apple's distinction). It is not glass — Apple's is a plain filled box —
//! and its label is part of it: pressing the words ticks the box.

use eframe::egui::{
    self, Align2, CursorIcon, Rect, Response, Role, Stroke, StrokeKind, Vec2, Widget, WidgetInfo,
};

use crate::ui::label;
use crate::ui::material::{self, Body};
use crate::ui::motion::{self, Preset};
use crate::ui::state::{self, Interaction};
use crate::ui::tokens::{choice, color, text};
use crate::widgets::icon::{self, lucide};

/// A checkbox with its label.
/// `ui.add(Checkbox::new(&mut form.remember, "Remember me"))`.
#[must_use = "a Checkbox does nothing until it is added to a Ui"]
pub(crate) struct Checkbox<'a> {
    checked: &'a mut bool,
    label: &'a str,
}

impl<'a> Checkbox<'a> {
    pub(crate) fn new(checked: &'a mut bool, label: &'a str) -> Self {
        Self { checked, label }
    }
}

impl Widget for Checkbox<'_> {
    fn ui(self, ui: &mut egui::Ui) -> Response {
        let font = text::body();
        let label_size = label::measure(ui, self.label, font.clone());
        let size = Vec2::new(
            choice::BOX + choice::GAP + label_size.x,
            choice::BOX.max(text::line_height(font.size)),
        );
        let (rect, mut response) = state::pressable(ui, size);
        let enabled = ui.is_enabled();
        if response.clicked() {
            *self.checked = !*self.checked;
            response.mark_changed();
        }
        let checked = *self.checked;
        response.widget_info(|| WidgetInfo::selected(Role::CheckBox, enabled, checked, self.label));
        let id = response.id;
        let ix = Interaction::track_pressable(ui, id, rect, &response);
        // The tick arrives on a quick spring and leaves the same way.
        let ticked = motion::animate(
            ui.ctx(),
            id.with("ticked"),
            if checked { 1.0 } else { 0.0 },
            Preset::Snappy,
        );

        if ui.is_rect_visible(rect) {
            let square = Rect::from_center_size(
                egui::pos2(rect.left() + choice::BOX * 0.5, rect.center().y),
                Vec2::splat(choice::BOX),
            );
            let body = paint_box(ui, square, choice::BOX_RADIUS, ticked, &ix);
            if ticked > 0.01 {
                label::draw(
                    ui.painter(),
                    body.rect.center(),
                    Align2::CENTER_CENTER,
                    &lucide::CHECK.to_string(),
                    icon::font(choice::MARK * ticked.clamp(0.0, 1.15)),
                    color::TEXT.gamma_multiply(ticked.clamp(0.0, 1.0) * ix.opacity()),
                );
            }
            label::draw(
                ui.painter(),
                egui::pos2(square.right() + choice::GAP, rect.center().y),
                Align2::LEFT_CENTER,
                self.label,
                font,
                color::TEXT.gamma_multiply(ix.opacity()),
            );
        }

        state::cursor(ui, response, CursorIcon::PointingHand)
    }
}

/// The box of a checkbox, or the ring of a radio button: a quiet outlined
/// fill when off, the accent colour when on (`on` is `0.0..=1.0` and may
/// overshoot a little). Pressed, it shrinks a touch; the focus ring follows
/// its edge.
pub(super) fn paint_box(
    ui: &egui::Ui,
    square: Rect,
    radius: f32,
    on: f32,
    ix: &Interaction,
) -> Body {
    let press = ix.press.clamp(0.0, 1.0) * motion::elasticity(ui.ctx());
    let rect = square.shrink(choice::PRESS_SHRINK * press);
    let radius = radius.min(rect.width() * 0.5);
    let body = Body { rect, radius };
    let opacity = ix.opacity();
    let amount = on.clamp(0.0, 1.0);
    let fill = color::TRACK
        .lerp_to_gamma(color::ACCENT, amount)
        .lerp_to_gamma(egui::Color32::WHITE, 0.10 * ix.hover)
        .gamma_multiply(opacity);
    let painter = ui.painter();
    painter.rect_filled(rect, radius, fill);
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(
            1.0,
            color::FLAT_RIM.gamma_multiply((1.0 - amount) * opacity),
        ),
        StrokeKind::Inside,
    );
    material::focus_ring(painter, body, ix.focus);
    body
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::testing::{Stage, button, key, moved};
    use eframe::egui::Key;

    #[test]
    fn a_press_on_the_box_or_on_its_label_ticks_it_and_so_does_space() {
        let mut stage = Stage::new();
        let mut checked = false;
        let mut show = |stage: &mut Stage, events: Vec<egui::Event>| {
            stage.frame(events, |ui| {
                let response = ui.add(Checkbox::new(&mut checked, "Remember me"));
                (response.id, response.rect, checked)
            })
        };
        let (id, rect, _) = show(&mut stage, vec![]);
        // On the words, well to the right of the box.
        let words = egui::pos2(rect.right() - 6.0, rect.center().y);
        show(&mut stage, vec![moved(words)]);
        assert_eq!(stage.cursor, CursorIcon::PointingHand);
        show(&mut stage, vec![button(words, true)]);
        let (.., ticked) = show(&mut stage, vec![button(words, false)]);
        assert!(ticked);

        stage.ctx.memory_mut(|m| m.request_focus(id));
        show(&mut stage, vec![]);
        let (.., ticked) = show(&mut stage, vec![key(Key::Space, true)]);
        assert!(!ticked, "Space unticks it again");
    }
}
