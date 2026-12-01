//! The card the player's option buttons open (Extras, Quality): a popover
//! of rows, each a name on the left and its control beside it, so every
//! option is in sight and one press or drag changes it. Nothing to pick
//! first, no panel behind a list.

use eframe::egui::{self, Align, Layout, Sense, Vec2};

use crate::ui::components::Tooltip;
use crate::ui::label;
use crate::ui::tokens::{color, popover, space, text};

/// How tall a row is.
pub(super) const ROW: f32 = 32.0;
/// How wide the names on the left are.
pub(super) const NAME_W: f32 = 112.0;

/// The height of a card of `rows` rows.
pub(super) fn height(rows: usize) -> f32 {
    stack_height(&vec![ROW; rows])
}

/// The height of a card whose lines, one under another, are `lines` tall
/// (rows and [`note`]s): the popover takes a fixed size, so it
/// is worked out from the same pieces the card is built of.
#[allow(clippy::cast_precision_loss, reason = "a handful of lines")]
pub(super) fn stack_height(lines: &[f32]) -> f32 {
    let gaps = lines.len().saturating_sub(1) as f32 * space::S;
    2.0 * popover::PAD + lines.iter().sum::<f32>() + gaps + SLACK
}

/// How tall a [`note`] is.
pub(super) fn note_height() -> f32 {
    text::line_height(text::caption().size)
}

/// Room kept under the last row: a control a little taller than its row
/// (a switch, a slider's thumb) must not touch the card's edge.
const SLACK: f32 = 8.0;

/// Sets the card's spacing: call first in a popover's content.
pub(super) fn begin(ui: &mut egui::Ui) {
    ui.spacing_mut().item_spacing = Vec2::new(space::S, space::S);
}

/// One row: `name`, then what `add` puts beside it.
pub(super) fn row(ui: &mut egui::Ui, name: &str, add: impl FnOnce(&mut egui::Ui)) {
    // The ink for words on a panel: the plain secondary grey is too dim over
    // glass.
    row_with(ui, name, NAME_W, color::PANEL_SECONDARY, add);
}

/// A row whose name takes `name_w` and is drawn in `ink` (a card with
/// short names keeps its controls closer to them; a name whose options are
/// all unavailable is quieter). An empty name takes no room.
pub(super) fn row_with(
    ui: &mut egui::Ui,
    name: &str,
    name_w: f32,
    ink: egui::Color32,
    add: impl FnOnce(&mut egui::Ui),
) {
    row_inner(ui, name, name_w, ink, None, add);
}

/// A [`row`] whose name explains itself on hover: for an option whose
/// name alone doesn't say what it does.
pub(super) fn row_hint(ui: &mut egui::Ui, name: &str, hint: &str, add: impl FnOnce(&mut egui::Ui)) {
    row_inner(ui, name, NAME_W, color::PANEL_SECONDARY, Some(hint), add);
}

fn row_inner(
    ui: &mut egui::Ui,
    name: &str,
    name_w: f32,
    ink: egui::Color32,
    hint: Option<&str>,
    add: impl FnOnce(&mut egui::Ui),
) {
    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), ROW),
        Layout::left_to_right(Align::Center),
        |ui| {
            if !name.is_empty() {
                let (place, over) = ui.allocate_exact_size(Vec2::new(name_w, ROW), Sense::hover());
                let _ = label::draw(
                    ui.painter(),
                    place.left_center(),
                    egui::Align2::LEFT_CENTER,
                    name,
                    text::body(),
                    ink,
                );
                if let Some(hint) = hint {
                    Tooltip::new(hint).show(ui, &over);
                }
            }
            add(ui);
        },
    );
}

/// How wide [`value`] is.
pub(super) const VALUE_W: f32 = 60.0;

/// A control's current value, in a slot of its own [`VALUE_W`] wide and
/// set to its right edge: the numbers of rows one under another line up,
/// and a control beside it keeps its width whatever the words.
pub(super) fn value(ui: &mut egui::Ui, words: &str, ink: egui::Color32) {
    let (place, _) = ui.allocate_exact_size(Vec2::new(VALUE_W, ROW), Sense::hover());
    let font = text::body();
    let words = label::fit(ui, words, &font, VALUE_W);
    let _ = label::draw(
        ui.painter(),
        place.right_center(),
        egui::Align2::RIGHT_CENTER,
        &words,
        font,
        ink,
    );
}

/// A line of small words under a row: what a choice does, or why.
/// Cut short with "…" rather than wrapped, so the card's height holds.
pub(super) fn note(ui: &mut egui::Ui, words: &str, ink: egui::Color32) {
    let width = ui.available_width();
    let (place, _) = ui.allocate_exact_size(Vec2::new(width, note_height()), Sense::hover());
    let font = text::caption();
    let words = label::fit(ui, words, &font, width);
    let _ = label::draw(
        ui.painter(),
        place.left_center(),
        egui::Align2::LEFT_CENTER,
        &words,
        font,
        ink,
    );
}
