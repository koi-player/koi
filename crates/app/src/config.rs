//! App configuration (non-secret session metadata) and per-OS paths.
//!
//! Access tokens are secrets and live in the OS keychain (see [`crate::secrets`]),
//! one per account, never here. This file persists the stable device id plus the
//! set of signed-in [`Account`]s and which one is active — as TOML in the per-OS
//! config dir (`docs/02 §2.6`).

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Resolved per-OS file locations.
#[derive(Debug, Clone)]
pub(crate) struct AppPaths {
    /// Which Koi window this is, if not the main one: 2, 3, … Each has its
    /// own folder (features/0021).
    pub window: Option<u32>,
    /// The saved accounts, shared by every window (`accounts.rs`).
    pub accounts_file: PathBuf,
    /// The main window's cache: what all windows share (the avatars).
    pub shared_cache_dir: PathBuf,
    pub config_file: PathBuf,
    pub log_dir: PathBuf,
    /// The cache dir itself (not a subfolder): where the splash keeps a few
    /// of the library's posters, and where the dev gallery looks for
    /// candidate fonts.
    pub cache_dir: PathBuf,
}

/// Whether this is a build CI made for a release or a beta: `KOI_OFFICIAL`
/// is set when it is compiled (`.github/workflows/build-windows.yml`). Any
/// other build — `cargo run`, a local `--release` — is a dev build.
pub(crate) const OFFICIAL: bool = option_env!("KOI_OFFICIAL").is_some();

/// The name Koi keeps its things under: its folders and its saved sign-ins.
/// A dev build uses its own, so trying something out never touches the
/// settings, accounts or sign-ins of the Koi that is installed.
pub(crate) const APP_NAME: &str = if OFFICIAL { "Koi" } else { "Koi Dev" };

/// The file beside the program that makes it a portable build: everything
/// it keeps goes in a `data` folder beside it (features/0022).
pub(crate) const PORTABLE_MARKER: &str = "portable";

/// A portable build's `data` folder (beside the program), or `None` for an
/// installed one.
pub(crate) fn portable_data() -> Option<PathBuf> {
    let program = std::env::current_exe().ok()?;
    let folder = program.parent()?;
    folder
        .join(PORTABLE_MARKER)
        .is_file()
        .then(|| folder.join("data"))
}

impl AppPaths {
    /// Discover where Koi keeps its settings and cache: the system's folders
    /// for an installed Koi (`%APPDATA%`/`%LOCALAPPDATA%`,
    /// `~/Library/…`, `~/.config` and `~/.cache`), or the `data` folder
    /// beside a portable one. Sign-in tokens are in the system's credential
    /// store either way (`secrets.rs`).
    pub(crate) fn discover() -> Result<Self> {
        let (config_root, cache_root) = if let Some(data) = portable_data() {
            (data.join("config"), data.join("cache"))
        } else {
            let dirs = ProjectDirs::from("", "", APP_NAME)
                .context("could not determine a home directory for config/cache")?;
            if OFFICIAL {
                move_old_dirs(&dirs);
            }
            (
                dirs.config_dir().to_path_buf(),
                dirs.cache_dir().to_path_buf(),
            )
        };
        let window = std::env::var(WINDOW_VAR)
            .ok()
            .and_then(|n| n.trim().parse::<u32>().ok())
            .filter(|n| *n >= 2);
        let accounts_file = config_root.join(crate::accounts::FILE);
        let shared_cache_dir = cache_root.clone();
        let (config_dir, cache_dir) = match window {
            Some(n) => (
                config_root.join("windows").join(n.to_string()),
                cache_root.join("windows").join(n.to_string()),
            ),
            None => (config_root, cache_root),
        };
        Ok(Self {
            window,
            accounts_file,
            shared_cache_dir,
            config_file: config_dir.join("config.toml"),
            log_dir: cache_dir.join("logs"),
            cache_dir,
        })
    }
}

/// The time now, in Unix seconds.
pub(crate) fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// Set by Koi on a window it opens: which window it is (features/0021).
pub(crate) const WINDOW_VAR: &str = "KOI_WINDOW";
/// Set by Koi on a window it opens: the saved account it signs in as.
pub(crate) const ACCOUNT_VAR: &str = "KOI_ACCOUNT";

/// The number of the window to open from window `this` (`None`: the main
/// one, number 1).
pub(crate) fn next_window(this: Option<u32>) -> u32 {
    this.unwrap_or(1) + 1
}

impl Config {
    /// The saved accounts, from the file all windows share
    /// (`accounts.rs`). A config from before that file kept its own: any
    /// of those the shared file lacks are added to it, once — every
    /// window's, whichever starts first.
    pub(crate) fn take_shared_accounts(&mut self, shared: Vec<Account>, path: &Path) {
        let older = std::mem::take(&mut self.accounts);
        self.accounts = shared;
        let missing: Vec<Account> = older
            .into_iter()
            .filter(|old| !self.accounts.iter().any(|saved| saved.id == old.id))
            .collect();
        if missing.is_empty() {
            return;
        }
        for account in missing {
            crate::accounts::merge(
                &mut self.accounts,
                &crate::accounts::Change::Upsert(account),
            );
        }
        if let Err(error) = crate::accounts::save(path, &self.accounts) {
            tracing::warn!(%error, "couldn't move the saved accounts to the shared file");
        }
    }

    /// A window opened for `account` (features/0021) signs in as it. A
    /// window has a config of its own — with a device id of its own, so the
    /// server sees another device — and its own choice of account, kept
    /// from one start to the next when it is opened with none.
    pub(crate) fn for_window(mut self, account: Option<&str>) -> Self {
        if let Some(account) = account.filter(|account| !account.is_empty()) {
            self.set_active(account);
        }
        self
    }
}

