//! Debug-only frame profiler: a history of every UI frame, what it spent its
//! time on, and whether it arrived on time — plus the on-screen readout
//! (`overlay.rs`) and a JSON report (`report.rs`) that a person or an agent
//! can read to see *what* made the app stutter, not just that it did.
//! `#![cfg(debug_assertions)]`-gated throughout; never in a release build.
//!
//! A single averaged fps number hides a stall inside one frame and the
//! difference between "slow" and "asleep"; this reports both.
//!
//! # How to read it
//!
//! The app only draws when something asks it to (an animation, video, input)
//! — the same model as `requestAnimationFrame` in a browser — and each draw
//! is paced to the display by vsync. So there are two kinds of frame:
//!
//! - **active**: the previous frame asked for another one straight away. The
//!   gap to it *should* be exactly one display refresh interval. If it is
//!   more than [`LATE_FACTOR`] intervals, the frame is **late** — a visible
//!   hitch — and gets a `jank:` line in the log naming where the time went.
//! - **idle**: nothing asked. The gap is however long the app slept before
//!   something woke it (input, a background task finishing, mpv wanting a
//!   frame drawn). A long gap here is not lag.
//!
//! A plain frames-per-second count mixes the two — an idle app "runs at
//! 0fps". The numbers to trust are `active_fps` and `late_frames`.
//!
//! # Attributing time
//!
//! [`scope`] / [`add`] record a named slice of UI-thread time against the
//! frame being produced. A frame's record carries its gap, the time spent in
//! `App::ui`, and those slices. Slices can nest, so they are not meant to
//! be added up. Whatever no slice
//! covers is egui's own tessellation and painting, the buffer swap (which
//! includes waiting for vsync — so a gap is never "all work"), and the OS.
//! To find out what a new piece of code costs, wrap it in a [`scope`].
//!
//! # Using it
//!
//! - A scenario (`dev_scenario`) drives it: its `segment` steps start named
//!   segments, and every run ends by writing the report (`perf.json`:
//!   overall and per-segment statistics and the worst frames with their
//!   slices) and printing the per-segment table in `summary.txt`.
//! - **F3** cycles the on-screen readout: text + graph → text → off.
//!
//! # When the numbers mean nothing
//!
//! All of this assumes the display paces the app. Sometimes it does not —
//! see [`UNPACED_ABOVE_HZ`] — and then frames arrive as fast as they can be
//! drawn. The report says so (`unpaced_hz`) rather than report every frame
//! as on time or late against an interval that was never in force.

#![cfg(debug_assertions)]

mod gpu;
mod overlay;
pub(crate) mod report;

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use eframe::egui;

/// Frames kept — about 3.8 minutes at 144Hz, more at lower rates.
const HISTORY_CAP: usize = 32_768;
/// How often the one-line `fps` summary is logged.
const LOG_INTERVAL: Duration = Duration::from_millis(500);
/// An active frame is late when its gap exceeds this many refresh intervals.
const LATE_FACTOR: f32 = 1.5;
/// A sustained frame rate above this is not a display's: the frames were
/// not being paced by vsync at all. Seen on the dev machine:
/// the same window, visible and unobscured, ran at ~1,400 frames a second
/// for several launches and at 144.0 a few minutes later, with nothing of
/// ours changed (the compositor decides; what the foreground application
/// on the other monitor is doing appears to matter). With no pacing a
/// "late" frame has no meaning, so the report says so instead of counting.
const UNPACED_ABOVE_HZ: f32 = 400.0;
/// The budget for our own UI-thread work in one frame: about
/// 4ms on the reference machine, half a frame at 144Hz. A late frame
/// that spent more than this in measured work is counted as *ours*; one
/// that did not was late for a reason outside the app's code — the
/// compositor, the GPU being busy with something else, the OS not running
/// this thread — and limits are not applied to those.
const WORK_BUDGET: Duration = Duration::from_millis(4);
/// At most this many `jank:` lines per [`LOG_INTERVAL`], and per minute;
/// the rest are counted in `late_frames` (the overlay, the report, the
/// `fps` line at `debug`) instead of flooding the log — six every half
/// second was most of a dev log.
const MAX_JANK_LOGS_PER_WINDOW: u32 = 6;
const MAX_JANK_LOGS_PER_MINUTE: u32 = 12;

