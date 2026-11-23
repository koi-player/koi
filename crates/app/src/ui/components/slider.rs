//! Slider: pick a value by dragging a thumb along a track.
//!
//! Built to match Apple's adoption-guide video of the 26 slider
//! (features/0008 Appendix E): a thin capsule track filled with the accent
//! colour up to the thumb's centre; a capsule thumb that is solid at rest
//! and, the moment it is pressed, swells into a clear glass lens with a
//! bright edge — the track showing through it, bent. While dragged the lens
//! stretches along its travel with the speed of the drag, and when the drag
//! stops it swings past round (taller than wide) before settling. Let go and
//! it shrinks back to the solid thumb.
//!
//! The thumb follows the pointer exactly while dragged: no animation is put
//! between a hand and what it is moving.
//!
//! Optional steps are shown as small dots just below the track, which the
//! thumb snaps to — sizes measured from Apple's guideline illustration
//! (track 6 points, dots 2 points wide, 5 points below the track).

use std::ops::RangeInclusive;

use eframe::egui::{self, CursorIcon, Key, Rect, Response, Sense, Vec2, Widget, WidgetInfo};

use crate::ui::material;
use crate::ui::motion::{self, Preset};
use crate::ui::state::Interaction;
use crate::ui::tokens::{color, liquid};

/// Tall enough for the thumb at its largest.
const HEIGHT: f32 = 40.0;
const RAIL: f32 = 6.0;
/// The thumb at rest. In Apple's video it is about 5 track-heights wide and
/// 3.4 tall.
const THUMB: Vec2 = Vec2::new(32.0, 21.0);
/// Tick dots: radius, and how far below the track's bottom edge they sit.
const TICK_RADIUS: f32 = 1.25;
const TICK_DROP: f32 = 5.0;
/// How much of the range one arrow-key press moves a slider without steps.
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
    ticks: u16,
}

impl<'a> Slider<'a> {
    pub(crate) fn new(value: &'a mut f32, range: RangeInclusive<f32>, label: &'a str) -> Self {
        Self {
            value,
            range,
            label,
            width: 220.0,
            ticks: 0,
        }
    }

