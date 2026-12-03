//! The button over the video that skips an intro, a recap or the credits,
//! or goes on to the next episode (features/0017) — bottom right, above the
//! bar while the controls show and in the corner while they don't, so a
//! skip never first needs the controls woken.
//!
//! It pops in when a segment begins and stays [`SHOW_FOR`] seconds, a soft
//! fill draining from it to show how long is left; then it goes, and comes
//! back only while the controls are up. With the setting on Automatic, a
//! segment is skipped once the moment it begins (going back into it plays
//! it); for the [`SKIP_IN`] seconds before, "Watch intro" with the same
//! draining fill lets it play instead. A season's first intro and last credits
//! always play. "Next episode" counts down before it goes on, its fill
//! draining with the count.

use eframe::egui::{self, Align, Layout, Rect, UiBuilder, pos2};

use super::{Act, Extras, Shown};
use api::SegmentKind;

use crate::segments::{self, Offer, SkipMode};
use crate::ui::components::Button;
use crate::ui::motion::{self, Preset};
use crate::ui::tokens::{Size, color};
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
    let countdown_id = countdown_id(item_id);

    // How long this offer has been up: from when it first was, for this
    // segment (or the end) of this item.
    let time = ctx.input(|i| i.time);
    let mark = offer.map(|offer| mark_of(offer, extras, shown));
    let since = mark.map(|mark| {
        let id = egui::Id::unique(("skip-since", item_id, mark));
        ctx.data_mut(|d| *d.get_temp_mut_or_insert_with(id, || time))
    });
    let elapsed = since.map_or(f64::INFINITY, |since| time - since);
    let auto = offer
        .zip(mark)
        .is_some_and(|(offer, mark)| is_auto(&ctx, item_id, offer, mark, shown, extras));
    // The fill drains with what it waits for: the next episode's countdown,
    // or how long the button stays.
    let counting = auto && offer == Some(Offer::Next);
    #[allow(clippy::cast_possible_truncation, reason = "a fraction")]
    let fill = if counting {
        countdown_left(&ctx, countdown_id, -1, time, extras.autoplay_secs) / extras.autoplay_secs
    } else {
        1.0 - elapsed / SHOW_FOR
    }
    .clamp(0.0, 1.0) as f32;
    let timing = counting || elapsed < SHOW_FOR;
    if timing {
        ctx.request_repaint();
    }

    if !auto {
        ctx.data_mut(|d| d.remove::<(i64, f64)>(countdown_id));
    }
    if let (Some(offer), Some(mark)) = (offer, mark)
        && auto
        && automatic(&ctx, item_id, (offer, mark), shown, extras, acts)
    {
        return;
    }
    if quiet {
        return;
    }
    heads_up(ui, column, shown, item_id, extras);

    let wanted = offer.is_some() && (timing || shown.seen > 0.5);
    let presence = motion::presence(
        &ctx,
        egui::Id::unique(("skip-presence", item_id)),
        wanted,
        Preset::Pop,
    );
    // Its words, kept while it goes so it leaves as it was.
    let words_id = egui::Id::unique(("skip-words", item_id));
    if let (Some(offer), Some(mark)) = (offer, mark) {
        let words = words_for(&ctx, countdown_id, (offer, mark), auto, extras);
        ctx.data_mut(|d| d.insert_temp(words_id, (words, offer == Offer::Next)));
    }
    if !presence.visible {
        return;
    }
    let Some((words, is_next)) = ctx.data(|d| d.get_temp::<(String, bool)>(words_id)) else {
        return;
    };
    let progress = presence.progress.clamp(0.0, 1.0);

    // Its shortcut (S unless changed) presses it, unless one of the
    // player's lists has the keys.
    let key = wanted
        && !super::parts::menu_open(&ctx)
        && crate::keys::pressed(&ctx, crate::keys::Command::SkipIntro);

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
    let response = child.add(Button::glass(&words).icon(icon).size(Size::Large));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, LABEL));
    crate::welcome::spot(&ctx, crate::welcome::Spot::PlayerSkip, response.rect);
    if timing {
        drain(&child, response.rect, fill);
    }
    if wanted && (response.clicked() || key) {
        ctx.data_mut(|d| d.remove::<(i64, f64)>(countdown_id));
        if let (Some(offer), Some(mark)) = (offer, mark) {
            if offer != Offer::Next {
                mark_skipped(&ctx, item_id, mark);
            }
            go(offer, shown, acts);
        }
    }
    // An X to its left while the next episode counts down: stay on this one.
    if auto && is_next && wanted {
        let cancel = child
            .add(crate::ui::components::IconButton::clear(lucide::X, CANCEL).size(Size::Large));
        if cancel.clicked() {
            cancel_next(&ctx, item_id);
        }
    }
}