thread_local! {
    /// Slices recorded on this thread since the current frame began.
    /// Thread-local on purpose: only the UI thread's time is the frame's
    /// time, and it keeps recording free of locks.
    // `allow`, not `expect`: on the same Rust release clippy flags these
    // `const { … }` initializers on some machines and not on others, so an
    // expectation fails wherever the lint stays quiet.
    #[allow(
        clippy::missing_const_for_thread_local,
        reason = "already `const { … }`; clippy 1.100 flags it on some machines"
    )]
    static SLICES: RefCell<Vec<Slice>> = const { RefCell::new(Vec::new()) };
    /// When `App::ui` returned for the frame being produced — the start of
    /// the `egui_pre_paint` slice (see [`paint_started`]).
    #[allow(clippy::missing_const_for_thread_local, reason = "as `SLICES`")]
    static UI_ENDED: Cell<Option<Instant>> = const { Cell::new(None) };
    /// Whether this thread is inside `App::ui` right now, and the time
    /// recorded in slices while it was not — the paint callbacks' share of
    /// the frame's work (see [`Frame::work`]).
    #[allow(clippy::missing_const_for_thread_local, reason = "as `SLICES`")]
    static IN_UI: Cell<bool> = const { Cell::new(false) };
    #[allow(clippy::missing_const_for_thread_local, reason = "as `SLICES`")]
    static OUTSIDE_UI: Cell<Duration> = const { Cell::new(Duration::ZERO) };
}

/// Bytes of texture data handed to egui since the last frame closed. Global
/// rather than thread-local so a texture registered from any thread counts.
static TEXTURE_BYTES: AtomicU64 = AtomicU64::new(0);

/// Note that `bytes` of pixel data were handed to egui as a new texture.
/// egui uploads it to the GPU in its paint step — on the UI thread — so
/// this is UI-thread work even when the image was decoded elsewhere.
pub(crate) fn texture_registered(bytes: usize) {
    TEXTURE_BYTES.fetch_add(bytes as u64, Ordering::Relaxed);
}

/// Called from a paint callback placed first in the frame: records, as the
/// `egui_pre_paint` slice, the time since `App::ui` returned. That stretch
/// is egui's own work before any of ours is painted — turning the frame's
/// shapes into triangles and uploading new or changed textures (new images,
/// and the font atlas whenever text needs glyphs it hasn't drawn before).
fn paint_started() {
    if let Some(ended) = UI_ENDED.take() {
        add("egui_pre_paint", ended.elapsed());
    }
}

/// Time attributed to one named piece of work within one frame.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Slice {
    pub(crate) name: &'static str,
    pub(crate) total: Duration,
    /// The longest single call, when the work ran more than once.
    pub(crate) max: Duration,
    pub(crate) calls: u32,
}

/// Collects the timings the libraries report: the UI and the player through
/// `koi_perf`, the glass through its own hook (it lives in another
/// repository and knows nothing of Koi's).
pub(crate) fn listen() {
    koi_perf::set_sink(add);
    koi_glass::timing::set_sink(add);
}

/// Record `elapsed` against `name` for the frame currently being produced.
/// Only meaningful on the UI thread (including inside paint callbacks).
pub(crate) fn add(name: &'static str, elapsed: Duration) {
    if !IN_UI.get() {
        // A paint callback's slice. None of these nest in one another, so
        // their sum is that part of the frame's work.
        OUTSIDE_UI.set(OUTSIDE_UI.get() + elapsed);
    }
    SLICES.with_borrow_mut(|slices| {
        if let Some(slice) = slices.iter_mut().find(|s| s.name == name) {
            slice.total += elapsed;
            slice.max = slice.max.max(elapsed);
            slice.calls += 1;
        } else {
            slices.push(Slice {
                name,
                total: elapsed,
                max: elapsed,
                calls: 1,
            });
        }
    });
}

