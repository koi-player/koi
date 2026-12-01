//! The button over the video that skips an intro, a recap or the credits,
//! or goes on to the next episode (features/0017) — bottom right, above the
//! bar while the controls show and in the corner while they don't, so a
//! skip never first needs the controls woken.
//!
//! It pops in when a segment begins and stays [`SHOW_FOR`] seconds, a soft
//! fill draining from it to show how long is left; then it goes, and comes
//! back only while the controls are up. With the setting on Automatic, a
//! segment is skipped once as it begins (going back into it plays it), and
//! "Next episode" counts down before it goes on.

use eframe::egui::{self, Align, Color32, Key, Layout, Rect, UiBuilder, pos2};

use super::{Act, Extras, Shown};
use crate::segments::{self, Offer, SkipMode};
use crate::ui::components::{Button, ButtonKind};
use crate::ui::motion::{self, Preset};
use crate::ui::tokens::Size;
use crate::widgets::icon::lucide;

/// The name the tests and the scenarios press it by.
pub(crate) const LABEL: &str = "Skip";
/// Seconds it stays by itself, the controls hidden.
const SHOW_FOR: f64 = 10.0;
/// The widest the button can be.
const ROOM: f32 = 320.0;
/// How far it rises as it pops in.
const RISE: f32 = 14.0;
/// The draining fill: how light, of 255.
const TIMER_FILL: u8 = 26;

/// With `quiet` (the credits view is up, features/0024) nothing is drawn,
/// but what is automatic still happens: the next episode's countdown.
pub(super) fn show(
    ui: &mut egui::Ui,
    column: &mut super::column::Column,
    shown: &Shown<'_>,
    item_id: &str,
    extras: Extras<'_>,
    quiet: bool,
    acts: &mut Vec<Act>,
) {
    let ctx = ui.ctx().clone();
    let offer = offer_now(shown, extras);
    let countdown_id = egui::Id::unique(("next-countdown", item_id));
    if offer != Some(Offer::Next) {
        ctx.data_mut(|d| d.remove::<f64>(countdown_id));
    }

    // How long this offer has been up: from when it first was, for this
    // segment (or the end) of this item.
    let time = ctx.input(|i| i.time);
    let mark = offer.map(|offer| mark_of(offer, extras, shown));
    let since = mark.map(|mark| {
        let id = egui::Id::unique(("skip-since", item_id, mark));
        ctx.data_mut(|d| *d.get_temp_mut_or_insert_with(id, || time))
    });
    let elapsed = since.map_or(f64::INFINITY, |since| time - since);
    let timing = elapsed < SHOW_FOR;
    if timing {
        ctx.request_repaint();
    }

    // Automatic skips segments; the next episode counts down by itself
    // when Settings → Playback says so (features/0023), whatever the
    // skipping.
    let playing = crate::player::playback().is_some();
    let auto = playing
        && match offer {
            // (Checked here too: a cancelled countdown never shows again.)
            Some(Offer::Next) => extras.autoplay_next && !cancelled(&ctx, item_id),
            _ => extras.skip == SkipMode::Auto,
        };
    if let Some(offer) = offer
        && auto
        && automatic(&ctx, item_id, offer, shown, extras, countdown_id, acts)
    {
        return;
    }
    if quiet {
        return;
    }

    let wanted = offer.is_some() && (timing || shown.seen > 0.5);
    let presence = motion::presence(
        &ctx,
        egui::Id::unique(("skip-presence", item_id)),
        wanted,
        Preset::Pop,
    );
    // Its words, kept while it goes so it leaves as it was.
    let words_id = egui::Id::unique(("skip-words", item_id));
    if let Some(offer) = offer {
        let words = words_for(
            &ctx,
            offer,
            auto,
            countdown_id,
            (time, extras.autoplay_secs),
        );
        ctx.data_mut(|d| d.insert_temp(words_id, (words, offer == Offer::Next)));
    }
    if !presence.visible {
        return;
    }
    let Some((words, is_next)) = ctx.data(|d| d.get_temp::<(String, bool)>(words_id)) else {
        return;
    };
    let progress = presence.progress.clamp(0.0, 1.0);

    // S presses it, unless one of the player's lists has the keys.
    let key = wanted
        && !super::parts::menu_open(&ctx)
        && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::S));

    // Its place in the column over the picture (`column.rs`); none left,
    // not shown. It rises the last few points as it arrives.
    let Some(place) = column.place(egui::vec2(ROOM, Size::Large.height())) else {
        return;
    };
    let place = place.translate(egui::vec2(0.0, (1.0 - progress) * RISE));
    let mut child = ui.new_child(
        UiBuilder::new()
            .id_salt("player-skip")
            .max_rect(place)
            .layout(Layout::right_to_left(Align::Center)),
    );
    child.set_opacity(presence.opacity * progress);
    let icon = if is_next {
        lucide::SKIP_FORWARD
    } else {
        lucide::CHEVRONS_RIGHT
    };
    let response = child.add(
        Button::new(&words)
            .icon(icon)
            .kind(ButtonKind::Glass)
            .size(Size::Large),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, LABEL));
    crate::welcome::spot(&ctx, crate::welcome::Spot::PlayerSkip, response.rect);
    if timing {
        drain(&child, response.rect, elapsed);
    }
    if wanted && (response.clicked() || key) {
        ctx.data_mut(|d| d.remove::<f64>(countdown_id));
        if let Some(offer) = offer {
            go(offer, shown, acts);
        }
    }
    // An X to its left while the next episode counts down: stay on this one.
    if auto && is_next && wanted {
        cancel_button(&mut child, item_id);
    }
}