/// Where Koi kept its things before: in a doubled `Koi\Koi` folder on
/// Windows (`rs.Koi.Koi` on macOS), and before that under the app's old
/// name, `JellyRS`. The newest of those that exists is moved to Koi's
/// folders the first time Koi starts (when Koi has none yet), so settings,
/// accounts and caches carry over. A folder that can't be moved is left
/// where it is and Koi starts fresh beside it. Runs in `main`, before the
/// window exists; an official build only (a dev build starts fresh).
fn move_old_dirs(dirs: &ProjectDirs) {
    let old: Vec<ProjectDirs> = [("rs", "Koi", "Koi"), ("rs", "JellyRS", "JellyRS")]
        .into_iter()
        .filter_map(|(qualifier, org, app)| ProjectDirs::from(qualifier, org, app))
        .collect();
    for pick in [ProjectDirs::config_dir, ProjectDirs::cache_dir] {
        let to = pick(dirs);
        let Some(from) = old
            .iter()
            .map(pick)
            .find(|from| *from != to && from.exists())
        else {
            continue;
        };
        if to.exists() {
            continue;
        }
        if let Some(parent) = to.parent()
            && let Err(error) = fs::create_dir_all(parent)
        {
            tracing::warn!(%error, "could not make a folder for the app's new name");
            continue;
        }
        match fs::rename(from, to) {
            Ok(()) => {
                tracing::info!(from = %from.display(), to = %to.display(), "moved Koi's old folder");
                // The doubled folder's outer half, now empty (fails, and
                // stays, if anything else is in it).
                if let Some(parent) = from.parent() {
                    let _ = fs::remove_dir(parent);
                }
            }
            Err(error) => {
                tracing::warn!(%error, from = %from.display(), "could not move Koi's old folder");
            }
        }
    }
}

/// One signed-in account on one server. The `id` is a stable UUID minted when the
/// account is first added; it also keys this account's token in the keychain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Account {
    pub id: String,
    pub server_url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_name: Option<String>,
    pub user_id: String,
    pub user_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar_tag: Option<String>,
    /// When it last signed in, in any window (Unix seconds).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_used: Option<i64>,
}

/// What the search button at the top of the window opens.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum SearchButton {
    /// The quick switcher, over the page.
    #[default]
    Quick,
    /// The search page, with everything and its filters.
    Page,
}

/// What a poster on Home opens (features/0014).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ItemView {
    /// The detail card it zooms into, over the page — Enlarge goes on to
    /// the detail page.
    #[default]
    Card,
    /// The detail page, straight away.
    Page,
}

/// Which subtitles a film starts with, unless chosen for it (features/0023).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum SubtitleMode {
    /// What the server picks for the user (its own settings).
    #[default]
    Server,
    /// The first in the chosen language, if there is one.
    Language,
    /// None.
    Off,
}

/// A setting that is on unless switched off: `true` by default, also in a
/// config made fresh (`Config::default`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct On(pub(crate) bool);

impl Default for On {
    fn default() -> Self {
        Self(true)
    }
}

/// How large subtitles are.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum SubtitleSize {
    Small,
    #[default]
    Normal,
    Large,
    Larger,
}

impl SubtitleSize {
    pub(crate) const ALL: [Self; 4] = [Self::Small, Self::Normal, Self::Large, Self::Larger];

    /// mpv's `sub-scale` for it.
    pub(crate) fn scale(self) -> f64 {
        match self {
            Self::Small => 0.8,
            Self::Normal => 1.0,
            Self::Large => 1.25,
            Self::Larger => 1.5,
        }
    }
}

/// The languages Settings offers for subtitles: a name, and the codes a
/// file may mark a track with (ISO 639-2, both forms, and 639-1) — every
/// language Jellyfin names ([`crate::languages`]).
pub(crate) const LANGUAGES: &[(&str, &[&str])] = crate::languages::ALL;

/// A colour for subtitles that are plain text (SRT, `WebVTT`; styled ASS
/// keeps its own): for the words, and for what sets them off the picture.
/// The eight colours TV captions offer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum SubtitleColour {
    #[default]
    White,
    Yellow,
    Green,
    Cyan,
    Blue,
    Magenta,
    Red,
    Black,
}

impl SubtitleColour {
    pub(crate) const ALL: [Self; 8] = [
        Self::White,
        Self::Yellow,
        Self::Green,
        Self::Cyan,
        Self::Blue,
        Self::Magenta,
        Self::Red,
        Self::Black,
    ];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::White => "White",
            Self::Yellow => "Yellow",
            Self::Green => "Green",
            Self::Cyan => "Cyan",
            Self::Blue => "Blue",
            Self::Magenta => "Magenta",
            Self::Red => "Red",
            Self::Black => "Black",
        }
    }

    /// `[r, g, b]`: a little softer than the pure colours, which glare on a
    /// dark picture.
    pub(crate) fn rgb(self) -> [u8; 3] {
        match self {
            Self::White => [255, 255, 255],
            Self::Yellow => [255, 227, 51],
            Self::Green => [64, 220, 96],
            Self::Cyan => [64, 224, 240],
            Self::Blue => [72, 128, 255],
            Self::Magenta => [240, 80, 220],
            Self::Red => [255, 72, 64],
            Self::Black => [0, 0, 0],
        }
    }
}

/// What sets plain-text subtitles off the picture ("edge", as TV captions
/// call it). `outline` and `box` are the names kept before there were
/// four.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum SubtitleEdge {
    None,
    #[default]
    Outline,
    Shadow,
    Box,
}