/// Times everything until the returned guard is dropped, as [`add`] would.
#[must_use = "the slice ends when this guard is dropped"]
pub(crate) fn scope(name: &'static str) -> Scope {
    Scope {
        name,
        started: Instant::now(),
    }
}

pub(crate) struct Scope {
    name: &'static str,
    started: Instant,
}

impl Drop for Scope {
    fn drop(&mut self) {
        add(self.name, self.started.elapsed());
    }
}

/// One finished frame.
#[derive(Clone, Debug)]
pub(crate) struct Frame {
    /// Running number since launch (not reset by `perf_reset`).
    pub(crate) seq: u64,
    /// When the frame began, relative to launch and as wall-clock time (to
    /// line a frame up with `koi.log` or a test driver's own clock).
    pub(crate) at: Duration,
    pub(crate) unix_ms: u64,
    /// From this frame beginning to the next one beginning.
    pub(crate) gap: Duration,
    /// Time inside `App::ui`.
    pub(crate) ui: Duration,
    /// All the UI-thread work this frame that the profiler measured:
    /// `App::ui` plus every slice recorded after it (egui's pre-paint step
    /// and the paint callbacks — mpv's render among them). What is left of
    /// the gap is egui's own painting, the buffer swap with its wait for
    /// vsync, and time this thread was not running at all.
    pub(crate) work: Duration,
    /// This frame asked for the next one immediately, so `gap` should have
    /// been one refresh interval.
    pub(crate) active: bool,
    pub(crate) late: bool,
    /// Texture data registered with egui during this frame (see
    /// [`texture_registered`]), in bytes.
    pub(crate) texture_bytes: u64,
    pub(crate) slices: Vec<Slice>,
    /// The GPU's side (see `gpu`), once it has answered: how long it took
    /// over the frame, and how long the frame waited for it to start.
    pub(crate) gpu: Option<Duration>,
    pub(crate) gpu_wait: Option<Duration>,
}

impl Frame {
    /// Whether this late frame's own measured work was over budget — i.e.
    /// whether it is the app's doing (see [`WORK_BUDGET`]).
    pub(crate) fn over_budget(&self) -> bool {
        self.work > WORK_BUDGET
    }
}

/// A named point in the history; the frames up to the next mark form a
/// segment in the report.
pub(crate) struct Mark {
    pub(crate) label: String,
    pub(crate) seq: u64,
}

/// The frame currently being produced.
struct OpenFrame {
    began: Instant,
    unix_ms: u64,
    ui: Duration,
    /// Whether, by the end of its own `App::ui`, this frame had asked egui
    /// for another one.
    asked_for_next: bool,
}

/// Works out the display's refresh interval from the frames themselves.
///
/// With vsync, a run of consecutive active frames cannot span less time than
/// the same number of refresh intervals, however much the individual gaps
/// jitter (measured here: they alternate around the interval, e.g. 5ms then
/// 9ms at 144Hz). So the *average* gap over an unbroken run is the interval
/// when the app keeps up and longer when it doesn't — and the smallest such
/// average ever seen is the display's. (An earlier version took the fast end
/// of individual gaps instead and "found" a 200Hz display on a 144Hz one.)
/// `KOI_DEV_REFRESH_HZ` overrides it.
struct Refresh {
    run_frames: u32,
    run_total_ms: f32,
    best_ms: Option<f32>,
    forced_ms: Option<f32>,
}

impl Refresh {
    /// Consecutive active frames averaged for one estimate.
    const RUN: u32 = 64;
    const FALLBACK_MS: f32 = 1000.0 / 60.0;

