//! The graphics card's side of a frame (2026-11-26): how long a frame of
//! ours waited for the GPU to start on it, and how long the GPU then took
//! over it — what the processor-side timings can't see, and what a game
//! keeping the GPU busy shows up in (docs/13 L-0025).
//!
//! Two OpenGL timestamp queries per frame: one written as the frame's first
//! drawing reaches the GPU, one as its last does (a paint callback at each
//! end of the frame). Alongside the first, the processor's clock as it
//! hands the frame over. The start minus that is the **wait** (queued
//! behind other programs' work — a game's — and behind the driver's own
//! queue), the end minus the start is the **GPU time** (ours, plus anything
//! that cut in while it ran).
//!
//! **What it costs the frame it measures.** Issuing a query costs nothing;
//! *reading* anything back from the driver (`glGet*`) is a synchronous call
//! — the same kind of stall as the `glGetError` docs/13 L-0020 took out of
//! `egui_glow`. So:
//! - The two clocks are lined up with one `glGetInteger64v(GL_TIMESTAMP)`
//!   at the start and then once every [`CALIBRATE`] — not every frame.
//! - Answers are read in batches, once every [`COLLECT_EVERY`] frames, and
//!   only for frames at least [`LAG`] frames old: one availability check
//!   (on the newest of them), then the results of those already-finished
//!   queries, which return at once. Every other frame reads nothing back.
//!   This leans on timestamp queries finishing in the order they were
//!   issued on one context, as the GPU writes them in order.
//!
//! The UI thread never waits on a query that hasn't finished (ADR-0006).
//! Raw GL calls are `unsafe` in `glow`; their scope is the one ADR-0005
//! gives the glass material, extended to this dev-only module. If the
//! context has no timer queries (OpenGL before 3.3 without
//! `GL_ARB_timer_query`, or OpenGL ES), this measures nothing — the
//! functions would not even be loaded, and calling one would panic.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

use glow::HasContext as _;

/// How many frames' queries may be in flight before the oldest is dropped
/// unanswered (a driver that never answers must not grow this forever).
const IN_FLIGHT: usize = 16;

/// A frame's answers are asked for no sooner than this many frames later,
/// by when they are almost always in.
const LAG: u64 = 3;

/// Answers are collected once in this many frames.
const COLLECT_EVERY: u64 = 4;

/// How often the GPU's clock is lined up with the processor's again.
const CALIBRATE: Duration = Duration::from_secs(5);

/// One frame's queries, waiting for their answers.
#[derive(Clone, Copy)]
struct Pending {
    seq: u64,
    start: glow::Query,
    end: Option<glow::Query>,
    /// The processor's clock as the frame was handed over.
    submitted: Instant,
}

/// The GPU's clock, in nanoseconds, at one moment of the processor's.
#[derive(Clone, Copy)]
struct Calibration {
    at: Instant,
    gpu_nanos: i64,
}

impl Calibration {
    /// `instant` on the GPU's clock.
    fn gpu_time(self, instant: Instant) -> i64 {
        let nanos = |d: Duration| i64::try_from(d.as_nanos()).unwrap_or(i64::MAX);
        if instant >= self.at {
            self.gpu_nanos
                .saturating_add(nanos(instant.duration_since(self.at)))
        } else {
            self.gpu_nanos
                .saturating_sub(nanos(self.at.duration_since(instant)))
        }
    }
}

/// A frame's GPU side, as measured.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Measured {
    pub(crate) seq: u64,
    /// Queued before the GPU started on it.
    pub(crate) wait: Duration,
    /// From the GPU starting on it to finishing it.
    pub(crate) gpu: Duration,
}

/// Whether this context can measure at all.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Support {
    #[default]
    Unknown,
    Yes,
    No,
}

#[derive(Default)]
struct Timer {
    support: Support,
    pending: VecDeque<Pending>,
    spare: Vec<glow::Query>,
    answered: Vec<Measured>,
    calibration: Option<Calibration>,
    /// Timer queries failed once: measure nothing from then on.
    off: bool,
}

thread_local! {
    static TIMER: RefCell<Timer> = RefCell::new(Timer::default());
}

/// Called from the paint callback first in frame `seq`: now and then
/// collects the answers that have come in, and stamps the frame's start.
pub(super) fn frame_started(gl: &glow::Context, seq: u64) {
    TIMER.with_borrow_mut(|timer| {
        if !timer.usable(gl) {
            return;
        }
        if seq.is_multiple_of(COLLECT_EVERY) {
            timer.collect(gl, seq);
        }
        let due = timer
            .calibration
            .is_none_or(|c| c.at.elapsed() >= CALIBRATE);
        if due {
            timer.calibrate(gl);
        }
        let Some(start) = timer.query(gl) else {
            timer.off = true;
            return;
        };
        #[allow(unsafe_code, reason = "dev_perf::gpu: see the module doc (ADR-0005)")]
        // SAFETY: called from an egui_glow paint callback, so `gl` is the
        // current context on this thread; `start` was made by that context,
        // and timer queries exist on it (`usable`). Issuing a query reads
        // nothing back.
        unsafe {
            gl.query_counter(start, glow::TIMESTAMP);
        }
        let submitted = Instant::now();
        if timer.pending.len() >= IN_FLIGHT
            && let Some(dropped) = timer.pending.pop_front()
        {
            timer.recycle(dropped);
        }
        timer.pending.push_back(Pending {
            seq,
            start,
            end: None,
            submitted,
        });
    });
}

