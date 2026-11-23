//! Icon button: a round button that is only an icon.

use eframe::egui::{self, Align2, CursorIcon, Response, Role, Sense, Vec2, Widget, WidgetInfo};

use crate::ui::label;
use crate::ui::material::{self, Glass, Liquid};
use crate::ui::state::Interaction;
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
}

impl<'a> IconButton<'a> {
    pub(crate) fn new(icon: char, label: &'a str) -> Self {
        Self {
            icon,
            label,
            size: Size::default(),
            selected: false,
        }
    }

    pub(crate) fn size(mut self, size: Size) -> Self {
        self.size = size;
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
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
        let enabled = ui.is_enabled();
        response
            .widget_info(|| WidgetInfo::selected(Role::Button, enabled, self.selected, self.label));
        let id = response.id;
        let ix = Interaction::track(ui, id, rect, &response);

        if ui.is_rect_visible(rect.expand(16.0)) {
            let mut liquid = Liquid::new(Glass::Control);
            if self.selected {
                liquid = liquid.tint(color::ACCENT);
            }
            let body = liquid.paint(ui, id, rect, &ix);
            let painter = ui.painter();
            material::focus_ring(painter, body, ix.focus);
            label::draw_on_glass(
                painter,
                body.rect.center(),
                Align2::CENTER_CENTER,
                &self.icon.to_string(),
                &icon::font(self.size.icon() + 2.0),
                color::TEXT.gamma_multiply(ix.opacity()),
            );
        }

        if enabled {
            response.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            response
        }
    }
}
