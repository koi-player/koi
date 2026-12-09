//! The video engine. Loads, plays, seeks and switches tracks;
//! the player's screen (controls, chapters, tracks) and the playback reports
//! to the server are the app's (`player_screen`, `playstate.rs`).
//!
//! # Architecture
//!
//! libmpv's OpenGL **render API** (not `wid` window embedding), composited
//! the same way the glass (`koi-ui`) composites its own material: an
//! `egui_glow::CallbackFn` running raw GL calls inside egui's own render
//! pass. Each UI frame that callback asks mpv whether a new video frame is
//! due, has mpv render it into an offscreen texture if so, and draws that
//! texture as a quad (`surface.rs`).
//!
//! Two rules keep the UI thread from ever waiting on mpv. Both were learned
//! the hard way; do not relax either without measuring.
//!
//! **1. Rendering is on the UI thread, and must not block there.** That is
//! only viable because of one mpv option set in [`PlayerState::new`]:
//! `video-timing-offset=0`. By default mpv hands a frame to the render API
//! up to 50ms *before* it is due and then makes `render()` block until the
//! frame's display time — fine for a dedicated render thread, fatal for a UI
//! thread: at 24fps that is ~40ms inside every `render()` call, pinning the
//! whole app to the video's frame rate. With the offset at 0 mpv hands the
//! frame over when it is due and `render()` costs only its real GPU work.
//! (A background render thread with a second WGL context once hid that wait
//! without understanding it.)
//!
//! **2. The UI thread never calls mpv's client API** (`loadfile`, `stop`,
//! properties); `control.rs` does, on its own threads. Those calls are
//! synchronous, and mpv can only answer once its video thread is free —
//! which, when it has a frame waiting to be rendered, means once *this*
//! thread has rendered it. Called from here, each one waited on something
//! only its caller could do, until mpv gave up after 200ms: a frozen window
//! every time the player was closed or a card reopened. This module keeps
//! the UI's own record of what it asked for instead.
//!
//! The same dependency runs the other way round, so [`service`] runs every
//! UI frame whether a video surface is on screen or not, and mpv's update
//! callback wakes the UI when it is asleep: mpv is never left holding a
//! frame nobody is going to render.

pub mod awake;
mod control;
pub mod fullscreen;
mod surface;
pub mod test_sound;

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use eframe::egui;
use egui::Rect;
use glow::HasContext as _;
use libmpv2::Mpv;
use libmpv2::render::{
    OpenGLInitParams, RenderContext, RenderParam, RenderParamApiType, mpv_render_update,
};

use control::{Command, Control};
pub use control::{Playback, Stats};
use surface::{Blit, Target};

/// While the requested size keeps changing with no new video frame arriving
/// (a paused picture during a window-resize drag, or the preview→fullscreen
/// zoom), re-render at the new size at most this often and stretch the
/// existing picture in between. Measured on the dev machine (RTX 3080,
/// nvdec): a render at a size mpv has not rendered at before costs ~10ms
/// (it rebuilds its scaler passes), against a 7ms frame budget at 143Hz —
/// doing that on every frame of a drag would itself be resize lag. The
/// stretch is at most this many milliseconds of size change, i.e. invisible.
const RESIZE_REDRAW_INTERVAL: Duration = Duration::from_millis(30);

/// A `render()` call slower than this is counted as slow: roughly one frame
/// at 120Hz+, so anything above it is a dropped UI frame.
const SLOW_RENDER: Duration = Duration::from_millis(8);
/// How often the slow calls are summed up in the log — one line, not one
/// per frame (that was most of the log: 12,000 lines in a session).
const RENDER_REPORT_EVERY: Duration = Duration::from_secs(60);
/// The share of slow calls in a report from which it is a warning: below
/// it, an odd slow frame (a seek, a resize) is normal and only `debug`.
const SLOW_SHARE_WARNS: f32 = 0.05;

/// The render calls since the last report: how many, how many slow, the
/// slowest. Only the UI thread renders, so a thread-local needs no lock.
#[derive(Default)]
struct RenderTally {
    since: Option<Instant>,
    calls: u32,
    slow: u32,
    slowest: Duration,
}

thread_local! {
    static RENDERS: std::cell::RefCell<RenderTally> =
        std::cell::RefCell::new(RenderTally::default());
}

/// The size mpv is asked to render at when it wants a frame drawn before any
/// video surface has ever been on screen. The picture is never shown at
/// this size; it only has to exist so mpv isn't kept waiting.
const UNSEEN_SIZE: (i32, i32) = (64, 36);

/// The render side of the player and the UI's record of what it has asked
/// mpv for. Only ever touched from the UI thread (app logic during a frame,
/// and the GL callbacks later in that same frame).
struct PlayerState {
    render_ctx: RenderContext<'static>,
    control: Control,
    blit: Blit,
    target: Option<Target>,
    /// The size (in pixels) of the picture currently in `target`, if any.
    rendered_size: Option<(i32, i32)>,
    /// Whether `target` holds a frame of the *currently loaded* item — reset
    /// on every load/stop so a new item never shows the previous one's last
    /// frame while its own first frame is still on the way.
    has_frame: bool,
    last_render: Instant,
    /// What the UI last asked for. mpv may not have caught up yet — see
    /// `control.rs` — but this is what the rest of the app should see.
    loaded_url: Option<String>,
    /// The tracks asked for with it — a different choice is a new load.
    loaded_pick: PlayOptions,
    paused: bool,
    /// The number of the current load/stop (`control.rs`'s "generation").
    generation: u64,
}