    fn new() -> Self {
        let forced_ms = std::env::var("KOI_DEV_REFRESH_HZ")
            .ok()
            .and_then(|hz| hz.trim().parse::<f32>().ok())
            .filter(|hz| *hz > 1.0)
            .map(|hz| 1000.0 / hz);
        Self {
            run_frames: 0,
            run_total_ms: 0.0,
            best_ms: None,
            forced_ms,
        }
    }

    /// Feed every finished frame, in order.
    fn observe(&mut self, gap_ms: f32, active: bool) {
        // An idle frame, or a gap beyond any plausible display interval
        // (below 20Hz), breaks the run: start counting again.
        if !active || gap_ms > 50.0 {
            self.run_frames = 0;
            self.run_total_ms = 0.0;
            return;
        }
        self.run_frames += 1;
        self.run_total_ms += gap_ms;
        if self.run_frames < Self::RUN {
            return;
        }
        #[allow(clippy::cast_precision_loss, reason = "RUN is a small constant")]
        let average = self.run_total_ms / Self::RUN as f32;
        self.best_ms = Some(self.best_ms.map_or(average, |best| best.min(average)));
        self.run_frames = 0;
        self.run_total_ms = 0.0;
    }

    fn interval_ms(&self) -> f32 {
        self.forced_ms.or(self.best_ms).unwrap_or(Self::FALLBACK_MS)
    }

    /// Whether [`Self::interval_ms`] is measured/forced rather than the
    /// 60Hz assumption used until enough frames have been seen.
    fn known(&self) -> bool {
        self.forced_ms.is_some() || self.best_ms.is_some()
    }

    /// The fastest sustained rate actually measured, if it is one no
    /// display runs at: a stretch of frames came faster than any display
    /// refreshes, so nothing was pacing them (see [`UNPACED_ABOVE_HZ`]).
    fn unpaced_hz(&self) -> Option<f32> {
        self.best_ms
            .map(|ms| 1000.0 / ms)
            .filter(|hz| *hz > UNPACED_ABOVE_HZ)
    }
}

/// Running totals for the current [`LOG_INTERVAL`], and the last finished
/// one's figures (what the overlay shows, so the numbers hold still long
/// enough to read).
#[derive(Default)]
struct Window {
    started: Option<Instant>,
    frames: u32,
    active_frames: u32,
    active_time: Duration,
    late_frames: u32,
    worst_active_gap: Duration,
    render_calls: u32,
    render_total: Duration,
    render_max: Duration,
    video_frames_at_start: u64,
    jank_logged: u32,
    /// The GPU's side of the frames measured in this window (see `gpu`).
    gpu_frames: u32,
    gpu_total: Duration,
    gpu_max: Duration,
    wait_total: Duration,
    wait_max: Duration,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Readout {
    pub(crate) fps: f32,
    pub(crate) active_fps: f32,
    /// Share of the window spent in active frames (0..=1); low means idle.
    pub(crate) active_share: f32,
    pub(crate) video_fps: f32,
    pub(crate) render_avg_ms: f32,
    /// The GPU's side of a frame, averaged and at its worst: how long it
    /// took over one, and how long one waited for it to start (`gpu`).
    /// `None` when nothing was measured (idle, or no timer queries).
    pub(crate) gpu: Option<GpuReadout>,
}

/// The GPU readout, all in milliseconds: how long a frame kept it busy and
/// how long a frame waited for it to start, averaged and at worst.
#[derive(Clone, Copy, Default)]
pub(crate) struct GpuReadout {
    pub(crate) busy_avg: f32,
    pub(crate) busy_max: f32,
    pub(crate) wait_avg: f32,
    pub(crate) wait_max: f32,
}

/// What the on-screen readout shows (F3 cycles it); remembered by the dev
/// menu's settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum OverlayMode {
    #[default]
    Graph,
    Text,
    Off,
}

/// Where the readout is and what it shows — what is remembered of it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct OverlayLayout {
    pub(crate) mode: OverlayMode,
    /// Its top-right corner, once it has been dragged somewhere; the
    /// window's top right otherwise.
    pub(crate) at: Option<egui::Pos2>,
}