/// The name of the button that stops the countdown.
pub(crate) const CANCEL: &str = "Cancel autoplay";
/// The name of the X that lets a coming segment play.
pub(crate) const CANCEL_SKIP: &str = "Cancel skip";
/// Seconds before a segment that Automatic shows it is about to skip it.
const SKIP_IN: f64 = 5.0;
/// Automatic, the [`SKIP_IN`] seconds before a segment it will skip: an X
/// whose fill drains down to the segment's start, like the skip button's;
/// pressed, the segment plays.
fn heads_up(
    ui: &mut egui::Ui,
    column: &mut super::column::Column,
    shown: &Shown<'_>,
    item_id: &str,
    extras: Extras<'_>,
) {
    let ctx = ui.ctx().clone();
    let now = shown.now;
    let coming = (!now.ended && extras.skip == SkipMode::Auto)
        .then(|| {
            segments::coming(
                extras.segments,
                now.position,
                now.duration,
                shown.next.is_some(),
                SKIP_IN,
            )
        })
        .flatten()
        .filter(|(segment, offer)| {
            is_auto(&ctx, item_id, *offer, ms(segment.start), shown, extras)
        });
    let presence = motion::presence(
        &ctx,
        egui::Id::unique(("skip-heads-up", item_id)),
        coming.is_some(),
        Preset::Pop,
    );
    // How much of the fill is left, which segment, and the words — kept
    // while it goes.
    let kept_id = egui::Id::unique(("skip-heads-up-left", item_id));
    if let Some((segment, _)) = coming {
        #[allow(clippy::cast_possible_truncation, reason = "a fraction")]
        let left = ((segment.start - now.position) / SKIP_IN).clamp(0.0, 1.0) as f32;
        let kept = (left, ms(segment.start), watch_words(segment.kind));
        ctx.data_mut(|d| d.insert_temp(kept_id, kept));
        ctx.request_repaint();
    }
    if !presence.visible {
        return;
    }
    let Some((left, mark, words)) = ctx.data(|d| d.get_temp::<(f32, i64, &str)>(kept_id)) else {
        return;
    };
    let Some(place) = column.place(egui::vec2(ROOM, Size::Large.height())) else {
        return;
    };
    let progress = presence.progress.clamp(0.0, 1.0);
    let mut child = ui.new_child(
        UiBuilder::new()
            .id_salt("player-skip-heads-up")
            .max_rect(place.translate(egui::vec2(0.0, (1.0 - progress) * RISE)))
            .layout(Layout::right_to_left(Align::Center)),
    );
    child.set_opacity(presence.opacity * progress);
    let cancel = child.add(
        Button::glass(words)
            .icon(lucide::CHEVRONS_RIGHT)
            .struck()
            .size(Size::Large),
    );
    cancel.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, CANCEL_SKIP));
    drain(&child, cancel.rect, left);
    if cancel.clicked() && coming.is_some() {
        mark_skipped(&ctx, item_id, mark);
    }
}

/// The heads-up's words: what pressing it keeps.
fn watch_words(kind: SegmentKind) -> &'static str {
    match kind {
        SegmentKind::Intro => "Watch intro",
        SegmentKind::Recap => "Watch recap",
        SegmentKind::Outro => "Watch credits",
        SegmentKind::Preview => "Watch preview",
        SegmentKind::Commercial => "Watch ad",
        SegmentKind::Unknown => "Don't skip",
    }
}

/// A segment's start in milliseconds: which segment it is.
fn ms(start: f64) -> i64 {
    #[allow(clippy::cast_possible_truncation, reason = "milliseconds of a video")]
    let ms = (start * 1000.0).round() as i64;
    ms
}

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
        Offer::Skip { .. } => {
            segments::at(extras.segments, shown.now.position).map_or(-2, |s| ms(s.start))
        }
    }
}

fn go(offer: Offer, shown: &Shown<'_>, acts: &mut Vec<Act>) {
    match offer {
        Offer::Skip { to, .. } => acts.push(Act::Seek { to, exact: true }),
        Offer::Next => acts.extend(shown.next.map(Act::Episode)),
    }
}