/// `PlayerState` holds raw pointers (inside `RenderContext`) that don't
/// auto-implement `Send`/`Sync`, but it has to live in a `static`. This is
/// sound because every access goes through `PLAYER`'s `Mutex` and, in
/// practice, from the UI thread alone — the render context in particular is
/// only ever used inside the GL callbacks, with egui's GL context current,
/// which is the one mpv's render context was created against. (The control
/// and events threads hold only the `&'static Mpv` and never this.)
struct PlayerStateCell(PlayerState);
#[allow(unsafe_code, reason = "see the struct doc comment above")]
unsafe impl Send for PlayerStateCell {}

static PLAYER: Mutex<Option<PlayerStateCell>> = Mutex::new(None);
static INIT_FAILED: OnceLock<()> = OnceLock::new();
static UPDATE_FAILED_LOGGED: OnceLock<()> = OnceLock::new();
/// One-time (per process) confirmation that the pipeline produced a real
/// picture at all, distinct from "resolved a stream URL" (`trailer.rs`).
static LOGGED_READY: OnceLock<()> = OnceLock::new();

/// Debug-only standing mute — see [`force_mute`].
static FORCE_MUTE: AtomicBool = AtomicBool::new(false);

/// How many *new video frames* have been rendered (size-only redraws of the
/// same frame are not counted) — the dev FPS overlay's source for the
/// video's own real frame rate, as opposed to the app's UI frame rate.
static VIDEO_FRAME_COUNT: AtomicU64 = AtomicU64::new(0);
/// Total count of new video frames rendered so far. Monotonic for the
/// process's lifetime; a caller wanting a rate polls this over time and
/// divides by the elapsed duration (see `dev_perf`).
#[allow(dead_code, reason = "only read by dev_perf, debug-only")]
pub fn rendered_frame_count() -> u64 {
    VIDEO_FRAME_COUNT.load(Ordering::Relaxed)
}

