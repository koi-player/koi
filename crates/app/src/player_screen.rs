//! The player's screen: the video, and the controls over it — the bar with
//! its chapters and trickplay, play, skip, volume, subtitles, audio,
//! quality, speed and full screen.
//!
//! The layout is `cinema.rs` (the bar the window's width, the chapters a
//! strip of their own), built from the pieces in `parts.rs`. (Two others —
//! everything in one capsule, and a slim bar with a side panel of choices —
//! were tried and removed.)
//!
//! The controls show while the pointer moves, while paused and while a
//! menu is open, and fade after a few seconds of stillness (with the
//! pointer hidden too). The screen never talks to mpv itself: it reports
//! what was done ([`Act`]) and the app does it.

mod card;
mod cinema;
pub(crate) mod column;
mod credits;
mod episodes;
mod extras;
mod facts;
mod parts;
mod paused;
mod quality;
mod skip;
mod stats;

use eframe::egui::{self, Color32, CursorIcon, Key, Rect, Sense};

use crate::about::Scene;
use crate::detail::{self, Detail};
use crate::images::ImageStore;
use crate::segments::{Segment, SkipMode};
use crate::series::Series;
use crate::session::NowPlaying;
use crate::tracks::{Choice, Streams};
use crate::trickplay::Trickplay;

/// The names of the controls the scenarios and tests press.
pub(crate) const CLOSE_LABEL: &str = "Close player";
pub(crate) const VIDEO_LABEL: &str = "Video";

/// Seconds the controls stay after the pointer stops.
const LINGER: f64 = 2.5;
/// Seconds a skip button or arrow key jumps.
const SKIP: f64 = 10.0;
/// How much an arrow key changes the volume.
const VOLUME_STEP: f64 = 5.0;

/// The volume one press up from `volume`: it stops at 100, so a boost (up
/// to `max`) takes a press from there, never one that started below it.
fn volume_up(volume: f64, max: f64) -> f64 {
    if volume < 100.0 {
        (volume + VOLUME_STEP).min(100.0)
    } else {
        (volume + VOLUME_STEP).min(max.max(100.0))
    }
}

/// The id under which an item is noted as seen playing (`show`).
fn seen_playing_id(item_id: &str) -> egui::Id {
    egui::Id::unique(("player-seen-playing", item_id))
}

/// A new stream of `item_id` was loaded (another quality, another audio
/// track): until it has been seen playing, an "ended" is the old one's, left
/// over from the file it replaced.
pub(crate) fn forget_playing(ctx: &egui::Context, item_id: &str) {
    ctx.data_mut(|d| d.remove::<bool>(seen_playing_id(item_id)));
}

/// Something done with the controls, for the app to carry out.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Act {
    /// Something asked of watch together, from its popover.
    Group(crate::together_ui::Ask),
    Close,
    Pause,
    Seek {
        to: f64,
        exact: bool,
    },
    Volume(f64),
    Mute(bool),
    Speed(f64),
    Tracks(Choice),
    /// Show the subtitles this many seconds later (negative: earlier);
    /// `None` puts them back in step with the file.
    SubDelay(Option<f64>),
    Fullscreen(bool),
    /// Play this episode of the series playing (by its place in
    /// [`Series::episodes`]).
    Episode(usize),
    /// Play this item instead: a pick from a film's credits
    /// — its id and title.
    Play(String, String),
    /// Send what plays to another device, or drive the one it was sent to
    Cast(Cast),
    /// Play it at this quality from now on.
    Quality(crate::quality::Quality),
    /// Measure the line to the server.
    SpeedTest,
}

/// What the quality panel shows (`quality.rs` is the logic, `app/stream.rs`
/// the state).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct QualityState {
    /// What was chosen.
    pub(crate) quality: crate::quality::Quality,
    /// What of the file the options come from, once its details are here.
    pub(crate) source: Option<crate::quality::Source>,
    /// The subtitles chosen are images, which only the original can show
    /// as they are: it plays whatever quality was chosen.
    pub(crate) held: bool,
    /// The line to the server, bits per second, and when it was measured
    /// (seconds since 1970); a measurement is being made.
    pub(crate) measured: Option<i64>,
    pub(crate) measured_at: u64,
    pub(crate) testing: bool,
    /// What plays now, if it is a transcode.
    pub(crate) now: Option<crate::quality::Target>,
}

/// What the Cast button asks.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Cast {
    /// Play it on the session with this id.
    To(String),
    /// Pause, resume or stop it on the device cast to.
    Command(api::remote::PlaystateCommand),
}

