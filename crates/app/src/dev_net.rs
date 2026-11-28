//! A bad connection on purpose, for trying watch together (owner,
//! 2026-11-28): the dev menu (F1) sets how long this window's watch-together
//! traffic with the server is held up, how much of it is lost, and can make
//! the player stall. Everything is off unless the dev menu sets it — a
//! release build has no way to — and it is per window (per process).
//!
//! Where it acts: SyncPlay messages from the server (`server_events.rs`),
//! SyncPlay requests to it (`app/group.rs`), the clock samples (half the
//! delay each way), and the group driver's view of the player
//! (`together/driver.rs`).

use std::hash::{BuildHasher as _, Hasher as _};
use std::sync::atomic::{AtomicI64, AtomicU32, Ordering};
use std::time::Duration;

static DELAY_MS: AtomicU32 = AtomicU32::new(0);
static DROP_PERCENT: AtomicU32 = AtomicU32::new(0);
/// Until when (Unix ms) the player is stalled.
static STALL_UNTIL: AtomicI64 = AtomicI64::new(0);
/// Until when (Unix ms) the live connection is down.
static DOWN_UNTIL: AtomicI64 = AtomicI64::new(0);

/// Whether the live connection is down on purpose now: it is closed, and
/// not opened again until this ends — a dropped connection, which is not
/// leaving the group (owner, 2026-11-28).
pub(crate) fn connection_down() -> bool {
    crate::together::clock::now_ms() < DOWN_UNTIL.load(Ordering::Relaxed)
}

/// The live connection drops for `ms` from now.
#[cfg(debug_assertions)]
pub(crate) fn drop_connection_for(ms: i64) {
    DOWN_UNTIL.store(crate::together::clock::now_ms() + ms, Ordering::Relaxed);
}

/// How long each message or request is held up.
pub(crate) fn delay() -> Duration {
    Duration::from_millis(u64::from(DELAY_MS.load(Ordering::Relaxed)))
}

/// Whether this message or request is lost.
pub(crate) fn dropped() -> bool {
    let percent = DROP_PERCENT.load(Ordering::Relaxed);
    if percent == 0 {
        return false;
    }
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    hasher.write_u64(crate::together::clock::now_ms().unsigned_abs());
    hasher.finish() % 100 < u64::from(percent)
}

/// Whether the player is stalled on purpose now.
pub(crate) fn stalled() -> bool {
    crate::together::clock::now_ms() < STALL_UNTIL.load(Ordering::Relaxed)
}

/// The dev menu's settings.
#[cfg(debug_assertions)]
pub(crate) fn set(delay_ms: u32, drop_percent: u32) {
    DELAY_MS.store(delay_ms, Ordering::Relaxed);
    DROP_PERCENT.store(drop_percent.min(100), Ordering::Relaxed);
}

/// The player stalls for `ms` from now.
#[cfg(debug_assertions)]
pub(crate) fn stall_for(ms: i64) {
    STALL_UNTIL.store(crate::together::clock::now_ms() + ms, Ordering::Relaxed);
}

#[cfg(debug_assertions)]
pub(crate) fn settings() -> (u32, u32) {
    (
        DELAY_MS.load(Ordering::Relaxed),
        DROP_PERCENT.load(Ordering::Relaxed),
    )
}
