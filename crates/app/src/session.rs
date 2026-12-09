//! UI state: the screen state machine, the login form, and the events that
//! background tasks send back to the UI thread.

use api::AccessToken;

use crate::config::Account;

/// Which screen the app is showing.
pub(crate) enum Screen {
    /// The setup: the server's address, then signing in.
    /// Not `Debug` — it holds the password as it is typed.
    Setup(Box<crate::setup::Setup>),
    /// A saved session is being restored.
    Connecting,
    /// Signed in.
    Connected(ConnectedView),
}

/// Where a background task that answers more than once sends its answers:
/// to the UI thread, which it wakes.
#[derive(Clone)]
pub(crate) struct Sink {
    pub(crate) events: std::sync::mpsc::Sender<AppEvent>,
    pub(crate) ctx: eframe::egui::Context,
}

impl Sink {
    pub(crate) fn send(&self, event: AppEvent) {
        // A failed send just means the UI is gone.
        let _ = self.events.send(event);
        self.ctx.request_repaint();
    }
}

/// What the connected screen displays.
#[derive(Debug, Clone)]
pub(crate) struct ConnectedView {
    /// The active account (name, server, avatar, ids). Not read anywhere
    /// yet: nothing displays the signed-in account.
    #[allow(dead_code, reason = "see field doc comment")]
    pub account: Account,
    /// The item currently loaded in the player, if any — when set, the
    /// screen renders the player view instead of the signed-in pages.
    pub playing: Option<NowPlaying>,
}

/// The item currently loaded in the player (no Jellyfin playback-progress
/// reporting yet).
#[derive(Debug, Clone)]
pub(crate) struct NowPlaying {
    pub item_id: String,
    pub title: String,
}

/// A result delivered from a background task to the UI thread.
#[derive(Debug)]
pub(crate) enum AppEvent {
    /// Something the server pushed over the live connection.
    Server(crate::server_events::Event),
    /// A page of a library, the answer to request
    /// `attempt`, which began `start` items in; `None` if it failed.
    LibraryPage {
        id: String,
        attempt: u32,
        start: usize,
        page: Option<api::LibraryPage>,
    },
    /// What a library can be filtered by.
    LibraryOptions {
        id: String,
        options: crate::shell::refine::Options,
    },
    /// What Koi keeps on the disk, measured.
    Storage(crate::storage::Usage),
    /// Whether Koi Enhanced is on the server of `account` (the saved
    /// account it was asked for: an answer for one switched away from is
    /// dropped).
    Enhanced {
        account: String,
        enhanced: crate::enhanced::Enhanced,
    },
    /// Ratings from Koi Enhanced, by item, for `account`; `failed` are the
    /// items whose batch couldn't be loaded, to be asked for again.
    Ratings {
        account: String,
        found: Vec<(String, Vec<api::koi_enhanced::Rating>)>,
        failed: Vec<String>,
    },
    /// The Jellyfin version the server of `account` reports, if it said
    /// (Settings → Server).
    ServerVersion {
        account: String,
        version: Option<String>,
    },
    /// The server refused to put a mark on an item, or take it off.
    MarkFailed {
        id: String,
        mark: crate::shell::Mark,
        on: bool,
    },
    /// How a change to the profile ended (Settings → Profile).
    Profile(crate::app::profile::Done),
    /// The saved accounts as all windows share them, read again.
    Accounts(Vec<crate::config::Account>),
    /// The server's watch-together groups.
    Groups(Vec<api::syncplay::GroupInfo>),
    /// The sessions this user may drive, for casting.
    Sessions(Vec<api::remote::SessionDto>),
    /// The server's answer to a transcode asked for item `item_id`: the
    /// stream, or `None` if it would not; with how to play it, and from
    /// where.
    Transcoded {
        item_id: String,
        /// Which asking this answers (`KoiApp::transcode_serial`).
        serial: u64,
        transcode: Option<api::transcode::Transcode>,
        pick: crate::player::PlayOptions,
        target: crate::quality::Target,
        start: Option<f64>,
    },
    /// How fast the line to the server is, bits per second; `None` if it
    /// could not be measured.
    Speed(Option<i64>),
    /// The server's users, for putting faces to a group's names.
    People(Vec<api::UserDto>),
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
    /// An answer for the setup screen.
    Setup(crate::setup::Event),
    /// Session restore didn't succeed; fall back to the setup, from the
    /// saved server.
    RestoreFailed,
    /// Restoring account `account_id`'s session couldn't reach its server:
    /// the user stays signed in while it tries again.
    Offline { account_id: String },
    /// The home screen's rows finished loading (best-effort — empty rows are
    /// normal). Carries the assembled view-model.
    HomeData(crate::media::HomeData),
    /// An item for its detail page, or `None` if it couldn't be had.
    /// A series' seasons and episodes for its detail card, or `None`.
    Series {
        id: String,
        series: Option<Box<crate::series::Series>>,
    },
    Item {
        id: String,
        item: Option<Box<api::BaseItemDto>>,
    },
    /// What to watch after film `id`, for its credits.
    Similar {
        id: String,
        picks: Vec<crate::media::MediaCard>,
    },
    /// What of item `id` can be skipped.
    Segments {
        id: String,
        segments: Vec<crate::segments::Segment>,
    },
    /// The answer to the quick switcher's search number `attempt`.
    Search {
        scope: crate::shell::results::Scope,
        attempt: u32,
        hits: Vec<crate::shell::results::Hit>,
    },
    /// What the server has to filter one kind by, for the search page.
    SearchOptions {
        filter: crate::shell::results::Filter,
        options: crate::shell::refine::Options,
    },
}

/// An action the rendered UI wants the app to take this frame.
pub(crate) enum UiAction {
    None,
    /// Work the setup screen asks for.
    Setup(crate::setup::Command),
    /// Sign out of this account — asked from the shell's account menu; the
    /// app confirms first.
    Leave(crate::shell::Leave),
    /// Switch to, sign out or add an account.
    Account(crate::shell::account::Ask),
    /// Something asked of watch together.
    Group(crate::together_ui::Ask),
    /// Play in this window's player, whatever the group (it already plays
    /// it).
    PlayHere(String, String),
    /// Open another Koi window (dev builds).
    NewWindow,
    /// Run the quick switcher's search.
    Search(crate::shell::results::Request),
    /// Ask what this kind can be filtered by.
    SearchOptions(crate::shell::results::Filter),
    /// Open this link in the user's browser.
    OpenLink(String),
    /// Keep the settings, changed, in the config.
    Prefs(crate::config::Prefs),
    /// Put a mark on an item, or take it off, on the server.
    Mark {
        id: String,
        mark: crate::shell::Mark,
        on: bool,
    },
    /// A card was clicked and its detail view's Play control was activated —
    /// start playing this item (`item_id`, display `title`).
    Play(String, String),
    /// Something done with the player's controls.
    Player(Vec<crate::player_screen::Act>),
}
