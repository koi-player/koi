//! Settings → Audio: where the sound goes and in what shape (with a
//! warning while the system's spatial sound would lose a film's voices in a
//! screen share), how it sounds, the audio language and delay, and how far
//! the volume goes.

use std::time::Duration;

use eframe::egui;

use super::rows::{button, choice, select, toggle};
use super::{
    AUDIO_DELAY, CLEARER_VOICES, EQUALIZER, EVEN_LOUDNESS, LANGUAGE, MAX_VOLUME, NIGHT_MODE,
    OUTPUT, PASSTHROUGH, RESET_BANDS, SPEAKERS, TEST_SOUND, group, separator,
};
use crate::config::{
    AUDIO_DELAY_MAX, AUDIO_DELAY_STEP, EQ_BANDS, Equalizer, LANGUAGES, MAX_VOLUMES, Prefs, Speakers,
};
use crate::ui::components::Stepper;
use crate::ui::label;
use crate::ui::tokens::{color, text};
use crate::widgets::icon::{self, lucide};

mod curve;

/// The spatial sound warning's button, which also names it.
pub(crate) const USE_STEREO: &str = "Use stereo";
/// The warning's other button, which opens the system's sound settings.
pub(crate) const SOUND_SETTINGS: &str = "Sound settings";

/// How often the list of outputs is asked for again while the page shows,
/// so a headset plugged in appears without leaving it.
const DEVICES_AGAIN: Duration = Duration::from_secs(3);
/// How an output that was chosen but isn't connected now is shown.
const NOT_CONNECTED: &str = "Saved output (not connected)";
/// How the chosen output is shown in the moment before the outputs are
/// listed, when it isn't known yet whether it is there.
const NOT_LISTED_YET: &str = "Saved output";

pub(super) fn show(ui: &mut egui::Ui, prefs: &mut Prefs) {
    group(ui, None, |ui| {
        output(ui, prefs);
        separator(ui);
        // Passthrough hands the sound over as it is: the channels can't
        // change it then.
        crate::ui::state::enabled(ui, !prefs.passthrough, |ui| {
            channels(ui, prefs);
        });
        separator(ui);
        let _ = toggle(
            ui,
            PASSTHROUGH,
            "Send Dolby and DTS straight to a receiver",
            lucide::RADIO_RECEIVER,
            &mut prefs.passthrough,
        );
    });
    // None of these touch sound that passes through.
    crate::ui::state::enabled(ui, !prefs.passthrough, |ui| {
        group(ui, Some("Sound"), |ui| {
            test_sound(ui, prefs);
            separator(ui);
            let _ = toggle(
                ui,
                CLEARER_VOICES,
                "Raise dialogue over music and effects",
                lucide::MIC_VOCAL,
                &mut prefs.clearer_voices,
            );
            separator(ui);
            equalizer(ui, prefs);
            separator(ui);
            let _ = toggle(
                ui,
                EVEN_LOUDNESS,
                "Play every video at the same loudness",
                lucide::AUDIO_LINES,
                &mut prefs.even_loudness,
            );
            separator(ui);
            let _ = toggle(
                ui,
                NIGHT_MODE,
                "Soften loud scenes and lift quiet ones",
                lucide::MOON,
                &mut prefs.night_mode,
            );
        });
    });
    group(ui, None, |ui| {
        // Most videos mark one track as their default (an anime's
        // Japanese, a French film's French): that one, unless a language
        // is chosen here.
        let mut names = vec!["Video's default"];
        names.extend(LANGUAGES.iter().map(|(name, _)| *name));
        let mut chosen = prefs.audio_language.map_or(0, |at| at + 1);
        if select(
            ui,
            LANGUAGE,
            "Pick this language first when there are several",
            lucide::LANGUAGES,
            &names,
            &mut chosen,
        ) {
            prefs.audio_language = chosen.checked_sub(1);
        }
        separator(ui);
        let _ = super::row(AUDIO_DELAY)
            .subtitle("Move the sound to match the picture")
            .icon(lucide::TIMER)
            .show_with(ui, |ui| {
                ui.add(
                    Stepper::new(
                        &mut prefs.audio_delay_ms,
                        -AUDIO_DELAY_MAX..=AUDIO_DELAY_MAX,
                        AUDIO_DELAY_STEP,
                        AUDIO_DELAY,
                    )
                    .suffix(" ms"),
                );
            });
    });
    crate::ui::state::enabled(ui, !prefs.passthrough, |ui| {
        group(ui, None, |ui| {
            let mut chosen = MAX_VOLUMES
                .iter()
                .position(|v| *v == prefs.max_volume)
                .unwrap_or(0);
            if choice(
                ui,
                MAX_VOLUME,
                "Let the volume go past 100% for one video",
                lucide::VOLUME_2,
                &["100%", "150%", "200%"],
                &mut chosen,
            ) {
                prefs.max_volume = MAX_VOLUMES.get(chosen).copied().unwrap_or(100);
            }
        });
    });
}

