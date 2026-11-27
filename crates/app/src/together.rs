//! Watch together (features/0010): Jellyfin's SyncPlay, done properly.
//!
//! - [`clock`] — the server's time, as seen from here.
//! - [`machine`] — the group as a pure state machine: what to do about each
//!   message, player event and user action, and when.
//!
//! Phase 3 adds the owner task that feeds the machine and carries out its
//! orders, and the player hooks it needs.

#![allow(
    dead_code,
    reason = "phase 2 of features/0010: wired to the player and the UI in phases 3 and 4"
)]

pub(crate) mod clock;
pub(crate) mod machine;
