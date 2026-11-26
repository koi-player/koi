//! Segmented control: pick one of a few closely related options.
//!
//! Built to match Apple's adoption-guide video of the 26 segmented control:
//! a capsule track with a lighter pill on the chosen segment. Press the
//! control and the pill swells into a clear glass lens with a soft shadow;
//! keep holding and drag, and the lens follows the pointer along the track.
//! What is under the lens reads as selected and is magnified a little.
//!
//! **The choice changes when the control is let go, not before** — while it
//! is held, the lens only shows where the choice would land. Let go and it
//! settles on the nearest segment and shrinks back to the pill.
//!
//! The track is the app's standard glass, so it follows the glass setting
//! (the owner's choice — Apple's own track is a plain fill). The lens is
//! always clear.
//!
//! A segment is a word, or — with [`Segmented::icons`] — an icon with the
//! word under it, as in Apple's taller segmented controls.
//!
//! With keyboard focus: the left and right arrow keys move the choice, Home
//! and End go to the first and last option.

use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, Id, Key, Rect, Response, Role, Sense, Vec2, Widget,
    WidgetInfo,
};

use crate::ui::label;
use crate::ui::material::{self, Body, Glass, Liquid};
use crate::ui::motion::{self, Preset};
use crate::ui::state::{self, Interaction};
use crate::ui::tokens::{Size, color, liquid, segmented, text};
use crate::widgets::icon;

/// Space between the track's edge and the pill.
const INSET: f32 = 3.0;
/// The pill at rest: a soft light fill.
pub(super) const PILL: Color32 = Color32::from_rgba_premultiplied(58, 58, 58, 58);

/// A segmented control over `options`, with `selected` the chosen index.
/// `ui.add(Segmented::new(&mut index, &["Full", "Reduced", "Off"], "Motion"))`.
///
/// The label names the control for accessibility and tests; it is not drawn.
#[must_use = "a Segmented does nothing until it is added to a Ui"]
pub(crate) struct Segmented<'a> {
    selected: &'a mut usize,
    options: &'a [&'a str],
    icons: &'a [char],
    label: &'a str,
    size: Size,
}