impl SubtitleEdge {
    pub(crate) const ALL: [Self; 4] = [Self::None, Self::Outline, Self::Shadow, Self::Box];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Outline => "Outline",
            Self::Shadow => "Shadow",
            Self::Box => "Box",
        }
    }
}

/// How plain-text subtitles look, together: what the player is given.
/// The default is white words with a black outline, as most players have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SubtitleLook {
    pub(crate) colour: SubtitleColour,
    pub(crate) edge: SubtitleEdge,
    pub(crate) edge_colour: SubtitleColour,
    pub(crate) bold: bool,
}

impl Default for SubtitleLook {
    fn default() -> Self {
        Self {
            colour: SubtitleColour::White,
            edge: SubtitleEdge::Outline,
            edge_colour: SubtitleColour::Black,
            bold: false,
        }
    }
}

impl SubtitleLook {
    /// The player's style for it.
    pub(crate) fn player(self) -> crate::player::SubStyle {
        use crate::player::SubEdge;
        crate::player::SubStyle {
            color: self.colour.rgb(),
            edge: match self.edge {
                SubtitleEdge::None => SubEdge::None,
                SubtitleEdge::Outline => SubEdge::Outline,
                SubtitleEdge::Shadow => SubEdge::Shadow,
                SubtitleEdge::Box => SubEdge::Box,
            },
            edge_color: self.edge_colour.rgb(),
            bold: self.bold,
        }
    }
}

/// The countdown Settings → Playback offers, in seconds: from none (the
/// next episode starts at once) to half a minute, in steps of five.
pub(crate) const AUTOPLAY_MAX: u32 = 30;
pub(crate) const AUTOPLAY_STEP: u32 = 5;
/// The countdown when none was chosen.
pub(crate) const AUTOPLAY_DEFAULT: u32 = 10;

impl Prefs {
    /// The subtitles a film starts with, for `tracks`.
    pub(crate) fn subtitle_preference(&self) -> crate::tracks::Preference {
        match self.subtitles {
            SubtitleMode::Server => crate::tracks::Preference::Server,
            SubtitleMode::Language => crate::tracks::Preference::Language {
                language: self.subtitle_language,
                sdh: self.subtitle_sdh,
            },
            SubtitleMode::Off => crate::tracks::Preference::Off,
        }
    }
}

/// The user's choices the shell's settings page shows and changes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools, reason = "independent on/off settings")]
pub(crate) struct Prefs {
    pub(crate) search_button: SearchButton,
    pub(crate) item_view: ItemView,
    /// How frosted the glass is, of 100: `0` clear, `100` frosted.
    pub(crate) glass: u8,
    /// What the player does at an intro, recap or credits (features/0017).
    pub(crate) skip: crate::segments::SkipMode,
    /// Which releases the updater offers (features/0022).
    pub(crate) updates: api::releases::Channel,
    /// Look for an update when Koi starts.
    pub(crate) check_updates: bool,
    /// The picture quality films play at (features/0009); the player's
    /// quality panel changes the same setting.
    pub(crate) quality: crate::quality::Quality,
    /// Discord Rich Presence (features/0020).
    pub(crate) discord: DiscordPrefs,
    /// How much the app animates (ADR-0008).
    pub(crate) motion: crate::ui::motion::Setting,
    /// The next episode starts by itself after a countdown.
    pub(crate) autoplay_next: bool,
    /// How many seconds that countdown is, 0 to [`AUTOPLAY_MAX`].
    pub(crate) autoplay_seconds: u32,
    /// What to watch next over the credits (features/0024).
    pub(crate) credits_view: bool,
    /// "Ends at 21:47" and the scores, on a pill between the player's
    /// two groups of controls.
    pub(crate) show_ends_at: bool,
    pub(crate) show_rating: bool,
    /// Which subtitles, in which language (an index into [`LANGUAGES`]),
    /// how large.
    pub(crate) subtitles: SubtitleMode,
    pub(crate) subtitle_language: usize,
    pub(crate) subtitle_size: SubtitleSize,
    /// In that language, closed captions (SDH) before plain subtitles.
    pub(crate) subtitle_sdh: bool,
    /// How plain-text subtitles look.
    pub(crate) subtitle_look: SubtitleLook,
    /// How big the cover art is, everywhere (features/0026).
    pub(crate) poster_size: crate::poster_size::PosterSize,
    /// How large text is, everywhere (features/0032).
    pub(crate) text_size: crate::text_size::TextSize,
    /// Dark, light or Windows' mode (features/0033).
    pub(crate) appearance: crate::appearance::Mode,
    /// The keyboard shortcuts (features/0038).
    pub(crate) keys: crate::keys::Keymap,
}

/// The Discord choices Settings shows (features/0020, 0023).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools, reason = "independent on/off settings")]
pub(crate) struct DiscordPrefs {
    /// The integration at all. (Whether it shows posters is each
    /// server's own choice: [`ServerPrefs`].)
    pub(crate) on: bool,
    /// Friends may ask to join a watch-together group from Discord.
    pub(crate) invites: bool,
    /// Shown for films, for episodes, and for music.
    pub(crate) movies: bool,
    pub(crate) shows: bool,
    pub(crate) music: bool,
    /// Still shown while paused (otherwise cleared until playing again).
    pub(crate) paused: bool,
}

impl Default for DiscordPrefs {
    fn default() -> Self {
        Discord::default().prefs()
    }
}

