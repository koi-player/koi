//! Whether Windows' spatial sound (Dolby Atmos for Headphones, Windows
//! Sonic, DTS Headphone:X) is on for the output the player uses.
//!
//! With it on, Windows tells the player the output takes 7.1, so a film's
//! centre channel (its voices) goes out on its own, and a Discord screen
//! share of the player loses it: viewers hear footsteps and music, no
//! voices. Stereo from the player has the voices in left and right and
//! comes through. Settings → Audio says so while it is on.
//!
//! Asking Windows waits on its audio service, so a thread of its own asks,
//! at the start and again whenever the output (the one chosen in Settings,
//! or the default) or its spatial sound changes, and publishes the answer
//! in an atomic the UI reads.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use eframe::egui;

#[cfg(windows)]
mod win;

/// Whether spatial sound is on for the player's output; off until known.
/// Which format doesn't matter: each loses the voices the same way.
static ON: AtomicBool = AtomicBool::new(false);

/// Starts watching, once for the process; Settings is repainted on a change.
pub(crate) fn watch(ctx: &egui::Context) {
    #[cfg(windows)]
    win::start(ctx.clone());
    #[cfg(not(windows))]
    let _ = ctx;
}

/// The output the player is set to, by mpv's name (empty: the system's
/// default): the one asked about, since the warning is about what the
/// player plays through.
static OUTPUT: Mutex<String> = Mutex::new(String::new());

/// Asks about `output` (mpv's name for it, empty for the system's
/// default) from now on.
pub(crate) fn follow(output: &str) {
    let mut kept = OUTPUT.lock().unwrap_or_else(PoisonError::into_inner);
    if *kept == output {
        return;
    }
    output.clone_into(&mut kept);
    drop(kept);
    #[cfg(windows)]
    win::nudge();
}

/// The output asked about: mpv's name for it, or empty for the default.
#[cfg_attr(not(windows), allow(dead_code, reason = "only Windows asks"))]
fn output() -> String {
    OUTPUT
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// Whether spatial sound is on for the player's output; false when it is
/// off, or not known (yet).
pub(crate) fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Publishes what was found. Whether it changed.
#[cfg_attr(not(windows), allow(dead_code, reason = "only Windows asks"))]
fn publish(on: bool) -> bool {
    ON.swap(on, Ordering::Relaxed) != on
}