/// Lives on `KoiApp` for the whole run.
pub(crate) struct Perf {
    launched: Instant,
    next_seq: u64,
    history: VecDeque<Frame>,
    marks: Vec<Mark>,
    open: Option<OpenFrame>,
    refresh: Refresh,
    window: Window,
    readout: Readout,
    overlay: OverlayMode,
    overlay_at: Option<egui::Pos2>,
    /// `jank:` lines written in the current minute, and when it began.
    jank_minute: (Option<Instant>, u32),
}

impl Default for Perf {
    fn default() -> Self {
        Self {
            launched: Instant::now(),
            next_seq: 0,
            history: VecDeque::new(),
            marks: Vec::new(),
            open: None,
            refresh: Refresh::new(),
            window: Window::default(),
            readout: Readout::default(),
            overlay: OverlayMode::Graph,
            overlay_at: None,
            jank_minute: (None, 0),
        }
    }
}

fn ms(d: Duration) -> f32 {
    d.as_secs_f32() * 1000.0
}

impl Perf {
    /// What the readout shows and where.
    pub(crate) fn overlay_layout(&self) -> OverlayLayout {
        OverlayLayout {
            mode: self.overlay,
            at: self.overlay_at,
        }
    }

    pub(crate) fn set_overlay_layout(&mut self, layout: OverlayLayout) {
        self.overlay = layout.mode;
        self.overlay_at = layout.at;
    }

    /// Call first thing in `App::ui`. Closes the previous frame's record
    /// (its gap is only known now) and opens this one's.
    pub(crate) fn begin_frame(&mut self, ui: &egui::Ui) {
        let ctx = ui.ctx();
        // egui can run `App::ui` more than once for a single displayed frame
        // (a "discarded" layout pass); only the first pass starts a frame.
        if ctx.current_pass_index() > 0 {
            return;
        }
        let now = Instant::now();
        if let Some(open) = self.open.take() {
            // Active means the frame being closed asked, itself, for this
            // one to follow immediately. Both halves are needed: egui's "an
            // immediate repaint was requested last pass" is also true when
            // another thread woke a sleeping app (a command arriving, mpv
            // wanting a frame drawn) — and then the gap is however long the
            // app slept, not a late frame; while "this frame asked for
            // another" alone also covers delayed requests such as a blinking
            // text cursor.
            let active = open.asked_for_next && ctx.requested_repaint_last_pass();
            self.close_frame(&open, now, active);
        }
        IN_UI.set(true);
        self.open = Some(OpenFrame {
            began: now,
            unix_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .ok()
                .and_then(|d| u64::try_from(d.as_millis()).ok())
                .unwrap_or(0),
            ui: Duration::ZERO,
            asked_for_next: false,
        });
        if ctx.input(|i| i.key_pressed(egui::Key::F3)) {
            self.overlay = match self.overlay {
                OverlayMode::Graph => OverlayMode::Text,
                OverlayMode::Text => OverlayMode::Off,
                OverlayMode::Off => OverlayMode::Graph,
            };
        }
        self.log_window_if_due(now);

        // The GPU's answers for frames gone by (they come a frame or two
        // late).
        self.take_gpu();

        // First thing added to the frame, so it is the first thing painted:
        // see `paint_started`, and the GPU's start stamp (`gpu`). One point
        // in the corner; it draws nothing.
        let seq = self.next_seq;
        ui.painter().add(egui::PaintCallback {
            rect: egui::Rect::from_min_size(ctx.content_rect().min, egui::vec2(1.0, 1.0)),
            callback: std::sync::Arc::new(egui_glow::CallbackFn::new(move |_, painter| {
                paint_started();
                gpu::frame_started(painter.gl(), seq);
            })),
        });
    }

