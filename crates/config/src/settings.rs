//! The kinds of value a setting takes, as they are kept in the file. What
//! each one does to the app (a scale applied to the type, a theme resolved
//! against Windows') is the app's; the names here are the file's and must
//! not change without a migration (`migrations.rs`).

use serde::{Deserialize, Serialize};

/// What the search button at the top of the window opens.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SearchButton {
    /// The quick switcher, over the page.
    #[default]
    Quick,
    /// The search page, with everything and its filters.
    Page,
}

/// What a poster on Home opens.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ItemView {
    /// The detail card it zooms into, over the page — Enlarge goes on to
    /// the detail page.
    #[default]
    Card,
    /// The detail page, straight away.
    Page,
}

/// What the player does when a segment begins: an intro, a recap, credits.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SkipMode {
    /// Shows a button to skip it.
    #[default]
    Ask,
    /// Skips it on its own — once: going back into it plays it.
    Auto,
    /// Neither.
    Off,
}

/// When the next episode starts by itself.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NextEpisode {
    /// When the credits begin, after a countdown.
    Credits,
    /// When the episode has played to its end.
    #[default]
    End,
    /// Never: the player stays on the episode's last picture.
    Off,
}

/// Which releases Koi updates to. The app's updater has
/// its own type for it (`api::releases::Channel`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UpdateChannel {
    #[default]
    Stable,
    /// The nightly builds of `main` too.
    Beta,
}

/// How much the app animates. The design system has its own
/// type for it (`koi_ui::ui::motion::Setting`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Motion {
    /// Follow the operating system's animation setting.
    System,
    #[default]
    Full,
    Reduced,
    Off,
}

/// Which subtitles a film starts with, unless chosen for it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SubtitleMode {
    /// What the server picks for the user (its own settings).
    #[default]
    Server,
    /// The first in the chosen language, if there is one.
    Language,
    /// None.
    Off,
}

/// The channels the player sends to the sound output.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Speakers {
    /// What the device takes: surround on a surround device, else stereo.
    #[default]
    Auto,
    /// Always two channels, surround mixed down with the voices in left
    /// and right.
    Stereo,
    #[serde(rename = "5.1")]
    Surround51,
    #[serde(rename = "7.1")]
    Surround71,
}

impl Speakers {
    pub const ALL: [Self; 4] = [Self::Auto, Self::Stereo, Self::Surround51, Self::Surround71];
}

/// The equalizer: off, one of a few shapes, or the person's own bands.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Equalizer {
    #[default]
    Off,
    /// For thin laptop speakers and earbuds.
    MoreBass,
    /// For a booming soundbar, or the neighbours.
    LessBass,
    /// Treble lifted, for a muffled mix.
    Brighter,
    /// The speech range lifted.
    Vocal,
    /// Less of the deep bass small speakers can't play, more of the
    /// middle, so they sound fuller.
    SmallSpeakers,
    /// The bands as the person set them (`Audio::bands`).
    Custom,
}

impl Equalizer {
    pub const ALL: [Self; 7] = [
        Self::Off,
        Self::MoreBass,
        Self::LessBass,
        Self::Brighter,
        Self::Vocal,
        Self::SmallSpeakers,
        Self::Custom,
    ];
}

/// How large subtitles are.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SubtitleSize {
    Small,
    #[default]
    Normal,
    Large,
    Larger,
}

impl SubtitleSize {
    pub const ALL: [Self; 4] = [Self::Small, Self::Normal, Self::Large, Self::Larger];

    /// mpv's `sub-scale` for it.
    pub fn scale(self) -> f64 {
        match self {
            Self::Small => 0.8,
            Self::Normal => 1.0,
            Self::Large => 1.25,
            Self::Larger => 1.5,
        }
    }
}

/// A colour for subtitles that are plain text (SRT, `WebVTT`; styled ASS
/// keeps its own): for the words, and for what sets them off the picture.
/// The eight colours TV captions offer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SubtitleColour {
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
    pub const ALL: [Self; 8] = [
        Self::White,
        Self::Yellow,
        Self::Green,
        Self::Cyan,
        Self::Blue,
        Self::Magenta,
        Self::Red,
        Self::Black,
    ];

    pub fn name(self) -> &'static str {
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
    pub fn rgb(self) -> [u8; 3] {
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
pub enum SubtitleEdge {
    None,
    #[default]
    Outline,
    Shadow,
    Box,
}

impl SubtitleEdge {
    pub const ALL: [Self; 4] = [Self::None, Self::Outline, Self::Shadow, Self::Box];

    pub fn name(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Outline => "Outline",
            Self::Shadow => "Shadow",
            Self::Box => "Box",
        }
    }
}

/// How big the cover art is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PosterSize {
    Small,
    #[default]
    Medium,
    Large,
    #[serde(rename = "extra-large")]
    ExtraLarge,
}

impl PosterSize {
    pub const ALL: [Self; 4] = [Self::Small, Self::Medium, Self::Large, Self::ExtraLarge];

    /// What a card's width is multiplied by (medium is the size the app
    /// was designed at).
    pub fn scale(self) -> f32 {
        match self {
            Self::Small => 0.8,
            Self::Medium => 1.0,
            Self::Large => 1.25,
            Self::ExtraLarge => 1.55,
        }
    }
}

/// How large text is: five steps around the size the app
/// was designed at. What each step multiplies the type by is the design
/// system's (`ui::tokens::text::STEPS`, in this order).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TextSize {
    Smaller,
    #[default]
    Default,
    Larger,
    EvenLarger,
    Largest,
}

impl TextSize {
    pub const ALL: [Self; 5] = [
        Self::Smaller,
        Self::Default,
        Self::Larger,
        Self::EvenLarger,
        Self::Largest,
    ];
}

/// A site whose rating Koi can show: any of them through Koi Enhanced,
/// and the two the user says Jellyfin's own ratings are from without it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RatingSource {
    Imdb,
    /// Rotten Tomatoes' critics (the Tomatometer).
    Tomatoes,
    /// Rotten Tomatoes' audience (the Popcornmeter).
    TomatoesAudience,
    Metacritic,
    MetacriticUsers,
    Letterboxd,
    Trakt,
    Tmdb,
    RogerEbert,
    MyAnimeList,
}

impl RatingSource {
    pub const ALL: [Self; 10] = [
        Self::Imdb,
        Self::Tomatoes,
        Self::TomatoesAudience,
        Self::Metacritic,
        Self::MetacriticUsers,
        Self::Letterboxd,
        Self::Trakt,
        Self::Tmdb,
        Self::RogerEbert,
        Self::MyAnimeList,
    ];
}

/// Dark, light, or Windows' app mode.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Theme {
    #[default]
    Dark,
    Light,
    /// Whatever Windows' app mode is, changing when it does.
    System,
}

impl Theme {
    pub const ALL: [Self; 3] = [Self::Dark, Self::Light, Self::System];
}