/// Persisted, non-secret session metadata.
///
/// Scalars are listed before `accounts` (an array-of-tables) so the serialized
/// TOML stays valid (values must precede tables within a table).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
#[allow(clippy::struct_excessive_bools, reason = "independent on/off settings")]
pub(crate) struct Config {
    /// Stable device id (a UUID), generated once on first run.
    pub device_id: String,
    /// The active account's [`Account::id`], if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active: Option<String>,
    /// Every signed-in account — in memory, from the shared
    /// `accounts.toml` (features/0021). Only read from the config file, to
    /// move an older one's accounts over.
    #[serde(skip_serializing)]
    pub accounts: Vec<Account>,
    /// How "frosted" the Liquid Glass chrome looks, `0.0` (Clear — near-sharp,
    /// almost no blur/color shift) to `1.0` (Regular — blur-dominant,
    /// strongly desaturated/darkened). Interpolates between
    /// `widgets::glass`'s two real Apple material presets
    /// (`clear_style()`/`regular_style()`), not an arbitrary blur slider.
    /// Defaults to `0.0` (derived `Default`) — Clear, per the project's own
    /// established preference (features/0003's "Regular read as frosted/
    /// horrible on these surfaces").
    pub glass_intensity: f32,
    /// `true` stops the glass following the operating system: by default
    /// it is frosted when the system's transparency effects are off, and
    /// flat when a contrast theme is on (`ui::material::system`).
    pub glass_ignores_system: bool,
    /// How much the app animates: `"system"` (follow the operating system's
    /// animation setting — the default), `"full"`, `"reduced"` or `"off"`
    /// (ADR-0008). `KOI_MOTION` overrides it for one run.
    pub motion: crate::ui::motion::Setting,
    /// What the search button opens: the quick switcher (the default) or
    /// the search page. A right-click on it opens the other (features/0013).
    pub search_button: SearchButton,
    /// What a poster on Home opens: its detail card (the default) or its
    /// detail page.
    pub item_view: ItemView,
    /// What the player does at an intro, recap or credits: `"ask"` (a
    /// button — the default), `"auto"` (skips it) or `"off"`.
    pub skip: crate::segments::SkipMode,
    /// Which releases Koi updates to: `"stable"` (the default) or `"beta"`
    /// (the nightly builds of `main` too). Settings → Updates.
    pub update_channel: api::releases::Channel,
    /// Koi asks GitHub for an update when it starts. On unless switched
    /// off (Settings → Updates).
    pub check_updates: On,
    /// The next episode starts by itself, after a countdown, at the end of
    /// one (features/0023).
    pub autoplay_next: On,
    /// How long that countdown is, in seconds, [`AUTOPLAY_MAX`] at most;
    /// `0` starts the next one at once. Not set: what `autoplay_seconds`
    /// held, else [`AUTOPLAY_DEFAULT`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub autoplay_countdown: Option<u32>,
    /// The countdown as it was kept before it could be `0`, when `0`
    /// meant not set. Read, never written again.
    #[serde(skip_serializing)]
    autoplay_seconds: u32,
    /// The picture quality: `"original"`, `"auto"` (the default) or a
    /// resolution and tier, `"1080p-medium"` (features/0009).
    pub quality: crate::quality::Quality,
    /// The last measured speed of the line to the server, bits per second;
    /// `0` if never measured. What Auto goes by.
    pub bitrate_bps: i64,
    /// When it was measured, in seconds since 1970.
    pub bitrate_at: u64,
    /// At a marked credits segment, the picture shrinks and what to watch
    /// next shows beside it (features/0024). On unless switched off.
    pub credits_view: On,
    /// The time the video ends at, on a pill between the player's two
    /// groups of controls. On unless switched off.
    pub show_ends_at: On,
    /// The IMDb and Rotten Tomatoes scores, beside it. On unless switched
    /// off.
    pub show_rating: On,
    /// Which subtitles a film starts with: `"server"` (the default),
    /// `"language"` (the first in `subtitle_language`) or `"off"`.
    pub subtitles: SubtitleMode,
    /// The language for `"language"`: its ISO 639-2 code (`"eng"`).
    pub subtitle_language: String,
    /// How large subtitles are: small, normal, large, larger.
    pub subtitle_size: SubtitleSize,
    /// Closed captions (SDH: subtitles that describe sounds too) first, in
    /// that language.
    pub subtitle_sdh: bool,
    /// Plain-text subtitles' colour (`"white"`, `"yellow"`, …), what sets
    /// them off (`"none"`, `"outline"`, `"shadow"`, `"box"`; the name kept
    /// from when it was only the background), in which colour (black when
    /// not set), and whether they are bold.
    pub subtitle_colour: SubtitleColour,
    pub subtitle_background: SubtitleEdge,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle_edge_colour: Option<SubtitleColour>,
    pub subtitle_bold: bool,
    /// How big the cover art is: `"small"`, `"medium"` (the default),
    /// `"large"` or `"extra-large"`.
    pub poster_size: crate::poster_size::PosterSize,
    /// How large text is: `"smaller"`, `"default"`, `"larger"`,
    /// `"even-larger"` or `"largest"`.
    pub text_size: crate::text_size::TextSize,
    /// `"dark"` (the default), `"light"` or `"system"` (Windows' app
    /// mode).
    pub appearance: crate::appearance::Mode,
    /// Before 2026-12-01 these two were one for every server: read once and
    /// moved into each saved server's [`Self::libraries`] entry
    /// ([`Self::libraries_for`]), then left empty, which isn't written.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    hidden_libraries: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    nav_order: Vec<String>,
    /// The first-run setup has been done or skipped (features/0023).
    pub setup_seen: bool,
    /// The welcome tour has been shown — finished or skipped — so it isn't
    /// shown again at the next start (features/0023).
    pub welcome_seen: bool,
    /// The id of the What's new notes last shown, so each set shows once
    /// (`whats_new::releases`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub whats_new_seen: String,
    /// The player's volume, 0–100, as last set; `None` (full) until then.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volume: Option<f64>,
    /// Discord Rich Presence (features/0020).
    pub discord: Discord,
    /// The top bar's libraries, per server (by its address): each server
    /// has libraries of its own. Settings → Browsing.
    pub libraries: std::collections::BTreeMap<String, ServerLibraries>,
    /// Other choices that belong to one server (by its address), such as
    /// whether Discord shows its posters.
    pub servers: std::collections::BTreeMap<String, ServerPrefs>,
    /// Keyboard shortcuts that differ from their defaults, by command
    /// (features/0038): `mute = ["M", "Ctrl+M"]`.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub keys: std::collections::BTreeMap<String, Vec<String>>,