#[derive(Debug, thiserror::Error)]
enum PlayerError {
    #[error("mpv error: {0}")]
    Mpv(#[from] libmpv2::Error),
    #[error("failed to allocate GL object: {0}")]
    Gl(String),
    #[error("couldn't start a player thread: {0}")]
    Thread(#[from] std::io::Error),
}

fn lock_player() -> MutexGuard<'static, Option<PlayerStateCell>> {
    PLAYER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl PlayerState {
    /// Creates the mpv instance, its OpenGL render context and the control
    /// threads. Must be called with a GL context current on this thread —
    /// mpv initializes its renderer against whatever context is current, and
    /// every later `render_ctx` call has to be made with that same context
    /// current (which is why this, and every use of `render_ctx`, lives
    /// inside a GL callback).
    ///
    /// Takes about a quarter of a second, nearly all of it mpv loading its
    /// hardware-decoding interop — which is why [`service`] gets it done on
    /// the app's first frame rather than the first time a video is wanted.
    fn new(gl: &glow::Context, ctx: &egui::Context) -> Result<Self, PlayerError> {
        let mpv = Mpv::with_initializer(|init| {
            // Route frames through the render API instead of letting mpv
            // open its own platform window.
            init.set_option("vo", "libmpv")?;
            // `hwdec=no` (software decode) was tried as a lag-investigation
            // experiment and confirmed, twice, with a single clean isolated
            // open→play sequence (no concurrent interaction) both times, to
            // reliably hang the whole app (`Get-Process` reports
            // `Responding: False`) shortly after playback starts. That was
            // observed under the old blocking render path and has not been
            // re-tested since; do not set this to anything but `auto-safe`
            // without re-investigating.
            init.set_option("hwdec", "auto-safe")?;
            // Rule 1 of the module doc. mpv's own render API documentation
            // (`mpv_render_context_render`): "libmpv will invoke your update
            // callback some time before the video frame should be shown, and
            // then lets this function block until the supposed display time.
            // This will limit your rendering to video FPS. You can prevent
            // this by setting the "video-timing-offset" global option to 0."
            // Measured here: `render()` went from 38-40ms per call (every
            // call, for 25,000+ calls) to under 8ms, and the app from
            // ~25-40fps during playback to the monitor's refresh rate.
            // Removing or raising this brings the whole problem back.
            init.set_option("video-timing-offset", "0")?;
            // At the end of a file, stay on its last picture, paused, with
            // the file still loaded. mpv's default unloads it: the picture
            // went black and every seek after was refused ("command error")
            // — the player looked broken. A jump near the end can reach the
            // end at once: an episode of The Nanny whose index sends a seek
            // to 1491 s of 1611 s to the file's last bytes.
            init.set_option("keep-open", "yes")?;
            // …without pausing there: the app's own paused state would no
            // longer match mpv's, and a seek back plays on by itself.
            init.set_option("keep-open-pause", "no")?;
            // `KOI_MPV_LOG=<file>` makes mpv write its own verbose log there
            // — the only way to see what mpv itself is doing (or waiting
            // for) when a stream won't start or a subtitle won't show. In a
            // release build too: nothing happens unless it is set.
            if let Ok(path) = std::env::var("KOI_MPV_LOG") {
                init.set_option("log-file", path)?;
                init.set_option("msg-level", "all=v")?;
            }
            Ok(())
        })?;
        // Leaked on purpose: there is exactly one player, it lives until the
        // process exits, and three things need it for that long — the render
        // context (which borrows it) and the two control threads.
        let mpv: &'static Mpv = Box::leak(Box::new(mpv));

        let mut render_ctx = mpv.create_render_context([
            RenderParam::ApiType(RenderParamApiType::OpenGl),
            RenderParam::InitParams(OpenGLInitParams {
                get_proc_address: surface::get_proc_address,
                ctx: (),
            }),
            // We decide when to render: `pump` polls `update()` and only
            // calls `render()` when there is something to draw. (This is
            // *not* what stops `render()` from blocking — that is
            // `video-timing-offset` above.) It also makes calling `update()`
            // after every update callback an obligation, which the callback
            // below plus `service` meet.
            RenderParam::AdvancedControl(true),
        ])?;
        // mpv calls this (from its own threads) whenever it wants `update()`
        // called — a new frame, typically. If the UI happens to be asleep
        // nothing would answer, and mpv's video thread would sit blocked on
        // that frame; so wake the UI, whose next frame runs `service`.
        let wake = ctx.clone();
        render_ctx.set_update_callback(move || wake.request_repaint());

        let control = Control::start(mpv, ctx.clone())?;
        let blit = Blit::new(gl)?;
        tracing::info!("player: mpv render context initialized");
        Ok(Self {
            render_ctx,
            control,
            blit,
            target: None,
            rendered_size: None,
            has_frame: false,
            last_render: Instant::now(),
            loaded_url: None,
            loaded_pick: PlayOptions::default(),
            paused: false,
            generation: 0,
        })
    }

    /// Gives mpv what it is waiting for: lets it render a new frame (or the
    /// current frame at a new size) into the offscreen target if one is due.
    /// Safe to call more than once per UI frame; the second call finds
    /// nothing to do.
    fn pump(&mut self, gl: &glow::Context, size: (i32, i32)) {
        // Has to be polled in advanced-control mode whether or not we end up
        // rendering (mpv also does renderer housekeeping on this thread
        // inside it).
        #[cfg(debug_assertions)]
        let update_scope = koi_perf::scope("mpv_update");
        let update = self.render_ctx.update();
        #[cfg(debug_assertions)]
        drop(update_scope);
        let new_frame = match update {
            Ok(flags) => flags & mpv_render_update::Frame != 0,
            Err(error) => {
                if UPDATE_FAILED_LOGGED.set(()).is_ok() {
                    tracing::warn!(%error, "player: render_ctx.update failed, rendering anyway");
                }
                true
            }
        };
        // mpv has announced the first frame of what is loaded now, so what
        // it renders from here on is that item's picture. Before that, a
        // frame can still be the previous item's, or a blank — rendered all
        // the same (mpv is waiting on it) but not shown.
        let ready = self.loaded_url.is_some() && self.control.is_ready(self.generation);
        let first_picture = ready && !self.has_frame;
        let resized = self.rendered_size != Some(size);
        let must_grow = !self.target.as_ref().is_some_and(|t| t.fits(size.0, size.1));
        let redraw_due = self.has_frame
            && resized
            && (must_grow || self.last_render.elapsed() >= RESIZE_REDRAW_INTERVAL);
        if new_frame || first_picture || redraw_due {
            self.render(gl, size, new_frame, ready);
        }
    }

    /// One UI frame of the video surface: [`Self::pump`], then draw the
    /// picture into the callback's viewport.
    #[allow(
        unsafe_code,
        reason = "player FFI: restoring the GL state egui's painter set up for this callback"
    )]
    fn present(&mut self, gl: &glow::Context, info: &egui::PaintCallbackInfo, alpha: f32) {
        let vp = info.viewport_in_pixels();
        self.pump(gl, (vp.width_px.max(1), vp.height_px.max(1)));

        let (Some(target), Some(rendered), true) =
            (&self.target, self.rendered_size, self.has_frame)
        else {
            return; // no picture of the current item yet
        };
        let clip = info.clip_rect_in_pixels();
        // SAFETY: plain state-setting calls with egui's context current.
        // mpv leaves the viewport and scissor rectangle undefined (its
        // documented exceptions to restoring GL state), so both are put back
        // to what egui's painter had set for this callback before drawing.
        unsafe {
            gl.viewport(vp.left_px, vp.from_bottom_px, vp.width_px, vp.height_px);
            gl.enable(glow::SCISSOR_TEST);
            gl.scissor(
                clip.left_px,
                clip.from_bottom_px,
                clip.width_px,
                clip.height_px,
            );
        }
        self.blit.draw(gl, target, rendered, alpha);
    }

