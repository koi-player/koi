//! Segmented control: pick one of a few closely related options.
//!
//! Built to match Apple's adoption-guide video of the 26 segmented control:
//! a plain capsule track with a lighter pill on the chosen segment. Press
//! the control and the pill swells into a clear glass lens with a soft
//! shadow; keep holding and drag, and the lens follows the pointer along the
//! track. What is under the lens reads as selected and is magnified a
//! little; at the lens's edges the neighbouring labels are bent into it.
//! Let go and it settles on the nearest segment and shrinks back to the
//! pill.
//!
//! With keyboard focus: the left and right arrow keys move the choice, Home
//! and End go to the first and last option.
//!
//! The track is a fill, not glass: in Apple's design only the moving part
//! is glass, and only while it is being used.

use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, Id, Key, Rect, Response, Role, Sense, Vec2, Widget,
    WidgetInfo,
};

use crate::ui::label;
use crate::ui::material::{self, Body};
use crate::ui::motion::{self, Preset};
use crate::ui::state::{self, Interaction};
use crate::ui::tokens::{Size, color, liquid, text};

/// Space between the track's edge and the pill.
const INSET: f32 = 3.0;
/// The pill at rest: a soft light fill.
const PILL: Color32 = Color32::from_rgba_premultiplied(58, 58, 58, 58);

/// A segmented control over `options`, with `selected` the chosen index.
/// `ui.add(Segmented::new(&mut index, &["Full", "Reduced", "Off"], "Motion"))`.
///
/// The label names the control for accessibility and tests; it is not drawn.
#[must_use = "a Segmented does nothing until it is added to a Ui"]
pub(crate) struct Segmented<'a> {
    selected: &'a mut usize,
    options: &'a [&'a str],
    label: &'a str,
    size: Size,
}

impl<'a> Segmented<'a> {
    pub(crate) fn new(selected: &'a mut usize, options: &'a [&'a str], label: &'a str) -> Self {
        Self {
            selected,
            options,
            label,
            size: Size::Small,
        }
    }

    pub(crate) fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }
}

/// Where the segments are.
#[derive(Clone, Copy)]
struct Track {
    rect: Rect,
    /// Left edge of the first segment.
    left: f32,
    segment_width: f32,
    count: usize,
}

impl Track {
    /// Which segment a horizontal position falls in.
    fn segment_at(&self, x: f32) -> usize {
        segment_at(x, self.left, self.segment_width, self.count)
    }

    /// Where along the track a pill centred on `x` sits, in segments — a
    /// fraction while it is between two, kept within the track.
    fn slot_at(&self, x: f32) -> f32 {
        let last = as_slot(self.count.saturating_sub(1));
        ((x - self.left) / self.segment_width.max(1.0) - 0.5).clamp(0.0, last)
    }

    /// The rectangle of the (possibly fractional) slot `slot`.
    fn slot(&self, slot: f32) -> Rect {
        Rect::from_min_size(
            egui::pos2(
                self.left + slot * self.segment_width,
                self.rect.top() + INSET,
            ),
            Vec2::new(self.segment_width, self.rect.height() - 2.0 * INSET),
        )
    }
}

/// Which segment a horizontal position falls in.
fn segment_at(x: f32, left: f32, segment_width: f32, count: usize) -> usize {
    if count == 0 || segment_width <= 0.0 {
        return 0;
    }
    let raw = ((x - left) / segment_width).floor().max(0.0);
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "floored and clamped to 0.0 or above"
    )]
    let index = raw as usize;
    index.min(count - 1)
}

/// A segment index as a position along the track.
#[allow(clippy::cast_precision_loss, reason = "a handful of segments")]
fn as_slot(index: usize) -> f32 {
    index as f32
}

/// What the keyboard asked of a focused control on this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Move {
    Back,
    Forward,
    First,
    Last,
}

impl Move {
    fn read(ui: &egui::Ui) -> Option<Self> {
        ui.input(|i| {
            [
                (Key::Home, Self::First),
                (Key::End, Self::Last),
                (Key::ArrowLeft, Self::Back),
                (Key::ArrowRight, Self::Forward),
            ]
            .into_iter()
            .find_map(|(key, to)| i.key_pressed(key).then_some(to))
        })
    }
}

/// Which of `count` options a key moves the choice to from `selected`. It
/// stops at the ends rather than wrapping round.
fn keyed(selected: usize, count: usize, to: Move) -> usize {
    let last = count.saturating_sub(1);
    let index = selected.min(last);
    match to {
        Move::First => 0,
        Move::Last => last,
        Move::Back => index.saturating_sub(1),
        Move::Forward => (index + 1).min(last),
    }
}

