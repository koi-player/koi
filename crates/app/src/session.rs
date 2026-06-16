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
    /// True when adding an account while another is signed in — lets the form
    /// offer a "cancel" back to the active session.
    pub can_cancel: bool,
}

/// What the connected screen displays.
#[derive(Debug, Clone)]
pub(crate) struct ConnectedView {
    /// The active account (name, server, avatar, ids).
    pub account: Account,
    /// The active section of the app shell.
    pub page: Page,
    /// Whether the sidebar is collapsed to icon-only width.
    pub sidebar_collapsed: bool,
    /// The topbar search query (search itself lands with M1).
    pub search: String,
}

/// Top-level sections reachable from the sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Page {
    #[default]
    Home,
    Library,
    Search,
    Settings,
}

impl Page {
    /// The section's display title.
    pub(crate) fn title(self) -> &'static str {
        match self {
            Page::Home => "Home",
            Page::Library => "Library",
            Page::Search => "Search",
            Page::Settings => "Settings",
        }
    }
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
    /// Switch to the account with this id.
    SwitchAccount(String),
    /// Open the login form to add another account (keeping the current session).
    AddAccount,
    /// Cancel adding an account and return to the active session.
    CancelAdd,
}
