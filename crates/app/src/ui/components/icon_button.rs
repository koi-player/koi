//! Icon button: a round button that is only an icon.
//!
//! Glass by default — for a button floating over content. [`IconButton::plain`]
//! gives one with no body of its own, for a button that sits *on* glass (in
//! a toolbar, on a panel): Apple's rule is no glass on glass.

use eframe::egui::{self, Align2, CursorIcon, Response, Role, Vec2, Widget, WidgetInfo};

use super::button::plain_body;
use crate::ui::label;
use crate::ui::material::{self, Glass, Liquid};
use crate::ui::state::{self, Interaction};
use crate::ui::tokens::{Size, color};
use crate::widgets::icon;

/// A round glass button showing one icon.
/// `ui.add(IconButton::new(icon::lucide::X, "Close"))`.
///
/// The label is required: it is what a screen reader and a test know the
/// button by.
#[must_use = "an IconButton does nothing until it is added to a Ui"]
pub(crate) struct IconButton<'a> {
    icon: char,
    label: &'a str,
    size: Size,
    selected: bool,
    plain: bool,
    glass: Glass,
}

impl<'a> IconButton<'a> {
    pub(crate) fn new(icon: char, label: &'a str) -> Self {
        Self {
            icon,
            label,
            size: Size::default(),
            selected: false,
            plain: false,
            glass: Glass::Standard,
        }
    }

    /// The glass it is made of — [`Glass::Standard`] unless it is part of
    /// the app's chrome ([`Glass::Bar`], beside the tab bar).
    pub(crate) fn glass(mut self, glass: Glass) -> Self {
        self.glass = glass;
        self
    }

    pub(crate) fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// No glass body: nothing at rest, a faint fill under the pointer. For
    /// a button that sits on glass.
    pub(crate) fn plain(mut self) -> Self {
        self.plain = true;
        self
    }

    /// Shown as switched on (an active filter, a toggled mode).
    pub(crate) fn selected(mut self, selected: bool) -> Self {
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
            let ink = if self.plain && self.selected {
                color::ACCENT
            } else {
                color::TEXT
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
