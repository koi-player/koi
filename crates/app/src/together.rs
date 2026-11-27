//! Watch together (features/0010): Jellyfin's SyncPlay, done properly.
//!
//! - [`clock`] — the server's time, as seen from here.
//! - [`machine`] — the group as a pure state machine: what to do about each
//!   message, player event and user action, and when.
//!
//! - [`driver`] — runs the machine for the app, on the UI thread: what
//!   the player did, and when the machine next needs a look.
//!
//! The app's side — carrying out the machine's orders — is `app/group.rs`.

pub(crate) mod clock;
pub(crate) mod driver;
pub(crate) mod machine;
