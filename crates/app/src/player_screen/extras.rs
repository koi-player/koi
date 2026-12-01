//! The Extras button on the player's right pill: a card of the things that
//! aren't needed every minute, each in sight with its control beside it:
//! playback speed, moving the subtitles in time, the picture's shape, and
//! a switch for the playback info panel ([`info_hud`], its own panel at the
//! top right, which stays until its X is pressed). Another option is a row
//! in [`card_body`] and one more in [`ROWS`].
//!
//! Every row ends at the same right edge: the two sliders are the same
//! length, their values sit in slots of one width with a reset after each,
//! the aspect-ratio control fills its row and the switch sits at the end.

mod info;

use eframe::egui::{self, Id, Rect, Vec2};

pub(super) use info::info_hud;

use super::card;
use super::{Act, Shown, parts};
use crate::ui::components::{IconButton, Popover, Segmented, Slider, Toggle, Tooltip, popover};
use crate::ui::state;
use crate::ui::tokens::{Size, color, text};
use crate::widgets::icon::lucide;

/// The name of its button.
pub(crate) const LABEL: &str = "Extras";
/// How many rows the card has.
const ROWS: usize = 4;
/// The card's width.
const WIDTH: f32 = 420.0;
/// The slider's reach either way, in seconds.
const SYNC_REACH: f32 = 10.0;
/// The reset button after a slider's value.
const RESET: Size = Size::Small;

fn info_open_id() -> Id {
    Id::unique("player-info-open")
}

/// The button, and the card it opens above the bar (`around`).
pub(super) fn button(ui: &mut egui::Ui, shown: &Shown<'_>, around: Rect, acts: &mut Vec<Act>) {
    let response = ui.add(IconButton::new(lucide::ELLIPSIS, LABEL).plain());
    parts::tip(ui, &response, LABEL);
    // The controls stay up while it is.
    parts::note_menu_open(ui.ctx(), popover::is_open(ui.ctx(), response.id));
    let _ = Popover::new(Vec2::new(WIDTH, card::height(ROWS)))
        .around(around)
        .show(ui, &response, |ui| card_body(ui, shown, acts));
}

fn card_body(ui: &mut egui::Ui, shown: &Shown<'_>, acts: &mut Vec<Act>) {
    card::begin(ui);
    card::row(ui, "Playback speed", |ui| speed(ui, shown, acts));
    card::row_hint(
        ui,
        "Subtitle sync",
        "Show the subtitles earlier or later, to match the speech",
        |ui| sync(ui, shown, acts),
    );
    card::row_hint(
        ui,
        "Aspect ratio",
        "The picture's shape. Fill crops it to the window.",
        shape,
    );
    card::row_hint(
        ui,
        "Playback info",
        "Video, audio and network details at the top right",
        |ui| {
            let ctx = ui.ctx().clone();
            let mut on = ctx
                .data(|d| d.get_temp::<bool>(info_open_id()))
                .unwrap_or(false);
            let before = on;
            // At the row's end, where a switch sits in a settings list.
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let _ = ui.add(Toggle::new(&mut on, "Show playback info"));
            });
            if on != before {
                ctx.data_mut(|d| d.insert_temp(info_open_id(), on));
            }
        },
    );
}

/// How long a slider is in what is left of its row: the same for both, so
/// their ends and values line up whatever the words.
fn slider_width(ui: &egui::Ui) -> f32 {
    let gap = ui.spacing().item_spacing.x;
    (ui.available_width() - card::VALUE_W - RESET.height() - 2.0 * gap).max(60.0)
}

/// A slider's reset: dimmed while there is nothing to put back. Whether it
/// was pressed.
fn reset(ui: &mut egui::Ui, label: &str, needed: bool) -> bool {
    let button = state::enabled(ui, needed, |ui| {
        ui.add(
            IconButton::new(lucide::ROTATE_CCW, label)
                .plain()
                .size(RESET),
        )
    });
    Tooltip::new(label).show(ui, &button);
    button.clicked() && needed
}

/// The speeds on a stepped slider, with the one it is at beside it.
fn speed(ui: &mut egui::Ui, shown: &Shown<'_>, acts: &mut Vec<Act>) {
    let names = parts::speed_rows();
    let at = parts::speed_at(shown);
    // "Normal" is where the reset goes back to.
    let normal = names.iter().position(|n| n == "Normal").unwrap_or(at);
    #[allow(clippy::cast_precision_loss, reason = "a handful of speeds")]
    let mut value = at as f32;
    #[allow(clippy::cast_precision_loss, reason = "a handful of speeds")]
    let last = names.len().saturating_sub(1) as f32;
    let slider = ui.add(
        Slider::new(&mut value, 0.0..=last, "Playback speed")
            .width(slider_width(ui))
            .ticks(u16::try_from(names.len()).unwrap_or(0)),
    );
    card::value(ui, names.get(at).map_or("", String::as_str), color::TEXT);
    if slider.changed() {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a place among a handful, rounded and not below 0"
        )]
        let to = value.round().max(0.0) as usize;
        if to != at {
            acts.extend(parts::speed(to));
        }
    }
    if reset(ui, "Back to normal speed", at != normal) {
        acts.extend(parts::speed(normal));
    }
}

/// The subtitles' time slider, with the time it is at and a reset. With
/// subtitles that can't be moved it says why instead.
fn sync(ui: &mut egui::Ui, shown: &Shown<'_>, acts: &mut Vec<Act>) {
    let on = shown.choice.subtitle != 0;
    let delay = crate::player::sub_delay();
    if on && let Some(why) = shown.sync_blocked() {
        let _ = ui.add(
            egui::Label::new(
                egui::RichText::new(why)
                    .font(text::caption())
                    .color(color::PANEL_SECONDARY),
            )
            .wrap(),
        );
        return;
    }
    ui.add_enabled_ui(on, |ui| {
        #[allow(clippy::cast_possible_truncation, reason = "seconds, to a tenth")]
        let mut value = delay as f32;
        let slider = ui.add(
            Slider::new(&mut value, -SYNC_REACH..=SYNC_REACH, "Subtitle sync")
                .width(slider_width(ui)),
        );
        let (words, ink) = if on {
            (parts::delay_words(delay), color::TEXT)
        } else {
            ("Off".to_owned(), color::PANEL_SECONDARY)
        };
        card::value(ui, &words, ink);
        if slider.changed() {
            let to = (f64::from(value) * 10.0).round() / 10.0;
            acts.push(Act::SubDelay(Some(to - delay)));
        }
        if reset(ui, "Back in step", on && delay.abs() >= 0.05) {
            acts.push(Act::SubDelay(None));
        }
    });
}

/// The picture's shapes, to pick one, across the row.
fn shape(ui: &mut egui::Ui) {
    let names = crate::player::shape_names();
    let mut chosen = crate::player::shape();
    let before = chosen;
    let width = ui.available_width();
    let _ = ui.add(
        Segmented::new(&mut chosen, &names, "Aspect ratio")
            .plain()
            .size(Size::Small)
            .min_width(width),
    );
    if chosen != before {
        crate::player::set_shape(chosen);
    }
}
