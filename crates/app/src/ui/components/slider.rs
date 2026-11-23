//! Slider: pick a value by dragging a knob along a rail.
//!
//! The knob follows the pointer exactly while dragged — no animation is put
//! between a hand and what it is moving. What is liquid is the knob itself:
//! it lifts into a clear lens while held, stretches along its travel with
//! the speed of the drag, and springs back to round when let go.

use std::ops::RangeInclusive;

use eframe::egui::{self, CursorIcon, Key, Rect, Response, Sense, Vec2, Widget, WidgetInfo};

use crate::ui::material::{self, Body, Glass, Liquid};
use crate::ui::motion::{self, Preset};
use crate::ui::state::Interaction;
use crate::ui::tokens::{color, liquid};

const HEIGHT: f32 = 30.0;
const RAIL: f32 = 6.0;
const KNOB: f32 = 22.0;
/// How much of the range one arrow-key press moves.
const KEY_STEP: f32 = 0.05;

/// A slider. `ui.add(Slider::new(&mut volume, 0.0..=1.0, "Volume"))`.
///
/// The label names the slider for accessibility and tests; it is not drawn.
#[must_use = "a Slider does nothing until it is added to a Ui"]
pub(crate) struct Slider<'a> {
    value: &'a mut f32,
    range: RangeInclusive<f32>,
    label: &'a str,
    width: f32,
}

impl<'a> Slider<'a> {
    pub(crate) fn new(value: &'a mut f32, range: RangeInclusive<f32>, label: &'a str) -> Self {
        Self {
            value,
            range,
            label,
            width: 220.0,
        }
    }

    pub(crate) fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
}

/// `value` as a fraction of `range`.
fn fraction(value: f32, range: &RangeInclusive<f32>) -> f32 {
    let span = range.end() - range.start();
    if span.abs() < f32::EPSILON {
        0.0
    } else {
        ((value - range.start()) / span).clamp(0.0, 1.0)
    }
}

impl Widget for Slider<'_> {
    fn ui(self, ui: &mut egui::Ui) -> Response {
        let width = self.width.min(ui.available_width()).max(KNOB * 3.0);
        let (rect, mut response) =
            ui.allocate_exact_size(Vec2::new(width, HEIGHT), Sense::click_and_drag());
        let enabled = ui.is_enabled();
        let id = response.id;
        let ctx = ui.ctx().clone();

        let left = rect.left() + KNOB * 0.5;
        let right = rect.right() - KNOB * 0.5;
        let span = self.range.end() - self.range.start();
        let dragging = enabled && response.is_pointer_button_down_on();
        if dragging && let Some(pos) = response.interact_pointer_pos() {
            let t = ((pos.x - left) / (right - left).max(1.0)).clamp(0.0, 1.0);
            let value = self.range.start() + span * t;
            if (value - *self.value).abs() > f32::EPSILON {
                *self.value = value;
                response.mark_changed();
            }
        }
        if enabled && response.has_focus() {
            let step = ui.input(|i| {
                f32::from(i8::from(i.key_pressed(Key::ArrowRight)))
                    - f32::from(i8::from(i.key_pressed(Key::ArrowLeft)))
            });
            if step.abs() > 0.0 {
                let value = (*self.value + step * span * KEY_STEP).clamp(
                    self.range.start().min(*self.range.end()),
                    self.range.start().max(*self.range.end()),
                );
                *self.value = value;
                response.mark_changed();
            }
        }

        let t = fraction(*self.value, &self.range);
        let label = self.label;
        let value = f64::from(*self.value);
        response.widget_info(|| WidgetInfo::slider(enabled, value, label));
        let ix = Interaction::track(ui, id, rect, &response);

        // Stretch with the speed of the drag; spring back when it stops.
        let speed = if dragging {
            ui.input(|i| i.pointer.velocity().x).abs()
        } else {
            0.0
        };
        let stretch = motion::animate(
            &ctx,
            id.with("stretch"),
            (speed / liquid::KNOB_STRETCH_SPEED).min(1.0),
            Preset::Press,
        ) * liquid::KNOB_STRETCH
            * motion::elasticity(&ctx);

        if ui.is_rect_visible(rect.expand(12.0)) {
            let opacity = ix.opacity();
            let centre = egui::pos2(left + (right - left) * t, rect.center().y);
            let rail = Rect::from_center_size(rect.center(), Vec2::new(rect.width(), RAIL));
            let painter = ui.painter();
            painter.rect_filled(rail, RAIL * 0.5, color::TRACK.gamma_multiply(opacity));
            let filled = Rect::from_min_max(rail.min, egui::pos2(centre.x, rail.max.y));
            painter.rect_filled(
                filled,
                RAIL * 0.5,
                color::TEXT.gamma_multiply(0.9 * opacity),
            );

            let lens = ix.press.max(ix.hold).clamp(0.0, 1.0) * motion::elasticity(&ctx);
            let grow = 1.0 + (liquid::KNOB_GROW - 1.0) * lens;
            let knob = Rect::from_center_size(
                centre,
                Vec2::new(KNOB * (1.0 + stretch), KNOB * (1.0 - 0.5 * stretch)) * grow,
            );
            if lens > 0.01 {
                let knob_ix = Interaction {
                    press: 0.0,
                    pointer: ix.pointer.map(|p| p - (centre - rect.center())),
                    ..ix
                };
                let _ = Liquid::new(Glass::Clear).appear(lens).anchored().paint(
                    ui,
                    id.with("knob"),
                    knob,
                    &knob_ix,
                );
            }
            let solid = color::TEXT.gamma_multiply((1.0 - 0.9 * lens) * opacity);
            ui.painter().rect_filled(knob, knob.height() * 0.5, solid);

            material::focus_ring(
                ui.painter(),
                Body {
                    rect: knob,
                    radius: knob.height() * 0.5,
                },
                ix.focus,
            );
        }

        if enabled {
            response.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            response
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fraction_clamps_and_survives_an_empty_range() {
        assert!((fraction(0.25, &(0.0..=1.0)) - 0.25).abs() < f32::EPSILON);
        assert!((fraction(15.0, &(10.0..=20.0)) - 0.5).abs() < f32::EPSILON);
        assert!(fraction(-3.0, &(0.0..=1.0)).abs() < f32::EPSILON);
        assert!((fraction(9.0, &(0.0..=1.0)) - 1.0).abs() < f32::EPSILON);
        assert!(fraction(5.0, &(5.0..=5.0)).abs() < f32::EPSILON);
    }
}
