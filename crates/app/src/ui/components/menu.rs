//! Menu: a button that drops down a list of actions — Apple's pull-down
//! button. For three or more actions that belong together ("More", "Sort
//! by"); for one or two, use buttons.
//!
//! Pressing the button drops the list ([`popup`]); choosing a row reports
//! it and closes the list. With keyboard focus: Space, Enter or an arrow
//! key opens it; then the arrows move, Enter chooses, Escape closes.
//!
//! Unlike a [`Select`](super::Select) it remembers nothing: the button
//! always shows the same label, and a row is an action, not a choice.
//!
//! Rows can be plain words, or [`Item`]s: with an icon before the words and
//! a keyboard shortcut after them, switched off, marked as destructive, and
//! grouped by separators — the layout of a macOS menu row. Apple's rules
//! that go with it: icons for every row of a group or for none, and
//! sparingly; the destructive row last.

use eframe::egui::{self, Align2, CursorIcon, Key, Response, Role, Vec2, WidgetInfo};

use crate::ui::label;
use crate::ui::material::{self, Glass, Liquid};
use crate::ui::popup::{self, Item, List, Rows};
use crate::ui::state::{self, Interaction};
use crate::ui::tokens::{Size, color, text};
use crate::widgets::icon::{self, lucide};

/// Gap between the label and the chevron.
const CHEVRON_GAP: f32 = 6.0;

/// A button that drops down `items`.
///
/// ```ignore
/// if let Some(action) = Menu::new("More", &["Play next", "Mark watched"]).show(ui).chosen {
///     …
/// }
/// ```
#[must_use = "a Menu does nothing until it is shown"]
pub(crate) struct Menu<'a> {
    label: &'a str,
    rows: Rows<'a>,
    size: Size,
}

/// What showing a [`Menu`] gives back.
pub(crate) struct Shown {
    /// The button's response.
    pub(crate) response: Response,
    /// The row chosen on this frame, if one was.
    pub(crate) chosen: Option<usize>,
}