    /// Has mpv render its current frame into the offscreen target at `size`.
    /// `shows_current_item` is whether that frame belongs to what is loaded
    /// now (see [`Self::pump`]).
    #[allow(
        unsafe_code,
        reason = "player FFI: handing mpv the GL state its render API requires, and restoring egui's framebuffer binding afterwards"
    )]
    fn render(
        &mut self,
        gl: &glow::Context,
        size: (i32, i32),
        new_frame: bool,
        shows_current_item: bool,
    ) {
        let started = Instant::now();
        // SAFETY: a plain query with egui's context current. egui_glow
        // normally paints into the default framebuffer, but that is its
        // business — whatever is bound now is what gets bound again below.
        let egui_fbo = unsafe { gl.get_parameter_framebuffer(glow::DRAW_FRAMEBUFFER_BINDING) };

        let result =
            surface::ensure_target(gl, &mut self.target, size.0, size.1).and_then(|reallocated| {
                if reallocated {
                    self.rendered_size = None;
                }
                let Some(target) = &self.target else {
                    return Ok(());
                };
                // SAFETY: plain state-setting calls. mpv's render API
                // expects GL state at its defaults on entry (render_gl.h,
                // "OpenGL state"); egui's painter has scissoring and
                // blending enabled and its own program/VAO bound at this
                // point. egui_glow re-establishes all of its own state
                // after every paint callback, so nothing here needs undoing
                // beyond the framebuffer binding.
                unsafe {
                    gl.disable(glow::SCISSOR_TEST);
                    gl.disable(glow::BLEND);
                    gl.use_program(None);
                    gl.bind_vertex_array(None);
                }
                self.render_ctx
                    .render::<()>(target.fbo_name(), size.0, size.1, true)
                    .map_err(PlayerError::from)
            });
        // SAFETY: rebinding the framebuffer that was bound on entry.
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, egui_fbo);
        }

        record_render(started.elapsed());
        match result {
            Ok(()) => {
                self.rendered_size = Some(size);
                self.last_render = started;
                if new_frame {
                    VIDEO_FRAME_COUNT.fetch_add(1, Ordering::Relaxed);
                }
                if shows_current_item && !self.has_frame {
                    self.has_frame = true;
                    if LOGGED_READY.set(()).is_ok() {
                        tracing::info!("player: first picture of a loaded item is on screen");
                    }
                }
            }
            Err(error) => {
                tracing::warn!(%error, "player: mpv render failed");
                if self.rendered_size.is_none() {
                    // The target was just replaced and never filled.
                    self.has_frame = false;
                }
            }
        }
    }
}

/// Bookkeeping after a `render()` call: its cost goes to the frame
/// profiler (`dev_perf`, debug builds), and into a tally that is logged
/// once a minute while video plays.
fn record_render(elapsed: Duration) {
    #[cfg(debug_assertions)]
    koi_perf::add("mpv_render", elapsed);
    // `render()` runs on the UI thread, so its cost comes straight out of
    // the frame budget. With `video-timing-offset=0` it should be a few
    // milliseconds of real GPU work at most; a large share of slow calls
    // means mpv is blocking for display time again (see
    // `PlayerState::new`).
    RENDERS.with_borrow_mut(|tally| {
        let now = Instant::now();
        let since = *tally.since.get_or_insert(now);
        tally.calls += 1;
        if elapsed > SLOW_RENDER {
            tally.slow += 1;
            tally.slowest = tally.slowest.max(elapsed);
        }
        if now.duration_since(since) < RENDER_REPORT_EVERY {
            return;
        }
        if tally.slow > 0 {
            #[allow(clippy::cast_precision_loss, reason = "frame counts")]
            let share = tally.slow as f32 / tally.calls.max(1) as f32;
            let (slow, calls) = (tally.slow, tally.calls);
            let slowest_ms = tally.slowest.as_secs_f32() * 1000.0;
            let over_ms = SLOW_RENDER.as_millis();
            if share >= SLOW_SHARE_WARNS {
                tracing::warn!(
                    slow,
                    calls,
                    slowest_ms,
                    over_ms,
                    "player: many video frames were slow to draw in the last minute"
                );
            } else {
                tracing::debug!(
                    slow,
                    calls,
                    slowest_ms,
                    over_ms,
                    "player: a few video frames were slow to draw in the last minute"
                );
            }
        }
        *tally = RenderTally {
            since: Some(now),
            ..RenderTally::default()
        };
    });
}

/// Runs `f` on the player from inside a GL callback, creating the player
/// first if this is the first time anything has needed it.
fn with_player(gl: &glow::Context, ctx: &egui::Context, f: impl FnOnce(&mut PlayerState)) {
    if INIT_FAILED.get().is_some() {
        return;
    }
    let mut guard = lock_player();
    if guard.is_none() {
        #[cfg(debug_assertions)]
        let _perf = koi_perf::scope("mpv_init");
        match PlayerState::new(gl, ctx) {
            Ok(state) => *guard = Some(PlayerStateCell(state)),
            Err(error) => {
                let _ = INIT_FAILED.set(());
                tracing::error!(%error, "player: GL/mpv init failed, video rendering disabled");
                return;
            }
        }
    }
    if let Some(PlayerStateCell(state)) = guard.as_mut() {
        f(state);
    }
}

/// How to play an item, in mpv's terms (chosen on the
/// detail card) — its tracks and where to start. mpv numbers each kind of
/// track from 1 in the file's order, then the external files it was given
/// after them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayOptions {
    /// `"auto"`, or a track number.
    pub audio: String,
    /// `"auto"`, `"no"`, or a track number.
    pub subtitle: String,
    /// A subtitle file to load beside the video (an external subtitle).
    pub subtitle_file: Option<String>,
    /// Seconds in to start at; `None` from the beginning.
    pub start: Option<String>,
}

