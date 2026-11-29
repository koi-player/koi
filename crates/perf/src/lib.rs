//! Timing hooks for the frame profiler (the app's `dev_perf`, docs/14 §14.7).
//!
//! The libraries under the app — the UI (`koi-ui`) and the player
//! (`koi-player`) — time their own work with [`scope`] and [`add`], without
//! knowing about the profiler. The app plugs the profiler in once, at start-up,
//! with [`set_sink`]; until then (and in a build without the profiler) a
//! timing goes nowhere and costs a clock read.

use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// Where finished timings go: a named slice of a frame's work, and how long
/// it took.
pub type Sink = fn(&'static str, Duration);

static SINK: OnceLock<Sink> = OnceLock::new();

/// Sends every timing to `sink` from now on. The first call wins.
pub fn set_sink(sink: Sink) {
    let _ = SINK.set(sink);
}

/// Records that the work named `name` took `elapsed`.
pub fn add(name: &'static str, elapsed: Duration) {
    if let Some(sink) = SINK.get() {
        sink(name, elapsed);
    }
}

/// Times the work named `name` until the returned guard is dropped.
#[must_use = "the timing ends when this is dropped"]
pub fn scope(name: &'static str) -> Scope {
    Scope {
        name,
        started: Instant::now(),
    }
}

/// A timing in progress: see [`scope`].
#[derive(Debug)]
pub struct Scope {
    name: &'static str,
    started: Instant,
}

impl Drop for Scope {
    fn drop(&mut self) {
        add(self.name, self.started.elapsed());
    }
}