/// Whether `offer` (at `mark`, see [`mark_of`]) happens by itself: a
/// segment with Automatic, the first time it plays; the next episode after
/// a countdown when Settings → Playback says so (features/0023), whatever
/// the skipping. A season's first intro and last credits play.
fn is_auto(
    ctx: &egui::Context,
    item_id: &str,
    offer: Offer,
    mark: i64,
    shown: &Shown<'_>,
    extras: Extras<'_>,
) -> bool {
    crate::player::playback().is_some()
        && match offer {
            // (Checked here too: a cancelled countdown never shows again.)
            Offer::Next => {
                extras.autoplay_next
                    && !cancelled(ctx, item_id)
                    && (shown.now.ended || !season_keeps(shown, SegmentKind::Outro))
            }
            Offer::Skip { kind, .. } => {
                extras.skip == SkipMode::Auto
                    && !season_keeps(shown, kind)
                    && !skip_done(ctx, item_id, mark)
            }
        }
}

fn countdown_id(item_id: &str) -> egui::Id {
    egui::Id::unique(("countdown", item_id))
}

/// The button's words; with autoplay, "Next episode in 4".
fn words_for(
    ctx: &egui::Context,
    countdown_id: egui::Id,
    (offer, mark): (Offer, i64),
    auto: bool,
    extras: Extras<'_>,
) -> String {
    if !(auto && offer == Offer::Next) {
        return offer.words().to_owned();
    }
    let time = ctx.input(|i| i.time);
    let left = countdown_left(ctx, countdown_id, mark, time, extras.autoplay_secs);
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a few seconds"
    )]
    let whole = left.max(0.0).ceil() as u32;
    format!("{} in {whole}", offer.words())
}

/// Seconds left of the countdown for the offer `mark` (see [`mark_of`]),
/// `seconds` long; it starts over when the offer changes.
fn countdown_left(
    ctx: &egui::Context,
    countdown_id: egui::Id,
    mark: i64,
    time: f64,
    seconds: f64,
) -> f64 {
    let since = ctx.data_mut(|d| {
        let (was, since) = d.get_temp_mut_or_insert_with(countdown_id, || (mark, time));
        if *was != mark {
            (*was, *since) = (mark, time);
        }
        *since
    });
    seconds - (time - since)
}

/// Automatic: skips a segment as it begins (its heads-up came before,
/// [`heads_up`]); counts the next episode down and goes on. Returns
/// whether it acted (and nothing is to be drawn).
fn automatic(
    ctx: &egui::Context,
    item_id: &str,
    (offer, mark): (Offer, i64),
    shown: &Shown<'_>,
    extras: Extras<'_>,
    acts: &mut Vec<Act>,
) -> bool {
    if offer == Offer::Next {
        let countdown_id = countdown_id(item_id);
        let time = ctx.input(|i| i.time);
        let left = countdown_left(ctx, countdown_id, mark, time, extras.autoplay_secs);
        if left > 0.0 {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(left.fract().max(0.05)));
            return false;
        }
        ctx.data_mut(|d| d.remove::<(i64, f64)>(countdown_id));
    } else {
        mark_skipped(ctx, item_id, mark);
    }
    go(offer, shown, acts);
    true
}

/// Whether this season's first episode is playing (for its intro) or its
/// last (for its credits): there they are often new or carry the story,
/// so Automatic lets them play.
fn season_keeps(shown: &Shown<'_>, kind: SegmentKind) -> bool {
    let (Some(series), Some(at)) = (shown.series, shown.episode) else {
        return false;
    };
    let episodes = &series.episodes;
    let Some(season) = episodes.get(at).map(|e| &e.season_id) else {
        return false;
    };
    let edge = |n: Option<usize>| {
        n.and_then(|n| episodes.get(n))
            .is_none_or(|e| &e.season_id != season)
    };
    match kind {
        SegmentKind::Intro => edge(at.checked_sub(1)),
        SegmentKind::Outro => edge(Some(at + 1)),
        _ => false,
    }
}

/// The soft fill over a button showing how long is `left` (0–1) of what it
/// waits for: full as it comes, drained when it is over.
fn drain(ui: &egui::Ui, button: Rect, left: f32) {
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
        color::wash(TIMER_FILL),
    );
}

fn skipped_id(item_id: &str) -> egui::Id {
    egui::Id::unique(("auto-skipped", item_id))
}

/// Whether the segment `mark` (see [`mark_of`]) of `item_id` was skipped or
/// its skip cancelled already: Automatic leaves it, so seeking back into
/// it plays it.
fn skip_done(ctx: &egui::Context, item_id: &str, mark: i64) -> bool {
    ctx.data(|d| {
        d.get_temp::<Vec<i64>>(skipped_id(item_id))
            .is_some_and(|done| done.contains(&mark))
    })
}

/// Remembers the segment `mark` of `item_id` as done (see [`skip_done`]).
fn mark_skipped(ctx: &egui::Context, item_id: &str, mark: i64) {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Vec<i64>>(skipped_id(item_id))
            .push(mark);
    });
}
