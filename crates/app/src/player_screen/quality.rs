//! The quality button on the right pill and the card it opens
//! (features/0009).
//!
//! The button is a small badge with the resolution on screen ("4K",
//! "720p"), filled with the accent colour while the server is transcoding:
//! what plays, and whether it is the file itself, read at a glance.
//!
//! The card, top to bottom: Auto and Original, with one line under them
//! saying what the choice plays and why; a row per resolution the file
//! has, each with Low, Medium and High in the same places (the ones it
//! can't give are dimmed, the reason on hover); and a quiet footer with
//! the line's measured speed and a way to measure it again. One chip in
//! the whole card is lit: the choice. Never a bare bit rate to pick.

use eframe::egui::{self, Rect, Sense, Vec2};

use super::card;
use super::{Act, QualityState, Shown, parts};
use crate::quality::{Missing, Quality, Resolution, Target, Tier, missing, target_for};
use crate::ui::components::{Chip, IconButton, Popover, Segmented, Tooltip, popover};
use crate::ui::label;
use crate::ui::state;
use crate::ui::tokens::{Size, color, text};
use crate::widgets::icon::{self, lucide};

/// The name of its button.
pub(crate) const LABEL: &str = "Quality";
/// The name of the button that measures the line.
pub(crate) const TEST: &str = "Test speed";
/// The card's width: the widest line (the note under Auto) and no more.
const WIDTH: f32 = 320.0;
/// The room for a resolution's name ("1080p") before its tiers.
const NAME_W: f32 = 64.0;
/// The badge is a chip this size; its slot on the pill is at least as wide
/// as the pill's other buttons, so it lines up with them.
const BADGE: Size = Size::Small;

/// The resolutions the file has, highest first: never above its own.
fn resolutions(state: QualityState) -> Vec<Resolution> {
    state.source.map_or_else(Vec::new, |source| {
        Resolution::ALL
            .into_iter()
            .filter(|r| *r <= source.resolution)
            .collect()
    })
}

/// The badge's words: the resolution on screen. Before the file's details
/// are here, the choice itself.
fn badge(state: QualityState) -> &'static str {
    match (state.now, state.source, state.quality) {
        (Some(target), ..) => target.resolution.name(),
        (None, Some(source), _) => source.resolution.name(),
        (None, None, Quality::Fixed(resolution, _)) => resolution.name(),
        (None, None, Quality::Auto) => "Auto",
        (None, None, Quality::Original) => "Original",
    }
}

/// How wide the button is on the pill (`cinema::right_pill` makes room for
/// it): its chip, the same sum `Chip` makes, and never narrower than the
/// pill's square buttons.
pub(super) fn button_width(ui: &egui::Ui, shown: &Shown<'_>) -> f32 {
    let words = label::measure(ui, badge(shown.quality), text::control(BADGE.text())).x;
    let chip = (words + 2.0 * BADGE.pad_x()).max(BADGE.height());
    chip.max(Size::Medium.height())
}

/// The button, and the card it opens above the bar (`around`).
pub(super) fn button(ui: &mut egui::Ui, shown: &Shown<'_>, around: Rect, acts: &mut Vec<Act>) {
    let state = shown.quality;
    let (slot, _) = ui.allocate_exact_size(
        Vec2::new(button_width(ui, shown), Size::Medium.height()),
        Sense::hover(),
    );
    let lit = state.now.is_some();
    // `put` centres the chip in its slot.
    let response = ui.put(slot, Chip::new(badge(state), lit).plain());
    // The chip names itself by its words ("720p"); a screen reader and the
    // tests know the button as Quality whatever plays. Named again after
    // the chip has named itself: egui keeps the last name given.
    let enabled = ui.is_enabled();
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, lit, LABEL));
    parts::tip(ui, &response, LABEL);
    // The controls stay up while it is open.
    parts::note_menu_open(ui.ctx(), popover::is_open(ui.ctx(), response.id));
    let _ = Popover::new(Vec2::new(WIDTH, height(state)))
        .around(around)
        .show(ui, &response, |ui| body(ui, state, acts));
}

/// The card's height, from the same pieces [`body`] lays out.
fn height(state: QualityState) -> f32 {
    // The switcher, and the row of speeds under it.
    let mut lines = vec![card::ROW, card::ROW];
    if effect(state).is_some() {
        lines.push(card::note_height());
    }
    lines.extend(std::iter::repeat_n(card::ROW, resolutions(state).len()));
    card::stack_height(&lines)
}