impl Default for PlayOptions {
    fn default() -> Self {
        Self {
            audio: "auto".to_owned(),
            subtitle: "auto".to_owned(),
            subtitle_file: None,
            start: None,
        }
    }
}

/// Start loading `url` — a direct Jellyfin stream URL (see
/// `api::Client::direct_stream_url`) — *without* playing it: the stream is
/// left paused and muted until `commit_playback` (or, in a watch-together
/// group, until the group starts). A no-op if `url` is already the loaded
/// item. Returns at once; mpv does the work on its control thread.
pub fn load(url: &str, pick: &PlayOptions) {
    let mut guard = lock_player();
    let Some(PlayerStateCell(state)) = guard.as_mut() else {
        return; // the player doesn't exist yet (no frame has been drawn).
    };
    if state.loaded_url.as_deref() == Some(url) && state.loaded_pick == *pick {
        return;
    }
    state.generation = state.control.next_generation();
    state.control.reset_playback();
    // Where it starts, shown at once: the bar waits there for the stream
    // (a transcode can take seconds to begin) rather than going back to 0.
    if let Some(start) = pick.start.as_deref().and_then(|s| s.parse::<f64>().ok()) {
        state.control.assume_position(start);
    }
    state.control.send(Command::Load {
        generation: state.generation,
        url: url.to_owned(),
        pick: pick.clone(),
    });
    state.loaded_url = Some(url.to_owned());
    state.loaded_pick = pick.clone();
    state.paused = true;
    state.has_frame = false;
    // A delay is for the file it was set on; mpv keeps the property
    // from one file to the next.
    SUB_DELAY.store(0, Ordering::Relaxed);
    state.control.send(Command::SetSubDelay(0.0));
    SHAPE.store(0, Ordering::Relaxed);
    state.control.send(Command::SetShape {
        aspect: SHAPES[0].1,
        panscan: SHAPES[0].2,
    });
}

/// Whether there is an actual picture of the currently loaded item to show
/// — i.e. mpv has announced that item's first frame and it has been
/// rendered. The signal to use for "fade the video in now", rather than a
/// fixed delay.
#[cfg_attr(
    not(debug_assertions),
    allow(dead_code, reason = "used by the dev tools only")
)]
pub fn video_ready() -> bool {
    lock_player()
        .as_ref()
        .is_some_and(|PlayerStateCell(state)| state.loaded_url.is_some() && state.has_frame)
}

/// Commit to actually playing the currently loaded item out loud: unmutes
/// and unpauses. Pairs with `load` (which always leaves things paused and
/// muted) — call this once the user has explicitly pressed Play (or, for
/// the card-grid's zoom-to-fullscreen transition, once that zoom has
/// actually finished).
pub fn commit_playback() {
    let mut guard = lock_player();
    let Some(PlayerStateCell(state)) = guard.as_mut() else {
        return;
    };
    state.control.send(Command::Play {
        generation: state.generation,
        mute: FORCE_MUTE.load(Ordering::Relaxed),
    });
    state.paused = false;
}

/// Stop playback and unload whatever's currently loaded — unlike `pause`,
/// this actually frees the player's one "loaded" slot (`loaded_url` goes
/// back to `None`) instead of leaving the movie sitting there paused.
/// Previously, closing the fullscreen player only switched the screen away
/// while the movie stayed loaded (just paused — confirmed live: a card
/// left paused mid-movie for over a minute of wall-clock time never
/// resumed or changed state on its own) — every detail card's embedded
/// trailer preview was then silently fighting over that same stuck slot,
/// and the close button seemed to do nothing. A no-op if
/// nothing is loaded.
pub fn stop() {
    let mut guard = lock_player();
    let Some(PlayerStateCell(state)) = guard.as_mut() else {
        return;
    };
    if state.loaded_url.is_none() {
        return;
    }
    // A new number even though nothing is being loaded: it is what turns
    // anything still queued for the item being closed into a no-op.
    state.generation = state.control.next_generation();
    state.control.send(Command::Stop);
    state.loaded_url = None;
    state.paused = true;
    state.has_frame = false;
}

/// Debug-only: a standing mute that outlives `commit_playback`. Dev builds
/// switch it on at startup (`KoiApp::new` says why: automated testing
/// shouldn't play real movie audio through the speakers), and a
/// scenario's `mute` step can lift it. Remembered rather than re-applied every frame: while it is
/// set, `commit_playback` starts playback muted instead of unmuting.
#[cfg(debug_assertions)]
pub fn force_mute(mute: bool) {
    FORCE_MUTE.store(mute, Ordering::Relaxed);
    let guard = lock_player();
    let Some(PlayerStateCell(state)) = guard.as_ref() else {
        return; // nothing to apply to yet; `commit_playback` will honor it.
    };
    // Turning the override off must not unmute a paused preload — those
    // stay muted until Play (see `load`).
    if mute || !state.paused {
        state.control.send(Command::SetMute(mute));
    }
}

/// Pauses (`true`) or plays the loaded item — for watch together, which
/// says which, where the controls only toggle.
pub fn set_paused(paused: bool) {
    let mut guard = lock_player();
    let Some(PlayerStateCell(state)) = guard.as_mut() else {
        return;
    };
    if state.loaded_url.is_none() || state.paused == paused {
        return;
    }
    state.paused = paused;
    state.control.send(Command::SetPause {
        generation: state.generation,
        paused,
    });
}

