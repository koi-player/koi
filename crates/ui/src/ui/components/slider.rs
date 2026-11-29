//! Slider: pick a value by dragging a thumb along a track.
//!
//! Built to match Apple's adoption-guide video of the 26 slider
//! (features/0008 Appendix E): a thin capsule track filled with the accent
//! colour up to the thumb's centre; a capsule thumb that is solid at rest
//! and, the moment it is pressed, swells into a clear glass lens with a
//! bright edge and a soft shadow — the track showing through it, magnified
//! a little and bent at the rim. While dragged the lens stretches along its
//! travel with the speed of the drag, and when the drag stops it swings past
//! round (taller than wide) before settling. Let go and it shrinks back to
//! the solid thumb.
//!
//! The thumb follows the pointer exactly while dragged: no animation is put
//! between a hand and what it is moving.
//!
//! With keyboard focus: the arrow keys move it a step, Page Up and Page Down
//! a larger one, Home and End go to the ends.
//!
//! Optional steps are shown as small dots just below the track, which the
//! thumb snaps to — sizes measured from Apple's guideline illustration
//! (track 6 points, dots 2 points wide, 5 points below the track).

use std::ops::RangeInclusive;

use eframe::egui::{self, CursorIcon, Key, Rect, Response, Sense, Vec2, Widget, WidgetInfo};

use crate::ui::material;
use crate::ui::motion::{self, Preset};
use crate::ui::state::{self, Interaction};
use crate::ui::tokens::{color, liquid};

/// Tall enough for the thumb at its largest.
const HEIGHT: f32 = 40.0;
const RAIL: f32 = 6.0;
/// The thumb at rest. In Apple's video it is about 5 track-heights wide and
/// 3.4 tall.
const THUMB: Vec2 = Vec2::new(32.0, 21.0);
/// Tick dots: radius, and how far below the track's bottom edge they sit.
const TICK_RADIUS: f32 = 1.75;
const TICK_DROP: f32 = 5.0;
/// How much of the range an arrow key, and Page Up or Down, moves a slider
/// without steps.
const KEY_STEP: f32 = 0.05;
const KEY_PAGE: f32 = 0.2;

/// A slider. `ui.add(Slider::new(&mut volume, 0.0..=1.0, "Volume"))`.
///
/// The label names the slider for accessibility and tests; it is not drawn.
#[must_use = "a Slider does nothing until it is added to a Ui"]
pub struct Slider<'a> {
    value: &'a mut f32,
    range: RangeInclusive<f32>,
    label: &'a str,
    width: f32,
    ticks: u16,
}

impl<'a> Slider<'a> {
    pub fn new(value: &'a mut f32, range: RangeInclusive<f32>, label: &'a str) -> Self {
        Self {
            value,
            range,
            label,
            width: 220.0,
            ticks: 0,
        }
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Makes the slider stepped: `ticks` evenly spaced values, both ends
    /// included, each shown as a dot. The thumb snaps to them. Five to nine
    /// reads well; fewer than two means no steps.
    pub fn ticks(mut self, ticks: u16) -> Self {
        self.ticks = ticks;
        self
    }
}

/// Where the thumb's centre is at each end of a slider drawn over `rect`:
/// for labels set under its steps.
#[must_use]
pub fn ends(rect: Rect) -> (f32, f32) {
    (rect.left() + THUMB.x * 0.5, rect.right() - THUMB.x * 0.5)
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

/// What the keyboard asked of a focused slider on this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Keys {
    /// Arrow keys: right and up count up, left and down count down.
    steps: f32,
    /// Page Up counts up, Page Down counts down.
    pages: f32,
    home: bool,
    end: bool,
}

impl Keys {
    fn read(ui: &egui::Ui) -> Self {
        ui.input(|i| {
            let pressed = |key: Key| f32::from(u8::from(i.key_pressed(key)));
            Self {
                steps: pressed(Key::ArrowRight) + pressed(Key::ArrowUp)
                    - pressed(Key::ArrowLeft)
                    - pressed(Key::ArrowDown),
                pages: pressed(Key::PageUp) - pressed(Key::PageDown),
                home: i.key_pressed(Key::Home),
                end: i.key_pressed(Key::End),
            }
        })
    }
}

/// Where the keyboard moves a slider at `t` (`0..=1`) with `ticks` steps.
fn keyed(t: f32, ticks: u16, keys: Keys) -> f32 {
    if keys.home {
        return 0.0;
    }
    if keys.end {
        return 1.0;
    }
    let (step, page) = if ticks >= 2 {
        let step = 1.0 / f32::from(ticks - 1);
        (step, step.max(KEY_PAGE))
    } else {
        (KEY_STEP, KEY_PAGE)
    };
    snap(t + keys.steps * step + keys.pages * page, ticks)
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
            state::keep_arrows(ui, id, true);
            t = keyed(t, self.ticks, Keys::read(ui));
        }
        let value = self.range.start() + span * t;
        if (value - *self.value).abs() > f32::EPSILON {
            *self.value = value;
            response.mark_changed();
        }