/// Called from the paint callback last in frame `seq`: stamps its end.
pub(super) fn frame_ended(gl: &glow::Context, seq: u64) {
    TIMER.with_borrow_mut(|timer| {
        if !timer.usable(gl) {
            return;
        }
        let Some(end) = timer.query(gl) else {
            return;
        };
        let Some(frame) = timer
            .pending
            .iter_mut()
            .find(|frame| frame.seq == seq && frame.end.is_none())
        else {
            timer.spare.push(end);
            return;
        };
        #[allow(unsafe_code, reason = "dev_perf::gpu: see the module doc (ADR-0005)")]
        // SAFETY: as in `frame_started` — the current context, its query.
        unsafe {
            gl.query_counter(end, glow::TIMESTAMP);
        }
        frame.end = Some(end);
    });
}

/// The frames measured since the last call.
pub(super) fn take() -> Vec<Measured> {
    TIMER.with_borrow_mut(|timer| std::mem::take(&mut timer.answered))
}

impl Timer {
    /// Whether to measure: the context has timer queries (looked up once)
    /// and they have not failed.
    fn usable(&mut self, gl: &glow::Context) -> bool {
        if self.support == Support::Unknown {
            let version = gl.version();
            let core = !version.is_embedded && (version.major, version.minor) >= (3, 3);
            let extension = gl.supported_extensions().contains("GL_ARB_timer_query");
            self.support = if core || extension {
                Support::Yes
            } else {
                tracing::info!("frame profiler: no GPU timer queries on this context");
                Support::No
            };
        }
        self.support == Support::Yes && !self.off
    }

    /// Lines the GPU's clock up with the processor's: one synchronous read,
    /// set against the processor's clock halfway through it.
    fn calibrate(&mut self, gl: &glow::Context) {
        let before = Instant::now();
        #[allow(unsafe_code, reason = "dev_perf::gpu: see the module doc (ADR-0005)")]
        // SAFETY: the current context (see `frame_started`), which has
        // timer queries. This read is synchronous — hence only every
        // `CALIBRATE`.
        let gpu_nanos = unsafe { gl.get_parameter_i64(glow::TIMESTAMP) };
        let after = Instant::now();
        self.calibration = Some(Calibration {
            at: before + after.duration_since(before) / 2,
            gpu_nanos,
        });
    }

    fn query(&mut self, gl: &glow::Context) -> Option<glow::Query> {
        if let Some(query) = self.spare.pop() {
            return Some(query);
        }
        #[allow(unsafe_code, reason = "dev_perf::gpu: see the module doc (ADR-0005)")]
        // SAFETY: the current context (see `frame_started`).
        unsafe { gl.create_query() }.ok()
    }

    fn recycle(&mut self, frame: Pending) {
        self.spare.push(frame.start);
        self.spare.extend(frame.end);
    }

    /// Takes in the answers of the frames at least [`LAG`] frames older
    /// than `now`: asks once whether the newest of them is in, and if it
    /// is, reads them all (they finish in order, so all are in).
    fn collect(&mut self, gl: &glow::Context, now: u64) {
        let Some(calibration) = self.calibration else {
            return;
        };
        let old_enough = self
            .pending
            .iter()
            .take_while(|frame| frame.end.is_some() && now.saturating_sub(frame.seq) >= LAG)
            .count();
        let Some(newest_end) = old_enough
            .checked_sub(1)
            .and_then(|last| self.pending.get(last))
            .and_then(|frame| frame.end)
        else {
            return;
        };
        #[allow(unsafe_code, reason = "dev_perf::gpu: see the module doc (ADR-0005)")]
        // SAFETY: the current context's own query; asking whether an answer
        // is ready does not wait for it.
        let ready = unsafe { gl.get_query_parameter_u32(newest_end, glow::QUERY_RESULT_AVAILABLE) };
        if ready == 0 {
            return;
        }
        for _ in 0..old_enough {
            let Some(frame) = self.pending.pop_front() else {
                break;
            };
            let Some(end) = frame.end else {
                self.recycle(frame);
                continue;
            };
            #[allow(unsafe_code, reason = "dev_perf::gpu: see the module doc (ADR-0005)")]
            // SAFETY: as above; these queries were issued before the one
            // just found ready, so their answers are in and reading them
            // does not wait.
            let (started, ended) = unsafe {
                (
                    gl.get_query_parameter_u64(frame.start, glow::QUERY_RESULT),
                    gl.get_query_parameter_u64(end, glow::QUERY_RESULT),
                )
            };
            let started = i64::try_from(started).unwrap_or(i64::MAX);
            let ended = i64::try_from(ended).unwrap_or(i64::MAX);
            let nanos = |from: i64, to: i64| {
                Duration::from_nanos(u64::try_from(to.saturating_sub(from).max(0)).unwrap_or(0))
            };
            self.answered.push(Measured {
                seq: frame.seq,
                wait: nanos(calibration.gpu_time(frame.submitted), started),
                gpu: nanos(started, ended),
            });
            self.recycle(frame);
        }
    }
}