fn body(ui: &mut egui::Ui, state: QualityState, acts: &mut Vec<Act>) {
    card::begin(ui);
    // The numbers Auto goes by, over the switcher: the video's bit rate at
    // one end, the speed of the connection (and the button that measures it
    // again) at the other.
    card::row_with(ui, "", 0.0, color::PANEL_SECONDARY, |ui| {
        speed(ui, state, acts);
    });
    // The file as it is, or what Auto picks. (A choice from the rows below
    // lights neither.)
    card::row_with(ui, "", 0.0, color::PANEL_SECONDARY, |ui| {
        mode(ui, state, acts);
    });
    if let Some(words) = effect(state) {
        card::note(ui, &words, color::PANEL_SECONDARY);
    }
    let rows = resolutions(state);
    if !rows.is_empty() {
        // The choice as this file can give it (a 4K choice for a 720p film).
        let chosen = match (state.quality, state.source) {
            (Quality::Fixed(..), Some(source)) => target_for(state.quality, source, state.measured),
            _ => None,
        };
        for resolution in rows {
            tiers(ui, state, resolution, chosen, acts);
        }
    }
}

/// The glass switcher: the file as it is (the default, on the left) or
/// Auto. A choice from the rows below lights neither.
fn mode(ui: &mut egui::Ui, state: QualityState, acts: &mut Vec<Act>) {
    let names = ["Original", "Auto"];
    let mut at = match state.quality {
        Quality::Original => 0,
        Quality::Auto => 1,
        // Past the last option: none lit.
        Quality::Fixed(..) => usize::MAX,
    };
    let before = at;
    let width = ui.available_width();
    let _ = ui.add(
        Segmented::new(&mut at, &names, "Quality")
            .plain()
            .min_width(width),
    );
    if at != before {
        acts.push(Act::Quality(if at == 0 {
            Quality::Original
        } else {
            Quality::Auto
        }));
    }
}

/// The row of `resolution`: its name, then Low, Medium and High, always
/// all three in the same places, the ones the file can't give dimmed.
fn tiers(
    ui: &mut egui::Ui,
    state: QualityState,
    resolution: Resolution,
    chosen: Option<Target>,
    acts: &mut Vec<Act>,
) {
    let Some(source) = state.source else {
        return;
    };
    let why = |tier| missing(source, Target { resolution, tier });
    card::row_with(
        ui,
        resolution.name(),
        NAME_W,
        color::PANEL_SECONDARY,
        |ui| {
            // The three share what is left of the row equally.
            let gap = ui.spacing().item_spacing.x;
            let share = (ui.available_width() - 2.0 * gap) / 3.0;
            for tier in Tier::ALL {
                let target = Target { resolution, tier };
                let reason = why(tier);
                let on = chosen == Some(target);
                let response = state::enabled(ui, reason.is_none(), |ui| {
                    ui.add(Chip::new(tier.name(), on).plain().min_width(share))
                });
                // A dimmed chip is never "hovered" to egui, which is when its
                // reason is wanted: so the hint hangs on a hover of its own over
                // the same place.
                let over = ui.interact(response.rect, response.id.with("why"), Sense::hover());
                let hint = match reason {
                    None => format!("About {}", mbps(target.bitrate())),
                    Some(Missing::NoSmaller) => "No smaller than the original".to_owned(),
                    Some(Missing::OneSize) => "480p comes in one size".to_owned(),
                    Some(Missing::Above) => "Higher than the file".to_owned(),
                };
                Tooltip::new(&hint).show(ui, &over);
                if response.clicked() && reason.is_none() {
                    acts.push(Act::Quality(Quality::Fixed(resolution, tier)));
                }
            }
        },
    );
}