        let label = self.label;
        response.widget_info(|| WidgetInfo::slider(enabled, f64::from(value), label));
        let ix = Interaction::track(ui, id, rect, &response);

        // Under the pointer the thumb is exactly where the pointer put it;
        // moved any other way (a key, a new value from outside) it glides.
        let shown = if dragging {
            motion::set(&ctx, id.with("at"), t);
            t
        } else {
            motion::animate(&ctx, id.with("at"), t, Preset::Snappy).clamp(0.0, 1.0)
        };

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
            let elasticity = motion::elasticity(&ctx);
            let lifted = ix.press.clamp(0.0, 1.0);
            let rail = Rect::from_center_size(rect.center(), Vec2::new(rect.width(), RAIL));
            let at_x = left + (right - left) * shown;
            let painter = ui.painter();
            painter.rect_filled(rail, RAIL * 0.5, color::TRACK.gamma_multiply(opacity));
            let filled = Rect::from_min_max(rail.min, egui::pos2(at_x, rail.max.y));
            painter.rect_filled(filled, RAIL * 0.5, color::ACCENT.gamma_multiply(opacity));
            for tick in 0..self.ticks {
                let at = f32::from(tick) / f32::from(self.ticks.max(2) - 1);
                painter.circle_filled(
                    egui::pos2(left + (right - left) * at, rail.bottom() + TICK_DROP),
                    TICK_RADIUS,
                    // Seen on glass over a picture too (the setup's card).
                    color::TEXT_SECONDARY.gamma_multiply(opacity),
                );
            }

            // The thumb moves along the track only — never up or down.
            let centre = egui::pos2(at_x, rect.center().y);
            let thumb = Rect::from_center_size(centre, thumb_size(lifted, wobble, elasticity));
            let thumb_ix = Interaction {
                pointer: ix.pointer.map(|p| p - (centre - rect.center())),
                ..ix
            };
            material::knob_fill(
                ui.painter(),
                thumb,
                material::CAPSULE,
                lifted,
                color::TEXT,
                &thumb_ix,
            );
            let body = material::knob_lens(
                ui,
                id.with("thumb"),
                thumb,
                material::CAPSULE,
                lifted,
                &thumb_ix,
            );
            material::focus_ring(ui.painter(), body, ix.focus);
        }

        state::cursor(ui, response, CursorIcon::PointingHand)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::testing::{Stage, button, moved};
    use eframe::egui::pos2;

    #[test]
    fn pressing_the_track_takes_the_thumb_there_and_dragging_moves_it() {
        let mut stage = Stage::new();
        let mut value = 0.0_f32;
        let mut show = |stage: &mut Stage, events: Vec<egui::Event>| {
            stage.frame(events, |ui| {
                let response = ui.add(Slider::new(&mut value, 0.0..=1.0, "Volume"));
                (response.rect, value)
            })
        };
        let (rect, _) = show(&mut stage, vec![]);
        let middle = rect.center();
        show(&mut stage, vec![moved(middle)]);
        let (_, pressed) = show(&mut stage, vec![button(middle, true)]);
        assert!((pressed - 0.5).abs() < 0.01, "{pressed}");
        // Dragged far past the end, and well below the slider: at the end.
        let (_, dragged) = show(&mut stage, vec![moved(pos2(rect.right() + 200.0, 300.0))]);
        assert!((dragged - 1.0).abs() < f32::EPSILON);
        // And the thumb is still on the line of the track: it moves
        // sideways only.
        for _ in 0..30 {
            show(&mut stage, vec![]);
        }
        assert!(!stage.glass.is_empty(), "the held thumb is a glass lens");
        for lens in &stage.glass {
            assert!((lens.center().y - rect.center().y).abs() < 0.01, "{lens:?}");
        }
    }
}