impl Widget for Segmented<'_> {
    fn ui(self, ui: &mut egui::Ui) -> Response {
        let font = text::control(self.size.text());
        let count = self.options.len().max(1);
        let widest = self
            .options
            .iter()
            .map(|option| label::measure(ui, option, font.clone()).x)
            .fold(0.0_f32, f32::max);
        let segment_width = widest + 2.0 * self.size.pad_x();
        let size = Vec2::new(
            segment_width * as_slot(count) + 2.0 * INSET,
            self.size.height(),
        );

        let (rect, mut response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let enabled = ui.is_enabled();
        let track = Track {
            rect,
            left: rect.left() + INSET,
            segment_width,
            count,
        };
        let before = (*self.selected).min(count - 1);

        // While the button is held the pill is under the pointer, and the
        // choice is whichever segment it is over.
        let held_at = if enabled && response.is_pointer_button_down_on() {
            response.interact_pointer_pos().map(|pos| pos.x)
        } else {
            None
        };
        let mut selected = held_at.map_or(before, |x| track.segment_at(x));
        if enabled && response.has_focus() {
            state::keep_arrows(ui, response.id, false);
            if let Some(to) = Move::read(ui) {
                selected = keyed(selected, count, to);
            }
        }
        if selected != *self.selected {
            *self.selected = selected;
            response.mark_changed();
        }
        let chosen = self.options.get(selected).copied().unwrap_or_default();
        let name = self.label;
        response.widget_info(|| {
            WidgetInfo::labeled(Role::RadioGroup, enabled, format!("{name}: {chosen}"))
        });

        let ix = Interaction::track(ui, response.id, rect, &response);
        if ui.is_rect_visible(rect.expand(16.0)) {
            let pill_at = held_at.map(|x| track.slot_at(x));
            paint(
                ui,
                response.id,
                track,
                &ix,
                self.options,
                selected,
                pill_at,
                &font,
            );
        }

        state::cursor(ui, response, CursorIcon::PointingHand)
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "one control's worth of layout and state, passed once"
)]
fn paint(
    ui: &mut egui::Ui,
    id: Id,
    track: Track,
    ix: &Interaction,
    options: &[&str],
    selected: usize,
    pill_at: Option<f32>,
    font: &FontId,
) {
    let ctx = ui.ctx().clone();
    let opacity = ix.opacity();
    let elasticity = motion::elasticity(&ctx);
    let labels = |painter: &egui::Painter, ink: Color32| {
        for (index, option) in options.iter().enumerate() {
            label::draw(
                painter,
                track.slot(as_slot(index)).center(),
                Align2::CENTER_CENTER,
                option,
                font.clone(),
                ink.gamma_multiply(opacity),
            );
        }
    };

    // Held: the pill keeps up with the pointer on a quick spring. Otherwise
    // it slides to the chosen segment.
    let slot = match pill_at {
        Some(target) => motion::animate(&ctx, id.with("pill"), target, Preset::Press),
        None => motion::animate(&ctx, id.with("pill"), as_slot(selected), Preset::Snappy),
    };
    let lifted = ix.press.clamp(0.0, 1.0);
    let grow = 1.0 + (liquid::PILL_GROW - 1.0) * lifted * elasticity;
    // The pill moves along the track only — never up or down.
    let pill = track.slot(slot).scale_from_center(grow);

    // Underneath: the track, a faint highlight on the segment the pointer is
    // over, and the labels in their quiet colour.
    let radius = track.rect.height() * 0.5;
    let painter = ui.painter().clone();
    painter.rect_filled(track.rect, radius, color::TRACK.gamma_multiply(opacity));
    if let Some(pointer) = ix.pointer.filter(|_| ix.hover > 0.01 && lifted < 0.01) {
        let index = track.segment_at(track.rect.center().x + pointer.x);
        if index != selected {
            let hover = track.slot(as_slot(index));
            painter.rect_filled(
                hover,
                hover.height() * 0.5,
                Color32::from_white_alpha(material::to_u8(16.0 * ix.hover)),
            );
        }
    }
    // Quiet labels beside the pill, selected-colour labels inside it — so
    // whatever the pill is over reads as chosen, mid-slide too. Both are
    // drawn before the lens, which is what lets the lens bend them: one
    // picture under the glass, never a second copy on top of it.
    let beside = [
        Rect::from_min_max(track.rect.min, egui::pos2(pill.left(), track.rect.bottom())),
        Rect::from_min_max(egui::pos2(pill.right(), track.rect.top()), track.rect.max),
    ];
    for side in beside {
        if side.is_positive() {
            labels(&painter.with_clip_rect(side), color::TEXT_SECONDARY);
        }
    }
    let pill_ix = Interaction {
        pointer: ix
            .pointer
            .map(|p| p - (pill.center() - track.rect.center())),
        ..*ix
    };
    material::knob_fill(&painter, pill, lifted, PILL, &pill_ix);
    labels(&painter.with_clip_rect(pill), color::TEXT);

    // The lens: clear glass over all of that while the control is held.
    let _ = material::knob_lens(ui, id.with("pill-lens"), pill, lifted, &pill_ix);

    material::focus_ring(
        &painter,
        Body {
            rect: track.rect,
            radius,
        },
        ix.focus,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::testing::{Stage, button, key, moved};
    use eframe::egui::{pos2, vec2};

    #[test]
    fn positions_map_to_segments_and_stay_in_range() {
        assert_eq!(segment_at(10.0, 0.0, 50.0, 3), 0);
        assert_eq!(segment_at(50.0, 0.0, 50.0, 3), 1);
        assert_eq!(segment_at(149.0, 0.0, 50.0, 3), 2);
        assert_eq!(segment_at(900.0, 0.0, 50.0, 3), 2);
        assert_eq!(segment_at(-40.0, 0.0, 50.0, 3), 0);
        assert_eq!(segment_at(10.0, 0.0, 50.0, 0), 0);
    }

    #[test]
    fn a_held_pill_is_centred_on_the_pointer_and_stays_on_the_track() {
        let track = Track {
            rect: Rect::from_min_size(pos2(0.0, 0.0), vec2(156.0, 28.0)),
            left: 3.0,
            segment_width: 50.0,
            count: 3,
        };
        // Pointer on the middle of the second segment: slot 1 exactly.
        assert!((track.slot_at(3.0 + 75.0) - 1.0).abs() < 1e-4);
        // Halfway between the first two: slot 0.5.
        assert!((track.slot_at(3.0 + 50.0) - 0.5).abs() < 1e-4);
        // Dragged past either end: held at the ends.
        assert!(track.slot_at(-400.0).abs() < f32::EPSILON);
        assert!((track.slot_at(9000.0) - 2.0).abs() < f32::EPSILON);
        // And the slot's rectangle is centred where the pointer was.
        assert!((track.slot(0.5).center().x - 53.0).abs() < 1e-4);
    }

    #[test]
    fn keys_move_the_choice_and_stop_at_the_ends() {
        assert_eq!(keyed(1, 3, Move::Back), 0);
        assert_eq!(keyed(0, 3, Move::Back), 0, "no wrapping round");
        assert_eq!(keyed(1, 3, Move::Forward), 2);
        assert_eq!(keyed(2, 3, Move::Forward), 2);
        assert_eq!(keyed(2, 3, Move::First), 0);
        assert_eq!(keyed(0, 3, Move::Last), 2);
        assert_eq!(keyed(0, 0, Move::Forward), 0, "nothing to choose from");
    }

    #[test]
    fn arrows_change_a_focused_control_and_dragging_follows_the_pointer() {
        let mut stage = Stage::new();
        let mut selected = 0_usize;
        let mut show = |stage: &mut Stage, events: Vec<egui::Event>| {
            stage.frame(events, |ui| {
                let response = ui.add(Segmented::new(&mut selected, &["One", "Two", "Three"], "T"));
                (response.id, response.rect, response.has_focus(), selected)
            })
        };
        let (id, rect, ..) = show(&mut stage, vec![]);
        stage.ctx.memory_mut(|m| m.request_focus(id));
        show(&mut stage, vec![]);
        show(&mut stage, vec![]);
        let (_, _, focused, chosen) = show(&mut stage, vec![key(Key::ArrowRight, true)]);
        assert_eq!(chosen, 1);
        assert!(focused, "the arrow moved the choice, not the focus");
        show(&mut stage, vec![key(Key::ArrowRight, false)]);
        let (.., chosen) = show(&mut stage, vec![key(Key::End, true)]);
        assert_eq!(chosen, 2);

        // Press on the first segment and drag to the middle one.
        let first = pos2(rect.left() + 10.0, rect.center().y);
        show(&mut stage, vec![moved(first)]);
        let (.., chosen) = show(&mut stage, vec![button(first, true)]);
        assert_eq!(chosen, 0);
        let (.., chosen) = show(&mut stage, vec![moved(rect.center())]);
        assert_eq!(chosen, 1);
        // Pulled well below the control: the pill stays on the track's line.
        show(
            &mut stage,
            vec![moved(pos2(rect.center().x, rect.bottom() + 80.0))],
        );
        for _ in 0..30 {
            show(&mut stage, vec![]);
        }
        assert!(!stage.glass.is_empty(), "the held pill is a glass lens");
        for lens in &stage.glass {
            assert!((lens.center().y - rect.center().y).abs() < 0.01, "{lens:?}");
        }
        show(&mut stage, vec![moved(rect.center())]);
        let (.., chosen) = show(&mut stage, vec![button(rect.center(), false)]);
        assert_eq!(chosen, 1, "it stays where it was let go");
    }
}