/// The equalizer's shapes' names, in [`Equalizer::ALL`]'s order.
const SHAPES: [&str; 7] = [
    "Off",
    "More bass",
    "Less bass",
    "Brighter",
    "Vocal",
    "Small speakers",
    "Custom",
];

/// The equalizer: its shape, and while it is on, its curve with a handle
/// per band. Moving a band makes the shape Custom, starting from the one
/// chosen, so a shape can be the start of one's own. While a band is held the sound
/// follows it, and it is kept when let go, so the settings file isn't
/// written on every frame of a drag.
fn equalizer(ui: &mut egui::Ui, prefs: &mut Prefs) {
    let mut chosen = Equalizer::ALL
        .iter()
        .position(|shape| *shape == prefs.equalizer)
        .unwrap_or(0);
    if select(
        ui,
        EQUALIZER,
        "Shape the sound for your speakers",
        lucide::SLIDERS_VERTICAL,
        &SHAPES,
        &mut chosen,
    ) {
        prefs.equalizer = Equalizer::ALL.get(chosen).copied().unwrap_or_default();
    }
    if prefs.equalizer == Equalizer::Off {
        return;
    }
    let held_id = egui::Id::unique("settings-audio-eq-held");
    let mut gains = live_gains(ui, prefs);
    let moved = curve::show(ui, EQUALIZER, &mut gains);
    if moved {
        ui.data_mut(|d| d.insert_temp(held_id, gains));
        crate::player::set_audio(crate::player::AudioSetup {
            bands: gains,
            ..prefs.audio_setup()
        });
    }
    let unkept = ui.data(|d| d.get_temp::<[i8; EQ_BANDS]>(held_id));
    if let Some(gains) = unkept
        && !ui.input(|i| i.pointer.any_down())
    {
        ui.data_mut(|d| d.remove::<[i8; EQ_BANDS]>(held_id));
        prefs.equalizer = Equalizer::Custom;
        prefs.bands = gains;
    }
    if prefs.equalizer == Equalizer::Custom {
        separator(ui);
        if button(
            ui,
            RESET_BANDS,
            "Set every band back to 0 dB",
            lucide::ROTATE_CCW,
            "Reset",
        ) {
            prefs.bands = [0; EQ_BANDS];
        }
    }
}

/// The bands as they sound now: those of a band still held, else the
/// shape's.
fn live_gains(ui: &egui::Ui, prefs: &Prefs) -> [i8; EQ_BANDS] {
    ui.data(|d| d.get_temp::<[i8; EQ_BANDS]>(egui::Id::unique("settings-audio-eq-held")))
        .unwrap_or_else(|| prefs.gains())
}