    // --- legacy single-account fields (pre-multi-account) ---
    // Read once for migration into `accounts`, then dropped; never re-serialized.
    #[serde(skip_serializing)]
    server_url: Option<String>,
    #[serde(skip_serializing)]
    user_id: Option<String>,
    #[serde(skip_serializing)]
    user_name: Option<String>,
}

/// One server's choices for the top bar's libraries.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ServerLibraries {
    /// Libraries left out of the top bar (their ids).
    pub(crate) hidden: Vec<String>,
    /// Their order in the top bar (ids); any not listed come after, in the
    /// server's order.
    pub(crate) order: Vec<String>,
}

/// One server's other choices.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ServerPrefs {
    /// Discord shows the item's poster rather than Koi's icon. Discord
    /// loads it from the server itself, so the server's address goes to
    /// Discord and shows in the poster's link: off until chosen, for each
    /// server on its own.
    pub(crate) discord_posters: bool,
}

/// Discord Rich Presence: "Watching *Dune*" on the user's Discord profile
/// while the player is open (features/0020).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
#[allow(clippy::struct_excessive_bools, reason = "independent on/off settings")]
pub(crate) struct Discord {
    /// On unless switched off.
    pub enabled: bool,
    /// The Discord application to show as (its "Application ID" in
    /// Discord's developer portal); empty for the built-in one.
    /// `KOI_DISCORD_CLIENT_ID` overrides it for one run.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub client_id: String,
    /// Friends may ask to join a watch-together group from Discord.
    pub invites: bool,
    /// Shown for films, episodes and music.
    pub movies: bool,
    pub shows: bool,
    pub music: bool,
    /// Still shown while paused.
    pub while_paused: bool,
}

impl Default for Discord {
    fn default() -> Self {
        Self {
            enabled: true,
            client_id: String::new(),
            invites: true,
            movies: true,
            shows: true,
            music: true,
            while_paused: true,
        }
    }
}

impl Discord {
    /// The choices Settings shows.
    pub(crate) fn prefs(&self) -> DiscordPrefs {
        DiscordPrefs {
            on: self.enabled,
            invites: self.invites,
            movies: self.movies,
            shows: self.shows,
            music: self.music,
            paused: self.while_paused,
        }
    }

    fn set_prefs(&mut self, prefs: DiscordPrefs) {
        self.enabled = prefs.on;
        self.invites = prefs.invites;
        self.movies = prefs.movies;
        self.shows = prefs.shows;
        self.music = prefs.music;
        self.while_paused = prefs.paused;
    }
}

/// Koi's own Discord application (registered in Discord's
/// developer portal, 2026-11-27). Its name is what Discord shows when the
/// details line is not: "Watching Koi".
const DISCORD_CLIENT_ID: &str = "1575144366723309588";

impl Discord {
    /// The application to show as, if presence is on and there is one.
    pub(crate) fn client_id(&self) -> Option<String> {
        if !self.enabled {
            return None;
        }
        std::env::var("KOI_DISCORD_CLIENT_ID")
            .ok()
            .or_else(|| Some(self.client_id.clone()))
            .filter(|id| !id.trim().is_empty())
            .or_else(|| Some(DISCORD_CLIENT_ID.to_owned()).filter(|id| !id.is_empty()))
    }
}

impl Config {
    /// The next episode's countdown, in seconds.
    pub(crate) fn autoplay_secs(&self) -> u32 {
        let seconds = self
            .autoplay_countdown
            .unwrap_or(match self.autoplay_seconds {
                0 => AUTOPLAY_DEFAULT,
                seconds => seconds,
            });
        // On the stepper's steps, as it shows them.
        (seconds.min(AUTOPLAY_MAX) + AUTOPLAY_STEP / 2) / AUTOPLAY_STEP * AUTOPLAY_STEP
    }

    /// How plain-text subtitles look.
    pub(crate) fn subtitle_look(&self) -> SubtitleLook {
        SubtitleLook {
            colour: self.subtitle_colour,
            edge: self.subtitle_background,
            edge_colour: self.subtitle_edge_colour.unwrap_or(SubtitleColour::Black),
            bold: self.subtitle_bold,
        }
    }

    /// The choices the settings page shows.
    pub(crate) fn prefs(&self) -> Prefs {
        Prefs {
            search_button: self.search_button,
            item_view: self.item_view,
            glass: crate::ui::material::to_u8(self.glass_intensity.clamp(0.0, 1.0) * 100.0),
            skip: self.skip,
            updates: self.update_channel,
            check_updates: self.check_updates.0,
            quality: self.quality,
            discord: self.discord.prefs(),
            motion: self.motion,
            autoplay_next: self.autoplay_next.0,
            autoplay_seconds: self.autoplay_secs(),
            credits_view: self.credits_view.0,
            show_ends_at: self.show_ends_at.0,
            show_rating: self.show_rating.0,
            subtitles: self.subtitles,
            subtitle_language: crate::languages::position(&self.subtitle_language)
                .unwrap_or_else(crate::languages::english),
            subtitle_size: self.subtitle_size,
            subtitle_sdh: self.subtitle_sdh,
            subtitle_look: self.subtitle_look(),
            poster_size: self.poster_size,
            text_size: self.text_size,
            appearance: self.appearance,
            keys: crate::keys::Keymap::from_config(&self.keys),
        }
    }