/// The X that stops the countdown.
fn cancel_button(ui: &mut egui::Ui, item_id: &str) {
    let cancel = ui.add(
        crate::ui::components::IconButton::new(lucide::X, CANCEL)
            .glass(crate::ui::material::Glass::Standard)
            .size(Size::Large),
    );
    if cancel.clicked() {
        cancel_next(ui.ctx(), item_id);
    }
}

/// The name of the button that stops the countdown.
pub(crate) const CANCEL: &str = "Cancel autoplay";

fn cancelled_id(item_id: &str) -> egui::Id {
    egui::Id::unique(("next-cancelled", item_id))
}

/// Stops the next episode counting down for `item_id`: it stays on this
/// one until it is played again.
pub(super) fn cancel_next(ctx: &egui::Context, item_id: &str) {
    ctx.data_mut(|d| d.insert_temp(cancelled_id(item_id), true));
}

/// Whether the countdown to the next episode was stopped for `item_id`.
pub(super) fn cancelled(ctx: &egui::Context, item_id: &str) -> bool {
    ctx.data(|d| d.get_temp::<bool>(cancelled_id(item_id)).unwrap_or(false))
}

/// What to offer now: the segment playing — or, at the end of the file,
/// the next episode.
fn offer_now(shown: &Shown<'_>, extras: Extras<'_>) -> Option<Offer> {
    let now = shown.now;
    // The end of the file is the next episode's, whatever the skipping.
    if now.ended {
        return shown.next.map(|_| Offer::Next);
    }
    if extras.skip == SkipMode::Off {
        return None;
    }
    segments::offer(
        extras.segments,
        now.position,
        now.duration,
        shown.next.is_some(),
    )
}

/// Which offer this is, for timing it: its segment's start in
/// milliseconds, or `-1` for the end.
fn mark_of(offer: Offer, extras: Extras<'_>, shown: &Shown<'_>) -> i64 {
    match offer {
        Offer::Next => -1,
        Offer::Skip { .. } => segments::at(extras.segments, shown.now.position).map_or(-2, |s| {
            #[allow(clippy::cast_possible_truncation, reason = "milliseconds of a video")]
            let ms = (s.start * 1000.0).round() as i64;
            ms
        }),
    }
}

fn go(offer: Offer, shown: &Shown<'_>, acts: &mut Vec<Act>) {
    match offer {
        Offer::Skip { to, .. } => acts.push(Act::Seek { to, exact: true }),
        Offer::Next => acts.extend(shown.next.map(Act::Episode)),
    }
}

/// The button's words; with Automatic, "Next episode in 4".
fn words_for(
    ctx: &egui::Context,
    offer: Offer,
    auto: bool,
    countdown_id: egui::Id,
    (time, seconds): (f64, f64),
) -> String {
    let words = offer.words();
    if !(auto && offer == Offer::Next) {
        return words.to_owned();
    }
    let since = ctx
        .data(|d| d.get_temp::<f64>(countdown_id))
        .unwrap_or(time);
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a few seconds"
    )]
    let whole = (seconds - (time - since)).max(0.0).ceil() as u32;
    format!("{words} in {whole}")
}

/// Automatic: skips a segment the first time it plays; counts the next
/// episode down and goes on. Returns whether it acted (and nothing is to be
/// drawn).
fn automatic(
    ctx: &egui::Context,
    item_id: &str,
    offer: Offer,
    shown: &Shown<'_>,
    extras: Extras<'_>,
    countdown_id: egui::Id,
    acts: &mut Vec<Act>,
) -> bool {
    match offer {
        Offer::Skip { .. } => {
            let start = segments::at(extras.segments, shown.now.position).map(|s| s.start);
            if first_time(ctx, item_id, start) {
                go(offer, shown, acts);
                return true;
            }
            false
        }
        Offer::Next => {
            let time = ctx.input(|i| i.time);
            let since = ctx.data_mut(|d| *d.get_temp_mut_or_insert_with(countdown_id, || time));
            let left = extras.autoplay_secs - (time - since);
            if left <= 0.0 {
                ctx.data_mut(|d| d.remove::<f64>(countdown_id));
                go(offer, shown, acts);
                return true;
            }
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(left.fract().max(0.05)));
            false
        }
    }
}

/// The soft fill over the button showing how long it stays: full as it
/// comes, drained by [`SHOW_FOR`].
fn drain(ui: &egui::Ui, button: Rect, elapsed: f64) {
    #[allow(clippy::cast_possible_truncation, reason = "a fraction")]
    let left = (1.0 - elapsed / SHOW_FOR).clamp(0.0, 1.0) as f32;
    if left <= 0.0 {
        return;
    }
    let level = Rect::from_min_max(
        button.min,
        pos2(button.left() + button.width() * left, button.bottom()),
    );
    ui.painter().with_clip_rect(level).rect_filled(
        button,
        button.height() * 0.5,
        Color32::from_white_alpha(TIMER_FILL),
    );
}

/// Whether the segment starting at `start` of `item_id` is skipped for the
/// first time — remembered, so seeking back into it plays it.
fn first_time(ctx: &egui::Context, item_id: &str, start: Option<f64>) -> bool {
    let Some(start) = start else {
        return false;
    };
    #[allow(clippy::cast_possible_truncation, reason = "milliseconds of a video")]
    let mark = (start * 1000.0).round() as i64;
    let id = egui::Id::unique(("auto-skipped", item_id));
    ctx.data_mut(|d| {
        let done = d.get_temp_mut_or_default::<Vec<i64>>(id);
        if done.contains(&mark) {
            false
        } else {
            done.push(mark);
            true
        }
    })
}
