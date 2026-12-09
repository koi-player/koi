//! Stepper: a number nudged up or down by a fixed step, between a least
//! and a most — Apple's stepper as the Mac draws it: a narrow glass
//! capsule, an up arrow over a down arrow, the value beside it.
//!
//! At either end its arrow greys, as Apple's does. With keyboard focus on
//! either half, the arrow keys step too.

use std::ops::RangeInclusive;

use eframe::egui::{
    self, Align2, CursorIcon, Key, Rect, Response, Role, Sense, Vec2, Widget, WidgetInfo, pos2,
};

use crate::ui::label;
use crate::ui::material::{self, Glass, Liquid};
use crate::ui::state::Interaction;
use crate::ui::tokens::{Size, color, stepper, text};
use crate::widgets::icon::{self, lucide};

/// `ui.add(Stepper::new(&mut seconds, 0..=30, 5, "Countdown").suffix(" s"))`.
/// The label names it for accessibility and tests; it is not drawn.
#[must_use = "a Stepper does nothing until it is added to a Ui"]
pub struct Stepper<'a> {
    value: &'a mut i32,
    range: RangeInclusive<i32>,
    step: i32,
    label: &'a str,
    suffix: &'a str,
}

impl<'a> Stepper<'a> {
    pub fn new(value: &'a mut i32, range: RangeInclusive<i32>, step: i32, label: &'a str) -> Self {
        Self {
            value,
            range,
            step: step.max(1),
            label,
            suffix: "",
        }
    }

    /// Words after the number: " s", " min".
    pub fn suffix(mut self, suffix: &'a str) -> Self {
        self.suffix = suffix;
        self
    }
}

impl Widget for Stepper<'_> {
    fn ui(self, ui: &mut egui::Ui) -> Response {
        let (least, most) = (*self.range.start(), *self.range.end());
        let font = text::body();
        // Room for the widest value, so the capsule never moves as it
        // changes.
        let widest = [least, most]
            .iter()
            .map(|v| {
                ui.painter()
                    .layout_no_wrap(
                        format!("{v}{}", self.suffix),
                        font.clone(),
                        color::primary(),
                    )
                    .size()
                    .x
            })
            .fold(0.0_f32, f32::max);
        let height = Size::Small.height();
        let capsule_width = stepper::WIDTH;
        let size = Vec2::new(widest + stepper::GAP + capsule_width, height);
        let (rect, mut response) = ui.allocate_exact_size(size, Sense::hover());
        let value = (*self.value).clamp(least, most);
        response.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::SpinButton, ui.is_enabled(), self.label);
            info.value = Some(f64::from(value));
            info
        });

        let capsule = Rect::from_min_size(
            pos2(rect.right() - capsule_width, rect.top()),
            Vec2::new(capsule_width, height),
        );
        let (plus_rect, minus_rect) = capsule.split_top_bottom_at_y(capsule.center().y);
        let can_down = ui.is_enabled() && value > least;
        let can_up = ui.is_enabled() && value < most;
        let id = response.id;
        let minus = ui.interact(minus_rect, id.with("minus"), Sense::click());
        let plus = ui.interact(plus_rect, id.with("plus"), Sense::click());
        let name = |words: &str| format!("{words} {}", self.label);
        minus.widget_info(|| WidgetInfo::labeled(Role::Button, can_down, name("Decrease")));
        plus.widget_info(|| WidgetInfo::labeled(Role::Button, can_up, name("Increase")));

        let focused = minus.has_focus() || plus.has_focus();
        let (key_down, key_up) = if focused {
            ui.input(|i| {
                (
                    i.key_pressed(Key::ArrowDown) || i.key_pressed(Key::ArrowLeft),
                    i.key_pressed(Key::ArrowUp) || i.key_pressed(Key::ArrowRight),
                )
            })
        } else {
            (false, false)
        };
        let mut next = value;
        if can_down && (minus.clicked() || key_down) {
            next = value.saturating_sub(self.step).max(least);
        }
        if can_up && (plus.clicked() || key_up) {
            next = value.saturating_add(self.step).min(most);
        }
        if next != *self.value {
            *self.value = next;
            response.mark_changed();
        }

        if ui.is_rect_visible(rect) {
            let painter = ui.painter().clone();
            label::draw(
                &painter,
                pos2(capsule.left() - stepper::GAP, rect.center().y),
                Align2::RIGHT_CENTER,
                &format!("{next}{}", self.suffix),
                font,
                color::secondary(),
            );
            capsule_paint(
                ui,
                id.with("glass"),
                capsule,
                [
                    (plus_rect, &plus, can_up, lucide::CHEVRON_UP),
                    (minus_rect, &minus, can_down, lucide::CHEVRON_DOWN),
                ],
                focused,
            );
        }
        for (response, can) in [(&minus, can_down), (&plus, can_up)] {
            if response.hovered() {
                ui.ctx().set_cursor_icon(if can {
                    CursorIcon::PointingHand
                } else {
                    CursorIcon::NotAllowed
                });
            }
        }
        response
    }
}

