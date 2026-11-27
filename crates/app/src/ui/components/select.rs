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
use crate::ui::popup::{self, List, Rows};
use crate::ui::state::{self, Interaction};
use crate::ui::tokens::{Size, chip, color, text};
use crate::widgets::icon::{self, lucide};

/// Gap between the label and the chevrons.
const CHEVRON_GAP: f32 = 8.0;
/// The widest a select's words get.
const SELECT_MOST_WIDE: f32 = 220.0;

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
    /// Shorter names for the button, one per option (the list shows
    /// `options` in full).
    short: Option<&'a [&'a str]>,
    /// A glyph before the words, inside the capsule: what is being chosen.
    icon: Option<char>,
}

impl<'a> Select<'a> {
    pub(crate) fn new(selected: &'a mut usize, options: &'a [&'a str], label: &'a str) -> Self {
        Self {
            selected,
            options,
            label,
            size: Size::default(),
            short: None,
            icon: None,
        }
    }

    /// A leading icon inside it (a Lucide glyph) — the audio or subtitles
    /// mark — so it reads as one chip rather than a glyph beside a button.
    pub(crate) fn icon(mut self, icon: char) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Room the leading icon takes before the words.
    fn lead(&self) -> f32 {
        self.icon.map_or(0.0, |_| self.size.icon() + chip::GAP)
    }

    /// Names the options shortly on the button — "English Atmos" — while
    /// the list shows each in full. One per option, in the same order; any
    /// other number is ignored.
    pub(crate) fn short(mut self, short: &'a [&'a str]) -> Self {
        self.short = Some(short).filter(|s| s.len() == self.options.len());
        self
    }

    pub(crate) fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// How wide it will be — for a row that lays out what fits before it
    /// adds it.
    pub(crate) fn width(&self, ui: &egui::Ui) -> f32 {
        self.lead()
            + self.words_width(ui)
            + CHEVRON_GAP
            + self.size.icon()
            + 2.0 * self.size.pad_x()
    }

    /// As wide as its widest option on the button, so it does not change
    /// size with the choice — but never wider than `SELECT_MOST_WIDE`: a long
    /// option is cut short on the button, and shown whole in the list.
    fn words_width(&self, ui: &egui::Ui) -> f32 {
        let font = text::control(self.size.text());
        self.short
            .unwrap_or(self.options)
            .iter()
            .map(|option| label::measure(ui, option, font.clone()).x)
            .fold(0.0_f32, f32::max)
            .min(SELECT_MOST_WIDE)
    }
}