    pub(crate) fn set_prefs(&mut self, prefs: Prefs) {
        self.search_button = prefs.search_button;
        self.item_view = prefs.item_view;
        self.skip = prefs.skip;
        self.update_channel = prefs.updates;
        self.check_updates = On(prefs.check_updates);
        self.quality = prefs.quality;
        self.discord.set_prefs(prefs.discord);
        self.motion = prefs.motion;
        self.autoplay_next = On(prefs.autoplay_next);
        self.autoplay_countdown = Some(prefs.autoplay_seconds);
        self.credits_view = On(prefs.credits_view);
        self.show_ends_at = On(prefs.show_ends_at);
        self.show_rating = On(prefs.show_rating);
        self.subtitles = prefs.subtitles;
        LANGUAGES
            .get(prefs.subtitle_language)
            .map_or("eng", |(_, codes)| codes[0])
            .clone_into(&mut self.subtitle_language);
        self.subtitle_size = prefs.subtitle_size;
        self.subtitle_sdh = prefs.subtitle_sdh;
        let look = prefs.subtitle_look;
        self.subtitle_colour = look.colour;
        self.subtitle_background = look.edge;
        self.subtitle_edge_colour = Some(look.edge_colour);
        self.subtitle_bold = look.bold;
        self.poster_size = prefs.poster_size;
        self.text_size = prefs.text_size;
        self.appearance = prefs.appearance;
        self.keys = prefs.keys.to_config();
        self.glass_intensity = f32::from(prefs.glass.min(100)) / 100.0;
    }

    /// Load the config, creating it (and a fresh device id) if absent. A corrupt
    /// file is logged and replaced with defaults rather than aborting startup.
    #[expect(
        clippy::disallowed_methods,
        reason = "runs in main(), before the window exists: there is no frame to hold up yet"
    )]
    pub(crate) fn load_or_init(path: &Path) -> Result<Self> {
        // Only a missing file means "start fresh". A file that can't be read
        // (locked by a virus scanner, no permission) is an error, not an
        // empty config: starting fresh used to save over it and lose every
        // account (docs/16 §16.3). A file that reads but doesn't parse is
        // kept beside the new one before starting fresh.
        let mut config = match fs::read_to_string(path) {
            Ok(text) => toml::from_str(&text).unwrap_or_else(|error| {
                let kept = path.with_extension("toml.unreadable");
                match fs::rename(path, &kept) {
                    Ok(()) => tracing::warn!(
                        %error,
                        kept = %kept.display(),
                        "config couldn't be understood; kept it aside and started fresh"
                    ),
                    Err(rename) => tracing::warn!(
                        %error, %rename,
                        "config couldn't be understood, nor kept aside; starting fresh"
                    ),
                }
                Self::default()
            }),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(error) => {
                return Err(error).with_context(|| format!("reading config {}", path.display()));
            }
        };
        if config.device_id.is_empty() {
            config.device_id = Uuid::new_v4().to_string();
            config.save(path)?;
            tracing::info!("generated a new device id");
        }
        Ok(config)
    }

    /// Persist the config as TOML, creating parent directories as needed.
    #[expect(
        clippy::disallowed_methods,
        reason = "runs on the persist thread (or at startup, before the first frame); `must_not_block` below enforces it"
    )]
    pub(crate) fn save(&self, path: &Path) -> Result<()> {
        crate::ui_thread::must_not_block("writing the config file");
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("creating config dir {}", parent.display()))?;
        }
        let text = toml::to_string_pretty(self).context("serializing config")?;
        // Written whole to a file beside it, then put in its place: a crash
        // or a full disk mid-write leaves the old config, never half of one
        // (docs/16 §16.3).
        let fresh = path.with_extension("toml.new");
        fs::write(&fresh, text).with_context(|| format!("writing config {}", fresh.display()))?;
        fs::rename(&fresh, path).with_context(|| format!("replacing config {}", path.display()))?;
        Ok(())
    }

    /// The top bar's libraries for the server at `server_url`. The first
    /// time, the lists from before they were per server move into an entry
    /// for every saved server: library ids are the server's own, so on
    /// the others they simply match nothing.
    pub(crate) fn libraries_for(&mut self, server_url: &str) -> ServerLibraries {
        if !self.hidden_libraries.is_empty() || !self.nav_order.is_empty() {
            let old = ServerLibraries {
                hidden: std::mem::take(&mut self.hidden_libraries),
                order: std::mem::take(&mut self.nav_order),
            };
            let servers = self
                .accounts
                .iter()
                .map(|account| account.server_url.clone())
                .chain(std::iter::once(server_url.to_owned()));
            for server in servers {
                self.libraries.entry(server).or_insert_with(|| old.clone());
            }
        }
        self.libraries.get(server_url).cloned().unwrap_or_default()
    }

    /// Changes the top bar's libraries for the server at `server_url`.
    pub(crate) fn set_libraries_for(
        &mut self,
        server_url: &str,
        change: impl FnOnce(&mut ServerLibraries),
    ) {
        let _ = self.libraries_for(server_url);
        change(self.libraries.entry(server_url.to_owned()).or_default());
    }

    /// The active account, if one is selected.
    pub(crate) fn active_account(&self) -> Option<&Account> {
        let id = self.active.as_ref()?;
        self.accounts.iter().find(|account| &account.id == id)
    }

    /// The active account's server's own choices, if it has any yet.
    pub(crate) fn active_server(&self) -> Option<&ServerPrefs> {
        self.servers.get(&self.active_account()?.server_url)
    }

    /// Insert or update the account for `(server_url, user_id)` and make it
    /// active, returning its stable id (the keychain key for its token).
    pub(crate) fn upsert_account(
        &mut self,
        server_url: String,
        user_id: String,
        user_name: String,
        server_name: Option<String>,
        avatar_tag: Option<String>,
    ) -> String {
        let id = if let Some(account) = self
            .accounts
            .iter_mut()
            .find(|a| a.user_id == user_id && a.server_url == server_url)
        {
            account.user_name = user_name;
            // A restored session doesn't learn the server's name: keep the
            // one saved, rather than forget it (docs/16 §16.3).
            if server_name.is_some() {
                account.server_name = server_name;
            }
            account.avatar_tag = avatar_tag;
            account.last_used = Some(now());
            account.id.clone()
        } else {
            let id = Uuid::new_v4().to_string();
            self.accounts.push(Account {
                id: id.clone(),
                server_url,
                server_name,
                user_id,
                user_name,
                avatar_tag,
                last_used: Some(now()),
            });
            id
        };
        self.active = Some(id.clone());
        id
    }

    /// Make `id` the active account (no-op if it isn't a known account).
    pub(crate) fn set_active(&mut self, id: &str) {
        if self.accounts.iter().any(|account| account.id == id) {
            self.active = Some(id.to_owned());
        }
    }

    /// Remove account `id`; if it was active, fall back to the first remaining one.
    pub(crate) fn remove_account(&mut self, id: &str) {
        self.accounts.retain(|account| account.id != id);
        if self.active.as_deref() == Some(id) {
            self.active = self.accounts.first().map(|account| account.id.clone());
        }
    }

    /// One-time migration: if there are no accounts yet but a legacy single-account
    /// record is present, fold it into a new [`Account`] (made active) and return
    /// it so the caller can re-key its token. Returns `None` when nothing to do.
    pub(crate) fn take_legacy_account(&mut self) -> Option<Account> {
        if !self.accounts.is_empty() {
            return None;
        }
        let server_url = self.server_url.take()?;
        let account = Account {
            id: Uuid::new_v4().to_string(),
            server_url,
            server_name: None,
            user_id: self.user_id.take().unwrap_or_default(),
            user_name: self.user_name.take().unwrap_or_default(),
            avatar_tag: None,
            last_used: None,
        };
        self.active = Some(account.id.clone());
        self.accounts.push(account.clone());
        Some(account)
    }
}