/// What the player shows besides the item itself: what can be skipped, and
/// — for an episode — its series.
#[derive(Clone, Copy)]
#[allow(clippy::struct_excessive_bools, reason = "independent on/off settings")]
pub(crate) struct Extras<'a> {
    pub(crate) segments: &'a [Segment],
    pub(crate) series: Option<&'a Series>,
    pub(crate) skip: SkipMode,
    /// The next episode starts by itself after a countdown, when the
    /// credits begin.
    pub(crate) autoplay_next: bool,
    /// The next episode starts at the end of this one's file.
    pub(crate) play_on: bool,
    /// How many seconds that countdown is.
    pub(crate) autoplay_secs: f64,
    /// The time it ends at, and the ratings, on the controls (Settings →
    /// Playback).
    pub(crate) show_ends_at: bool,
    /// The devices it can be sent to (id, name), and the one it was sent to.
    pub(crate) devices: &'a [(String, String)],
    pub(crate) casting: Option<&'a str>,
    /// The quality chosen, and what it is made from.
    pub(crate) quality: QualityState,
    /// Watch together, for its button and the members' row.
    pub(crate) group: &'a crate::together_ui::GroupView,
    /// The controls never hide (the setup's demo).
    pub(crate) keep_controls: bool,
    /// How far the volume goes (Settings → Audio): 100, or a boost's 150
    /// or 200.
    pub(crate) max_volume: f64,
    /// What to watch next, shown over a film's credits.
    pub(crate) picks: &'a [crate::media::MediaCard],
    /// The credits view is on (Settings → Playback).
    pub(crate) credits_view: bool,
}

/// Where playback is, as the controls show it.
#[allow(
    clippy::struct_excessive_bools,
    reason = "mpv's own flags, read once a frame"
)]
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Now {
    pub(super) position: f64,
    pub(super) duration: f64,
    pub(super) buffered: f64,
    pub(super) paused: bool,
    pub(super) volume: f64,
    pub(super) muted: bool,
    pub(super) speed: f64,
    pub(super) waiting: bool,
    /// Played to the end of the file (which can come before `duration`
    /// says: some files' headers claim minutes they don't have).
    pub(super) ended: bool,
}

/// Everything the controls draw from.
pub(super) struct Shown<'a> {
    pub(super) title: &'a str,
    /// The line over or under the title: "The Nanny · S1E3", the year…
    pub(super) subtitle: Option<&'a str>,
    pub(super) item_id: &'a str,
    pub(super) images: &'a ImageStore,
    pub(super) now: Now,
    pub(super) scenes: &'a [Scene],
    pub(super) streams: Option<&'a Streams>,
    pub(super) choice: Choice,
    pub(super) trickplay: Option<&'a Trickplay>,
    pub(super) fullscreen: bool,
    /// How far the controls are shown, 0–1.
    pub(super) seen: f32,
    /// Watch together, for its button and the members' row.
    pub(super) group: &'a crate::together_ui::GroupView,
    /// The series of the episode playing, and where in its episodes this
    /// one and the next are.
    pub(super) series: Option<&'a Series>,
    pub(super) episode: Option<usize>,
    pub(super) next: Option<usize>,
    /// The episode before this one, by its place in the series.
    pub(super) previous: Option<usize>,
    /// What Settings → Playback asks to show on the controls.
    pub(super) show_ends_at: bool,
    /// How far the volume goes: above 100 is a boost.
    pub(super) max_volume: f64,
    /// For the Cast button: where it can go, and where it went.
    pub(super) devices: &'a [(String, String)],
    pub(super) casting: Option<&'a str>,
    pub(super) quality: QualityState,
}

impl Shown<'_> {
    /// Why the subtitles can't be moved in time right now, if they can't:
    /// none are on, or the server is transcoding with image subtitles
    /// (PGS, DVD) burned into the picture, which no player can move. (A
    /// text subtitle can be, in a transcode too: Koi loads it itself. And
    /// image subtitles can be, in the original: mpv shifts those.)
    pub(super) fn sync_blocked(&self) -> Option<&'static str> {
        if self.choice.subtitle == 0 {
            return Some("Turn subtitles on first");
        }
        let burned = self.quality.now.is_some()
            && self
                .streams
                .is_some_and(|streams| streams.burn_in(self.choice).is_some());
        burned.then_some("Burned in by the server. Play the original to move them.")
    }

    /// The scene playing at `seconds`, with its number.
    pub(super) fn scene_at(&self, seconds: f64) -> Option<(usize, &Scene)> {
        self.scenes
            .iter()
            .enumerate()
            .rev()
            .find(|(_, scene)| scene.start <= seconds + 0.5)
    }
}