impl Widget for Select<'_> {
    fn ui(self, ui: &mut egui::Ui) -> Response {
        let font = text::control(self.size.text());
        let on_button = self.short.unwrap_or(self.options);
        let widest = self.words_width(ui);
        let chevron = self.size.icon();
        let height = self.size.height();
        let width = self.width(ui);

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
            rows: Rows::Words(self.options),
            checked: Some(*self.selected),
            // The current row's words land over the button's.
            lead: Some(self.size.pad_x() + self.lead()),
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

        let current = on_button.get(*self.selected).copied().unwrap_or_default();
        let name = self.label;
        response.widget_info(|| {
            WidgetInfo::labeled(Role::ComboBox, enabled, format!("{name}: {current}"))
        });
        let ix = Interaction::track_pressable(ui, id, rect, &response);

        if ui.is_rect_visible(rect.expand(16.0)) {
            let body = Liquid::new(Glass::Standard).paint(ui, id, rect, &ix);
            let painter = ui.painter();
            material::focus_ring(painter, body, ix.focus);
            // The list opens over the control, with the current choice's
            // words exactly over these: they go as it arrives, or the two
            // would show through each other.
            // (Gone by the time the list is a third of the way there, so
            // the two are never both half-seen.)
            let uncovered = 1.0 - popup::ramp(popup::shown(&ctx, id), 0.0, 0.3);
            let ink = color::TEXT.gamma_multiply(ix.opacity() * uncovered);
            let left = body.rect.left() + self.size.pad_x();
            if let Some(glyph) = self.icon {
                // Stays while the list is open: the list covers the words,
                // not what the control is for.
                label::draw(
                    painter,
                    egui::pos2(left, body.rect.center().y),
                    Align2::LEFT_CENTER,
                    &glyph.to_string(),
                    icon::font(chevron),
                    color::TEXT_SECONDARY.gamma_multiply(ix.opacity()),
                );
            }
            label::draw(
                painter,
                egui::pos2(left + self.lead(), body.rect.center().y),
                Align2::LEFT_CENTER,
                &label::fit(ui, current, &font, widest),
                font.clone(),
                ink,
            );
            label::draw(
                painter,
                egui::pos2(body.rect.right() - self.size.pad_x(), body.rect.center().y),
                Align2::RIGHT_CENTER,
                &lucide::CHEVRONS_UP_DOWN.to_string(),
                icon::font(chevron),
                color::TEXT_SECONDARY.gamma_multiply(ix.opacity() * uncovered),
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

    /// Two bugs this guards. Choosing another option made the list
    /// jump — it re-placed itself round the new choice while it was still
    /// closing. And scrolling the page left the list stuck to the edge of
    /// the window instead of going with its button.
    #[test]
    fn its_list_stays_where_it_opened_follows_its_button_and_goes_when_that_is_out_of_sight() {
        let mut stage = Stage::new();
        let mut selected = 0_usize;
        let mut above = 100.0_f32;
        let mut show = |stage: &mut Stage, events: Vec<egui::Event>, above: f32| {
            stage.frame(events, |ui| {
                ui.add_space(above);
                let response = ui.add(Select::new(&mut selected, &OPTIONS, "Audio"));
                let ctx = ui.ctx();
                (
                    response.id,
                    response.rect,
                    popup::is_open(ctx, response.id),
                    popup::offset_of(ctx, response.id),
                    selected,
                )
            })
        };
        let (id, rect, ..) = show(&mut stage, vec![], above);
        stage.ctx.memory_mut(|m| m.request_focus(id));
        show(&mut stage, vec![], above);
        show(&mut stage, vec![], above);
        show(&mut stage, vec![key(Key::ArrowDown, true)], above);
        show(&mut stage, vec![key(Key::ArrowDown, false)], above);
        let (.., open, placed, _) = show(&mut stage, vec![], above);
        let placed = placed.expect("an open list has a place");
        assert!(open);

        // The page scrolls a little: the button moves, the list keeps its
        // place relative to it.
        above = 60.0;
        let (_, moved_rect, open, offset, _) = show(&mut stage, vec![], above);
        assert!((moved_rect.top() - (rect.top() - 40.0)).abs() < 0.5);
        assert!(open);
        assert_eq!(offset, Some(placed), "it went with its button");

        // Choose the last option: while the list closes it is where it was.
        show(&mut stage, vec![key(Key::End, true)], above);
        show(&mut stage, vec![key(Key::End, false)], above);
        let (.., open, offset, chosen) = show(&mut stage, vec![key(Key::Enter, true)], above);
        assert_eq!(chosen, 2);
        assert!(!open);
        assert_eq!(offset, Some(placed), "choosing did not move it");
        let (.., offset, _) = show(&mut stage, vec![key(Key::Enter, false)], above);
        assert_eq!(offset, Some(placed), "nor while it closes");

        // Opened again it is placed afresh, round the new choice.
        for _ in 0..40 {
            show(&mut stage, vec![], above);
        }
        show(&mut stage, vec![key(Key::ArrowDown, true)], above);
        show(&mut stage, vec![key(Key::ArrowDown, false)], above);
        let (.., open, offset, _) = show(&mut stage, vec![], above);
        assert!(open);
        assert_ne!(offset, Some(placed), "placed round the option now chosen");

        // Scrolled right out of sight: the list closes.
        above = 5000.0;
        let (.., open, _, _) = show(&mut stage, vec![], above);
        assert!(!open, "its button is out of sight");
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
