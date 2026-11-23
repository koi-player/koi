//! Segmented control: pick one of a few closely related options.
//!
//! The track is glass; the selection is a bright pill that slides between
//! segments on a spring. Press anywhere on the track and drag: the pill
//! follows the pointer from segment to segment.

use eframe::egui::{
    self, Align2, CursorIcon, FontId, Id, Key, Rect, Response, Role, Sense, Vec2, Widget,
    WidgetInfo,
};

use crate::ui::label;
use crate::ui::material::{self, Glass, Liquid};
use crate::ui::motion::{self, Preset};
use crate::ui::state::Interaction;
use crate::ui::tokens::{Size, color, text};

/// Space between the track's edge and the pill.
const INSET: f32 = 3.0;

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

        let pressed = enabled && response.is_pointer_button_down_on();
        if pressed && let Some(pos) = response.interact_pointer_pos() {
            let index = track.segment_at(pos.x);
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
        if ui.is_rect_visible(rect.expand(12.0)) {
            paint(ui, response.id, track, &ix, self.options, selected, &font);
        }

        if enabled {
            response.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            response
        }
    }
}

fn paint(
    ui: &mut egui::Ui,
    id: Id,
    track: Track,
    ix: &Interaction,
    options: &[&str],
    selected: usize,
    font: &FontId,
) {
    let ctx = ui.ctx().clone();
    // The track answers hover with light, but stays put: it is a container,
    // and its pill does the moving.
    let track_ix = Interaction { press: 0.0, ..*ix };
    let body = Liquid::new(Glass::Control)
        .anchored()
        .paint(ui, id, track.rect, &track_ix);

    // The pill is a bright fill, not a second sheet of glass on the glass
    // track. It still gives: it grows a little while pressed.
    let slot = motion::animate(&ctx, id.with("pill"), as_slot(selected), Preset::Snappy);
    let pill_ix = Interaction {
        hover: 0.0,
        pointer: None,
        ..*ix
    };
    let pill = material::deform(track.slot(slot), &pill_ix, motion::elasticity(&ctx), false);
    let strength = 46.0 + 30.0 * ix.press.clamp(0.0, 1.0);
    let painter = ui.painter();
    painter.rect_filled(
        pill,
        pill.height() * 0.5,
        egui::Color32::from_white_alpha(material::to_u8(strength)).gamma_multiply(ix.opacity()),
    );

    // A faint highlight under the pointer's segment.
    if let Some(pointer) = ix.pointer.filter(|_| ix.hover > 0.01) {
        let index = track.segment_at(track.rect.center().x + pointer.x);
        if index != selected {
            let hover = track.slot(as_slot(index));
            painter.rect_filled(
                hover,
                hover.height() * 0.5,
                egui::Color32::from_white_alpha(material::to_u8(16.0 * ix.hover)),
            );
        }
    }

    for (index, option) in options.iter().enumerate() {
        let ink = if index == selected {
            color::TEXT
        } else {
            color::TEXT_SECONDARY
        };
        label::draw_on_glass(
            painter,
            track.slot(as_slot(index)).center(),
            Align2::CENTER_CENTER,
            option,
            font,
            ink.gamma_multiply(ix.opacity()),
        );
    }
    material::focus_ring(painter, body, ix.focus);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_map_to_segments_and_stay_in_range() {
        assert_eq!(segment_at(10.0, 0.0, 50.0, 3), 0);
        assert_eq!(segment_at(50.0, 0.0, 50.0, 3), 1);
        assert_eq!(segment_at(149.0, 0.0, 50.0, 3), 2);
        assert_eq!(segment_at(900.0, 0.0, 50.0, 3), 2);
        assert_eq!(segment_at(-40.0, 0.0, 50.0, 3), 0);
        assert_eq!(segment_at(10.0, 0.0, 50.0, 0), 0);
    }
}
