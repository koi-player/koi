//! Whether the dev-only on-screen extras are drawn: the frame profiler's
//! readout (`dev_perf`) and the glass tuning panel (`dev_glass_panel`).
//! They are for a person at the keyboard; a screenshot that is going to be
//! compared with a stored one, or shown as "what the app looks like", must
//! not have them in it. Off in tests, and for a scenario that asks
//! (`dev_scenario`); on otherwise.

#![cfg(debug_assertions)]

use std::sync::atomic::{AtomicBool, Ordering};

static HIDDEN: AtomicBool = AtomicBool::new(cfg!(test));

pub(crate) fn hidden() -> bool {
    HIDDEN.load(Ordering::Relaxed)
}

pub(crate) fn set_hidden(hidden: bool) {
    HIDDEN.store(hidden, Ordering::Relaxed);
}
