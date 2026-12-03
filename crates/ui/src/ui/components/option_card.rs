//! Option card: one of a few options that exclude each other, each a card
//! with an icon, a name and a line of explanation — for a choice that is
//! easier to make seeing what each option means (how much the app moves,
//! what happens at an intro). Laid side by side, they read as one choice.
//!
//! Not glass, so it sits on a panel: a faint fill, lighter under the
//! pointer; the chosen card takes a wash of the accent colour and a ring.
//! Pressed with the pointer, or with Space or Enter when focused.

use eframe::egui::{self, Align2, CursorIcon, Response, Role, Stroke, Vec2, Widget, WidgetInfo};

use crate::ui::label;
use crate::ui::material::{self, Body};
use crate::ui::motion::{self, Preset};
use crate::ui::state::{self, Interaction};
use crate::ui::tokens::{color, option_card as tokens, text};
use crate::widgets::icon;

/// One option: chosen when `selected` equals its `value`; pressing it sets
/// `selected` to that.
///
/// ```ignore
/// ui.add(OptionCard::new(&mut motion, 2, "Reduced").icon(lucide::FEATHER).line("Fades only"));
/// ```
#[must_use = "an OptionCard does nothing until it is added to a Ui"]
pub struct OptionCard<'a> {
    selected: &'a mut usize,
    value: usize,
    title: &'a str,
    line: &'a str,
    icon: Option<char>,
    width: f32,
}

impl<'a> OptionCard<'a> {
    pub fn new(selected: &'a mut usize, value: usize, title: &'a str) -> Self {
        Self {
            selected,
            value,
            title,
            line: "",
            icon: None,
            width: 140.0,
        }
    }

    /// A line under the name: what the option does.
    pub fn line(mut self, line: &'a str) -> Self {
        self.line = line;
        self
    }

    /// A Lucide glyph above the name.
    pub fn icon(mut self, icon: char) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
}

impl Widget for OptionCard<'_> {
    fn ui(self, ui: &mut egui::Ui) -> Response {
        let (rect, mut response) = state::pressable(ui, Vec2::new(self.width, tokens::HEIGHT));
        let enabled = ui.is_enabled();
        if response.clicked() && *self.selected != self.value {
            *self.selected = self.value;
            response.mark_changed();
        }
        let on = *self.selected == self.value;
        response.widget_info(|| WidgetInfo::selected(Role::RadioButton, enabled, on, self.title));
        let id = response.id;
        let ix = Interaction::track_pressable(ui, id, rect, &response);
        let chosen = motion::animate(
            ui.ctx(),
            id.with("chosen"),
            if on { 1.0 } else { 0.0 },
            Preset::Snappy,
        )
        .clamp(0.0, 1.0);

        if ui.is_rect_visible(rect) {
            let body_rect = material::deform(rect, &ix, motion::elasticity(ui.ctx()));
            let body = Body {
                rect: body_rect,
                radius: tokens::RADIUS,
            };
            let painter = ui.painter();
            let opacity = ix.opacity();
            let resting = color::wash(material::to_u8(
                f32::from(tokens::REST) + tokens::HOVER * ix.hover,
            ));
            let wash = color::ACCENT.gamma_multiply(tokens::CHOSEN_FILL * chosen);
            painter.rect_filled(body.rect, body.radius, resting.gamma_multiply(opacity));
            if chosen > 0.01 {
                painter.rect_filled(body.rect, body.radius, wash.gamma_multiply(opacity));
                material::edge_line(
                    painter,
                    body,
                    Stroke::new(tokens::RING, color::ACCENT.gamma_multiply(chosen * opacity)),
                    material::Edge::Inside,
                );
            }
            material::focus_ring(painter, body, ix.focus);

            let inner = body.rect.shrink(tokens::PAD);
            let mut y = inner.top();
            if let Some(glyph) = self.icon {
                label::draw(
                    painter,
                    egui::pos2(inner.left(), y),
                    Align2::LEFT_TOP,
                    &glyph.to_string(),
                    icon::font(text::symbol(tokens::ICON)),
                    color::primary().gamma_multiply(opacity),
                );
                y += text::symbol(tokens::ICON) + tokens::ICON_GAP;
            }
            // The name on one line, cut short with "…" if it must be; the
            // line under it wrapped to two lines at most.
            let title = label::fit(ui, self.title, &text::body(), inner.width());
            label::draw(
                painter,
                egui::pos2(inner.left(), y),
                Align2::LEFT_TOP,
                &title,
                text::body(),
                color::primary().gamma_multiply(opacity),
            );
            if !self.line.is_empty() {
                y += text::line_height(text::body().size);
                let mut job = egui::text::LayoutJob::simple(
                    self.line.to_owned(),
                    text::caption(),
                    color::secondary().gamma_multiply(opacity),
                    inner.width(),
                );
                job.wrap.max_rows = 2;
                job.wrap.break_anywhere = false;
                let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
                painter.galley(egui::pos2(inner.left(), y), galley, color::secondary());
            }
        }
        state::cursor(ui, response, CursorIcon::PointingHand)
    }
}
