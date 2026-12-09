//! The tables of `config.toml`, one per part of the app. Each is written
//! whole, defaults included, so a default changed in a later Koi doesn't
//! change what a user already has; a field missing from the file (a new
//! setting) takes the default here.
//!
//! **Names** are `snake_case`, and never start with a group's name:
//! settings that would share a prefix are a table of their own
//! (`[playback.autoplay] countdown`, not `autoplay_countdown`).

use serde::{Deserialize, Serialize};

use crate::quality::Quality;
use crate::settings::{
    Equalizer, ItemView, Motion, NextEpisode, PosterSize, RatingSource, SearchButton, SkipMode,
    Speakers, SubtitleColour, SubtitleEdge, SubtitleMode, SubtitleSize, TextSize, Theme,
    UpdateChannel,
};

/// The countdown when none was chosen, in seconds.
pub const AUTOPLAY_DEFAULT: u32 = 10;

/// This window as the server sees it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Device {
    /// Stable device id (a UUID), generated once on first run.
    pub id: String,
    /// The account this window is on ([`crate::Account::id`]), if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_account: Option<String>,
}

/// How the app looks.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    /// Dark, light, or Windows' app mode.
    pub theme: Theme,
    /// How large text is.
    pub text_size: TextSize,
    /// How big the cover art is.
    pub poster_size: PosterSize,
    /// How much the app animates. `KOI_MOTION` overrides it for
    /// one run.
    pub motion: Motion,
    pub glass: Glass,
}

/// The glass.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Glass {
    /// How frosted it is, `0.0` (Clear) to `1.0` (Regular): between the
    /// design system's two glass presets.
    pub intensity: f32,
    /// `true` stops it following the operating system: frosted when its
    /// transparency effects are off, flat when a contrast theme is on.
    pub ignores_system: bool,
}

impl Default for Glass {
    fn default() -> Self {
        Self {
            intensity: 0.0,
            ignores_system: false,
        }
    }
}

/// Finding things.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Browsing {
    /// What the search button opens; a right-click opens the other.
    pub search_button: SearchButton,
    /// What a poster on Home opens.
    pub item_view: ItemView,
    pub ratings: Ratings,
}

/// Which sites' ratings show, in this order. In `[browsing.ratings]` it is
/// the default, for every account that hasn't chosen its own
/// (`[account."<id>".ratings.sites]`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ratings {
    /// Every site in the order they show in, those switched off among them:
    /// switching one on leaves it where it is. A site missing here (one
    /// added since) goes at the end.
    pub order: Vec<RatingSource>,
    /// Those switched on, shown on Home, a card or page and the player's
    /// pause screen. A site the server can't give (no Koi Enhanced) just
    /// doesn't show there.
    pub on: Vec<RatingSource>,
}

impl Default for Ratings {
    fn default() -> Self {
        Self {
            order: RatingSource::ALL.to_vec(),
            // With Jellyfin's own two among them, so some show without the
            // plugin too.
            on: vec![
                RatingSource::Imdb,
                RatingSource::Tomatoes,
                RatingSource::TomatoesAudience,
                RatingSource::Tmdb,
            ],
        }
    }
}

/// Ratings as one account has them, `[account."<id>".ratings]`. Each
/// server differs: whether it has Koi Enhanced, and which metadata sources
/// its two Jellyfin ratings come from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AccountRatings {
    /// Which sites Jellyfin's own two ratings are from. Jellyfin doesn't
    /// say: the server's metadata sources decide. Used without Koi
    /// Enhanced.
    pub community: RatingSource,
    pub critic: RatingSource,
    /// This account's own sites to show; none follows `[browsing.ratings]`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sites: Option<Ratings>,
}

impl AccountRatings {
    /// Jellyfin's own out of the box: TMDB for the community rating, Rotten
    /// Tomatoes' critics for the critic rating; the default sites.
    pub const DEFAULT: Self = Self {
        community: RatingSource::Tmdb,
        critic: RatingSource::Tomatoes,
        sites: None,
    };
}

