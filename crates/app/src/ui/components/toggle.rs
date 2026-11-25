//! Toggle: a switch between off and on.
//!
//! The knob is solid at rest and lifts into a clear glass lens while it is
//! held — Apple's description of how toggles and sliders use the material
//! (only the knob, and only during interaction).
//!
//! Click it, press Space or Enter on it, or take the knob and drag it: a
//! dragged knob follows the pointer and stays on the side it is let go on.
//!
//! The shape follows Apple's 26 switch: a long, low track with a capsule
//! knob rather than a round one. The held lens is larger than the track and
//! overhangs its edges, and a knob dragged past an end follows a little way
//! before it stops.

use eframe::egui::{self, CursorIcon, Rect, Response, Role, Vec2, Widget, WidgetInfo};

use crate::ui::material::{self, Body};
use crate::ui::motion::{self, Preset};
use crate::ui::state::{self, Interaction};
use crate::ui::tokens::{color, liquid};

const TRACK: Vec2 = Vec2::new(54.0, 26.0);
/// The knob at rest: a capsule.
const KNOB: Vec2 = Vec2::new(32.0, 20.0);
const INSET: f32 = 3.0;
/// How far sideways the pointer has to go before a press becomes a drag of
/// the knob rather than a click.
const DRAG_SLOP: f32 = 4.0;

/// A switch. `ui.add(Toggle::new(&mut settings.autoplay, "Autoplay trailers"))`.
///
/// The label names the switch for accessibility and tests; it is not drawn —
/// put the visible text next to it in the layout.
#[must_use = "a Toggle does nothing until it is added to a Ui"]
pub(crate) struct Toggle<'a> {
    on: &'a mut bool,
    label: &'a str,
}

impl<'a> Toggle<'a> {
    pub(crate) fn new(on: &'a mut bool, label: &'a str) -> Self {
        Self { on, label }
    }
}

/// Where the knob's centre is when it is off and when it is on.
fn ends(rect: Rect) -> (f32, f32) {
    (
        rect.left() + INSET + KNOB.x * 0.5,
        rect.right() - INSET - KNOB.x * 0.5,
    )
}

/// Where a knob dragged to the horizontal position `x` sits between off
/// (`0.0`) and on (`1.0`) on a switch occupying `rect`. Dragged past an
/// end it goes on a little way — a few points at most — and then holds.
fn travel_at(x: f32, rect: Rect) -> f32 {
    let (left, right) = ends(rect);
    let span = (right - left).max(1.0);
    let past = if x < left {
        x - left
    } else if x > right {
        x - right
    } else {
        0.0
    };
    ((x - left) / span).clamp(0.0, 1.0) + material::give(past, KNOB.y) / span
}