    pub(crate) fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Makes the slider stepped: `ticks` evenly spaced values, both ends
    /// included, each shown as a dot. The thumb snaps to them. Five to nine
    /// reads well; fewer than two means no steps.
    pub(crate) fn ticks(mut self, ticks: u16) -> Self {
        self.ticks = ticks;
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

/// `t` (`0..=1`) moved to the nearest of `ticks` evenly spaced stops.
fn snap(t: f32, ticks: u16) -> f32 {
    if ticks < 2 {
        return t.clamp(0.0, 1.0);
    }
    let intervals = f32::from(ticks - 1);
    (t.clamp(0.0, 1.0) * intervals).round() / intervals
}

/// The thumb's size for a lens `lifted` this far (`0..=1`) and a stretch of
/// `wobble` (positive: wider and thinner; negative: narrower and taller).
fn thumb_size(lifted: f32, wobble: f32, elasticity: f32) -> Vec2 {
    let grow = 1.0 + (liquid::SLIDER_GROW - 1.0) * lifted * elasticity;
    let stretch = wobble * liquid::KNOB_STRETCH * elasticity;
    Vec2::new(THUMB.x * (1.0 + stretch), THUMB.y * (1.0 - 0.5 * stretch)) * grow
}

impl Widget for Slider<'_> {
    fn ui(self, ui: &mut egui::Ui) -> Response {
        let width = self.width.min(ui.available_width()).max(THUMB.x * 2.5);
        let (rect, mut response) =
            ui.allocate_exact_size(Vec2::new(width, HEIGHT), Sense::click_and_drag());
        let enabled = ui.is_enabled();
        let id = response.id;
        let ctx = ui.ctx().clone();

        // The thumb's centre travels between these, so at rest it never
        // leaves the control's width.
        let left = rect.left() + THUMB.x * 0.5;
        let right = rect.right() - THUMB.x * 0.5;
        let span = self.range.end() - self.range.start();
        let mut t = snap(fraction(*self.value, &self.range), self.ticks);

        let dragging = enabled && response.is_pointer_button_down_on();
        if dragging && let Some(pos) = response.interact_pointer_pos() {
            t = snap((pos.x - left) / (right - left).max(1.0), self.ticks);
        }
        if enabled && response.has_focus() {
            let direction = ui.input(|i| {
                f32::from(i8::from(i.key_pressed(Key::ArrowRight)))
                    - f32::from(i8::from(i.key_pressed(Key::ArrowLeft)))
            });
            let step = if self.ticks >= 2 {
                1.0 / f32::from(self.ticks - 1)
            } else {
                KEY_STEP
            };
            t = snap(t + direction * step, self.ticks);
        }
        let value = self.range.start() + span * t;
        if (value - *self.value).abs() > f32::EPSILON {
            *self.value = value;
            response.mark_changed();
        }

        let label = self.label;
        response.widget_info(|| WidgetInfo::slider(enabled, f64::from(value), label));
        let ix = Interaction::track(ui, id, rect, &response);

        // The stretch follows the speed of the drag on a loose spring, so
        // when the drag stops it swings through zero: wide, then tall, then
        // round.
        let speed = if dragging {
            ui.input(|i| i.pointer.velocity().x).abs()
        } else {
            0.0
        };
        let wobble = motion::animate(
            &ctx,
            id.with("wobble"),
            (speed / liquid::KNOB_STRETCH_SPEED).min(1.0),
            Preset::Wobble,
        )
        .clamp(-1.0, 1.0);

        if ui.is_rect_visible(rect.expand(16.0)) {
            let opacity = ix.opacity();
            let centre = egui::pos2(left + (right - left) * t, rect.center().y);
            let rail = Rect::from_center_size(rect.center(), Vec2::new(rect.width(), RAIL));
            let painter = ui.painter();
            painter.rect_filled(rail, RAIL * 0.5, color::TRACK.gamma_multiply(opacity));
            let filled = Rect::from_min_max(rail.min, egui::pos2(centre.x, rail.max.y));
            painter.rect_filled(filled, RAIL * 0.5, color::ACCENT.gamma_multiply(opacity));
            for tick in 0..self.ticks {
                let at = f32::from(tick) / f32::from(self.ticks.max(2) - 1);
                painter.circle_filled(
                    egui::pos2(left + (right - left) * at, rail.bottom() + TICK_DROP),
                    TICK_RADIUS,
                    color::TEXT_TERTIARY.gamma_multiply(opacity),
                );
            }

            let lifted = ix.press.clamp(0.0, 1.0);
            let size = thumb_size(lifted, wobble, motion::elasticity(&ctx));
            let thumb = Rect::from_center_size(centre, size);
            let thumb_ix = Interaction {
                pointer: ix.pointer.map(|p| p - (centre - rect.center())),
                ..ix
            };
            let body = material::knob(ui, id.with("thumb"), thumb, lifted, color::TEXT, &thumb_ix);
            material::focus_ring(ui.painter(), body, ix.focus);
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

    #[test]
    fn snapping_goes_to_the_nearest_stop_and_no_ticks_means_free() {
        // Five ticks: stops at 0, 0.25, 0.5, 0.75, 1.
        assert!((snap(0.10, 5) - 0.0).abs() < f32::EPSILON);
        assert!((snap(0.13, 5) - 0.25).abs() < f32::EPSILON);
        assert!((snap(0.62, 5) - 0.5).abs() < f32::EPSILON);
        assert!((snap(0.99, 5) - 1.0).abs() < f32::EPSILON);
        assert!((snap(7.0, 5) - 1.0).abs() < f32::EPSILON);
        // No steps: untouched apart from clamping.
        assert!((snap(0.37, 0) - 0.37).abs() < f32::EPSILON);
        assert!((snap(0.37, 1) - 0.37).abs() < f32::EPSILON);
        assert!(snap(-1.0, 0).abs() < f32::EPSILON);
    }

    #[test]
    fn the_thumb_swells_when_held_and_squashes_and_stretches_with_the_drag() {
        let rest = thumb_size(0.0, 0.0, 1.0);
        assert!((rest - THUMB).length() < 1e-4);
        // Held: bigger by the token factor, same proportions.
        let held = thumb_size(1.0, 0.0, 1.0);
        assert!((held.x / rest.x - liquid::SLIDER_GROW).abs() < 1e-4);
        assert!((held.y / rest.y - liquid::SLIDER_GROW).abs() < 1e-4);
        // Moving fast: wider and thinner. Swinging back: narrower and taller.
        let fast = thumb_size(1.0, 1.0, 1.0);
        assert!(fast.x > held.x && fast.y < held.y);
        let rebound = thumb_size(1.0, -0.5, 1.0);
        assert!(rebound.x < held.x && rebound.y > held.y);
        // No elasticity (reduced motion, or off): the thumb keeps its size.
        assert!((thumb_size(1.0, 1.0, 0.0) - THUMB).length() < 1e-4);
    }
}