impl<'a> Menu<'a> {
    /// A menu of plain rows.
    pub(crate) fn new(label: &'a str, items: &'a [&'a str]) -> Self {
        Self {
            label,
            rows: Rows::Words(items),
            size: Size::default(),
        }
    }

    /// A menu whose rows can have icons and shortcuts, be switched off or
    /// marked destructive, and be grouped with separators ([`Item`]). The
    /// row reported as chosen is its place in `items`, separators counted.
    pub(crate) fn with_items(label: &'a str, items: &'a [Item<'a>]) -> Self {
        Self {
            label,
            rows: Rows::Items(items),
            size: Size::default(),
        }
    }

    pub(crate) fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// Adds the menu to `ui`.
    pub(crate) fn show(self, ui: &mut egui::Ui) -> Shown {
        let font = text::control(self.size.text());
        let label_width = label::measure(ui, self.label, font.clone()).x;
        let chevron = self.size.icon();
        let height = self.size.height();
        let width = label_width + CHEVRON_GAP + chevron + 2.0 * self.size.pad_x();

        let (rect, response) = state::pressable(ui, Vec2::new(width, height));
        let enabled = ui.is_enabled();
        let id = response.id;
        let ctx = ui.ctx().clone();

        let was_open = popup::is_open(&ctx, id);
        if response.has_focus() {
            popup::keep_arrows(ui, id);
        }
        let list = List {
            rows: self.rows,
            checked: None,
            lead: None,
        };
        let chosen = popup::show(ui, id, rect, &list);
        let arrow = enabled
            && !was_open
            && response.has_focus()
            && ui.input(|i| i.key_pressed(Key::ArrowDown) || i.key_pressed(Key::ArrowUp));
        if response.clicked() || arrow {
            popup::set_open(&ctx, id, !was_open, None);
        }

        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, self.label));
        let ix = Interaction::track_pressable(ui, id, rect, &response);

        if ui.is_rect_visible(rect.expand(16.0)) {
            let body = Liquid::new(Glass::Standard).paint(ui, id, rect, &ix);
            let painter = ui.painter();
            material::focus_ring(painter, body, ix.focus);
            // The button opens into its list: its own words go as the
            // list takes its place, and come back as it closes.
            let uncovered = 1.0 - popup::ramp(popup::shown(&ctx, id), 0.0, 0.3);
            let ink = color::TEXT.gamma_multiply(ix.opacity() * uncovered);
            label::draw(
                painter,
                egui::pos2(body.rect.left() + self.size.pad_x(), body.rect.center().y),
                Align2::LEFT_CENTER,
                self.label,
                font,
                ink,
            );
            label::draw(
                painter,
                egui::pos2(body.rect.right() - self.size.pad_x(), body.rect.center().y),
                Align2::RIGHT_CENTER,
                &lucide::CHEVRON_DOWN.to_string(),
                icon::font(chevron),
                color::TEXT_SECONDARY.gamma_multiply(ix.opacity() * uncovered),
            );
        }

        Shown {
            response: state::cursor(ui, response, CursorIcon::PointingHand),
            chosen,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::testing::{Stage, button, key, moved};

    const ITEMS: [&str; 3] = ["Play next", "Add to queue", "Mark watched"];

    #[test]
    fn it_reports_the_action_chosen_and_then_forgets_it() {
        let mut stage = Stage::new();
        let show = |stage: &mut Stage, events: Vec<egui::Event>| {
            stage.frame(events, |ui| {
                let shown = Menu::new("More", &ITEMS).show(ui);
                let open = popup::is_open(ui.ctx(), shown.response.id);
                (shown.response.id, shown.response.rect, open, shown.chosen)
            })
        };
        let (id, rect, ..) = show(&mut stage, vec![]);
        stage.ctx.memory_mut(|m| m.request_focus(id));
        show(&mut stage, vec![]);
        show(&mut stage, vec![]);
        // Space opens it; nothing is highlighted, so Down goes to the top.
        let (_, _, _, chosen) = show(&mut stage, vec![key(Key::Space, true)]);
        assert_eq!(chosen, None);
        let (_, _, open, _) = show(&mut stage, vec![key(Key::Space, false)]);
        assert!(open);
        show(&mut stage, vec![key(Key::ArrowDown, true)]);
        show(&mut stage, vec![key(Key::ArrowDown, false)]);
        show(&mut stage, vec![key(Key::ArrowDown, true)]);
        show(&mut stage, vec![key(Key::ArrowDown, false)]);
        let (_, _, open, chosen) = show(&mut stage, vec![key(Key::Enter, true)]);
        assert_eq!(chosen, Some(1));
        assert!(!open);
        let (.., chosen) = show(&mut stage, vec![key(Key::Enter, false)]);
        assert_eq!(chosen, None, "an action is reported once");

        // Opened with the pointer, then a press somewhere else closes it.
        let at = rect.center();
        show(&mut stage, vec![moved(at)]);
        show(&mut stage, vec![button(at, true)]);
        let (_, _, open, _) = show(&mut stage, vec![button(at, false)]);
        assert!(open);
        let away = egui::pos2(500.0, 350.0);
        show(&mut stage, vec![moved(away)]);
        show(&mut stage, vec![button(away, true)]);
        let (_, _, open, chosen) = show(&mut stage, vec![button(away, false)]);
        assert!(!open && chosen.is_none());
    }

    /// The list comes out of its button and lies over it, so its first row
    /// ends up under the pointer that opened it. A second click there — a
    /// double click, or the click that means "close it again" — closes the
    /// list and presses nothing; once the pointer has moved, a click on a
    /// row is for the row.
    #[test]
    fn a_second_click_where_it_was_opened_closes_it_and_presses_no_row() {
        let mut stage = Stage::new();
        let show = |stage: &mut Stage, events: Vec<egui::Event>| {
            stage.frame(events, |ui| {
                let shown = Menu::new("More", &ITEMS).show(ui);
                let open = popup::is_open(ui.ctx(), shown.response.id);
                (shown.response.rect, open, shown.chosen)
            })
        };
        let (rect, ..) = show(&mut stage, vec![]);
        let at = rect.center();
        let open_it = |stage: &mut Stage| {
            show(stage, vec![moved(at)]);
            show(stage, vec![button(at, true)]);
            show(stage, vec![button(at, false)]);
            // Until it is all the way open.
            for _ in 0..60 {
                show(stage, vec![]);
            }
        };
        open_it(&mut stage);
        let (_, open, _) = show(&mut stage, vec![]);
        assert!(open);
        show(&mut stage, vec![button(at, true)]);
        let (_, _, pressed) = show(&mut stage, vec![button(at, false)]);
        let (_, open, later) = show(&mut stage, vec![]);
        assert!(!open, "the second click closed it");
        assert_eq!((pressed, later), (None, None), "and pressed no row");

        // Moved onto a row and clicked: that row.
        for _ in 0..60 {
            show(&mut stage, vec![]);
        }
        open_it(&mut stage);
        let row = at + egui::vec2(6.0, crate::ui::tokens::menu::ROW);
        show(&mut stage, vec![moved(row)]);
        show(&mut stage, vec![button(row, true)]);
        let (_, _, pressed) = show(&mut stage, vec![button(row, false)]);
        assert!(
            pressed.is_some(),
            "a click after moving presses the row under it"
        );
    }
}
