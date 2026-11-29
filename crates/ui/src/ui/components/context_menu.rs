//! Context menu: what a right-click on something offers — Apple's
//! contextual menu. It opens where the pointer is, as the same drop-down
//! list as a [`Menu`](super::Menu)'s ([`popup`]), with the actions for the
//! thing clicked: Play, Mark as watched, Add to favourites…
//!
//! Attached to any control's response ([`ContextMenu::show`]); the control
//! itself still does what a left click does. Choosing a row reports it and
//! closes the list; a press anywhere else, or Escape, closes it. Apple's
//! rules that go with it: only the actions that make sense for this thing,
//! the most used first, and never the only way to do something.

use eframe::egui::{self, Pos2, Rect, Response, Vec2};

use crate::ui::motion::Preset;
use crate::ui::popup::{self, Item, List, Rows};

/// A right-click menu of `items` for a control.
///
/// ```ignore
/// let response = ui.add(PosterCard::new("Dune", lucide::FILM));
/// if let Some(row) = ContextMenu::new(&ITEMS).show(ui, &response) { … }
/// ```
#[must_use = "a ContextMenu does nothing until it is shown"]
pub struct ContextMenu<'a> {
    items: &'a [Item<'a>],
}

impl<'a> ContextMenu<'a> {
    pub fn new(items: &'a [Item<'a>]) -> Self {
        Self { items }
    }

    /// Opens the menu where `on` was right-clicked, and draws it while it
    /// is open. Returns the row chosen on this frame — its place in the
    /// items, separators counted.
    pub fn show(self, ui: &egui::Ui, on: &Response) -> Option<usize> {
        let ctx = ui.ctx().clone();
        let id = on.id.with("context-menu");
        let at_id = id.with("at");
        let pending_id = id.with("opening");
        // Opened a frame after the right-click: on the click's own frame
        // the list would take that very click for one "elsewhere" and close
        // straight away — its anchor is only a point.
        if ui.data(|d| d.get_temp::<bool>(pending_id)).unwrap_or(false) {
            ui.data_mut(|d| d.remove::<bool>(pending_id));
            popup::set_open(&ctx, id, true, None);
        }
        if on.secondary_clicked() {
            let at = on
                .interact_pointer_pos()
                .or_else(|| ctx.pointer_latest_pos())
                .unwrap_or(on.rect.center());
            ui.data_mut(|d| {
                d.insert_temp(at_id, at);
                d.insert_temp(pending_id, true);
            });
            ctx.request_repaint();
        }
        let at = ui.data(|d| d.get_temp::<Pos2>(at_id))?;
        let list = List::actions(Rows::Items(self.items));
        let anchor = Rect::from_min_size(at, Vec2::ZERO);
        popup::show_arriving(ui, id, anchor, &list, Preset::PopQuick)
    }
}
