//! The shell's search: a round button at the top of the window that grows,
//! where it stands, into a search field — and shrinks back into the button
//! when the field is left empty. Ctrl+F opens it from anywhere, and so does
//! `/` when nothing else is being typed into.
//!
//! What is searched, and the quick switcher that will show the results
//! under the field, come later (features/0012).

use eframe::egui::{self, Key, Modifiers, Rect, UiBuilder, Vec2, emath::lerp};

use crate::ui::components::{IconButton, SearchField};
use crate::ui::motion::{self, Preset};
use crate::ui::tokens::Size;
use crate::widgets::icon::lucide;

/// The search button's name, and the field's hint.
pub(crate) const LABEL: &str = "Search";

/// How wide the field is once it has grown.
pub(crate) const FIELD_WIDTH: f32 = 240.0;

/// The search control's state.
#[derive(Debug, Default)]
pub(crate) struct Search {
    open: bool,
    /// Set when it opens: the field takes the keyboard on its next frame.
    focus: bool,
    pub(crate) query: String,
}

impl Search {
    #[cfg(test)]
    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    /// Opens it, ready to type into.
    pub(crate) fn open(&mut self) {
        self.open = true;
        self.focus = true;
    }

    /// Opens it on Ctrl+F, or on `/` when no field has the keyboard.
    fn keys(&mut self, ui: &egui::Ui) {
        if self.open {
            return;
        }
        let typing = ui.ctx().memory(|m| m.focused().is_some());
        let asked = ui.input_mut(|i| {
            i.consume_key(Modifiers::COMMAND, Key::F)
                || (!typing && i.consume_key(Modifiers::NONE, Key::Slash))
        });
        if asked {
            self.open();
        }
    }

    /// Draws the button or the field, its right edge at `right` (the
    /// middle of its right end). Returns the rectangle it took.
    pub(crate) fn show(&mut self, ui: &mut egui::Ui, right: egui::Pos2) -> Rect {
        self.keys(ui);
        let id = ui.scope_id().with("shell-search");
        let side = Size::Medium.height();
        let grown = motion::animate(
            ui.ctx(),
            id.with("grown"),
            if self.open { 1.0 } else { 0.0 },
            Preset::Expand,
        );
        // Shrunk all the way: the button. Otherwise the field, as wide as
        // it has grown — at its narrowest as round as the button.
        let width = if !self.open && grown < 0.02 {
            side
        } else {
            lerp(side..=FIELD_WIDTH, grown.clamp(0.0, 1.0))
        };
        let rect =
            Rect::from_min_size(right - Vec2::new(width, side * 0.5), Vec2::new(width, side));
        let mut child = ui.new_child(UiBuilder::new().id_salt(id).max_rect(rect));
        if width <= side {
            if child.add(IconButton::new(lucide::SEARCH, LABEL)).clicked() {
                self.open();
            }
            return rect;
        }
        let response = child.add(SearchField::new(&mut self.query, LABEL).width(width));
        if self.focus {
            response.request_focus();
            self.focus = false;
        } else if self.open && !response.has_focus() && self.query.is_empty() {
            // Left empty — by Escape, a click elsewhere or Tab: back into
            // the button. Left with words in it, it stays open.
            self.open = false;
        }
        rect
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::testing::{Stage, key};
    use eframe::egui::{Event, pos2};

    /// Ctrl+F opens it and the field takes the keyboard; Escape, with
    /// nothing typed, closes it again. Words typed keep it open.
    #[test]
    fn it_opens_from_the_keyboard_and_closes_when_left_empty() {
        let mut stage = Stage::new();
        let mut search = Search::default();
        let right = pos2(560.0, 40.0);
        let mut show = |stage: &mut Stage, events: Vec<Event>| {
            stage.frame(events, |ui| {
                let rect = search.show(ui, right);
                (rect, search.is_open(), search.query.clone())
            })
        };
        let (rect, open, _) = show(&mut stage, vec![]);
        assert!(!open);
        assert!(
            (rect.width() - Size::Medium.height()).abs() < 1e-3,
            "a button"
        );

        let ctrl_f = Event::Key {
            key: Key::F,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        };
        let (_, open, _) = show(&mut stage, vec![ctrl_f]);
        assert!(open);
        for _ in 0..60 {
            show(&mut stage, vec![]);
        }
        let (rect, open, _) = show(&mut stage, vec![Event::Text("alien".to_owned())]);
        assert!(open);
        assert!((rect.width() - FIELD_WIDTH).abs() < 1.0, "grown: {rect:?}");
        assert!((rect.right() - right.x).abs() < 1e-3, "from where it stood");
        let (_, _, typed) = show(&mut stage, vec![]);
        assert_eq!(typed, "alien", "the field had the keyboard");

        // Escape empties it, and empty it closes.
        show(&mut stage, vec![key(Key::Escape, true)]);
        let (_, open, typed) = show(&mut stage, vec![key(Key::Escape, false)]);
        assert_eq!(typed, "");
        assert!(!open);
        for _ in 0..60 {
            show(&mut stage, vec![]);
        }
        let (rect, ..) = show(&mut stage, vec![]);
        assert!(
            (rect.width() - Size::Medium.height()).abs() < 1e-3,
            "a button again"
        );
    }

    #[test]
    fn slash_opens_it_unless_something_is_being_typed_into() {
        let mut stage = Stage::new();
        let mut search = Search::default();
        let mut other = String::new();
        let mut show = |stage: &mut Stage, events: Vec<Event>, field: bool| {
            stage.frame(events, |ui| {
                let typing = field.then(|| ui.add(egui::TextEdit::singleline(&mut other)).id);
                let _ = search.show(ui, pos2(560.0, 40.0));
                (typing, search.is_open())
            })
        };
        let (typing, _) = show(&mut stage, vec![], true);
        if let Some(id) = typing {
            stage.ctx.memory_mut(|m| m.request_focus(id));
        }
        show(&mut stage, vec![], true);
        let (_, open) = show(&mut stage, vec![key(Key::Slash, true)], true);
        assert!(!open, "a '/' typed into another field is that field's");

        stage.ctx.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id);
            }
        });
        show(&mut stage, vec![key(Key::Slash, false)], false);
        let (_, open) = show(&mut stage, vec![key(Key::Slash, true)], false);
        assert!(open);
    }
}
