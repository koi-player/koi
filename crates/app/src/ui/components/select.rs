//! Select: pick one of a list of options from a drop-down — Apple's pop-up
//! button. For an exclusive choice with too many options for a segmented
//! control, or one that does not deserve the room: audio track, subtitle
//! language, sort order.
//!
//! The button shows the current choice; pressing it drops the list
//! ([`popup`]), with a check mark on the current one. With keyboard focus:
//! Space, Enter or an arrow key opens it; then the arrows move, Enter
//! chooses, Escape closes.

use eframe::egui::{self, Align2, CursorIcon, Key, Response, Role, Vec2, Widget, WidgetInfo};

use crate::ui::label;
use crate::ui::material::{self, Glass, Liquid};
use crate::ui::popup::{self, List};
use crate::ui::state::{self, Interaction};
use crate::ui::tokens::{Size, color, text};
use crate::widgets::icon::{self, lucide};

/// Gap between the label and the chevrons.
const CHEVRON_GAP: f32 = 8.0;

/// A drop-down over `options`, with `selected` the chosen index.
/// `ui.add(Select::new(&mut track, &["English", "Dutch"], "Audio track"))`.
///
/// The label names the control for accessibility and tests; it is not drawn.
#[must_use = "a Select does nothing until it is added to a Ui"]
pub(crate) struct Select<'a> {
    selected: &'a mut usize,
    options: &'a [&'a str],
    label: &'a str,
    size: Size,
}

impl<'a> Select<'a> {
    pub(crate) fn new(selected: &'a mut usize, options: &'a [&'a str], label: &'a str) -> Self {
        Self {
            selected,
            options,
            label,
            size: Size::default(),
        }
    }

    pub(crate) fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }
}