/// A human-readable device name for the dashboard (e.g. the host name).
pub(crate) fn device_name() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "Koi Desktop".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(id: &str, user: &str) -> Account {
        Account {
            id: id.to_owned(),
            server_url: "https://jelly.example.com".to_owned(),
            server_name: Some("My Jellyfin".to_owned()),
            user_id: format!("{user}-id"),
            user_name: user.to_owned(),
            avatar_tag: None,
            last_used: None,
        }
    }

    #[test]
    fn config_round_trips_through_toml_without_the_accounts() {
        let config = Config {
            device_id: "11111111-2222-3333-4444-555555555555".to_owned(),
            active: Some("a1".to_owned()),
            accounts: vec![account("a1", "alice"), account("a2", "bob")],
            ..Config::default()
        };
        let text = toml::to_string_pretty(&config).unwrap();
        let parsed: Config = toml::from_str(&text).unwrap();
        assert_eq!(parsed.device_id, config.device_id);
        assert_eq!(parsed.active.as_deref(), Some("a1"));
        // The accounts live in the shared `accounts.toml` (features/0021),
        // not in a window's config.
        assert!(!text.contains("[[accounts]]"), "{text}");
        assert_eq!(parsed.accounts.len(), 0);
    }

    /// The top bar's libraries are each server's own; the lists from before
    /// that move to every saved server once, and are not written again.
    #[test]
    fn library_choices_are_per_server_and_the_old_ones_move_once() {
        let mut other = account("a2", "bob");
        other.server_url = "https://other.example".to_owned();
        let mut config: Config = toml::from_str(
            "device_id = \"d\"\nhidden_libraries = [\"films\"]\nnav_order = [\"tv\", \"films\"]\n",
        )
        .unwrap();
        config.accounts = vec![account("a1", "alice"), other];
        let first = config.libraries_for("https://jelly.example.com");
        assert_eq!(first.hidden, ["films"]);
        assert_eq!(
            config.libraries_for("https://other.example").order,
            ["tv", "films"]
        );
        config.set_libraries_for("https://other.example", |l| l.hidden.clear());
        assert_eq!(
            config.libraries_for("https://jelly.example.com").hidden,
            ["films"]
        );
        assert_eq!(
            config.libraries_for("https://other.example").hidden,
            Vec::<String>::new()
        );
        let text = toml::to_string_pretty(&config).unwrap();
        assert!(!text.contains("hidden_libraries"), "{text}");
        let parsed: Config = toml::from_str(&text).unwrap();
        assert_eq!(parsed.libraries, config.libraries);
    }

    /// The countdown kept before 0 meant "at once": 0 there was "not set",
    /// so it reads as the default, and a length chosen then is kept.
    #[test]
    fn an_old_countdown_of_none_is_the_default_and_a_new_one_starts_at_once() {
        let read = |text: &str| toml::from_str::<Config>(text).unwrap().autoplay_secs();
        assert_eq!(read("autoplay_seconds = 0\n"), AUTOPLAY_DEFAULT);
        assert_eq!(read("autoplay_seconds = 15\n"), 15);
        assert_eq!(read("autoplay_seconds = 15\nautoplay_countdown = 0\n"), 0);
        let mut config = Config::default();
        let mut prefs = config.prefs();
        prefs.autoplay_seconds = 0;
        config.set_prefs(prefs);
        let text = toml::to_string_pretty(&config).unwrap();
        assert!(!text.contains("autoplay_seconds"), "{text}");
        assert_eq!(read(&text), 0);
    }

    /// A folder of its own for one test's config file.
    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("koi-config-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A config that reads but can't be understood is kept aside, never
    /// lost; saving writes the whole file and leaves nothing half-done.
    #[test]
    fn a_broken_config_is_kept_aside_and_saving_is_whole() {
        let dir = scratch("broken");
        let path = dir.join("config.toml");
        fs::write(&path, "this is [not toml").unwrap();
        let config = Config::load_or_init(&path).unwrap();
        assert!(!config.device_id.is_empty(), "started fresh");
        assert_eq!(
            fs::read_to_string(path.with_extension("toml.unreadable")).unwrap(),
            "this is [not toml",
            "the broken file is kept"
        );
        let again = Config::load_or_init(&path).unwrap();
        assert_eq!(again.device_id, config.device_id, "the fresh one was saved");
        assert!(
            !path.with_extension("toml.new").exists(),
            "no half-written file left"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    /// A config that can't be read at all is an error — not an empty config
    /// saved over it.
    #[test]
    fn an_unreadable_config_is_an_error_not_a_reset() {
        let dir = scratch("unreadable");
        // A folder where the file should be: reading it fails, and not with
        // "not found".
        let path = dir.join("config.toml");
        fs::create_dir_all(&path).unwrap();
        assert!(Config::load_or_init(&path).is_err());
        assert!(path.is_dir(), "left alone");
        let _ = fs::remove_dir_all(&dir);
    }

    /// Restoring a session doesn't know the server's name; the saved one
    /// stays.
    #[test]
    fn a_restore_keeps_the_saved_server_name() {
        let mut config = Config::default();
        let id = config.upsert_account(
            "https://s".to_owned(),
            "u1".to_owned(),
            "Alice".to_owned(),
            Some("Living Room".to_owned()),
            None,
        );
        config.upsert_account(
            "https://s".to_owned(),
            "u1".to_owned(),
            "Alice".to_owned(),
            None,
            None,
        );
        let account = config.accounts.iter().find(|a| a.id == id).unwrap();
        assert_eq!(account.server_name.as_deref(), Some("Living Room"));
    }

    /// A window (features/0021) signs in as the account it was opened
    /// for, and keeps its own choice when opened with none; a config from
    /// before the shared accounts file moves its accounts there once.
    #[test]
    fn a_window_signs_in_as_asked_and_old_accounts_move_to_the_shared_file() {
        let mut config = Config::default();
        let alice = config.upsert_account(
            "https://s".to_owned(),
            "u1".to_owned(),
            "Alice".to_owned(),
            None,
            None,
        );
        let bob = config.upsert_account(
            "https://s".to_owned(),
            "u2".to_owned(),
            "Bob".to_owned(),
            None,
            None,
        );
        assert!(config.accounts.iter().all(|a| a.last_used.is_some()));

        let config = config.for_window(Some(&alice));
        assert_eq!(config.active.as_deref(), Some(alice.as_str()));
        // Opened with none ("" or not at all): its own choice stays.
        let config = config.for_window(Some("")).for_window(None);
        assert_eq!(config.active.as_deref(), Some(alice.as_str()));

        // An older config's accounts move to an empty shared file…
        let dir = std::env::temp_dir().join(format!("koi-shared-{}", std::process::id()));
        let path = dir.join(crate::accounts::FILE);
        let _ = std::fs::remove_dir_all(&dir);
        let mut older = config;
        older.take_shared_accounts(Vec::new(), &path);
        assert_eq!(crate::accounts::load(&path).unwrap().len(), 2);
        // …and once it has some, the shared file is what counts.
        let mut fresh = Config::default();
        fresh.take_shared_accounts(crate::accounts::load(&path).unwrap(), &path);
        assert!(fresh.accounts.iter().any(|a| a.id == bob));
        // Another window's older config with an account the file lacks:
        // added to it, not lost.
        let mut window = Config::default();
        window.upsert_account(
            "https://s".to_owned(),
            "u3".to_owned(),
            "TestUser".to_owned(),
            None,
            None,
        );
        window.take_shared_accounts(crate::accounts::load(&path).unwrap(), &path);
        assert_eq!(window.accounts.len(), 3);
        assert_eq!(crate::accounts::load(&path).unwrap().len(), 3);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(next_window(None), 2);
        assert_eq!(next_window(Some(2)), 3);
    }

    #[test]
    fn upsert_updates_in_place_and_remove_repoints_active() {
        let mut config = Config::default();
        let id1 = config.upsert_account(
            "https://s".to_owned(),
            "u1".to_owned(),
            "Alice".to_owned(),
            None,
            None,
        );
        let id1_again = config.upsert_account(
            "https://s".to_owned(),
            "u1".to_owned(),
            "Alice Renamed".to_owned(),
            None,
            Some("tag".to_owned()),
        );
        assert_eq!(id1, id1_again, "same (server,user) updates in place");
        assert_eq!(config.accounts.len(), 1);
        assert_eq!(config.accounts[0].user_name, "Alice Renamed");

        let id2 = config.upsert_account(
            "https://s".to_owned(),
            "u2".to_owned(),
            "Bob".to_owned(),
            None,
            None,
        );
        assert_eq!(config.accounts.len(), 2);
        assert_eq!(config.active.as_deref(), Some(id2.as_str()));

        config.remove_account(&id2);
        assert_eq!(config.accounts.len(), 1);
        assert_eq!(
            config.active.as_deref(),
            Some(id1.as_str()),
            "active repoints"
        );
    }
}