/// The test sound's button, and while it plays, the sound kept going with
/// what the page is set to now (a band still held included). It stops by
/// itself a moment after the page is left: only a drawn page keeps it.
fn test_sound(ui: &mut egui::Ui, prefs: &Prefs) {
    let wanted_id = egui::Id::unique("settings-audio-test-wanted");
    let pass = ui.ctx().cumulative_pass_nr();
    // Wanted, and drawn on the frame before: a page left and opened again
    // starts quiet.
    let wanted = ui
        .data(|d| d.get_temp::<(bool, u64)>(wanted_id))
        .is_some_and(|(on, at)| on && at + 1 >= pass);
    let words = if wanted { "Stop" } else { "Play" };
    let pressed = button(
        ui,
        TEST_SOUND,
        "Hear the changes as you make them",
        lucide::MUSIC,
        words,
    );
    let wanted = wanted != pressed;
    ui.data_mut(|d| d.insert_temp(wanted_id, (wanted, pass)));
    if wanted {
        let mut setup = prefs.audio_setup();
        setup.bands = live_gains(ui, prefs);
        crate::player::test_sound::keep(setup, prefs.audio_device);
        // Drawn often enough that the sound isn't forgotten.
        ui.ctx().request_repaint_after(Duration::from_millis(400));
    } else if pressed {
        crate::player::test_sound::stop();
    }
}

/// The output to play through: the system's default, or one of those the
/// player found. One kept that isn't there now (a headset unplugged) stays
/// chosen, under its own name, so it is used again when it comes back.
fn output(ui: &mut egui::Ui, prefs: &mut Prefs) {
    ask_for_devices(ui);
    let devices = crate::player::audio_devices();
    if devices.is_empty() {
        // The first answer comes in a moment: shown then, not at the next
        // ask.
        ui.ctx().request_repaint_after(Duration::from_millis(300));
    }
    let mut keys: Vec<&str> = vec![""];
    let mut names: Vec<&str> = vec!["System default"];
    for device in &devices {
        keys.push(&device.name);
        names.push(&device.description);
    }
    if !keys.contains(&prefs.audio_device) {
        keys.push(prefs.audio_device);
        // Its own name is a long id; the device isn't here to say more.
        // Before the first list comes it isn't known to be missing, only
        // not yet listed.
        names.push(if devices.is_empty() {
            NOT_LISTED_YET
        } else {
            NOT_CONNECTED
        });
    }
    let mut chosen = keys
        .iter()
        .position(|key| *key == prefs.audio_device)
        .unwrap_or(0);
    if select(
        ui,
        OUTPUT,
        "Play sound through this device",
        lucide::SPEAKER,
        &names,
        &mut chosen,
    ) && let Some(key) = keys.get(chosen)
    {
        prefs.audio_device = crate::config::output_name(key);
    }
}

/// Asks the player for the outputs when the page opens, and again every
/// few seconds while it shows. The answer comes from the player's own
/// thread, which wakes the page.
fn ask_for_devices(ui: &egui::Ui) {
    let id = egui::Id::unique("settings-audio-devices-asked");
    let now = ui.input(|i| i.time);
    let last = ui.data(|d| d.get_temp::<f64>(id));
    if last.is_none_or(|at| now - at >= DEVICES_AGAIN.as_secs_f64()) {
        ui.data_mut(|d| d.insert_temp(id, now));
        crate::player::ask_audio_devices();
    }
    ui.ctx().request_repaint_after(DEVICES_AGAIN);
}

/// The channels, and under them, while the system's spatial sound is on
/// and the player sends more than stereo, what that does to a screen share
/// and the one-press way out.
fn channels(ui: &mut egui::Ui, prefs: &mut Prefs) {
    let mut chosen = Speakers::ALL
        .iter()
        .position(|s| *s == prefs.speakers)
        .unwrap_or(0);
    if choice(
        ui,
        SPEAKERS,
        "Send surround or stereo",
        lucide::AUDIO_WAVEFORM,
        &["Automatic", "Stereo", "5.1", "7.1"],
        &mut chosen,
    ) {
        prefs.speakers = Speakers::ALL.get(chosen).copied().unwrap_or_default();
    }
    if !crate::spatial::on() || prefs.speakers == Speakers::Stereo {
        return;
    }
    // Stereo has the voices in left and right, which a Discord screen share
    // keeps; with spatial sound on, the separate centre channel is lost.
    if spatial_warning(ui) {
        prefs.speakers = Speakers::Stereo;
    }
}

/// Room the warning keeps at its end for its two buttons.
const WARNING_BUTTONS: f32 = 200.0;