impl Default for AccountRatings {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Watching.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[allow(clippy::struct_excessive_bools, reason = "independent on/off settings")]
pub struct Playback {
    /// The picture quality.
    pub quality: Quality,
    /// What the player does at an intro, recap or credits.
    pub skip: SkipMode,
    /// At a marked credits segment, the picture shrinks and what to watch
    /// next shows beside it.
    pub credits_view: bool,
    /// The time the video ends at, on a pill between the player's two
    /// groups of controls.
    pub show_ends_at: bool,
    /// The player's volume, 0–100, as last set.
    pub volume: f64,
    pub autoplay: Autoplay,
}

impl Default for Playback {
    fn default() -> Self {
        Self {
            quality: Quality::default(),
            skip: SkipMode::default(),
            credits_view: true,
            show_ends_at: true,
            volume: 100.0,
            autoplay: Autoplay::default(),
        }
    }
}

/// The next episode starting by itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Autoplay {
    pub start: NextEpisode,
    /// The countdown before it when it starts with the credits, in seconds, [`crate::AUTOPLAY_MAX`] at
    /// most; `0` starts it at once.
    pub countdown: u32,
}

impl Default for Autoplay {
    fn default() -> Self {
        Self {
            start: NextEpisode::default(),
            countdown: AUTOPLAY_DEFAULT,
        }
    }
}

/// How the player sounds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[allow(clippy::struct_excessive_bools, reason = "independent on/off settings")]
pub struct Audio {
    /// The channels sent to the sound output.
    pub speakers: Speakers,
    /// Every film and episode brought to about the same loudness.
    pub even_loudness: bool,
    /// Loud scenes quieter and quiet ones louder.
    pub night_mode: bool,
    /// The audio language a video starts with: its ISO 639-2 code, or
    /// empty for the video's own default track.
    pub language: String,
    /// How far the volume goes, in percent: 100, 150 or 200. Above 100 is
    /// a boost that lasts until the next video.
    pub max_volume: u32,
    /// The sound output, by mpv's name for it (`audio-device`), or empty
    /// to follow the system's default.
    pub device: String,
    /// How much later the sound plays than the picture, in milliseconds;
    /// below zero, earlier (Bluetooth headphones lag).
    pub delay_ms: i32,
    /// Dolby and DTS sent as they are, for a receiver to decode.
    pub passthrough: bool,
    /// Dialogue raised against music and effects when surround is mixed
    /// down to stereo.
    pub clearer_voices: bool,
    /// The equalizer's shape.
    pub equalizer: Equalizer,
    /// The custom equalizer's bands, low to high, in dB (-12 to 12): kept
    /// while another shape is chosen, for when Custom is chosen again.
    pub bands: [i8; EQ_BANDS],
}

/// How many bands the equalizer has.
pub const EQ_BANDS: usize = 6;

impl Default for Audio {
    fn default() -> Self {
        Self {
            speakers: Speakers::Auto,
            even_loudness: false,
            night_mode: false,
            language: String::new(),
            max_volume: 100,
            device: String::new(),
            delay_ms: 0,
            passthrough: false,
            clearer_voices: false,
            equalizer: Equalizer::Off,
            bands: [0; EQ_BANDS],
        }
    }
}

/// Which subtitles a film starts with, and how plain-text ones look.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Subtitles {
    /// Which subtitles a film starts with.
    pub mode: SubtitleMode,
    /// The language for [`SubtitleMode::Language`]: its ISO 639-2 code.
    pub language: String,
    pub size: SubtitleSize,
    /// Closed captions (SDH: subtitles that describe sounds too) first, in
    /// that language.
    pub sdh: bool,
    /// Plain-text subtitles' colour, and whether they are bold.
    pub colour: SubtitleColour,
    pub bold: bool,
    pub edge: Edge,
}