    /// Notes the GPU's side of the frames it has answered for: on each
    /// frame in the history, and in the current window's totals.
    fn take_gpu(&mut self) {
        for measured in gpu::take() {
            if let Some(frame) = self
                .history
                .iter_mut()
                .rev()
                .find(|f| f.seq == measured.seq)
            {
                frame.gpu = Some(measured.gpu);
                frame.gpu_wait = Some(measured.wait);
            }
            let window = &mut self.window;
            window.gpu_frames += 1;
            window.gpu_total += measured.gpu;
            window.gpu_max = window.gpu_max.max(measured.gpu);
            window.wait_total += measured.wait;
            window.wait_max = window.wait_max.max(measured.wait);
        }
    }

    /// Call last thing in `App::ui`: draws the readout and notes how long
    /// the UI pass took.
    pub(crate) fn end_ui(&mut self, ctx: &egui::Context) {
        if self.overlay != OverlayMode::Off
            && !crate::dev_chrome::hidden()
            && let Some(moved) = overlay::show(ctx, self, self.overlay == OverlayMode::Graph)
        {
            self.overlay_at = Some(moved);
        }
        // The readout shows the last finished half-second. Once the app goes
        // quiet nothing would redraw it, and it would sit there claiming the
        // frame rate of a moment ago — so while it is still showing activity,
        // come back after the current half-second to let it say "idle".
        if self.overlay != OverlayMode::Off && self.readout.active_share >= 0.5 {
            ctx.request_repaint_after(LOG_INTERVAL + Duration::from_millis(20));
        }
        if let Some(open) = &mut self.open {
            open.ui = open.began.elapsed();
            open.asked_for_next = ctx.has_requested_repaint();
        }
        // Last thing painted, on the topmost layer: the GPU's end stamp.
        let seq = self.next_seq;
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Debug,
            egui::Id::unique("dev_perf_gpu_end"),
        ))
        .add(egui::PaintCallback {
            rect: egui::Rect::from_min_size(ctx.content_rect().min, egui::vec2(1.0, 1.0)),
            callback: std::sync::Arc::new(egui_glow::CallbackFn::new(move |_, painter| {
                gpu::frame_ended(painter.gl(), seq);
            })),
        });
        UI_ENDED.set(Some(Instant::now()));
        IN_UI.set(false);
    }

    fn close_frame(&mut self, open: &OpenFrame, now: Instant, active: bool) {
        let gap = now.duration_since(open.began);
        let slices = SLICES.with_borrow_mut(std::mem::take);
        let texture_bytes = TEXTURE_BYTES.swap(0, Ordering::Relaxed);
        let work = open.ui + OUTSIDE_UI.take();
        self.refresh.observe(ms(gap), active);
        let interval_ms = self.refresh.interval_ms();
        let late = active && ms(gap) > interval_ms * LATE_FACTOR;

        let window = &mut self.window;
        window.frames += 1;
        if active {
            window.active_frames += 1;
            window.active_time += gap;
            window.worst_active_gap = window.worst_active_gap.max(gap);
        }
        if let Some(render) = slices.iter().find(|s| s.name == "mpv_render") {
            window.render_calls += render.calls;
            window.render_total += render.total;
            window.render_max = window.render_max.max(render.max);
        }
        if late {
            window.late_frames += 1;
            let (minute, logged) = &mut self.jank_minute;
            if minute.is_none_or(|began| began.elapsed() >= Duration::from_mins(1)) {
                *minute = Some(Instant::now());
                *logged = 0;
            }
            if window.jank_logged < MAX_JANK_LOGS_PER_WINDOW && *logged < MAX_JANK_LOGS_PER_MINUTE {
                window.jank_logged += 1;
                *logged += 1;
                tracing::warn!(
                    gap_ms = ms(gap),
                    expected_ms = interval_ms,
                    ui_ms = ms(open.ui),
                    work_ms = ms(work),
                    texture_kb = texture_bytes / 1024,
                    slices = %report::describe_slices(&slices),
                    "jank: late frame"
                );
            }
        }

        if self.history.len() == HISTORY_CAP {
            self.history.pop_front();
        }
        self.history.push_back(Frame {
            seq: self.next_seq,
            at: open.began.duration_since(self.launched),
            unix_ms: open.unix_ms,
            gap,
            ui: open.ui,
            work,
            active,
            late,
            texture_bytes,
            slices,
            gpu: None,
            gpu_wait: None,
        });
        self.next_seq += 1;
    }

    /// The half-second `fps` log line. Field by field:
    /// `app_fps` — every frame drawn, idle ones included (so near 0 when
    /// the app is asleep; see the module doc); `active_fps` — frames per second
    /// over the time the app was actually trying to draw; `late_frames` and
    /// `frame_ms_max` — hitches among those, and the longest gap; `mpv_fps`
    /// — new video frames; `render_*` — what mpv's `render()` calls cost
    /// the UI thread.
    fn log_window_if_due(&mut self, now: Instant) {
        let started = *self.window.started.get_or_insert(now);
        let elapsed = now.duration_since(started);
        if elapsed < LOG_INTERVAL {
            return;
        }
        let video_frames = crate::player::rendered_frame_count();
        let w = &self.window;
        let secs = elapsed.as_secs_f32();
        #[allow(
            clippy::cast_precision_loss,
            reason = "frame counts over half a second are tiny"
        )]
        let readout = Readout {
            fps: w.frames as f32 / secs,
            active_fps: if w.active_time.is_zero() {
                0.0
            } else {
                w.active_frames as f32 / w.active_time.as_secs_f32()
            },
            active_share: (w.active_time.as_secs_f32() / secs).min(1.0),
            video_fps: video_frames.saturating_sub(w.video_frames_at_start) as f32 / secs,
            render_avg_ms: if w.render_calls == 0 {
                0.0
            } else {
                ms(w.render_total) / w.render_calls as f32
            },
            gpu: (w.gpu_frames > 0).then(|| GpuReadout {
                busy_avg: ms(w.gpu_total) / w.gpu_frames as f32,
                busy_max: ms(w.gpu_max),
                wait_avg: ms(w.wait_total) / w.gpu_frames as f32,
                wait_max: ms(w.wait_max),
            }),
        };
        let gpu = readout.gpu.unwrap_or_default();
        // Twice a second while drawing: `RUST_LOG=koi::dev_perf=debug` for
        // it; the overlay and the report have the same numbers.
        tracing::debug!(
            app_fps = readout.fps,
            active_fps = readout.active_fps,
            mpv_fps = readout.video_fps,
            late_frames = w.late_frames,
            frame_ms_max = ms(w.worst_active_gap),
            render_calls = w.render_calls,
            render_ms_avg = readout.render_avg_ms,
            render_ms_max = ms(w.render_max),
            gpu_ms_avg = gpu.busy_avg,
            gpu_ms_max = gpu.busy_max,
            gpu_wait_ms_avg = gpu.wait_avg,
            gpu_wait_ms_max = gpu.wait_max,
            "fps"
        );
        self.readout = readout;
        self.window = Window {
            started: Some(now),
            video_frames_at_start: video_frames,
            ..Window::default()
        };
    }

    /// Start a named segment at the current frame.
    pub(crate) fn mark(&mut self, label: &str) {
        tracing::info!(label, seq = self.next_seq, "perf: mark");
        self.marks.push(Mark {
            label: label.to_owned(),
            seq: self.next_seq,
        });
    }

    /// The JSON report (see `report.rs`), ready to be written somewhere —
    /// by another thread: this one built it, and that is all it does.
    /// `full` includes every frame in the history.
    pub(crate) fn report_json(&self, full: bool) -> Option<Vec<u8>> {
        let _scope = scope("perf_dump");
        tracing::info!(frames = self.history.len(), "perf: building report");
        report::json(self, full)
            .inspect_err(|error| tracing::error!(%error, "perf: couldn't build the report"))
            .ok()
    }

    /// The report's headline figures: per-segment statistics and the worst
    /// frames, as plain data.
    pub(crate) fn summary(&self) -> report::Summary {
        report::summary(self)
    }
}
