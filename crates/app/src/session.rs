//! UI state: the screen state machine, the login form, and the events that
//! background tasks send back to the UI thread (`docs/02 §2.4`, `docs/06 §6.5`).

use api::AccessToken;

use crate::config::Account;

/// Which screen the app is showing.
pub(crate) enum Screen {
    /// Entering server + credentials (with an optional error from a failed try).
    Connect(ConnectForm),
    /// A login or session-restore request is in flight.
    Connecting,
    /// Signed in.
    Connected(ConnectedView),
}

/// The login form's editable fields. Deliberately **not** `Debug` — it holds the
/// password in plaintext (`docs/06 §6.8`).
#[derive(Default)]
pub(crate) struct ConnectForm {
    pub server: String,
    pub username: String,
    pub password: String,
    pub error: Option<String>,
}

/// What the connected screen displays.
#[derive(Debug, Clone)]
pub(crate) struct ConnectedView {
    /// The active account (name, server, avatar, ids). Not read anywhere
    /// yet — nothing displays the signed-in account since the old account
    /// menu went with `shell.rs` (AGENTS.md §7, 2026-11-23); will come back
    /// with the new chrome.
    #[allow(dead_code, reason = "see field doc comment")]
    pub account: Account,
    /// The item currently loaded in the player, if any — when set, the
    /// screen renders the player view instead of the card grid
    /// (features/0005).
    pub playing: Option<NowPlaying>,
}

/// The item currently loaded in the player (minimal MVP — see
/// `crate::player` and features/0005: no track/subtitle selection, no
/// Jellyfin playback-progress reporting yet).
#[derive(Debug, Clone)]
pub(crate) struct NowPlaying {
    /// Not read yet — reserved for Jellyfin playback-progress reporting
    /// (`POST /Sessions/Playing*`, docs/05 §5.4), still future work.
    #[allow(dead_code, reason = "see field doc comment")]
    pub item_id: String,
    pub title: String,
}

/// A result delivered from a background task to the UI thread.
#[derive(Debug)]
pub(crate) enum AppEvent {
    /// Login or restore succeeded. The token is carried back for the UI thread to
    /// persist; its `Debug` is redacted, so logging an `AppEvent` is safe.
    Connected {
        server_url: String,
        server_name: Option<String>,
        user_id: String,
        user_name: String,
        avatar_tag: Option<String>,
        token: AccessToken,
    },
    /// A login attempt failed, with a user-facing message.
    LoginFailed(String),
    /// Session restore didn't succeed; fall back to the (prefilled) login form.
    RestoreFailed,
    /// The home screen's rows finished loading (best-effort — empty rows are
    /// normal). Carries the assembled view-model.
    HomeData(crate::media::HomeData),
}

/// An action the rendered UI wants the app to take this frame.
pub(crate) enum UiAction {
    None,
    /// Submit the login form.
    Connect,
    /// Sign out of the active account.
    Logout,
    /// A card was clicked and its detail view's Play control was activated —
    /// start playing this item (`item_id`, display `title`).
    Play(String, String),
    /// The player view's close/back control was clicked.
    StopPlaying,
}
