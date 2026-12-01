//! Keeping the computer awake while something plays: Windows goes to sleep,
//! and the screen goes dark, after a while without a key or the mouse, and
//! watching a film is neither. Asked every frame ([`set`]); only a change
//! is told to the system.
//!
//! On Windows: `SetThreadExecutionState`, which holds for the thread that
//! asks (the UI thread, always) until it asks again or ends. Elsewhere
//! nothing is done yet (the packages for those are not made, docs/10 §10.4).

use std::sync::atomic::{AtomicU8, Ordering};

/// What was last asked: bit 0 the system, bit 1 the display.
static ASKED: AtomicU8 = AtomicU8::new(0);

/// Keeps the system from sleeping while `system` (something plays), and the
/// screen from going dark while `screen` (it has a picture). Both false
/// lets the computer do as its settings say. Call from the UI thread.
pub fn set(system: bool, screen: bool) {
    let wanted = u8::from(system) | (u8::from(screen) << 1);
    if ASKED.swap(wanted, Ordering::Relaxed) == wanted {
        return;
    }
    apply(system, screen);
    tracing::debug!(system, screen, "player: keep awake");
}

#[cfg(windows)]
#[allow(
    unsafe_code,
    reason = "one OS call that takes flags and returns the old ones"
)]
fn apply(system: bool, display: bool) {
    use windows_sys::Win32::System::Power::{
        ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState,
    };
    let mut flags = ES_CONTINUOUS;
    if system {
        flags |= ES_SYSTEM_REQUIRED;
    }
    if display {
        flags |= ES_DISPLAY_REQUIRED;
    }
    // SAFETY: takes only a set of flags; it has no pointers and no failure
    // that matters (0 means the state was not changed, and the next change
    // asks again).
    let before = unsafe { SetThreadExecutionState(flags) };
    if before == 0 {
        tracing::warn!("player: the system would not keep awake");
    }
}

#[cfg(not(windows))]
fn apply(_system: bool, _display: bool) {}
