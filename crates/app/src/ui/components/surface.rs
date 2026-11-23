//! Surface: a piece of glass that holds other things — a bar, a panel, the
//! sheet of a dialog.

use eframe::egui::{self, Rect, UiBuilder};

use crate::ui::material::{Glass, Liquid};
use crate::ui::state::Interaction;
use crate::ui::tokens::{radius, space};

/// A glass container. It does not react to the pointer itself, and what is
/// put on it should not be glass (no glass on glass).
/// `Surface::new(Glass::Regular).show(ui, "bar", rect, |ui| { … })`.
#[must_use = "a Surface does nothing until it is shown"]
pub(crate) struct Surface {
    glass: Glass,
    radius: f32,
    padding: f32,
    appear: f32,
    opacity: f32,
}

impl Surface {
    pub(crate) fn new(glass: Glass) -> Self {
        Self {
            glass,
            radius: radius::PANEL,
            padding: space::L,
            appear: 1.0,
            opacity: 1.0,
        }
    }

    pub(crate) fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    /// Space between the glass edge and the content.
    pub(crate) fn padding(mut self, padding: f32) -> Self {
        self.padding = padding;
        self
    }

    /// For a surface that appears and disappears: pass a
    /// `motion::presence(..)`'s `progress` and `opacity`.
    pub(crate) fn presence(mut self, progress: f32, opacity: f32) -> Self {
        self.appear = progress;
        self.opacity = opacity;
        self
    }

    /// Draws the glass over `rect` and lays `add` out inside it. `name`
    /// tells this surface apart from others in the same place.
    pub(crate) fn show<R>(
        self,
        ui: &mut egui::Ui,
        name: &'static str,
        rect: Rect,
        add: impl FnOnce(&mut egui::Ui) -> R,
    ) -> R {
        let id = ui.scope_id().with(name);
        let _ = Liquid::new(self.glass)
            .radius(self.radius)
            .appear(self.appear)
            .opacity(self.opacity)
            .anchored()
            .paint(ui, id, rect, &Interaction::rest());
        let mut child = ui.new_child(UiBuilder::new().max_rect(rect.shrink(self.padding)));
        child.set_opacity(self.opacity.clamp(0.0, 1.0));
        add(&mut child)
    }
}
