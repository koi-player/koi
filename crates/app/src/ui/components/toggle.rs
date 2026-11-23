//! Toggle: a switch between off and on.
//!
//! The knob is solid at rest and lifts into a clear glass lens while it is
//! held — Apple's description of how toggles and sliders use the material
//! (only the knob, and only during interaction).

use eframe::egui::{self, CursorIcon, Rect, Response, Role, Sense, Vec2, Widget, WidgetInfo};

use crate::ui::material::{self, Body, Glass, Liquid};
use crate::ui::motion::{self, Preset};
use crate::ui::state::Interaction;
use crate::ui::tokens::{color, liquid};

const TRACK: Vec2 = Vec2::new(50.0, 30.0);
const KNOB: f32 = 24.0;
const INSET: f32 = 3.0;
/// How much wider the knob gets while pressed.
const KNOB_WIDEN: f32 = 0.3;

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

impl Widget for Toggle<'_> {
    fn ui(self, ui: &mut egui::Ui) -> Response {
        let (rect, mut response) = ui.allocate_exact_size(TRACK, Sense::click());
        let enabled = ui.is_enabled();
        if response.clicked() {
            *self.on = !*self.on;
            response.mark_changed();
        }
        let on = *self.on;
        response.widget_info(|| WidgetInfo::selected(Role::Switch, enabled, on, self.label));
        let id = response.id;
        let ix = Interaction::track(ui, id, rect, &response);
        let ctx = ui.ctx().clone();

        // Where the knob is, 0 = off … 1 = on. A spring, so it can overshoot
        // a touch; the track colour uses the clamped value.
        let travel = motion::animate(
            &ctx,
            id.with("travel"),
            if on { 1.0 } else { 0.0 },
            Preset::Snappy,
        );

        if ui.is_rect_visible(rect.expand(12.0)) {
            let elasticity = motion::elasticity(&ctx);
            let opacity = ix.opacity();
            let track_fill = color::TRACK
                .lerp_to_gamma(color::POSITIVE, travel.clamp(0.0, 1.0))
                .gamma_multiply(opacity);
            ui.painter()
                .rect_filled(rect, rect.height() * 0.5, track_fill);

            // Pressed: the knob widens and becomes a lens.
            let lens = ix.press.max(ix.hold).clamp(0.0, 1.0) * elasticity;
            let knob_width = KNOB * (1.0 + KNOB_WIDEN * ix.press.clamp(0.0, 1.0) * elasticity);
            let left = rect.left() + INSET + knob_width * 0.5;
            let right = rect.right() - INSET - knob_width * 0.5;
            let centre = egui::pos2(left + (right - left) * travel, rect.center().y);
            let grow = 1.0 + (liquid::KNOB_GROW - 1.0) * lens;
            let knob = Rect::from_center_size(centre, Vec2::new(knob_width, KNOB) * grow);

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
                    rect,
                    radius: rect.height() * 0.5,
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