/// Lets the loaded item be heard without starting it — a group's film
/// waits, paused, for the group's start.
pub fn unmute_paused() {
    with_control(|control| control.send(Command::SetMute(FORCE_MUTE.load(Ordering::Relaxed))));
}

/// The number of the last seek that has landed: [`seek`] returns each
/// seek's.
pub fn seek_landed() -> u64 {
    lock_player()
        .as_ref()
        .map_or(0, |PlayerStateCell(state)| state.control.seek_landed())
}

/// Toggle play/pause on the currently loaded item, if any.
pub fn toggle_pause() {
    let mut guard = lock_player();
    let Some(PlayerStateCell(state)) = guard.as_mut() else {
        return;
    };
    if state.loaded_url.is_none() {
        return;
    }
    state.paused = !state.paused;
    state.control.send(Command::SetPause {
        generation: state.generation,
        paused: state.paused,
    });
}

/// Where playback is, and whether it is paused — `None` with nothing
/// loaded.
pub fn playback() -> Option<(Playback, bool)> {
    let guard = lock_player();
    let PlayerStateCell(state) = guard.as_ref()?;
    state.loaded_url.as_ref()?;
    Some((state.control.playback(), state.paused))
}

/// What decodes the picture of what is playing: `Some("d3d11va")` for the
/// hardware decoder by that name, `Some("software")`, or `None` before the
/// first frame.
pub fn decoder() -> Option<String> {
    let guard = lock_player();
    let PlayerStateCell(state) = guard.as_ref()?;
    state.loaded_url.as_ref()?;
    let decoder = state.control.decoder();
    match decoder.as_str() {
        "" => None,
        "no" => Some("software".to_owned()),
        _ => Some(decoder),
    }
}

/// The playback info panel's numbers for what is playing, as mpv last
/// gave them (about once a second while [`want_stats`] is called); `None`
/// with nothing loaded.
pub fn stats() -> Option<Stats> {
    let guard = lock_player();
    let PlayerStateCell(state) = guard.as_ref()?;
    state.loaded_url.as_ref()?;
    Some(state.control.stats())
}

/// Keeps [`stats`] current: call on each frame the playback info panel
/// shows. Once the calls stop, so does the reading.
pub fn want_stats() {
    with_control(Control::want_stats);
}

/// Jumps to `seconds` in. `exact` for a click or a key; a drag along the
/// bar asks for the nearest keyframe, which keeps up with the pointer.
/// Returns the seek's number, which [`seek_landed`] reaches once it has
/// landed (0: nothing loaded).
pub fn seek(seconds: f64, exact: bool) -> u64 {
    let guard = lock_player();
    let Some(PlayerStateCell(state)) = guard.as_ref() else {
        return 0;
    };
    if state.loaded_url.is_none() {
        return 0;
    }
    let seconds = seconds.max(0.0);
    let number = SEEK_NUMBER.fetch_add(1, Ordering::Relaxed) + 1;
    state.control.assume_position(seconds);
    state.control.send(Command::Seek {
        generation: state.generation,
        seconds,
        exact,
        number,
    });
    number
}

/// Numbers the seeks: see [`seek`].
static SEEK_NUMBER: AtomicU64 = AtomicU64::new(0);

/// The furthest the volume goes: above 100 is a boost, with a limiter
/// holding the peaks.
pub const MAX_VOLUME: f64 = 200.0;

/// Sets the volume, 0 to [`MAX_VOLUME`], and unmutes.
pub fn set_volume(volume: f64) {
    with_control(|control| {
        let volume = volume.clamp(0.0, MAX_VOLUME);
        control.note_volume(volume);
        control.send(Command::SetVolume(volume));
        if !FORCE_MUTE.load(Ordering::Relaxed) {
            control.send(Command::SetMute(false));
        }
    });
}

/// The channels the player sends to Windows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Channels {
    /// What the device takes (mpv's `auto-safe`).
    #[default]
    Auto,
    Stereo,
    Surround51,
    Surround71,
}

/// How the sound is sent: its channels and what it passes through.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools, reason = "independent on/off settings")]
pub struct AudioSetup {
    pub channels: Channels,
    /// Films and episodes brought to about the same loudness.
    pub even_loudness: bool,
    /// Loud scenes quieter, quiet ones louder.
    pub night_mode: bool,
    /// Dialogue raised against music and effects when surround is mixed
    /// down to stereo.
    pub clearer_voices: bool,
    /// Dolby and DTS sent as they are, for a receiver to decode. Nothing
    /// else touches that sound then: no filter, no volume, no mix.
    pub passthrough: bool,
    /// How much later the sound plays than the picture, in milliseconds;
    /// below zero, earlier.
    pub delay_ms: i32,
    /// The equalizer's bands at [`EQ_FREQUENCIES`], in dB; all 0 is off.
    pub bands: [i8; EQ_BANDS],
}

/// How many bands the equalizer has.
pub const EQ_BANDS: usize = 6;
/// The equalizer's bands' centres, in Hz: deep bass, bass, low mids,
/// the middle of speech, presence, air.
pub const EQ_FREQUENCIES: [u32; EQ_BANDS] = [60, 150, 400, 1000, 4000, 12000];
/// How far a band goes either way, in dB.
pub const EQ_MOST: i8 = 12;

