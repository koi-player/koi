//! Chip: a small capsule that is a filter, on or off — Favourites, a genre.
//! Pressing it is the caller's to answer (switch it, or open a popover of
//! more chips: [`Chip::menu`] adds a chevron for that).
//!
//! Glass by default, the accent tint showing it is on. [`Chip::plain`] is
//! for chips that sit on glass (in a popover): a faint fill when off, solid
//! accent when on — no glass on glass.

use eframe::egui::{self, Align2, CursorIcon, Response, Role, Vec2, Widget, WidgetInfo};

use super::button::plain_body;
use crate::ui::label;
use crate::ui::material::{self, CAPSULE, Glass, Liquid};
use crate::ui::state::{self, Interaction};
use crate::ui::tokens::{Size, chip, color, text};
use crate::widgets::icon::{self, lucide};

/// A filter chip. `if ui.add(Chip::new("Favourites", on)).clicked() { on = !on }`.
#[must_use = "a Chip does nothing until it is added to a Ui"]
pub(crate) struct Chip<'a> {
    label: &'a str,
    on: bool,
    icon: Option<char>,
    menu: bool,
    plain: bool,
    size: Size,
}

impl<'a> Chip<'a> {
    pub(crate) fn new(label: &'a str, on: bool) -> Self {
        Self {
            label,
            on,
            icon: None,
            menu: false,
            plain: false,
            size: Size::Small,
        }
    }

    /// A leading icon (a Lucide glyph).
    pub(crate) fn icon(mut self, icon: char) -> Self {
        self.icon = Some(icon);
        self
    }

    /// A chevron at its end: pressing it opens more choices.
    pub(crate) fn menu(mut self) -> Self {
        self.menu = true;
        self
    }

    /// No glass of its own, for a chip on glass.
    pub(crate) fn plain(mut self) -> Self {
        self.plain = true;
        self
    }
}

impl Widget for Chip<'_> {
    fn ui(self, ui: &mut egui::Ui) -> Response {
        let font = text::control(self.size.text());
        let words = label::measure(ui, self.label, font.clone()).x;
        let glyph = self.size.icon();
        let lead = self.icon.map_or(0.0, |_| glyph + chip::GAP);
        let trail = if self.menu { chip::GAP + glyph } else { 0.0 };
        let height = self.size.height();
        let width = (lead + words + trail + 2.0 * self.size.pad_x()).max(height);

        let (rect, response) = state::pressable(ui, Vec2::new(width, height));
        let enabled = ui.is_enabled();
        let on = self.on;
        let name = self.label;
        response.widget_info(|| WidgetInfo::selected(Role::Button, enabled, on, name));
        let id = response.id;
        let ix = Interaction::track_pressable(ui, id, rect, &response);

        if ui.is_rect_visible(rect.expand(16.0)) {
            let body = match (self.plain, on) {
                (false, false) => Liquid::new(Glass::Standard).paint(ui, id, rect, &ix),
                (false, true) => Liquid::new(Glass::Standard)
                    .tint(color::ACCENT)
                    .paint(ui, id, rect, &ix),
                (true, true) => material::solid(ui, rect, CAPSULE, color::ACCENT, &ix),
                (true, false) => {
                    ui.painter().rect_filled(
                        rect,
                        rect.height() * 0.5,
                        egui::Color32::from_white_alpha(chip::REST),
                    );
                    plain_body(ui, rect, &ix)
                }
            };
            let painter = ui.painter();
            material::focus_ring(painter, body, ix.focus);
            let ink = if on || !self.plain {
                color::TEXT
            } else {
                color::TEXT_SECONDARY
            }
            .gamma_multiply(ix.opacity());
            let centre = body.rect.center();
            let mut x = centre.x - (lead + words + trail) * 0.5;
            if let Some(glyph_char) = self.icon {
                label::draw(
                    painter,
                    egui::pos2(x, centre.y),
                    Align2::LEFT_CENTER,
                    &glyph_char.to_string(),
                    icon::font(glyph),
                    ink,
                );
                x += lead;
            }
            label::draw(
                painter,
                egui::pos2(x, centre.y),
                Align2::LEFT_CENTER,
                self.label,
                font,
                ink,
            );
            if self.menu {
                label::draw(
                    painter,
                    egui::pos2(x + words + chip::GAP, centre.y),
                    Align2::LEFT_CENTER,
                    &lucide::CHEVRON_DOWN.to_string(),
                    icon::font(glyph),
                    ink,
                );
            }
        }

        state::cursor(ui, response, CursorIcon::PointingHand)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::testing::{Stage, button, moved};

    #[test]
    fn a_press_is_reported_and_its_state_is_named() {
        let mut stage = Stage::new();
        let mut on = false;
        let show = |stage: &mut Stage, events: Vec<egui::Event>, on: &mut bool| {
            stage.frame(events, |ui| {
                let response = ui.add(Chip::new("Favourites", *on).icon(lucide::HEART));
                if response.clicked() {
                    *on = !*on;
                }
                response.rect
            })
        };
        let rect = show(&mut stage, vec![], &mut on);
        let at = rect.center();
        show(&mut stage, vec![moved(at)], &mut on);
        show(&mut stage, vec![button(at, true)], &mut on);
        show(&mut stage, vec![button(at, false)], &mut on);
        assert!(on, "a press switched it on");
        let wide = show(&mut stage, vec![], &mut on);
        let menu = stage.frame(vec![], |ui| {
            ui.add(Chip::new("Favourites", true).icon(lucide::HEART).menu())
                .rect
        });
        assert!(menu.width() > wide.width(), "the chevron takes room");
    }
}