/// The warning's icon's size.
const WARNING_ICON: f32 = 18.0;
/// Room between the icon, the words and the buttons.
const WARNING_GAP: f32 = 10.0;

/// The spatial sound warning: an amber note inside the group, under the
/// channels it is about, with the way out in Koi and the system's own
/// settings at its end. A note rather than a row, since it isn't a setting.
/// It names no format: Windows has several, and to someone sharing their
/// screen they are all the same effect. Whether Use stereo was pressed.
fn spatial_warning(ui: &mut egui::Ui) -> bool {
    const WORDS: &str =
        "Surround sound effects are on. Others may not hear voices when you share your screen.";
    // Amber reads on dark; on light it is too pale for words, so they go
    // dark there.
    let ink = if ui.visuals().dark_mode {
        color::CAUTION
    } else {
        color::ON_CAUTION
    };
    let mut pressed = false;
    egui::Frame::new()
        .fill(color::CAUTION.gamma_multiply(0.16))
        .corner_radius(10.0)
        .inner_margin(egui::Margin::symmetric(12, 10))
        .outer_margin(egui::Margin {
            left: 14,
            right: 14,
            top: 0,
            bottom: 12,
        })
        .show(ui, |ui| {
            // The words are measured first, so the row has their height
            // and the icon, the words and the buttons all sit at its
            // middle; laid out one after another, each centred on the
            // height before it.
            let room =
                (ui.available_width() - WARNING_ICON - WARNING_GAP - WARNING_BUTTONS).max(80.0);
            let words = ui
                .painter()
                .layout(WORDS.to_owned(), text::callout(), ink, room);
            let height = words.size().y.max(NOTE_BUTTON);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = WARNING_GAP;
                ui.set_min_height(height);
                let (icon_rect, _) =
                    ui.allocate_exact_size(egui::vec2(WARNING_ICON, height), egui::Sense::hover());
                label::draw_centred_ink(
                    ui.painter(),
                    icon_rect.center(),
                    &lucide::TRIANGLE_ALERT.to_string(),
                    icon::font(WARNING_ICON),
                    color::CAUTION,
                );
                let (words_rect, _) =
                    ui.allocate_exact_size(egui::vec2(room, height), egui::Sense::hover());
                let top = words_rect.center().y - words.size().y / 2.0;
                ui.painter()
                    .galley(egui::pos2(words_rect.left(), top), words, ink);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    pressed = note_button(ui, USE_STEREO, ink, true).clicked();
                    if note_button(ui, SOUND_SETTINGS, ink, false).clicked() {
                        crate::external::ask_to_open(ui.ctx(), crate::external::SOUND_SETTINGS);
                    }
                });
            });
        });
    pressed
}

/// The height of the warning's buttons.
const NOTE_BUTTON: f32 = 28.0;

/// A button of the warning, flat in the note's own amber at its words'
/// size: glass or a full-size button is louder than the note around it.
/// `filled` is the main one, a pill; the other is words alone, lit under
/// the pointer.
fn note_button(ui: &mut egui::Ui, words: &str, ink: egui::Color32, filled: bool) -> egui::Response {
    let font = text::callout();
    let measured = label::measure(ui, words, font.clone());
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(measured.x + 20.0, NOTE_BUTTON),
        egui::Sense::click(),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), words));
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let lit = response.hovered() || response.has_focus();
    let fill = match (filled, lit) {
        (true, false) => color::CAUTION.gamma_multiply(0.24),
        (true, true) => color::CAUTION.gamma_multiply(0.36),
        (false, true) => color::CAUTION.gamma_multiply(0.14),
        (false, false) => egui::Color32::TRANSPARENT,
    };
    let painter = ui.painter();
    let radius = rect.height() / 2.0;
    painter.rect_filled(rect, radius, fill);
    if response.has_focus() {
        painter.rect_stroke(
            rect.expand(2.0),
            radius + 2.0,
            egui::Stroke::new(2.0, color::FOCUS_RING),
            egui::StrokeKind::Outside,
        );
    }
    label::draw_centred_caps(painter, rect.center(), words, font, ink);
    response
}