impl Widget for Toggle<'_> {
    fn ui(self, ui: &mut egui::Ui) -> Response {
        let (rect, mut response) = state::pressable(ui, TRACK);
        let enabled = ui.is_enabled();
        let id = response.id;
        let ctx = ui.ctx().clone();

        // A press that travels sideways is a drag of the knob; one that does
        // not is a click.
        let drag_id = id.with("dragging");
        let was_dragging = ctx.data(|d| d.get_temp::<bool>(drag_id)).unwrap_or(false);
        let down = enabled && response.is_pointer_button_down_on();
        let pointer = ctx.pointer_latest_pos();
        let travelled = pointer
            .zip(ui.input(|i| i.pointer.press_origin()))
            .is_some_and(|(at, origin)| (at.x - origin.x).abs() > DRAG_SLOP);
        let dragging = down && (was_dragging || travelled);
        if dragging != was_dragging {
            ctx.data_mut(|d| d.insert_temp(drag_id, dragging));
        }

        if was_dragging && !down {
            // Let go of a dragged knob: it stays on the side it was left on.
            if let Some(at) = pointer {
                let on = travel_at(at.x, rect) > 0.5;
                if on != *self.on {
                    *self.on = on;
                    response.mark_changed();
                }
            }
        } else if !dragging && response.clicked() {
            *self.on = !*self.on;
            response.mark_changed();
        }
        let on = *self.on;
        response.widget_info(|| WidgetInfo::selected(Role::Switch, enabled, on, self.label));
        let ix = Interaction::track_pressable(ui, id, rect, &response);

        // Where the knob is, 0 = off … 1 = on. Dragged, it keeps up with the
        // pointer; otherwise a spring carries it across, so it can overshoot
        // a touch (the track colour uses the clamped value).
        let held_at = pointer.filter(|_| dragging).map(|at| travel_at(at.x, rect));
        let travel = match held_at {
            Some(target) => motion::animate(&ctx, id.with("travel"), target, Preset::Press),
            None => motion::animate(
                &ctx,
                id.with("travel"),
                if on { 1.0 } else { 0.0 },
                Preset::Snappy,
            ),
        };

        if ui.is_rect_visible(rect.expand(16.0)) {
            let elasticity = motion::elasticity(&ctx);
            let track_fill = color::TRACK
                .lerp_to_gamma(color::POSITIVE, travel.clamp(0.0, 1.0))
                .gamma_multiply(ix.opacity());
            ui.painter()
                .rect_filled(rect, rect.height() * 0.5, track_fill);

            // Pressed: the knob swells into a lens larger than the track,
            // overhanging its edges. It moves along the track only — never
            // up or down.
            let lifted = ix.press.clamp(0.0, 1.0);
            let (left, right) = ends(rect);
            let centre = egui::pos2(left + (right - left) * travel, rect.center().y);
            let grow = 1.0 + (liquid::KNOB_GROW - 1.0) * lifted * elasticity;
            let knob = Rect::from_center_size(centre, KNOB * grow);
            let knob_ix = Interaction {
                pointer: ix.pointer.map(|p| p - (centre - rect.center())),
                ..ix
            };
            material::knob_fill(
                ui.painter(),
                knob,
                material::CAPSULE,
                lifted,
                color::TEXT,
                &knob_ix,
            );
            let _ = material::knob_lens(
                ui,
                id.with("knob"),
                knob,
                material::CAPSULE,
                lifted,
                &knob_ix,
            );

            material::focus_ring(
                ui.painter(),
                Body {
                    rect,
                    radius: rect.height() * 0.5,
                },
                ix.focus,
            );
        }

        state::cursor(ui, response, CursorIcon::PointingHand)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::testing::{Stage, button, key, moved};
    use eframe::egui::{Key, pos2};

    /// One frame with a toggle at the top-left; returns its response.
    fn show(stage: &mut Stage, events: Vec<egui::Event>, on: &mut bool) -> Response {
        stage.frame(events, |ui| ui.add(Toggle::new(&mut *on, "Test switch")))
    }

    #[test]
    fn a_click_flips_it() {
        let mut stage = Stage::new();
        let mut on = false;
        let rect = show(&mut stage, vec![], &mut on).rect;
        let at = rect.center();
        show(&mut stage, vec![moved(at)], &mut on);
        assert_eq!(stage.cursor, CursorIcon::PointingHand);
        show(&mut stage, vec![button(at, true)], &mut on);
        assert!(!on, "nothing happens until the button is let go");
        let response = show(&mut stage, vec![button(at, false)], &mut on);
        assert!(on && response.changed());
    }

    #[test]
    fn a_dragged_knob_stays_where_it_is_let_go() {
        let mut stage = Stage::new();
        let mut on = false;
        let rect = show(&mut stage, vec![], &mut on).rect;
        let knob = pos2(rect.left() + 14.0, rect.center().y);
        show(&mut stage, vec![moved(knob)], &mut on);
        show(&mut stage, vec![button(knob, true)], &mut on);
        // Dragged to the far side, and on past the end of the switch.
        let far = pos2(rect.right() + 30.0, rect.center().y + 20.0);
        show(&mut stage, vec![moved(rect.right_center())], &mut on);
        show(&mut stage, vec![moved(far)], &mut on);
        assert!(!on, "still held: not decided yet");
        show(&mut stage, vec![button(far, false)], &mut on);
        assert!(on, "let go on the on side");

        // Dragged out and brought back to where it started: no change, even
        // though the button is let go over the switch.
        let start = pos2(rect.right() - 14.0, rect.center().y);
        show(&mut stage, vec![moved(start)], &mut on);
        show(&mut stage, vec![button(start, true)], &mut on);
        show(&mut stage, vec![moved(rect.left_center())], &mut on);
        show(&mut stage, vec![moved(start)], &mut on);
        show(&mut stage, vec![button(start, false)], &mut on);
        assert!(on, "a drag that ends where it began changes nothing");
    }

    /// The owner's rule: the knob travels along the track and nowhere
    /// else, however far above or below the pointer is pulled.
    #[test]
    fn a_held_knob_never_leaves_the_line_of_the_track() {
        let mut stage = Stage::new();
        let mut on = false;
        let rect = show(&mut stage, vec![], &mut on).rect;
        let at = rect.center();
        show(&mut stage, vec![moved(at)], &mut on);
        show(&mut stage, vec![button(at, true)], &mut on);
        show(
            &mut stage,
            vec![moved(pos2(at.x + 8.0, at.y + 90.0))],
            &mut on,
        );
        for _ in 0..30 {
            show(&mut stage, vec![], &mut on);
        }
        assert!(!stage.glass.is_empty(), "the held knob is a glass lens");
        for lens in &stage.glass {
            assert!(
                (lens.center().y - rect.center().y).abs() < 0.01,
                "lens at {lens:?}, track at {rect:?}"
            );
        }
    }

    #[test]
    fn a_knob_dragged_past_an_end_goes_a_little_further_and_then_holds() {
        let rect = Rect::from_min_size(pos2(100.0, 100.0), TRACK);
        let (left, right) = ends(rect);
        assert!(travel_at(left, rect).abs() < f32::EPSILON);
        assert!((travel_at(right, rect) - 1.0).abs() < f32::EPSILON);
        assert!((travel_at(f32::midpoint(left, right), rect) - 0.5).abs() < 1e-4);
        // Past the on end: beyond 1, by more the further it is pulled, but
        // never by more than a few points of travel.
        let span = right - left;
        let near = travel_at(right + 10.0, rect);
        let far = travel_at(right + 4000.0, rect);
        assert!(near > 1.0 && far > near);
        assert!((far - 1.0) * span <= liquid::LEAN_PRESS + 1e-3);
        assert!(travel_at(left - 4000.0, rect) < 0.0);
    }

    #[test]
    fn a_disabled_switch_cannot_be_used_and_says_so_with_its_cursor() {
        let mut stage = Stage::new();
        let mut on = false;
        let mut show = |stage: &mut Stage, events: Vec<egui::Event>| {
            stage.frame(events, |ui| {
                state::enabled(ui, false, |ui| ui.add(Toggle::new(&mut on, "Off limits")));
                on
            })
        };
        let at = pos2(30.0, 20.0);
        show(&mut stage, vec![moved(at)]);
        assert_eq!(stage.cursor, CursorIcon::NotAllowed);
        show(&mut stage, vec![button(at, true)]);
        assert!(
            !show(&mut stage, vec![button(at, false)]),
            "a click does nothing"
        );
    }

    #[test]
    fn space_and_enter_flip_it_when_it_has_focus() {
        let mut stage = Stage::new();
        let mut on = false;
        let id = show(&mut stage, vec![], &mut on).id;
        stage.ctx.memory_mut(|m| m.request_focus(id));
        show(&mut stage, vec![], &mut on);
        show(&mut stage, vec![key(Key::Space, true)], &mut on);
        assert!(on, "Space switches it on");
        show(&mut stage, vec![key(Key::Space, false)], &mut on);
        show(&mut stage, vec![key(Key::Enter, true)], &mut on);
        assert!(!on, "Enter switches it off again");
    }
}