/// The places in `series` of the episodes before and after `item_id` that
/// can be played (an upcoming one has no file yet): what Previous and Next
/// go to, from the player's buttons, the system's media keys or a remote.
pub(crate) fn episode_steps(series: &Series, item_id: &str) -> (Option<usize>, Option<usize>) {
    let Some(at) = series.episodes.iter().position(|e| e.id == item_id) else {
        return (None, None);
    };
    let playable = |&(_, e): &(usize, &crate::series::Episode)| !e.upcoming;
    let all = || series.episodes.iter().enumerate();
    let previous = all().take(at).rev().find(playable).map(|(n, _)| n);
    let next = all().skip(at + 1).find(playable).map(|(n, _)| n);
    (previous, next)
}

/// Draws the player screen. Returns what was done, in order.
#[allow(clippy::too_many_lines, reason = "the player's frame, drawn in order")]
pub(crate) fn show(
    ui: &mut egui::Ui,
    playing: &NowPlaying,
    found: Option<&detail::State>,
    images: &ImageStore,
    extras: Extras<'_>,
) -> Vec<Act> {
    let rect = ui.max_rect();
    let ctx = ui.ctx().clone();
    let detail: Option<&Detail> = match found {
        Some(detail::State::Ready(found)) => Some(found),
        _ => None,
    };
    let mut now = now(detail);
    // mpv says "ended" for the file before until the next one is loaded:
    // an item only ends once it has been seen playing, or the next episode
    // would end the moment it was chosen, and skip on, and on.
    let seen_playing = seen_playing_id(&playing.item_id);
    // Seen playing means a picture was there, not merely that it was
    // loaded: a stream that never started (a transcode the server was
    // still preparing) is not one that could end.
    if !now.ended && crate::player::video_ready() {
        ctx.data_mut(|d| d.insert_temp(seen_playing, true));
    }
    now.ended = now.ended && ctx.data(|d| d.get_temp::<bool>(seen_playing).unwrap_or(false));
    let fullscreen = crate::player::fullscreen::is_on(&ctx);
    // A cancelled countdown stays cancelled, in the end screen and the
    // skip button both.
    // (The end of the file goes on whatever was cancelled: `play_on`.)
    let autoplay = extras.play_on;
    let extras = Extras {
        autoplay_next: extras.autoplay_next && !skip::cancelled(&ctx, &playing.item_id),
        ..extras
    };

    let series = extras.series;
    let episode = series.and_then(|s| s.episodes.iter().position(|e| e.id == playing.item_id));
    let (previous, next) = series.map_or((None, None), |s| episode_steps(s, &playing.item_id));
    // A marked credits segment: the picture shrinks and what to watch
    // next comes beside it.
    let chapters = detail.and_then(|d| {
        crate::segments::credits_from_chapters(
            d.about.scenes.iter().map(|s| (s.start, s.name.as_str())),
            now.duration,
        )
    });
    // At the end of the file with one to go on to, the view is done: the
    // next episode is on its way.
    let going_on = now.ended && autoplay && next.is_some();
    let credits = credits::place(
        &ctx,
        rect,
        &playing.item_id,
        now,
        extras,
        (next, chapters, going_on),
    );

    ui.painter().rect_filled(rect, 0.0, Color32::BLACK);
    // The credits view's art: the main pick's, or this film's or show's.
    let current = [
        crate::home::zoom::backdrop_key(&playing.item_id),
        crate::images::ImageKey::new(
            &playing.item_id,
            api::ImageType::Backdrop,
            crate::ui::tokens::home::BACKDROP_PX,
        ),
    ]
    .into_iter()
    .chain(
        detail
            .and_then(|d| d.card.series_id.as_deref())
            .map(crate::home::zoom::backdrop_key),
    )
    .collect::<Vec<_>>();
    let art = credits::art(images, extras, credits, &current);
    credits::background(ui, rect, art, credits.shown);
    let ready = crate::player::video_ready();
    if !ready {
        backdrop(ui, credits.video, &playing.item_id, images);
    }
    // (Not in the headless tests: with no mpv there, the video's paint
    // callback leaves the test's frame black.)
    if !cfg!(test) {
        crate::player::paint(ui, credits.video, 1.0);
    }
    // Rounded, shrunk for the credits.
    credits::round_corners(ui, rect, credits.video, art, credits.shown);

    let mut acts = Vec::new();
    // Played to the end of an episode with one after it: on to that one
    // at once, the countdown or not (a countdown longer than what is
    // left of the file would leave a frozen last picture).
    let advanced_id = egui::Id::unique(("player-ended-advanced", &playing.item_id));
    if now.ended
        && autoplay
        && let Some(n) = next
        && crate::player::playback().is_some()
        && !ctx.data(|d| d.get_temp::<bool>(advanced_id).unwrap_or(false))
    {
        ctx.data_mut(|d| d.insert_temp(advanced_id, true));
        acts.push(Act::Episode(n));
    }
    // Played to the end with nothing next: the player closes by itself
    // — not in a group, whose film is the group's, nor
    // in the tour's demo. An episode whose series isn't known yet stays:
    // its next one may be on the way.
    // Only when it is known to be a film (its details are here, with no
    // series), or the last of a series that is known: a jump to the end
    // before the series arrived used to close the player.
    let is_film = detail.is_some_and(|d| d.card.series_id.is_none());
    let last_episode = episode.is_some() && next.is_none();
    let closed_id = egui::Id::unique(("player-ended-closed", &playing.item_id));
    if now.ended
        && next.is_none()
        && (is_film || last_episode)
        && extras.group.group.is_none()
        && !extras.keep_controls
        && crate::player::playback().is_some()
        && !ctx.data(|d| d.get_temp::<bool>(closed_id).unwrap_or(false))
    {
        ctx.data_mut(|d| d.insert_temp(closed_id, true));
        acts.push(Act::Close);
    }
    // The video itself: a click pauses, a double click goes full screen —
    // or, shrunk for the credits, puts it back.
    let video = ui.interact(
        credits.video,
        ui.scope_id().with("player-video"),
        Sense::click(),
    );
    video.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, VIDEO_LABEL));
    if credits.shown > 0.5 {
        // Shrunk, it is a button: back to the full picture.
        if video
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            credits::dismiss(&ctx, &playing.item_id);
        }
    } else {
        acts.extend(video_click(&video, fullscreen));
    }
    credits::show(
        ui,
        rect,
        credits,
        &playing.item_id,
        extras,
        images,
        &mut acts,
    );

    // Paused and left alone: the pause screen, with the controls gone
    // until the pointer moves.
    let stirred_at = last_stir(&ctx, &playing.item_id);
    let resting = paused::up(
        &ctx,
        &playing.item_id,
        now.paused
            && ready
            && !now.ended
            && credits.shown <= 0.01
            && !extras.keep_controls
            && detail.is_some(),
        stirred_at,
    );
    let rest_seen = paused::seen(&ctx, &playing.item_id, resting);
    // The controls give way to the credits view.
    let seen = visibility(
        ui,
        (now.paused && !resting) || !ready || extras.keep_controls,
        stirred_at,
    ) * (1.0 - credits.shown);
    let shown = Shown {
        // Its own name once its details are here; until then, the name it
        // was started by.
        title: detail.map_or(playing.title.as_str(), |d| d.playing_title.0.as_str()),
        subtitle: detail
            .and_then(|d| d.playing_title.1.as_deref())
            .filter(|s| !s.is_empty()),
        item_id: &playing.item_id,
        images,
        now,
        scenes: detail.map_or(&[], |d| d.about.scenes.as_slice()),
        streams: detail.and_then(|d| d.streams.as_ref()),
        choice: detail
            .and_then(|d| d.streams.as_ref())
            .map_or_else(Choice::default, |s| s.chosen(&ctx, &playing.item_id)),
        trickplay: detail.and_then(|d| d.trickplay.as_ref()),
        fullscreen,
        seen,
        group: extras.group,
        series,
        episode,
        next,
        previous,
        show_ends_at: extras.show_ends_at,
        max_volume: extras.max_volume.max(100.0),
        devices: extras.devices,
        casting: extras.casting,
        quality: extras.quality,
    };

    // Loading: mpv waiting for data, or the item's details still on the way
    // (it starts once they are here).
    let details_coming = matches!(found, Some(detail::State::Loading));
    if (now.waiting || !ready) && (crate::player::playback().is_some() || details_coming) {
        loading(ui, rect);
    }
    // Before the controls: a key is the player's, not the focused button's.
    keys(ui, &shown, &mut acts);
    // Under the controls, which come back over it when the pointer moves.
    if let Some(d) = detail {
        paused::show(ui, rect, (shown.title, shown.subtitle), &d.card, rest_seen);
    }
    let mut floor = cinema::floor(rect, 0.0);
    if seen > 0.0 && credits.shown <= 0.01 {
        let mut over = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect)
                .id_salt("player-controls"),
        );
        over.set_opacity(seen);
        floor = cinema::show(&mut over, rect, &shown, &mut acts);
    } else if credits.shown > 0.01 {
        // The credits view: the group's button stays in reach.
        let mut corner = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect)
                .id_salt("player-credits-corner"),
        );
        corner.set_opacity(credits.shown);
        cinema::credits_corner(&mut corner, rect, &shown, &mut acts);
    }
    // What floats over the right of the picture takes its place in one
    // column, from the floor up: it can't overlap (`column.rs`).
    let mut column = column::Column::new(
        rect.right() - cinema::MARGIN,
        floor,
        rect.top() + cinema::MARGIN + crate::ui::tokens::Size::Large.height() + 16.0,
    );
    // Over the video whether or not the controls are: an intro is skipped
    // without first waking them.
    if crate::player::playback().is_some() || cfg!(debug_assertions) {
        skip::show(
            ui,
            &mut column,
            &shown,
            &playing.item_id,
            // While the end screen is up its own countdown plays the next
            // episode, not the skip button's.
            Extras {
                autoplay_next: extras.autoplay_next && credits.shown <= 0.01 && !credits.coming,
                ..extras
            },
            credits.shown > 0.01 || credits.coming,
            &mut acts,
        );
    }
    delay_readout(ui, rect);
    extras::info_hud(ui, rect, &shown);
    // The credits view put away: the way back to it.
    credits::reopen(ui, &mut column, credits, &playing.item_id, seen);
    // Who is watching.
    crate::together_ui::player_row(ui, &mut column, shown.group, shown.seen);
    // The subtitles move above the controls in one step as they begin to
    // come, and back down once they have gone. Not along with the fade:
    // mpv draws subtitles once per video frame, so a quarter-second fade is
    // ~6 frames of a 24 fps film — a move in ~30 px jumps, which looked
    // choppy however finely the place was given.
    let lift = if seen > 0.0 {
        cinema::covered(&ctx)
    } else {
        0.0
    };
    crate::player::lift_subtitles(lift, rect.height());
    acts
}

