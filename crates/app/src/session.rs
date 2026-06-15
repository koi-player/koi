//! UI state: the screen state machine, the login form, and the events that
//! background tasks send back to the UI thread (`docs/02 §2.4`, `docs/06 §6.5`).

use api::AccessToken;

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
    pub user_name: String,
    pub server_url: String,
}

/// A result delivered from a background task to the UI thread.
#[derive(Debug)]
pub(crate) enum AppEvent {
    /// Login or restore succeeded. The token is carried back for the UI thread to
    /// persist; its `Debug` is redacted, so logging an `AppEvent` is safe.
    Connected {
        server_url: String,
        user_id: String,
        user_name: String,
        token: AccessToken,
    },
    /// A login attempt failed, with a user-facing message.
    LoginFailed(String),
    /// Session restore didn't succeed; fall back to the (prefilled) login form.
    RestoreFailed,
}

/// An action the rendered UI wants the app to take this frame.
pub(crate) enum UiAction {
    None,
    Connect,
    Logout,
}