/// One half of the capsule: where it is, its button, whether it can be
/// pressed, and its symbol.
type Half<'r> = (Rect, &'r Response, bool, char);

/// The capsule: its glass, the half under the pointer (or pressed) lit a
/// little, the divider across it, the two arrows, and the focus ring.
fn capsule_paint(
    ui: &mut egui::Ui,
    id: egui::Id,
    capsule: Rect,
    halves: [Half<'_>; 2],
    focused: bool,
) {
    let body = Liquid::new(Glass::Regular)
        .radius(capsule.height() * 0.5)
        .paint(ui, id, capsule, &Interaction::rest());
    let painter = ui.painter();
    for (half, response, can, _) in halves {
        let lit = if !can {
            0.0
        } else if response.is_pointer_button_down_on() {
            stepper::PRESS
        } else if response.hovered() {
            stepper::HOVER
        } else {
            0.0
        };
        if lit > 0.0 {
            painter.with_clip_rect(half).rect_filled(
                body.rect,
                body.radius,
                color::wash(material::to_u8(lit)),
            );
        }
    }
    painter.hline(
        capsule
            .shrink2(Vec2::new(stepper::DIVIDER_INSET, 0.0))
            .x_range(),
        capsule.center().y,
        egui::Stroke::new(1.0, color::separator()),
    );
    for (half, _, can, glyph) in halves {
        let ink = if can {
            color::primary()
        } else {
            color::tertiary()
        };
        label::draw(
            painter,
            half.center(),
            Align2::CENTER_CENTER,
            &glyph.to_string(),
            icon::font(stepper::SYMBOL),
            ink,
        );
    }
    if focused {
        material::focus_ring(painter, body, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::testing::{Stage, button, moved};

    /// It steps by its step, and stops at its ends.
    #[test]
    fn it_steps_and_stops_at_its_ends() {
        let mut stage = Stage::new();
        let mut value = 25_i32;
        let rect = stage.frame(vec![], |ui| {
            ui.add(Stepper::new(&mut value, 0..=30, 5, "Countdown"))
                .rect
        });
        let x = rect.right() - stepper::WIDTH * 0.5;
        let plus = pos2(x, rect.top() + rect.height() * 0.25);
        let minus = pos2(x, rect.bottom() - rect.height() * 0.25);
        let press = |stage: &mut Stage, value: &mut i32, at| {
            for events in [
                vec![moved(at)],
                vec![button(at, true)],
                vec![button(at, false)],
            ] {
                stage.frame(events, |ui| {
                    ui.add(Stepper::new(value, 0..=30, 5, "Countdown"))
                });
            }
        };
        press(&mut stage, &mut value, plus);
        assert_eq!(value, 30);
        press(&mut stage, &mut value, plus);
        assert_eq!(value, 30, "no further than the most");
        for _ in 0..7 {
            press(&mut stage, &mut value, minus);
        }
        assert_eq!(value, 0, "no lower than the least");
    }
}