/// How long the subtitle delay shows after it changes.
const DELAY_READOUT: f64 = 2.0;

/// When Z or X was last pressed with subtitles that can't be moved.
fn sync_refused_id() -> egui::Id {
    egui::Id::unique("player-sub-sync-refused")
}

/// "Subtitles +0.3 s" at the top, for a couple of seconds after the delay
/// changes (from the keys or the menu), so a nudge is seen to land; or why
/// the subtitles can't be moved, if Z or X was pressed for ones that can't.
fn delay_readout(ui: &egui::Ui, rect: Rect) {
    let ctx = ui.ctx();
    let time = ctx.input(|i| i.time);
    let refused = ctx.data(|d| d.get_temp::<f64>(sync_refused_id()));
    if refused.is_some_and(|at| time - at < DELAY_READOUT) {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(DELAY_READOUT));
        crate::ui::label::draw(
            ui.painter(),
            egui::pos2(rect.center().x, rect.top() + cinema::MARGIN),
            egui::Align2::CENTER_TOP,
            "These subtitles are burned into the picture and can't be moved",
            crate::ui::tokens::text::title(),
            crate::ui::tokens::color::on_picture::PRIMARY,
        );
        return;
    }
    let delay = crate::player::sub_delay();
    let id = egui::Id::unique("player-sub-delay-seen");
    let (seen, since) = ctx.data_mut(|d| *d.get_temp_mut_or_insert_with(id, || (delay, f64::MIN)));
    let since = if (seen - delay).abs() > 1e-6 {
        ctx.data_mut(|d| d.insert_temp(id, (delay, time)));
        time
    } else {
        since
    };
    if time - since >= DELAY_READOUT {
        return;
    }
    ctx.request_repaint_after(std::time::Duration::from_secs_f64(DELAY_READOUT));
    crate::ui::label::draw(
        ui.painter(),
        egui::pos2(rect.center().x, rect.top() + cinema::MARGIN),
        egui::Align2::CENTER_TOP,
        &format!("Subtitles {}", parts::delay_words(delay)),
        crate::ui::tokens::text::title(),
        crate::ui::tokens::color::on_picture::PRIMARY,
    );
}

