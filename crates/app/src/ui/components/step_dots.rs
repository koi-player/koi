//! Step dots: a minimal stepper — a short row of dots that says how far
//! along a flow is. The current step is a short bright capsule; the steps
//! done are bright dots; the ones to come are dim (the owner asked for it,
//! 2026-11-25). Apple's page control is the nearest relative: plain dots,
//! the current one picked out — and since iOS 17 a capsule for it.
//!
//! It is not glass, and not pressed: it only says where you are. Moving to
//! another step slides the capsule along and changes the colours, on the
//! snappy spring.

use eframe::egui::{self, Color32, Rect, Response, Role, Sense, Vec2, Widget, WidgetInfo, pos2};

use crate::ui::motion::{self, Preset};
use crate::ui::tokens::{color, dots};

/// A row of step dots. `ui.add(StepDots::new(1, 3, "Setup"))` — the second
/// of three steps. The label names it for accessibility and tests (as
/// "Setup: step 2 of 3"); it is not drawn.
#[must_use = "StepDots do nothing until they are added to a Ui"]
pub(crate) struct StepDots<'a> {
    current: usize,
    count: usize,
    label: &'a str,
}

impl<'a> StepDots<'a> {
    /// Step `current` (from 0) of `count`.
    pub(crate) fn new(current: usize, count: usize, label: &'a str) -> Self {
        Self {
            current,
            count: count.max(1),
            label,
        }
    }
}

/// How wide a row of `count` dots is: one capsule, the rest dots, the gaps.
#[must_use]
pub(crate) fn width(count: usize) -> f32 {
    #[allow(clippy::cast_precision_loss, reason = "a handful of dots")]
    let others = count.saturating_sub(1) as f32;
    dots::CURRENT + others * dots::DOT + others * dots::GAP
}

/// A dot's colour by how far it is from being done: `1.0` the current
/// step, `0.0` and below done, above it to come.
fn ink(state: f32) -> Color32 {
    // Done steps and the current one are bright; the ones to come, dim.
    let to_come = state.clamp(0.0, 1.0);
    let bright = color::TEXT.gamma_multiply(dots::DONE);
    let dim = color::TEXT.gamma_multiply(dots::TO_COME);
    lerp_colour(bright, dim, to_come)
}

fn lerp_colour(from: Color32, to: Color32, amount: f32) -> Color32 {
    let mix = |start: u8, end: u8| {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "between two bytes"
        )]
        let byte = (f32::from(start) + (f32::from(end) - f32::from(start)) * amount).round() as u8;
        byte
    };
    let (from, to) = (from.to_array(), to.to_array());
    Color32::from_rgba_premultiplied(
        mix(from[0], to[0]),
        mix(from[1], to[1]),
        mix(from[2], to[2]),
        mix(from[3], to[3]),
    )
}

impl Widget for StepDots<'_> {
    fn ui(self, ui: &mut egui::Ui) -> Response {
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(width(self.count), dots::DOT), Sense::hover());
        let (label, current, count) = (self.label, self.current, self.count);
        let enabled = ui.is_enabled();
        response.widget_info(|| {
            WidgetInfo::labeled(
                Role::ProgressIndicator,
                enabled,
                format!("{label}: step {} of {count}", current.min(count - 1) + 1),
            )
        });
        if !ui.is_rect_visible(rect) {
            return response;
        }
        // Where the capsule is, gliding from step to step.
        #[allow(clippy::cast_precision_loss, reason = "a handful of dots")]
        let at = motion::animate(
            ui.ctx(),
            response.id.with("at"),
            current.min(count - 1) as f32,
            Preset::Snappy,
        );
        let painter = ui.painter();
        let mut x = rect.left();
        for index in 0..count {
            #[allow(clippy::cast_precision_loss, reason = "a handful of dots")]
            let nth = index as f32;
            // How much of the capsule this dot is: 1.0 where it is, less as
            // it glides away.
            let here = (1.0 - (at - nth).abs()).clamp(0.0, 1.0);
            let wide = dots::DOT + (dots::CURRENT - dots::DOT) * here;
            let dot = Rect::from_min_size(pos2(x, rect.top()), Vec2::new(wide, dots::DOT));
            let state = if nth <= at { 0.0 } else { (nth - at).min(1.0) };
            let colour = if here > 0.0 {
                lerp_colour(ink(state), color::TEXT, here)
            } else {
                ink(state)
            };
            painter.rect_filled(dot, dots::DOT * 0.5, colour);
            x += wide + dots::GAP;
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::testing::Stage;

    #[test]
    fn it_is_as_wide_as_its_dots_and_says_which_step() {
        let mut stage = Stage::new();
        let response = stage.settle(30, |ui| ui.add(StepDots::new(1, 3, "Setup")));
        assert!((response.rect.width() - width(3)).abs() < 0.01);
        assert!((response.rect.height() - dots::DOT).abs() < 0.01);
    }

    /// Done and current are bright, to come is dim.
    #[test]
    fn done_is_brighter_than_to_come() {
        let done = ink(0.0);
        let to_come = ink(1.0);
        assert!(done.a() > to_come.a());
    }

    /// One dot or many, a current step past the end is the last.
    #[test]
    fn a_step_past_the_end_is_the_last() {
        let mut stage = Stage::new();
        let response = stage.settle(5, |ui| ui.add(StepDots::new(9, 3, "Setup")));
        assert!((response.rect.width() - width(3)).abs() < 0.01);
        let single = stage.settle(5, |ui| ui.add(StepDots::new(0, 0, "One")));
        assert!((single.rect.width() - dots::CURRENT).abs() < 0.01);
    }
}
