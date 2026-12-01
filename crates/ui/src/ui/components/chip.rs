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
pub struct Chip<'a> {
    label: &'a str,
    on: bool,
    icon: Option<char>,
    menu: bool,
    plain: bool,
    size: Size,
    min_width: f32,
}

impl<'a> Chip<'a> {
    pub fn new(label: &'a str, on: bool) -> Self {
        Self {
            label,
            on,
            icon: None,
            menu: false,
            plain: false,
            size: Size::Small,
            min_width: 0.0,
        }
    }

    /// At least this wide, its words centred: for chips that share a row
    /// and fill it equally.
    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = width;
        self
    }

    /// A leading icon (a Lucide glyph).
    pub fn icon(mut self, icon: char) -> Self {
        self.icon = Some(icon);
        self
    }

    /// A chevron at its end: pressing it opens more choices.
    pub fn menu(mut self) -> Self {
        self.menu = true;
        self
    }

    /// No glass of its own, for a chip on glass.
    pub fn plain(mut self) -> Self {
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
        let width = (lead + words + trail + 2.0 * self.size.pad_x())
            .max(height)
            .max(self.min_width);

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
            // Words at full strength either way: a chip off is told from one
            // on by its fill (solid blue when on), not by dimmer words.
            let ink = color::TEXT.gamma_multiply(ix.opacity());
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
            if self.icon.is_none() && !self.menu {
                // Words alone: centred as their ink and capitals are, not by
                // the line box (a "4K" sat a little off).
                label::draw_centred_caps(painter, centre, self.label, font, ink);
            } else {
                label::draw(
                    painter,
                    egui::pos2(x, centre.y),
                    Align2::LEFT_CENTER,
                    self.label,
                    font,
                    ink,
                );
            }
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
