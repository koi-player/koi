//! Segmented control: pick one of a few closely related options.
//!
//! Built to match Apple's adoption-guide video of the 26 segmented control:
//! a plain capsule track with a lighter pill on the chosen segment. Press
//! the control and the pill swells into a clear glass lens; keep holding and
//! drag, and the lens follows the pointer along the track, the labels
//! beneath it showing through — and reading as selected wherever the lens
//! is. Let go and it settles on the nearest segment and shrinks back to the
//! pill.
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
use crate::ui::state::Interaction;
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

        // While the button is held the pill is under the pointer, and the
        // choice is whichever segment it is over.
        let held_at = if enabled && response.is_pointer_button_down_on() {
            response.interact_pointer_pos().map(|pos| pos.x)
        } else {
            None
        };
        if let Some(x) = held_at {
            let index = track.segment_at(x);
            if index != *self.selected {
                *self.selected = index;
                response.mark_changed();
            }
        }
        if enabled && response.has_focus() {
            let (back, forward) = ui.input(|i| {
                (
                    i.key_pressed(Key::ArrowLeft),
                    i.key_pressed(Key::ArrowRight),
                )
            });
            if back && *self.selected > 0 {
                *self.selected -= 1;
                response.mark_changed();
            }
            if forward && *self.selected + 1 < count {
                *self.selected += 1;
                response.mark_changed();
            }
        }
        *self.selected = (*self.selected).min(count - 1);
        let selected = *self.selected;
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

        if enabled {
            response.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            response
        }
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
    let grow = 1.0 + (liquid::PILL_GROW - 1.0) * lifted * motion::elasticity(&ctx);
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
    // The quiet labels are left out from under the pill: bent by the lens
    // they would show as a ghost behind the selected label drawn on top.
    let beside = [
        Rect::from_min_max(track.rect.min, egui::pos2(pill.left(), track.rect.bottom())),
        Rect::from_min_max(egui::pos2(pill.right(), track.rect.top()), track.rect.max),
    ];
    for side in beside {
        if side.is_positive() {
            labels(&painter.with_clip_rect(side), color::TEXT_SECONDARY);
        }
    }

    // The pill: a soft fill at rest, a clear lens while held.
    let pill_ix = Interaction {
        pointer: ix
            .pointer
            .map(|p| p - (pill.center() - track.rect.center())),
        ..*ix
    };
    let body = material::knob(ui, id.with("pill-lens"), pill, lifted, PILL, &pill_ix);

    // On top, inside the pill only: the labels again in the selected
    // colour — so whatever the pill is over reads as chosen, mid-slide too.
    labels(&painter.with_clip_rect(body.rect), color::TEXT);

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
}