/// A click on the picture plays or pauses at once; a second click soon
/// after makes it a double click, which goes full screen (or back) and
/// undoes the first click's pause — so a double click leaves playback as
/// it was. (It used to wait out the double-click time before pausing,
/// which felt like the click hadn't landed: a second click then went full
/// screen instead.)
fn video_click(video: &egui::Response, fullscreen: bool) -> Vec<Act> {
    if video.double_clicked() {
        return vec![Act::Pause, Act::Fullscreen(!fullscreen)];
    }
    if video.clicked() {
        return vec![Act::Pause];
    }
    Vec::new()
}

/// Where playback is: mpv's word, or — before mpv has said anything (the
/// dev preview, or the first frames) — what the item says.
fn now(detail: Option<&Detail>) -> Now {
    let runtime = detail
        .and_then(|d| d.card.runtime_minutes)
        .map_or(0.0, |m| f64::from(m) * 60.0);
    let resume = detail.and_then(|d| d.about.resume).unwrap_or(0.0);
    match crate::player::playback() {
        Some((playback, paused)) => Now {
            position: playback.position,
            duration: if playback.duration > 0.0 {
                playback.duration
            } else {
                runtime
            },
            buffered: playback.buffered,
            paused,
            volume: playback.volume,
            muted: playback.muted,
            speed: playback.speed,
            waiting: playback.waiting,
            ended: playback.ended,
        },
        None => Now {
            position: resume,
            duration: runtime,
            paused: true,
            volume: 100.0,
            speed: 1.0,
            ..Now::default()
        },
    }
}

