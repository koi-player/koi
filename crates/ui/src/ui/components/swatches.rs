//! Swatches: a choice of a few colours, each a small disc in a row; the
//! chosen one has a ring around it, as Apple's accent-colour picker does.
//! For when the colour itself is the choice: a word for each would make
//! the reader picture it.

use eframe::egui::{
    self, CursorIcon, Rect, Response, Role, Sense, Stroke, Vec2, Widget, WidgetInfo,
};

use crate::ui::material;
use crate::ui::tokens::{color, swatch};

/// `ui.add(Swatches::new(&mut chosen, &colours, &names, "Colour"))`: one
/// disc of each of `colours`, named by `names` ("Colour: White") for
/// screen readers and tests. The label is not drawn.
#[must_use = "Swatches do nothing until they are added to a Ui"]
pub struct Swatches<'a> {
    chosen: &'a mut usize,
    colours: &'a [egui::Color32],
    names: &'a [&'a str],
    label: &'a str,
}

impl<'a> Swatches<'a> {
    pub fn new(
        chosen: &'a mut usize,
        colours: &'a [egui::Color32],
        names: &'a [&'a str],
        label: &'a str,
    ) -> Self {
        Self {
            chosen,
            colours,
            names,
            label,
        }
    }
}

impl Widget for Swatches<'_> {
    fn ui(self, ui: &mut egui::Ui) -> Response {
        let count = self.colours.len();
        #[allow(clippy::cast_precision_loss, reason = "a few colours")]
        let width = count as f32 * swatch::SIDE + count.saturating_sub(1) as f32 * swatch::GAP;
        let (rect, mut response) =
            ui.allocate_exact_size(Vec2::new(width, swatch::SIDE), Sense::hover());
        let enabled = ui.is_enabled();
        response.widget_info(|| WidgetInfo::labeled(Role::RadioGroup, enabled, self.label));
        let opacity = if enabled {
            1.0
        } else {
            ui.visuals().disabled_alpha
        };
        for (n, ink) in self.colours.iter().enumerate() {
            #[allow(clippy::cast_precision_loss, reason = "a few colours")]
            let left = rect.left() + n as f32 * (swatch::SIDE + swatch::GAP);
            let disc = Rect::from_min_size(egui::pos2(left, rect.top()), Vec2::splat(swatch::SIDE));
            let one = ui.interact(disc, response.id.with(n), Sense::click());
            let selected = *self.chosen == n;
            let name = self.names.get(n).copied().unwrap_or_default();
            one.widget_info(|| {
                WidgetInfo::selected(
                    Role::RadioButton,
                    enabled,
                    selected,
                    format!("{}: {name}", self.label),
                )
            });
            if enabled && one.clicked() && !selected {
                *self.chosen = n;
                response.mark_changed();
            }
            if enabled && one.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if !ui.is_rect_visible(disc) {
                continue;
            }
            let painter = ui.painter();
            let centre = disc.center();
            let radius = swatch::SIDE * 0.5;
            // The chosen one stands inside a ring, with a gap between.
            let inner = if *self.chosen == n {
                painter.circle_stroke(
                    centre,
                    radius - swatch::RING * 0.5,
                    Stroke::new(swatch::RING, color::primary().gamma_multiply(opacity)),
                );
                radius - swatch::RING - swatch::RING_GAP
            } else if one.hovered() && enabled {
                radius - swatch::RING_GAP * 0.5
            } else {
                radius - swatch::RING_GAP
            };
            painter.circle_filled(centre, inner, ink.gamma_multiply(opacity));
            // A hairline keeps a disc the colour of the ground in sight.
            painter.circle_stroke(
                centre,
                inner,
                Stroke::new(1.0, color::separator().gamma_multiply(opacity)),
            );
            if one.has_focus() {
                material::focus_ring(painter, material::Body { rect: disc, radius }, 1.0);
            }
        }
        response
    }
}
