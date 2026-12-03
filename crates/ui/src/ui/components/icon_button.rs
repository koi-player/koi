//! Icon button: a round button that is only an icon.
//!
//! Made as one of three: glass, for a button floating over content; clear
//! glass, over a picture or video; plain, with no body of its own, for a
//! button that sits *on* glass (in a toolbar, on a panel) — Apple's rule is
//! no glass on glass.

use eframe::egui::{self, Align2, CursorIcon, Response, Role, Vec2, Widget, WidgetInfo};

use super::button::plain_body;
use crate::ui::label;
use crate::ui::material::{self, Glass, Liquid};
use crate::ui::state::{self, Interaction};
use crate::ui::tokens::{Size, color};
use crate::widgets::icon;

/// A round button showing one icon:
/// `ui.add(IconButton::glass(icon::lucide::X, "Close"))`.
///
/// The label is required: it is what a screen reader and a test know the
/// button by.
#[must_use = "an IconButton does nothing until it is added to a Ui"]
pub struct IconButton<'a> {
    icon: char,
    label: &'a str,
    size: Size,
    selected: bool,
    plain: bool,
    glass: Glass,
}

impl<'a> IconButton<'a> {
    fn made(icon: char, label: &'a str, plain: bool, glass: Glass) -> Self {
        Self {
            icon,
            label,
            size: Size::default(),
            selected: false,
            plain,
            glass,
        }
    }

    /// Regular glass: a button floating over content.
    pub fn glass(icon: char, label: &'a str) -> Self {
        Self::made(icon, label, false, Glass::Regular)
    }

    /// Clear glass, over a picture or video: its symbol stays white.
    pub fn clear(icon: char, label: &'a str) -> Self {
        Self::made(icon, label, false, Glass::Clear)
    }

    /// No glass body: nothing at rest, a faint fill under the pointer. For
    /// a button that sits on glass.
    pub fn plain(icon: char, label: &'a str) -> Self {
        Self::made(icon, label, true, Glass::Regular)
    }

    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// Shown as switched on (an active filter, a toggled mode).
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
}

impl Widget for IconButton<'_> {
    fn ui(self, ui: &mut egui::Ui) -> Response {
        let side = self.size.height();
        let (rect, response) = state::pressable(ui, Vec2::splat(side));
        let enabled = ui.is_enabled();
        response
            .widget_info(|| WidgetInfo::selected(Role::Button, enabled, self.selected, self.label));
        let id = response.id;
        let ix = Interaction::track_pressable(ui, id, rect, &response);

        if ui.is_rect_visible(rect.expand(16.0)) {
            let body = if self.plain {
                plain_body(ui, rect, &ix)
            } else if self.selected {
                Liquid::new(self.glass)
                    .tint(color::ACCENT)
                    .paint(ui, id, rect, &ix)
            } else {
                Liquid::new(self.glass).paint(ui, id, rect, &ix)
            };
            let painter = ui.painter();
            material::focus_ring(painter, body, ix.focus);
            // With no body to tint, a plain button shows it is switched on
            // by its icon's colour.
            // Clear glass sits over a picture, and a selected one is tinted
            // blue: on both the symbol stays white in either mode.
            let ink = if self.plain && self.selected {
                color::ACCENT
            } else if !self.plain && (self.selected || matches!(self.glass, Glass::Clear)) {
                color::on_picture::PRIMARY
            } else {
                color::primary()
            };
            label::draw(
                painter,
                body.rect.center(),
                Align2::CENTER_CENTER,
                &self.icon.to_string(),
                icon::font(self.size.icon() + 2.0),
                ink.gamma_multiply(ix.opacity()),
            );
        }

        state::cursor(ui, response, CursorIcon::PointingHand)
    }
}
