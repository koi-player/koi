//! Which thread is the UI thread, and a tripwire for work that must never
//! run on it.
//!
//! The rule (ADR-0006, docs/06 §6.4): **the UI thread never waits on
//! anything** — not the network, the disk, the OS, a subprocess, another
//! library's synchronous API, or a lock some other thread holds while it
//! works. A frame is ~7ms at 144Hz; one wait is a visible freeze.
//!
//! A rule in a document was not enough — it was already written down while
//! the player broke it three different ways (docs/13 L-0009, L-0010). So
//! every function that *can* wait starts with [`must_not_block`], which
//! reports it the moment such a function is reached from the UI thread.

use std::sync::OnceLock;
use std::thread::ThreadId;

static UI_THREAD: OnceLock<ThreadId> = OnceLock::new();

/// The functions caught blocking on the UI thread so far (each named once),
/// and how many times in all — see [`violations`].
#[cfg(debug_assertions)]
static BROKEN: std::sync::Mutex<(u32, Vec<&'static str>)> = std::sync::Mutex::new((0, Vec::new()));

/// Declare the calling thread to be the UI thread. Called at the start of
/// every frame (only the first call does anything), so the rule applies
/// from the first frame on; one-time setup before that — reading the config
/// in `main`, say — is not a frame anyone is waiting on.
pub(crate) fn claim() {
    let _ = UI_THREAD.set(std::thread::current().id());
}

/// Whether the calling thread is the one that draws the UI.
#[cfg_attr(
    not(debug_assertions),
    allow(dead_code, reason = "used by the dev tools only")
)]
pub(crate) fn is_ui_thread() -> bool {
    UI_THREAD
        .get()
        .is_some_and(|ui| *ui == std::thread::current().id())
}

/// Put this first in any function that can wait (see the module doc), with
/// a few words saying what it does. Reached from the UI thread, it logs an
/// error naming the function and its caller — once per function, so one
/// mistake doesn't flood the log. Debug builds only; free in release.
///
/// It reports rather than panics: a frozen frame is a bug, not a reason to
/// take the app down mid-session. Every scenario (`dev_scenario`) checks the
/// count and fails if there are more than it allows — none, by default.
#[track_caller]
pub(crate) fn must_not_block(what: &'static str) {
    #[cfg(debug_assertions)]
    if is_ui_thread() {
        let mut broken = BROKEN
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        broken.0 += 1;
        if !broken.1.contains(&what) {
            broken.1.push(what);
            tracing::error!(
                what,
                caller = %std::panic::Location::caller(),
                "UI-thread rule broken: work that can block ran on the UI thread (ADR-0006)"
            );
        }
    }
    #[cfg(not(debug_assertions))]
    let _ = what;
}

/// How many times blocking work has run on the UI thread since launch, and
/// in which functions.
#[cfg(debug_assertions)]
pub(crate) fn violations() -> (u32, Vec<&'static str>) {
    BROKEN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One test, not two: the UI thread can be claimed once per process,
    /// and tests share one.
    #[test]
    fn only_the_claiming_thread_is_the_ui_thread_and_only_there_is_blocking_counted() {
        #[cfg(debug_assertions)]
        fn blocking_counted() -> u32 {
            let before = violations().0;
            must_not_block("ui_thread test: pretending to block");
            violations().0 - before
        }
        #[cfg(not(debug_assertions))]
        fn blocking_counted() -> u32 {
            u32::from(is_ui_thread()) // nothing is counted in a release build
        }

        // Claim from a thread of our own rather than whichever test thread
        // happens to run this.
        let on_ui = std::thread::spawn(|| {
            claim();
            (is_ui_thread(), blocking_counted())
        })
        .join()
        .unwrap();
        let on_other = std::thread::spawn(|| (is_ui_thread(), blocking_counted()))
            .join()
            .unwrap();

        assert_eq!(on_ui, (true, 1));
        assert_eq!(on_other, (false, 0));
    }
}