/// Sets the channels and filters of the sound, for what plays now and
/// after.
pub fn set_audio(setup: AudioSetup) {
    with_control(|control| control.send(Command::SetAudio(setup)));
}

/// A sound output: mpv's name for it, and the name people know it by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioDevice {
    pub name: String,
    pub description: String,
}

/// Plays the sound through the output mpv calls `name`; empty follows the
/// system's default.
pub fn set_audio_device(name: &str) {
    let name = if name.is_empty() { "auto" } else { name };
    with_control(|control| control.send(Command::SetAudioDevice(name.to_owned())));
}

/// Asks mpv for the sound outputs there are; [`audio_devices`] has them
/// once it has answered. The player's mpv is asked, and wakes the UI;
/// before the first video there is none, and the test sound's thread asks
/// an mpv of its own.
pub fn ask_audio_devices() {
    let mut asked = false;
    with_control(|control| {
        control.send(Command::ListAudioDevices);
        asked = true;
    });
    if !asked {
        test_sound::list_outputs();
    }
}

/// The sound outputs, as last asked for with [`ask_audio_devices`]; empty
/// before.
pub fn audio_devices() -> Vec<AudioDevice> {
    let guard = lock_player();
    guard
        .as_ref()
        .map_or_else(test_sound::listed, |PlayerStateCell(state)| {
            state.control.audio_devices()
        })
}

pub fn set_mute(mute: bool) {
    with_control(|control| control.send(Command::SetMute(mute)));
}

pub fn set_speed(speed: f64) {
    with_control(|control| control.send(Command::SetSpeed(speed)));
}

/// How large the subtitles are: mpv's `sub-scale`, 1 its own size. Sent
/// with each load (mpv keeps it from one file to the next).
pub fn set_sub_scale(scale: f64) {
    with_control(|control| control.send(Command::SetSubScale(scale.clamp(0.5, 3.0))));
}

/// How subtitles look. Plain-text ones (SRT, `WebVTT`) always look like
/// this; styled (ASS) ones keep their own look unless `restyle` is set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SubStyle {
    /// The words' colour, `[r, g, b]`.
    pub color: [u8; 3],
    /// What sets them off the picture.
    pub edge: SubEdge,
    /// The outline's, shadow's or box's colour.
    pub edge_color: [u8; 3],
    pub bold: bool,
    /// Styled (ASS) subtitles take this look too, in place of their own
    /// (mpv's `sub-ass-override=force`; signs can lose their styling).
    pub restyle: bool,
}

/// What sets subtitles off the picture, as TV captions name them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubEdge {
    None,
    Outline,
    /// A shadow down and to the right.
    Shadow,
    /// A box behind the words, a little see-through.
    Box,
}

/// Sets how plain-text subtitles look ([`SubStyle`]).
pub fn set_sub_style(style: SubStyle) {
    with_control(|control| control.send(Command::SetSubStyle(style)));
}

/// The subtitle delay last asked for (`sub-delay` in seconds, as `f64`
/// bits; 0.0 is all zero bits), for the controls to show.
static SUB_DELAY: AtomicU64 = AtomicU64::new(0);

/// The furthest the subtitles can be moved either way, in seconds.
const SUB_DELAY_MAX: f64 = 60.0;

/// How late the subtitles show now, in seconds (negative: early).
pub fn sub_delay() -> f64 {
    f64::from_bits(SUB_DELAY.load(Ordering::Relaxed))
}

/// Moves the subtitles `by` seconds later (negative: earlier), in steps
/// kept to a tenth so repeated nudges don't drift in the last digits.
pub fn nudge_sub_delay(by: f64) {
    set_sub_delay(sub_delay() + by);
}

/// Sets the subtitle delay; 0 puts them back in step with the file.
pub fn set_sub_delay(seconds: f64) {
    let delay = ((seconds * 10.0).round() / 10.0).clamp(-SUB_DELAY_MAX, SUB_DELAY_MAX);
    SUB_DELAY.store(delay.to_bits(), Ordering::Relaxed);
    with_control(|control| control.send(Command::SetSubDelay(delay)));
}

/// The shapes the picture can take: its name, mpv's aspect override and
/// panscan. The first is the file's own.
const SHAPES: [(&str, &str, f64); 5] = [
    ("Auto", "-1", 0.0),
    ("16:9", "16:9", 0.0),
    ("4:3", "4:3", 0.0),
    ("21:9", "21:9", 0.0),
    ("Fill", "-1", 1.0),
];

/// Which of [`SHAPES`] is on.
static SHAPE: AtomicUsize = AtomicUsize::new(0);

/// The names of the shapes, in order.
#[must_use]
pub fn shape_names() -> [&'static str; 5] {
    SHAPES.map(|(name, ..)| name)
}

/// Which shape is on, as a place in [`shape_names`].
pub fn shape() -> usize {
    SHAPE.load(Ordering::Relaxed)
}

/// Shows the picture in shape `n` of [`shape_names`]; a number past them
/// is the file's own.
pub fn set_shape(n: usize) {
    let n = if n < SHAPES.len() { n } else { 0 };
    let (_, aspect, panscan) = SHAPES[n];
    SHAPE.store(n, Ordering::Relaxed);
    with_control(|control| control.send(Command::SetShape { aspect, panscan }));
}