/// What the choice plays, and why when that isn't plain: one short line,
/// under Auto and Original, that fits the card without wrapping.
fn effect(state: QualityState) -> Option<String> {
    // The original needs no words: the badge and the lit switcher say it,
    // and so for what plays it because nothing smaller can be made (image
    // subtitles, a file already below every tier, no speed measured yet).
    if state.held {
        return None;
    }
    match (state.quality, state.source) {
        (_, Some(source)) if offered_none(source) => None,
        (Quality::Original, _) => None,
        (Quality::Auto, _) if state.measured.is_none() => {
            state.testing.then(|| "Measuring the speed…".to_owned())
        }
        (Quality::Auto | Quality::Fixed(..), None) => {
            Some("Waiting for the film's details".to_owned())
        }
        (Quality::Auto, Some(source)) => {
            target_for(state.quality, source, state.measured).map(|target| {
                format!(
                    "{}, {}, to fit your speed",
                    target.name(),
                    mbps(target.bitrate())
                )
            })
        }
        (Quality::Fixed(resolution, tier), Some(source)) => {
            let target = target_for(state.quality, source, state.measured)?;
            Some(if target == (Target { resolution, tier }) {
                match source.bitrate {
                    Some(bits) => {
                        format!("About {} instead of {}", mbps(target.bitrate()), mbps(bits))
                    }
                    None => format!("About {}", mbps(target.bitrate())),
                }
            } else {
                // Chosen for another film: say what this one gives instead.
                format!(
                    "Closest this film has: {}, {}",
                    target.name(),
                    mbps(target.bitrate())
                )
            })
        }
    }
}

/// The file is below every tier: Auto and a fixed choice both play it.
fn offered_none(source: crate::quality::Source) -> bool {
    crate::quality::offered(source).is_empty()
}

/// The numbers, left to right: the video's own bit rate, the speed of the
/// connection measured, and a small button that measures it again (when it
/// was measured is in the button's hint). "51 Mbps · 54 Mbps ↻".
fn speed(ui: &mut egui::Ui, state: QualityState, acts: &mut Vec<Act>) {
    // At the left, the video's own rate: a film icon, then the number.
    if let Some(bits) = state.source.and_then(|source| source.bitrate) {
        let icon = label::show(
            ui,
            lucide::FILM.to_string(),
            icon::font(SMALL_ICON),
            color::PANEL_SECONDARY,
        );
        let native = label::show(ui, mbps(bits), text::caption(), color::PANEL_SECONDARY);
        let both = icon.rect.union(native.rect);
        let over = ui.interact(both, icon.id.with("native"), Sense::hover());
        Tooltip::new("This video's native bitrate").show(ui, &over);
    }
    // At the right, in reverse order (the layout runs right to left): the
    // refresh button, the measured speed, a signal icon before it.
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let testing = state.testing;
        let button = state::enabled(ui, !testing, |ui| {
            ui.add(
                IconButton::new(lucide::ROTATE_CW, TEST)
                    .plain()
                    .size(Size::Small),
            )
        });
        let again = match (testing, state.measured) {
            (true, _) => "Measuring…".to_owned(),
            (false, Some(_)) => format!(
                "Test speed again (last {})",
                ago(now_secs(), state.measured_at)
            ),
            (false, None) => "Test speed".to_owned(),
        };
        Tooltip::new(&again).show(ui, &button);
        if button.clicked() && !testing {
            acts.push(Act::SpeedTest);
        }
        let words = match (testing, state.measured) {
            (true, _) => "Testing…".to_owned(),
            (false, Some(bits)) => mbps(bits),
            (false, None) => "Not tested".to_owned(),
        };
        let measured = label::show(ui, words, text::caption(), color::PANEL_SECONDARY);
        let icon = label::show(
            ui,
            lucide::WIFI.to_string(),
            icon::font(SMALL_ICON),
            color::PANEL_SECONDARY,
        );
        let both = icon.rect.union(measured.rect);
        let over = ui.interact(both, measured.id.with("speed"), Sense::hover());
        Tooltip::new("Your connection speed to the server").show(ui, &over);
    });
}

/// The size of the icons beside the numbers.
const SMALL_ICON: f32 = 14.0;

/// "just now", "12 min ago", "3 h ago".
fn ago(now: u64, then: u64) -> String {
    let seconds = now.saturating_sub(then);
    match seconds {
        0..=59 => "just now".to_owned(),
        60..=3599 => format!("{} min ago", seconds / 60),
        _ => format!("{} h ago", seconds / 3600),
    }
}

/// "54 Mbps", and "4.8 Mbps" under ten, where a tenth tells tiers apart.
#[allow(clippy::cast_precision_loss, reason = "a speed, to a tenth of a Mbps")]
fn mbps(bits: i64) -> String {
    let speed = bits as f64 / 1_000_000.0;
    if speed < 9.95 && (speed * 10.0).round() % 10.0 != 0.0 {
        format!("{speed:.1} Mbps")
    } else {
        format!("{speed:.0} Mbps")
    }
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}