/// The item's backdrop, dimmed, until the video's first picture is there.
fn backdrop(ui: &egui::Ui, rect: Rect, item_id: &str, images: &ImageStore) {
    // The card's backdrop, else the hero's (the same picture, another size).
    let hero = crate::images::ImageKey::new(
        item_id,
        api::ImageType::Backdrop,
        crate::ui::tokens::home::BACKDROP_PX,
    );
    let Some(texture) = images
        .texture(&crate::home::zoom::backdrop_key(item_id))
        .or_else(|| images.texture(&hero))
    else {
        return;
    };
    let size = texture.size_vec2();
    let (aspect, wanted) = (size.x / size.y.max(1.0), rect.aspect_ratio());
    let uv = if aspect > wanted {
        let part = wanted / aspect;
        Rect::from_min_max(
            egui::pos2(0.5 - part * 0.5, 0.0),
            egui::pos2(0.5 + part * 0.5, 1.0),
        )
    } else {
        let part = aspect / wanted;
        Rect::from_min_max(
            egui::pos2(0.0, 0.5 - part * 0.5),
            egui::pos2(1.0, 0.5 + part * 0.5),
        )
    };
    ui.painter()
        .image(texture.id(), rect, uv, Color32::from_gray(110));
}

/// The glass loader in the middle, while there is nothing to show yet or
/// mpv is waiting for data.
fn loading(ui: &mut egui::Ui, rect: Rect) {
    let side = 2.0 * crate::ui::components::glass_loader::reach(crate::ui::tokens::loader::RADIUS);
    let place = Rect::from_center_size(rect.center(), egui::Vec2::splat(side));
    ui.put(
        place,
        crate::ui::components::GlassLoader::new("Loading the video"),
    );
}

/// When the pointer last moved or pressed, or a key was pressed, noting
/// this frame's.
fn last_stir(ctx: &egui::Context, item_id: &str) -> f64 {
    // Per item: the tour's demo film must not hand its last stir to the
    // next film.
    let id = egui::Id::unique(("player-last-stir", item_id));
    let time = ctx.input(|i| i.time);
    let stirred = ctx.input(|i| {
        i.pointer.delta() != egui::Vec2::ZERO
            || i.pointer.any_down()
            || i.events
                .iter()
                .any(|e| matches!(e, egui::Event::Key { .. }))
    });
    if stirred {
        ctx.data_mut(|d| d.insert_temp(id, time));
    }
    // Remembered from the first frame: without a stir (the pointer still
    // since the film opened) "last" was "now" every frame, and the
    // controls never went until the pointer moved or clicked.
    ctx.data_mut(|d| *d.get_temp_mut_or_insert_with(id, || time))
}

/// How far the controls are shown (0–1), and the pointer hidden with them.
/// They stay while `keep` (paused, or nothing to watch yet), while the
/// pointer moves or is over them, and for [`LINGER`] seconds after the
/// `last` stir.
fn visibility(ui: &egui::Ui, keep: bool, last: f64) -> f32 {
    let ctx = ui.ctx();
    let time = ctx.input(|i| i.time);
    let menu_open = parts::menu_open(ctx);
    let showing = keep || menu_open || time - last < LINGER;
    if !showing {
        ctx.set_cursor_icon(CursorIcon::None);
    } else if !keep {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(LINGER));
    }
    ctx.animate_bool_with_time(egui::Id::unique("player-controls-seen"), showing, 0.25)
}