/// The subtitles' place last asked for (`sub-pos`, as `f64` bits), so a
/// frame asking for the same again sends nothing.
static SUB_POS: AtomicU64 = AtomicU64::new(0x4059_0000_0000_0000); // 100.0

/// The least change of `sub-pos` worth sending: a tenth of a percent, about
/// a pixel on a 1080-line window.
const SUB_POS_STEP: f64 = 0.1;

/// Moves the subtitles up so their foot is `covered_from_foot` of the
/// window's `height` above the window's foot — above the controls while
/// they show; 0 puts them back. In fractions of a percent (mpv 0.37+ takes
/// them): whole percents moved them in visible jumps of ~9 px.
pub fn lift_subtitles(covered_from_foot: f32, height: f32) {
    let pos = (100.0 * (1.0 - f64::from(covered_from_foot) / f64::from(height.max(1.0))))
        .clamp(0.0, 100.0);
    let was = f64::from_bits(SUB_POS.load(Ordering::Relaxed));
    // The resting place is always sent exactly, so it never stops a hair off.
    if (pos - was).abs() >= SUB_POS_STEP || (pos >= 100.0 && was < 100.0) {
        SUB_POS.store(pos.to_bits(), Ordering::Relaxed);
        with_control(|control| control.send(Command::SetSubPos(pos)));
    }
}

/// Switches the tracks of what is playing, without loading it again.
/// Returns the switch's number, which [`seek_landed`] reaches once mpv has
/// the new tracks (0: nothing loaded).
pub fn set_tracks(pick: &PlayOptions) -> u64 {
    let mut guard = lock_player();
    let Some(PlayerStateCell(state)) = guard.as_mut() else {
        return 0;
    };
    if state.loaded_url.is_none() {
        return 0;
    }
    let number = SEEK_NUMBER.fetch_add(1, Ordering::Relaxed) + 1;
    // Remembered as what is loaded, so a later `load` with the same choice
    // is not taken for a new one.
    state.loaded_pick = PlayOptions {
        start: state.loaded_pick.start.clone(),
        ..pick.clone()
    };
    state.control.send(Command::SetTracks {
        generation: state.generation,
        pick: pick.clone(),
        number,
    });
    number
}

fn with_control(f: impl FnOnce(&Control)) {
    if let Some(PlayerStateCell(state)) = lock_player().as_ref() {
        f(&state.control);
    }
}

/// Draw the player's video surface into `rect`. Draws nothing if nothing is
/// loaded or the loaded item has no picture yet. `alpha` (0.0..=1.0) scales
/// the surface's own opacity, blended over whatever egui has already
/// painted at `rect` — the embedded detail-card preview crossfades the live
/// feed in over the static poster this way.
pub fn paint(ui: &mut egui::Ui, rect: Rect, alpha: f32) {
    let alpha = alpha.clamp(0.0, 1.0);
    let ctx = ui.ctx().clone();
    let cb = egui_glow::CallbackFn::new(move |info, painter| {
        let gl = painter.gl();
        with_player(gl, &ctx, |state| state.present(gl, &info, alpha));
    });
    ui.painter().add(egui::PaintCallback {
        rect,
        callback: std::sync::Arc::new(cb),
    });
    // Keeps the UI drawing at the display's rate for as long as a video
    // surface is on screen. (mpv's update callback alone would wake it once
    // per video frame, which is all correctness needs — a possible later
    // saving for a paused or hidden picture.)
    ui.ctx().request_repaint();
}

/// Call once per UI frame, on every screen, after everything else has been
/// laid out. Two jobs, neither of which draws anything:
///
/// - **Creates the player on the app's very first frame**, when its quarter
///   second (see [`PlayerState::new`]) disappears into startup, instead of
///   on the first frame of the first video — where it was a visible freeze
///   as the first detail card opened.
/// - **Answers mpv when no video surface is on screen.** In the mode this
///   player uses, mpv requires `update()` to be called after each of its
///   update callbacks, and its video thread waits (up to 200ms a frame) for
///   a frame it has handed over to be rendered. `paint` does both while a
///   surface is showing; this does them the rest of the time — e.g. just
///   after the player is closed with a frame still pending. (Measured: with
///   the control calls already off this thread, leaving this out changed no
///   number in the standard scenario. It is here because the API says so
///   and because the cost of being wrong is mpv stalling, not because a
///   measurement demanded it.)
pub fn service(ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    let cb = egui_glow::CallbackFn::new(move |_info, painter| {
        let gl = painter.gl();
        with_player(gl, &ctx, |state| {
            // At whatever size the picture already has: this is not the
            // place to decide a new one. (If `paint` also ran this frame it
            // ran first and there is nothing left to do here.)
            state.pump(gl, state.rendered_size.unwrap_or(UNSEEN_SIZE));
        });
    });
    // A callback needs a non-empty rect to be run at all; one point in the
    // corner is enough, since nothing is drawn through it.
    let corner = ui.ctx().content_rect().min;
    ui.painter().add(egui::PaintCallback {
        rect: Rect::from_min_size(corner, egui::vec2(1.0, 1.0)),
        callback: std::sync::Arc::new(cb),
    });
}