impl Widget for Select<'_> {
    fn ui(self, ui: &mut egui::Ui) -> Response {
        let font = text::control(self.size.text());
        // As wide as its widest option, so it does not change size with
        // the choice.
        let widest = self
            .options
            .iter()
            .map(|option| label::measure(ui, option, font.clone()).x)
            .fold(0.0_f32, f32::max);
        let chevron = self.size.icon();
        let height = self.size.height();
        let width = widest + CHEVRON_GAP + chevron + 2.0 * self.size.pad_x();

        let (rect, mut response) = state::pressable(ui, Vec2::new(width, height));
        let enabled = ui.is_enabled();
        let id = response.id;
        let ctx = ui.ctx().clone();
        *self.selected = (*self.selected).min(self.options.len().saturating_sub(1));

        let was_open = popup::is_open(&ctx, id);
        if response.has_focus() {
            popup::keep_arrows(ui, id);
        }
        let list = List {
            items: self.options,
            checked: Some(*self.selected),
        };
        if let Some(chosen) = popup::show(ui, id, rect, &list)
            && chosen != *self.selected
        {
            *self.selected = chosen;
            response.mark_changed();
        }
        // A press opens it, or closes it; so does an arrow key when it has
        // focus and is closed.
        let arrow = enabled
            && !was_open
            && response.has_focus()
            && ui.input(|i| i.key_pressed(Key::ArrowDown) || i.key_pressed(Key::ArrowUp));
        if response.clicked() || arrow {
            popup::set_open(&ctx, id, !was_open, Some(*self.selected));
        }

        let current = self
            .options
            .get(*self.selected)
            .copied()
            .unwrap_or_default();
        let name = self.label;
        response.widget_info(|| {
            WidgetInfo::labeled(Role::ComboBox, enabled, format!("{name}: {current}"))
        });
        let ix = Interaction::track_pressable(ui, id, rect, &response);

        if ui.is_rect_visible(rect.expand(16.0)) {
            let body = Liquid::new(Glass::Standard).paint(ui, id, rect, &ix);
            let painter = ui.painter();
            material::focus_ring(painter, body, ix.focus);
            let ink = color::TEXT.gamma_multiply(ix.opacity());
            label::draw(
                painter,
                egui::pos2(body.rect.left() + self.size.pad_x(), body.rect.center().y),
                Align2::LEFT_CENTER,
                current,
                font,
                ink,
            );
            label::draw(
                painter,
                egui::pos2(body.rect.right() - self.size.pad_x(), body.rect.center().y),
                Align2::RIGHT_CENTER,
                &lucide::CHEVRONS_UP_DOWN.to_string(),
                icon::font(chevron),
                color::TEXT_SECONDARY.gamma_multiply(ix.opacity()),
            );
        }

        state::cursor(ui, response, CursorIcon::PointingHand)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::testing::{Stage, button, key, moved};
    use eframe::egui::pos2;

    const OPTIONS: [&str; 3] = ["English", "Dutch", "Japanese"];

    #[test]
    fn a_press_drops_the_list_and_a_press_on_a_row_chooses_it() {
        let mut stage = Stage::new();
        let mut selected = 0_usize;
        let mut show = |stage: &mut Stage, events: Vec<egui::Event>| {
            stage.frame(events, |ui| {
                let response = ui.add(Select::new(&mut selected, &OPTIONS, "Audio"));
                let open = popup::is_open(ui.ctx(), response.id);
                (response.rect, open, selected)
            })
        };
        let (rect, open, _) = show(&mut stage, vec![]);
        assert!(!open);
        let at = rect.center();
        show(&mut stage, vec![moved(at)]);
        show(&mut stage, vec![button(at, true)]);
        show(&mut stage, vec![button(at, false)]);
        let (_, open, _) = stage.settle(20, |ui| {
            let response = ui.add(Select::new(&mut selected, &OPTIONS, "Audio"));
            (response.rect, popup::is_open(ui.ctx(), response.id), 0)
        });
        assert!(open, "the list is open");
        assert!(!stage.glass.is_empty(), "and drawn on glass");

        // The list opens with the current choice (the first row) over the
        // control, so the third row is two rows further down.
        let mut show = |stage: &mut Stage, events: Vec<egui::Event>| {
            stage.frame(events, |ui| {
                let response = ui.add(Select::new(&mut selected, &OPTIONS, "Audio"));
                let open = popup::is_open(ui.ctx(), response.id);
                (response.changed(), open, selected)
            })
        };
        let row = pos2(
            rect.left() + 30.0,
            rect.center().y + 2.0 * crate::ui::tokens::menu::ROW,
        );
        show(&mut stage, vec![moved(row)]);
        show(&mut stage, vec![button(row, true)]);
        let (changed, open, chosen) = show(&mut stage, vec![button(row, false)]);
        assert_eq!(chosen, 2);
        assert!(changed && !open, "chosen, and the list has closed");
    }

    #[test]
    fn the_keyboard_opens_it_moves_through_it_and_chooses() {
        let mut stage = Stage::new();
        let mut selected = 0_usize;
        let mut show = |stage: &mut Stage, events: Vec<egui::Event>| {
            stage.frame(events, |ui| {
                let response = ui.add(Select::new(&mut selected, &OPTIONS, "Audio"));
                let open = popup::is_open(ui.ctx(), response.id);
                (response.id, open, response.has_focus(), selected)
            })
        };
        let (id, ..) = show(&mut stage, vec![]);
        stage.ctx.memory_mut(|m| m.request_focus(id));
        show(&mut stage, vec![]);
        show(&mut stage, vec![]);
        let (_, open, ..) = show(&mut stage, vec![key(Key::ArrowDown, true)]);
        assert!(open, "an arrow opens it");
        show(&mut stage, vec![key(Key::ArrowDown, false)]);
        // Down once from the current choice, then choose.
        let (_, _, focused, _) = show(&mut stage, vec![key(Key::ArrowDown, true)]);
        assert!(focused, "the arrows move in the list, not the focus");
        show(&mut stage, vec![key(Key::ArrowDown, false)]);
        let (_, open, _, chosen) = show(&mut stage, vec![key(Key::Enter, true)]);
        assert_eq!(chosen, 1);
        assert!(!open, "choosing closes it");
        show(&mut stage, vec![key(Key::Enter, false)]);

        // Open again, and Escape closes it without changing anything.
        show(&mut stage, vec![key(Key::ArrowUp, true)]);
        show(&mut stage, vec![key(Key::ArrowUp, false)]);
        show(&mut stage, vec![key(Key::ArrowDown, true)]);
        let (_, open, focused, chosen) = show(&mut stage, vec![key(Key::Escape, true)]);
        assert!(!open && focused, "closed, and focus stays on the control");
        assert_eq!(chosen, 1);
    }
}