impl<'a> Segmented<'a> {
    pub(crate) fn new(selected: &'a mut usize, options: &'a [&'a str], label: &'a str) -> Self {
        Self {
            selected,
            options,
            icons: &[],
            label,
            size: Size::Small,
        }
    }

    pub(crate) fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// Gives each option an icon, drawn above its word; the control is
    /// taller for it. One icon per option, in the same order — any other
    /// number and the control stays words only.
    pub(crate) fn icons(mut self, icons: &'a [char]) -> Self {
        self.icons = icons;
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
pub(super) fn as_slot(index: usize) -> f32 {
    index as f32
}

/// What the keyboard asked of a focused control on this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Move {
    Back,
    Forward,
    First,
    Last,
}

impl Move {
    pub(super) fn read(ui: &egui::Ui) -> Option<Self> {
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
pub(super) fn keyed(selected: usize, count: usize, to: Move) -> usize {
    let last = count.saturating_sub(1);
    let index = selected.min(last);
    match to {
        Move::First => 0,
        Move::Last => last,
        Move::Back => index.saturating_sub(1),
        Move::Forward => (index + 1).min(last),
    }
}

/// How one segment's content is laid out.
#[derive(Clone)]
struct Content<'a> {
    options: &'a [&'a str],
    /// One per option, or empty for words only.
    icons: &'a [char],
    font: FontId,
    icon_size: f32,
}

impl Content<'_> {
    /// Draws every segment's content in `ink`.
    fn draw(&self, painter: &egui::Painter, track: Track, ink: Color32) {
        for (index, option) in self.options.iter().enumerate() {
            let centre = track.slot(as_slot(index)).center();
            let Some(glyph) = self.icons.get(index) else {
                label::draw(
                    painter,
                    centre,
                    Align2::CENTER_CENTER,
                    option,
                    self.font.clone(),
                    ink,
                );
                continue;
            };
            // The icon above, the word below, the pair centred together.
            let words = text::line_height(self.font.size);
            let block = self.icon_size + segmented::STACK_GAP + words;
            let top = centre.y - block * 0.5;
            label::draw(
                painter,
                egui::pos2(centre.x, top + self.icon_size * 0.5),
                Align2::CENTER_CENTER,
                &glyph.to_string(),
                icon::font(self.icon_size),
                ink,
            );
            label::draw(
                painter,
                egui::pos2(centre.x, top + block - words * 0.5),
                Align2::CENTER_CENTER,
                option,
                self.font.clone(),
                ink,
            );
        }
    }
}

impl Widget for Segmented<'_> {
    fn ui(self, ui: &mut egui::Ui) -> Response {
        let count = self.options.len().max(1);
        let stacked = !self.icons.is_empty() && self.icons.len() == self.options.len();
        let content = Content {
            options: self.options,
            icons: if stacked { self.icons } else { &[] },
            font: if stacked {
                text::control(segmented::STACK_TEXT)
            } else {
                text::control(self.size.text())
            },
            icon_size: segmented::STACK_ICON,
        };
        let widest = self
            .options
            .iter()
            .map(|option| label::measure(ui, option, content.font.clone()).x)
            .fold(0.0_f32, f32::max);
        let (segment_width, height) = if stacked {
            (
                (widest + 2.0 * self.size.pad_x()).max(segmented::STACK_MIN_WIDTH),
                segmented::STACK_HEIGHT,
            )
        } else {
            (widest + 2.0 * self.size.pad_x(), self.size.height())
        };
        let size = Vec2::new(segment_width * as_slot(count) + 2.0 * INSET, height);

        let (rect, mut response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let enabled = ui.is_enabled();
        let id = response.id;
        let track = Track {
            rect,
            left: rect.left() + INSET,
            segment_width,
            count,
        };
        let mut selected = (*self.selected).min(count - 1);

        // A press puts the pill on the option pressed (where it is already,
        // for the current one); dragged, it goes with the pointer from
        // there. The choice is made when it is let go, under the pill.
        let hold = state::hold(ui, id, &response);
        let centre_of =
            |x: f32| track.left + track.segment_width * (as_slot(track.segment_at(x)) + 0.5);
        if let Some(x) = hold.chosen_at(centre_of) {
            selected = track.segment_at(x);
        }
        if enabled && response.has_focus() {
            state::keep_arrows(ui, id, false);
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

        let ix = Interaction::track(ui, id, rect, &response);
        if ui.is_rect_visible(rect.expand(16.0)) {
            let pill_at = hold.pill_centre(centre_of).map(|x| track.slot_at(x));
            paint(ui, id, track, &ix, &content, selected, pill_at);
        }

        state::cursor(ui, response, CursorIcon::PointingHand)
    }
}

fn paint(
    ui: &mut egui::Ui,
    id: Id,
    track: Track,
    ix: &Interaction,
    content: &Content<'_>,
    selected: usize,
    pill_at: Option<f32>,
) {
    let ctx = ui.ctx().clone();
    let opacity = ix.opacity();
    let elasticity = motion::elasticity(&ctx);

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
    let pill_radius = pill.height() * 0.5;

    // Underneath: the track — the app's standard glass, answering the
    // pointer with its light but not pressed in itself (the pill is what a
    // press moves) — and a faint highlight on the segment under the pointer.
    let radius = track.rect.height() * 0.5;
    let track_ix = Interaction {
        press: 0.0,
        hold: 0.0,
        ..*ix
    };
    let body = Liquid::new(Glass::Standard).radius(radius).paint(
        ui,
        id.with("track"),
        track.rect,
        &track_ix,
    );
    let painter = ui.painter().clone();
    if let Some(pointer) = ix.pointer.filter(|_| ix.hover > 0.01 && lifted < 0.01) {
        let index = track.segment_at(track.rect.center().x + pointer.x);
        if index != selected {
            painter.rect_filled(
                track.slot(as_slot(index)),
                pill_radius,
                Color32::from_white_alpha(material::to_u8(16.0 * ix.hover)),
            );
        }
    }
    // Quiet content beside the pill, selected-colour content inside it — so
    // whatever the pill is over reads as chosen, mid-slide too. Both are
    // drawn before the lens, which is what lets the lens bend them: one
    // picture under the glass, never a second copy on top of it.
    let beside = [
        Rect::from_min_max(track.rect.min, egui::pos2(pill.left(), track.rect.bottom())),
        Rect::from_min_max(egui::pos2(pill.right(), track.rect.top()), track.rect.max),
    ];
    for side in beside {
        if side.is_positive() {
            content.draw(
                &painter.with_clip_rect(side),
                track,
                color::TEXT_SECONDARY.gamma_multiply(opacity),
            );
        }
    }
    let pill_ix = Interaction {
        pointer: ix
            .pointer
            .map(|p| p - (pill.center() - track.rect.center())),
        ..*ix
    };
    material::knob_fill(&painter, pill, pill_radius, lifted, PILL, &pill_ix);
    content.draw(
        &painter.with_clip_rect(pill),
        track,
        color::TEXT.gamma_multiply(opacity),
    );

    // The lens: clear glass over all of that while the control is held.
    let _ = material::knob_lens(
        ui,
        id.with("pill-lens"),
        pill,
        pill_radius,
        lifted,
        &pill_ix,
    );

    material::focus_ring(
        &painter,
        Body {
            rect: body.rect,
            radius,
        },
        ix.focus,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::testing::{Stage, button, key, moved};
    use crate::widgets::icon::lucide;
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
    fn arrows_change_a_focused_control() {
        let mut stage = Stage::new();
        let mut selected = 0_usize;
        let mut show = |stage: &mut Stage, events: Vec<egui::Event>| {
            stage.frame(events, |ui| {
                let response = ui.add(Segmented::new(&mut selected, &["One", "Two", "Three"], "T"));
                (response.id, response.has_focus(), selected)
            })
        };
        let (id, ..) = show(&mut stage, vec![]);
        stage.ctx.memory_mut(|m| m.request_focus(id));
        show(&mut stage, vec![]);
        show(&mut stage, vec![]);
        let (_, focused, chosen) = show(&mut stage, vec![key(Key::ArrowRight, true)]);
        assert_eq!(chosen, 1);
        assert!(focused, "the arrow moved the choice, not the focus");
        show(&mut stage, vec![key(Key::ArrowRight, false)]);
        let (.., chosen) = show(&mut stage, vec![key(Key::End, true)]);
        assert_eq!(chosen, 2);
    }

    /// The owner's rule: holding the control and moving over the options
    /// changes nothing yet; the choice is made by letting go.
    #[test]
    /// The owner: pressing the current option off its centre shifted the
    /// pill under the pointer. A press swells it in place; a drag moves it
    /// from where it was grabbed, without a jump.
    fn pressing_the_current_option_leaves_the_pill_where_it_is() {
        let mut stage = Stage::new();
        let mut selected = 0_usize;
        let mut show = |stage: &mut Stage, events: Vec<egui::Event>| {
            stage.frame(events, |ui| {
                ui.add(Segmented::new(&mut selected, &["One", "Two", "Three"], "T"))
                    .rect
            })
        };
        let rect = show(&mut stage, vec![]);
        let width = (rect.width() - 2.0 * INSET) / 3.0;
        let centre = rect.left() + INSET + width * 0.5;
        // Pressed near the first option's left edge, and held.
        let edge = pos2(rect.left() + INSET + 4.0, rect.center().y);
        show(&mut stage, vec![moved(edge)]);
        show(&mut stage, vec![button(edge, true)]);
        for _ in 0..30 {
            show(&mut stage, vec![]);
        }
        let lens = |stage: &Stage| stage.glass.last().map_or(0.0, |glass| glass.center().x);
        assert!(
            (lens(&stage) - centre).abs() < 0.5,
            "held, the pill stays put: {} vs {centre}",
            lens(&stage)
        );
        // Dragged 20 points right: the pill goes 20 points right.
        show(&mut stage, vec![moved(edge + vec2(20.0, 0.0))]);
        for _ in 0..30 {
            show(&mut stage, vec![]);
        }
        assert!(
            (lens(&stage) - (centre + 20.0)).abs() < 0.5,
            "dragged, it follows from where it was grabbed: {}",
            lens(&stage)
        );
    }

    #[test]
    fn the_choice_is_made_on_release_not_while_the_control_is_held() {
        let mut stage = Stage::new();
        let mut selected = 2_usize;
        let mut show = |stage: &mut Stage, events: Vec<egui::Event>| {
            stage.frame(events, |ui| {
                let response = ui.add(Segmented::new(&mut selected, &["One", "Two", "Three"], "T"));
                (response.rect, response.changed(), selected)
            })
        };
        let (rect, ..) = show(&mut stage, vec![]);
        let first = pos2(rect.left() + 10.0, rect.center().y);
        show(&mut stage, vec![moved(first)]);
        let (_, changed, chosen) = show(&mut stage, vec![button(first, true)]);
        assert_eq!(chosen, 2, "pressed on the first option: nothing yet");
        assert!(!changed);
        let (.., chosen) = show(&mut stage, vec![moved(rect.center())]);
        assert_eq!(chosen, 2, "dragged over the middle one: still nothing");
        // Pulled well below the control: the pill stays on the track's line.
        show(
            &mut stage,
            vec![moved(pos2(rect.center().x, rect.bottom() + 80.0))],
        );
        for _ in 0..30 {
            show(&mut stage, vec![]);
        }
        assert!(stage.glass.len() >= 2, "a glass track and the held lens");
        for glass in &stage.glass {
            assert!(
                (glass.center().y - rect.center().y).abs() < 0.01,
                "{glass:?}"
            );
        }
        show(&mut stage, vec![moved(rect.center())]);
        let (_, changed, chosen) = show(&mut stage, vec![button(rect.center(), false)]);
        assert_eq!(chosen, 1, "let go over the middle one: chosen");
        assert!(changed);

        // A plain click, without moving, chooses too.
        show(&mut stage, vec![moved(first)]);
        show(&mut stage, vec![button(first, true)]);
        let (.., chosen) = show(&mut stage, vec![button(first, false)]);
        assert_eq!(chosen, 0);
    }

    #[test]
    fn icons_make_it_taller_and_a_wrong_number_of_them_is_ignored() {
        let mut stage = Stage::new();
        let (mut a, mut b, mut c) = (0_usize, 0_usize, 0_usize);
        let options = ["Films", "Series"];
        let (plain, stacked, mismatched) = stage.frame(vec![], |ui| {
            let plain = ui.add(Segmented::new(&mut a, &options, "A")).rect;
            let icons = [lucide::FILM, lucide::TV];
            let stacked = ui
                .add(Segmented::new(&mut b, &options, "B").icons(&icons))
                .rect;
            let one = [lucide::FILM];
            let mismatched = ui
                .add(Segmented::new(&mut c, &options, "C").icons(&one))
                .rect;
            (plain, stacked, mismatched)
        });
        assert!((stacked.height() - segmented::STACK_HEIGHT).abs() < f32::EPSILON);
        assert!(stacked.height() > plain.height());
        assert!((mismatched.height() - plain.height()).abs() < f32::EPSILON);
    }
}