/// The keys, as Settings → Shortcuts has them (`crate::keys`); Escape
/// always leaves full screen. Each key is taken (consumed): a focused
/// button or list must not act on it a second time. While one of the
/// player's lists is open, its keys are its own.
#[allow(clippy::too_many_lines, reason = "one arm a command, in their order")]
fn keys(ui: &egui::Ui, shown: &Shown<'_>, acts: &mut Vec<Act>) {
    use crate::keys::Command;
    if parts::menu_open(ui.ctx()) {
        return;
    }
    let now = shown.now;
    let pressed = |command: Command| crate::keys::pressed(ui.ctx(), command);
    if pressed(Command::PlayPause) {
        acts.push(Act::Pause);
    }
    if pressed(Command::SkipBack) {
        acts.push(Act::Seek {
            to: now.position - SKIP,
            exact: true,
        });
    }
    if pressed(Command::SkipForward) {
        acts.push(Act::Seek {
            to: (now.position + SKIP).min(now.duration),
            exact: true,
        });
    }
    if pressed(Command::NextChapter)
        && let Some(next) = shown.scenes.iter().find(|s| s.start > now.position + 0.5)
    {
        acts.push(Act::Seek {
            to: next.start,
            exact: true,
        });
    }
    if pressed(Command::PreviousChapter) {
        // Back to this chapter's start, or — just after it began — the one before.
        let back = shown
            .scenes
            .iter()
            .rev()
            .find(|s| s.start < now.position - 3.0);
        acts.push(Act::Seek {
            to: back.map_or(0.0, |s| s.start),
            exact: true,
        });
    }
    if let Some(episode) = shown.next.filter(|_| pressed(Command::NextEpisode)) {
        acts.push(Act::Episode(episode));
    }
    if pressed(Command::VolumeUp) {
        acts.push(Act::Volume(volume_up(now.volume, shown.max_volume)));
    }
    if pressed(Command::VolumeDown) {
        acts.push(Act::Volume(now.volume - VOLUME_STEP));
    }
    // Through the subtitles and then Off.
    if let Some(streams) = shown.streams
        && !streams.subtitles.is_empty()
        && pressed(Command::NextSubtitles)
    {
        let choice = shown.choice;
        acts.push(Act::Tracks(crate::tracks::Choice {
            subtitle: (choice.subtitle + 1) % (streams.subtitles.len() + 1),
            ..choice
        }));
    }
    for (command, step) in [
        (Command::SubtitlesEarlier, -parts::SUB_STEP),
        (Command::SubtitlesLater, parts::SUB_STEP),
    ] {
        if !pressed(command) || shown.choice.subtitle == 0 {
            continue;
        }
        if shown.sync_blocked().is_some() {
            // Said, not ignored: the picture has the words in it.
            let time = ui.ctx().input(|i| i.time);
            ui.ctx()
                .data_mut(|d| d.insert_temp(sync_refused_id(), time));
        } else {
            acts.push(Act::SubDelay(Some(step)));
        }
    }
    if pressed(Command::Mute) {
        acts.push(Act::Mute(!now.muted));
    }
    if pressed(Command::Fullscreen) {
        acts.push(Act::Fullscreen(!shown.fullscreen));
    }
    if ui
        .ctx()
        .input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape))
        && shown.fullscreen
    {
        acts.push(Act::Fullscreen(false));
    }
}

#[cfg(test)]
mod tests {
    //! A click on the picture (see `video_click`), and the credits view,
    //! through the player screen with no mpv behind it.

    use super::*;
    use crate::ui_test::{Queryable as _, Role};
    use eframe::egui::{Event, Modifiers, PointerButton, Pos2};

    #[test]
    fn volume_up_stops_at_100_before_a_boost() {
        assert!((volume_up(97.0, 150.0) - 100.0).abs() < f64::EPSILON);
        // From 100, a press goes on: that is asking for the boost.
        assert!((volume_up(100.0, 150.0) - 105.0).abs() < f64::EPSILON);
        assert!((volume_up(148.0, 150.0) - 150.0).abs() < f64::EPSILON);
        // No boost allowed: it stays at 100.
        assert!((volume_up(100.0, 100.0) - 100.0).abs() < f64::EPSILON);
    }

    struct State {
        images: ImageStore,
        group: crate::together_ui::GroupView,
        segments: Vec<Segment>,
        picks: Vec<crate::media::MediaCard>,
        acts: Vec<String>,
    }

