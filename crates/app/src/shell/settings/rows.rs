//! One setting's row, in each of its shapes — a switch, a short choice, a
//! drop-down, option cards, a button — and the rows the welcome tour's
//! setup shares with this page. Everything here is plain: it sits in a
//! group, and on the tour's glass.

use eframe::egui::{self, Align2, Sense, Vec2};

use crate::segments::SkipMode;
use crate::ui::components::{
    Button, ListRow, OptionCard, Segmented, Select, Slider, Toggle, slider,
};
use crate::ui::label;
use crate::ui::material;
use crate::ui::tokens::{Size, color, list, settings as tokens, text};
use crate::widgets::icon::lucide;
use koi_config::NextEpisode;

use super::{GLASS, NEXT_EPISODE, SKIP};

/// The glass slider's stops, clear to frosted.
pub(crate) const STOPS: [&str; 5] = ["Clear", "Light", "Balanced", "Strong", "Frosted"];

/// A row named `name` with its icon, and `line` under the name. Every row
/// of Settings has one short line (a few words, never a paragraph): rows
/// with and without one side by side looked unfinished. Empty only for the
/// setup's rows, which sit under a step's own heading.
fn titled<'a>(name: &'a str, line: &'a str, glyph: char) -> ListRow<'a> {
    let row = super::row(name).icon(glyph);
    if line.is_empty() {
        row
    } else {
        row.subtitle(line)
    }
}

/// A row with a switch. Whether it changed.
pub(crate) fn toggle(
    ui: &mut egui::Ui,
    name: &str,
    line: &str,
    glyph: char,
    on: &mut bool,
) -> bool {
    let mut changed = false;
    let _ = titled(name, line, glyph).show_with(ui, |ui| {
        changed = ui.add(Toggle::new(on, name)).changed();
    });
    changed
}

/// A row with a short choice of a few words. Whether it changed.
pub(super) fn choice(
    ui: &mut egui::Ui,
    name: &str,
    line: &str,
    glyph: char,
    choices: &[&str],
    chosen: &mut usize,
) -> bool {
    let mut changed = false;
    let _ = titled(name, line, glyph).show_with(ui, |ui| {
        changed = ui
            .add(Segmented::new(chosen, choices, name).plain())
            .changed();
    });
    changed
}

/// A row with a drop-down, for a choice of many. Whether it changed.
pub(super) fn select(
    ui: &mut egui::Ui,
    name: &str,
    line: &str,
    glyph: char,
    options: &[&str],
    chosen: &mut usize,
) -> bool {
    let mut changed = false;
    let _ = titled(name, line, glyph).show_with(ui, |ui| {
        changed = ui.add(Select::new(chosen, options, name).plain()).changed();
    });
    changed
}

/// A row with a button at its end. Whether it was pressed.
pub(super) fn button(ui: &mut egui::Ui, name: &str, line: &str, glyph: char, words: &str) -> bool {
    let mut pressed = false;
    let _ = titled(name, line, glyph).show_with(ui, |ui| {
        pressed = ui.add(Button::plain(words).size(Size::Medium)).clicked();
    });
    pressed
}

/// Option cards side by side, filling the group's width: `(glyph, name,
/// line)` each. Whether the choice changed.
pub(crate) fn cards(ui: &mut egui::Ui, options: &[(char, &str, &str)], chosen: &mut usize) -> bool {
    #[allow(clippy::cast_precision_loss, reason = "a few cards")]
    let count = options.len().max(1) as f32;
    let room = ui.available_width() - 2.0 * tokens::CARDS_PAD;
    let width = (room - tokens::CARDS_GAP * (count - 1.0)) / count;
    let mut changed = false;
    ui.add_space(tokens::CARDS_PAD);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::CARDS_GAP;
        ui.add_space(tokens::CARDS_PAD);
        for (value, &(glyph, name, line)) in options.iter().enumerate() {
            changed |= ui
                .add(
                    OptionCard::new(chosen, value, name)
                        .icon(glyph)
                        .line(line)
                        .width(width),
                )
                .changed();
        }
    });
    ui.add_space(tokens::CARDS_PAD);
    changed
}

/// What the player does at an intro, recap or credits: a
/// row like every other — Ask (a Skip button), Skip, or Off. Whether it
/// changed.
pub(super) fn skip_row(ui: &mut egui::Ui, skip: &mut SkipMode) -> bool {
    const MODES: [SkipMode; 3] = [SkipMode::Ask, SkipMode::Auto, SkipMode::Off];
    let mut chosen = MODES.iter().position(|m| m == skip).unwrap_or(0);
    let changed = choice(
        ui,
        SKIP,
        "At intros, recaps and credits",
        lucide::CHEVRONS_RIGHT,
        &["Ask", "Skip", "Off"],
        &mut chosen,
    );
    if changed {
        *skip = MODES.get(chosen).copied().unwrap_or_default();
    }
    changed
}