impl Default for Subtitles {
    fn default() -> Self {
        Self {
            mode: SubtitleMode::default(),
            language: "eng".to_owned(),
            size: SubtitleSize::default(),
            sdh: false,
            colour: SubtitleColour::White,
            bold: false,
            edge: Edge::default(),
        }
    }
}

/// What sets plain-text subtitles off the picture.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Edge {
    pub style: SubtitleEdge,
    pub colour: SubtitleColour,
}

impl Default for Edge {
    fn default() -> Self {
        Self {
            style: SubtitleEdge::Outline,
            colour: SubtitleColour::Black,
        }
    }
}

/// Koi's own updates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Updates {
    /// Which releases Koi updates to.
    pub channel: UpdateChannel,
    /// Koi asks GitHub for an update when it starts.
    pub check: bool,
}

impl Default for Updates {
    fn default() -> Self {
        Self {
            channel: UpdateChannel::default(),
            check: true,
        }
    }
}

/// The line to the server, as last measured: what Auto quality goes by.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Connection {
    /// Bits per second; `0` if never measured.
    pub bitrate: i64,
    /// When, in seconds since 1970.
    pub measured_at: u64,
}

/// What has been shown once and shouldn't be again.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Seen {
    /// The first-run setup was done or skipped.
    pub setup: bool,
    /// The welcome tour was shown, finished or skipped.
    pub welcome: bool,
    /// The id of the What's new notes last shown, so each set shows once.
    pub whats_new: String,
}

/// What one account chose, `[account."<id>"]`: two people on one server
/// see different libraries and choose for themselves.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AccountPrefs {
    /// The top bar's libraries.
    pub libraries: Libraries,
    pub discord: AccountDiscord,
    pub ratings: AccountRatings,
}

/// Discord, as one account has it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AccountDiscord {
    /// Discord shows the item's poster rather than Koi's icon. Discord
    /// loads it from the server itself, so the server's address goes to
    /// Discord: off until chosen.
    pub posters: bool,
}

/// The top bar's libraries, as one account has them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Libraries {
    /// Libraries left out of the top bar (their ids).
    pub hidden: Vec<String>,
    /// Their order in the top bar (ids); any not listed come after, in the
    /// server's order.
    pub order: Vec<String>,
}

/// Discord Rich Presence: "Watching *Dune*" on the user's Discord profile
/// while the player is open.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
#[allow(clippy::struct_excessive_bools, reason = "independent on/off settings")]
pub struct Discord {
    pub enabled: bool,
    /// The Discord application to show as (its "Application ID"); empty
    /// for the built-in one. `KOI_DISCORD_CLIENT_ID` overrides it for one
    /// run.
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

/// The Discord choices Settings shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools, reason = "independent on/off settings")]
pub struct DiscordPrefs {
    /// The integration at all. (Whether it shows posters is each account's
    /// own choice: [`AccountPrefs`].)
    pub on: bool,
    pub invites: bool,
    pub movies: bool,
    pub shows: bool,
    pub music: bool,
    /// Still shown while paused (otherwise cleared until playing again).
    pub paused: bool,
}

impl Default for DiscordPrefs {
    fn default() -> Self {
        Discord::default().prefs()
    }
}

/// Koi's own Discord application. Its name is what Discord shows when the
/// details line is not: "Watching Koi".
const DISCORD_CLIENT_ID: &str = "1575144366723309588";

impl Discord {
    /// The choices Settings shows.
    pub fn prefs(&self) -> DiscordPrefs {
        DiscordPrefs {
            on: self.enabled,
            invites: self.invites,
            movies: self.movies,
            shows: self.shows,
            music: self.music,
            paused: self.while_paused,
        }
    }

    pub fn set_prefs(&mut self, prefs: DiscordPrefs) {
        self.enabled = prefs.on;
        self.invites = prefs.invites;
        self.movies = prefs.movies;
        self.shows = prefs.shows;
        self.music = prefs.music;
        self.while_paused = prefs.paused;
    }

    /// The application to show as, if presence is on and there is one.
    pub fn client_id(&self) -> Option<String> {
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