    fn player<'a>() -> egui_kittest::Harness<'a, State> {
        player_with(Vec::new(), Vec::new())
    }

    fn player_with<'a>(
        segments: Vec<Segment>,
        picks: Vec<crate::media::MediaCard>,
    ) -> egui_kittest::Harness<'a, State> {
        let state = State {
            images: ImageStore::new(),
            group: crate::together_ui::GroupView::default(),
            segments,
            picks,
            acts: Vec::new(),
        };
        crate::ui_test::harness([1280.0, 720.0], state, |ui, s| {
            let playing = NowPlaying {
                item_id: "film".to_owned(),
                title: "Film".to_owned(),
            };
            let extras = Extras {
                segments: &s.segments,
                series: None,
                skip: SkipMode::Ask,
                autoplay_next: false,
                play_on: false,
                autoplay_secs: 10.0,
                show_ends_at: false,
                devices: &[],
                casting: None,
                quality: QualityState::default(),
                group: &s.group,
                keep_controls: false,
                max_volume: 100.0,
                picks: &s.picks,
                credits_view: true,
            };
            for act in show(ui, &playing, None, &s.images, extras) {
                s.acts.push(format!("{act:?}"));
            }
        })
    }

    fn click(harness: &mut egui_kittest::Harness<'_, State>, at: Pos2) {
        for pressed in [true, false] {
            harness.event(Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
            harness.step();
        }
    }

    /// One click pauses at once — no wait for a second — even with the
    /// pointer never over the window first (it wasn't focused). A double
    /// click goes full screen and undoes its first click's pause.
    #[test]
    fn a_click_pauses_at_once_and_a_double_click_goes_full_screen() {
        let at = Pos2::new(640.0, 300.0);
        let mut harness = player();
        harness.run_steps(10);
        click(&mut harness, at);
        assert_eq!(harness.state().acts, ["Pause"]);

        harness.run_steps(60);
        harness.state_mut().acts.clear();
        click(&mut harness, at);
        harness.run_steps(2);
        click(&mut harness, at);
        assert_eq!(harness.state().acts, ["Pause", "Pause", "Fullscreen(true)"]);
    }

    /// In a film's marked credits the picture shrinks and the picks come
    /// beside it; a pick plays; Watch credits puts the picture back, and
    /// What's next brings the view back.
    #[test]
    fn the_credits_show_what_to_watch_next() {
        // Begun a while ago: the view waits a few seconds into them.
        let credits = Segment {
            kind: api::SegmentKind::Outro,
            start: -30.0,
            end: 600.0,
        };
        let picks = [
            "Interstellar",
            "Arrival",
            "Blade Runner 2049",
            "Sicario",
            "Prisoners",
            "Enemy",
            "Gravity",
            "Annihilation",
            "Contact",
            "Moon",
        ]
        .iter()
        .enumerate()
        .map(|(n, title)| crate::media::MediaCard::bare(&format!("pick-{n}"), title))
        .collect();
        let mut harness = player_with(vec![credits], picks);
        harness.run_steps(60);

        harness
            .get_by_role_and_label(Role::Button, credits::PLAY_PICK)
            .click();
        harness.run_steps(2);
        assert_eq!(harness.state().acts, [r#"Play("pick-0", "Interstellar")"#]);

        harness
            .get_by_role_and_label(Role::Button, credits::WATCH_CREDITS)
            .click();
        harness.run_steps(60);
        assert!(
            harness
                .query_by_role_and_label(Role::Button, credits::WATCH_CREDITS)
                .is_none(),
            "the picture is back"
        );

        // What's next brings the view back.
        harness
            .get_by_role_and_label(Role::Button, credits::WHATS_NEXT)
            .click();
        harness.run_steps(60);
        assert!(
            harness
                .query_by_role_and_label(Role::Button, credits::WATCH_CREDITS)
                .is_some(),
            "the view is back"
        );
    }

    /// Credits that have only just begun play on their own for a few
    /// seconds before the view comes.
    #[test]
    fn the_credits_view_waits_a_moment() {
        let credits = Segment {
            kind: api::SegmentKind::Outro,
            start: -2.0,
            end: 600.0,
        };
        let picks = vec![crate::media::MediaCard::bare("pick-0", "Arrival")];
        let mut harness = player_with(vec![credits], picks);
        harness.run_steps(60);
        assert!(
            harness
                .query_by_role_and_label(Role::Button, credits::WATCH_CREDITS)
                .is_none(),
            "not yet"
        );
    }
}