/// When the next episode starts: when the credits begin (after the
/// countdown), when this one has ended, or never. Whether it changed.
pub(crate) fn next_episode_row(ui: &mut egui::Ui, next: &mut NextEpisode) -> bool {
    const MODES: [NextEpisode; 3] = [NextEpisode::Credits, NextEpisode::End, NextEpisode::Off];
    let mut chosen = MODES.iter().position(|m| m == next).unwrap_or(1);
    let changed = select(
        ui,
        NEXT_EPISODE,
        "When to play the next one",
        lucide::SKIP_FORWARD,
        &["When credits start", "After the episode", "Off"],
        &mut chosen,
    );
    if changed {
        *next = MODES.get(chosen).copied().unwrap_or_default();
    }
    changed
}

/// Discord Rich Presence on or off. Whether it changed.
pub(crate) fn discord_row(ui: &mut egui::Ui, on: &mut bool) -> bool {
    toggle(
        ui,
        super::DISCORD,
        "Show what you watch on Discord",
        lucide::GAMEPAD_2,
        on,
    )
}

/// The glass setting: a slider from clear to frosted, in five stops named
/// under it. The glass follows it as it moves; the new amount (of 100) is
/// given back once, when the slider is let go, so the config is not written
/// on every frame of a drag.
pub(crate) fn glass_row(ui: &mut egui::Ui) -> Option<u8> {
    let ctx = ui.ctx().clone();
    let mut amount = material::glassiness(&ctx);
    // With the system's transparency effects off the glass is frosted
    // whatever this says (`ui::material::system`): the page says so under
    // the group. The stops' names under the slider say what it sets.
    let _ = super::row(GLASS)
        .subtitle("How clear the glass is")
        .icon(lucide::BLEND)
        .show_with(ui, |_| {});
    // The slider on a line of its own, under the words, as wide as the
    // row allows: room for its five stops' names.
    let inset = list::tiled_inset();
    let width = ui.available_width() - inset - list::PAD_X;
    let mut moved = false;
    let track = ui
        .horizontal(|ui| {
            ui.add_space(inset);
            let response = ui.add(
                Slider::new(&mut amount, 0.0..=1.0, GLASS)
                    .width(width)
                    .ticks(5),
            );
            moved = response.changed();
            response.rect
        })
        .inner;
    stop_words(ui, track, amount);
    if moved {
        material::set_glassiness(&ctx, amount);
    }
    let waiting = ui.scope_id().with("glass moved, not yet kept");
    let unkept = moved || ui.data(|d| d.get_temp::<bool>(waiting)).unwrap_or(false);
    let held = ui.input(|i| i.pointer.any_down());
    if unkept && !held {
        ui.data_mut(|d| d.remove::<bool>(waiting));
        Some(material::to_u8(amount * 100.0))
    } else {
        if unkept {
            ui.data_mut(|d| d.insert_temp(waiting, true));
        }
        None
    }
}

/// The stops' names under the slider over `track`, the nearest to `amount`
/// brighter.
fn stop_words(ui: &mut egui::Ui, track: egui::Rect, amount: f32) {
    let font = text::caption();
    let height = text::line_height(font.size) + tokens::STOP_GAP + list::PAD_X * 0.5;
    let (strip, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    if !track.is_positive() {
        return;
    }
    let (left, right) = slider::ends(track);
    #[allow(clippy::cast_precision_loss, reason = "five stops")]
    let last = (STOPS.len() - 1) as f32;
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a stop's number, 0 to 4"
    )]
    let nearest = (amount.clamp(0.0, 1.0) * last).round() as usize;
    for (at, word) in STOPS.iter().enumerate() {
        #[allow(clippy::cast_precision_loss, reason = "five stops")]
        let x = left + (right - left) * at as f32 / last;
        let ink = if at == nearest {
            color::primary()
        } else {
            color::secondary()
        };
        // The ends' words stay inside the slider's width.
        let anchor = match at {
            0 => Align2::LEFT_TOP,
            n if n == STOPS.len() - 1 => Align2::RIGHT_TOP,
            _ => Align2::CENTER_TOP,
        };
        let x = match at {
            0 => track.left(),
            n if n == STOPS.len() - 1 => track.right(),
            _ => x,
        };
        label::draw(
            ui.painter(),
            egui::pos2(x, strip.top() + tokens::STOP_GAP),
            anchor,
            word,
            font.clone(),
            ink,
        );
    }
}
