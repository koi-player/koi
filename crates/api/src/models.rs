//! Wire DTOs for the Jellyfin API.
//!
//! Hand-written serde structs modelling only the fields Koi uses; serde
//! ignores unknown fields, so we don't transcribe the whole spec (`docs/03 §3.3`).
//! Server-optional fields are `Option`. JSON keys are `PascalCase`.

use serde::Deserialize;

use crate::auth::AccessToken;

/// `PublicSystemInfo` — the unauthenticated server descriptor returned by
/// `GET /System/Info/Public` (`docs/04 §4.2`). Used to confirm a URL really is a
/// Jellyfin server and to read its name/version.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
#[non_exhaustive]
pub struct PublicSystemInfo {
    /// The server's display name.
    pub server_name: Option<String>,
    /// The Jellyfin server version (e.g. `"10.11.11"`).
    pub version: Option<String>,
    /// The server's stable unique id.
    pub id: Option<String>,
    /// The product name (e.g. `"Jellyfin Server"`).
    pub product_name: Option<String>,
    /// The host operating system.
    pub operating_system: Option<String>,
}

impl PublicSystemInfo {
    /// Whether this response is plausibly from a Jellyfin server. A real server
    /// always returns an `Id`; a reachable-but-wrong server (or `{}`) will not.
    pub(crate) fn looks_like_jellyfin(&self) -> bool {
        self.id.is_some()
    }
}

/// `AuthenticationResult` — the response to `POST /Users/AuthenticateByName`
/// (`docs/04 §4.1`). Carries the user access token and the authenticated user.
///
/// `access_token` is the redacting [`AccessToken`], so the secret never leaks
/// through this struct's `Debug`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
#[non_exhaustive]
pub struct AuthenticationResult {
    /// The user access token to carry in the `Authorization` header thereafter.
    pub access_token: Option<AccessToken>,
    /// The authenticated user.
    pub user: Option<UserDto>,
    /// The server's id.
    pub server_id: Option<String>,
}

/// `QuickConnectResult` — the state of a Quick Connect request, from
/// `POST /QuickConnect/Initiate` and `GET /QuickConnect/Connect`. The user
/// types [`code`](Self::code) into a device that is already signed in; the
/// [`secret`](Self::secret) is what this client polls with and finally
/// signs in with. Not `Debug`-printed in full: the secret is a credential.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
#[non_exhaustive]
pub struct QuickConnectResult {
    /// Whether a signed-in user has approved the request.
    #[serde(default)]
    pub authenticated: bool,
    /// The secret identifying the request. Never shown or logged.
    pub secret: String,
    /// The six-digit code the user types on the other device.
    pub code: String,
}

impl std::fmt::Debug for QuickConnectResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("QuickConnectResult")
            .field("authenticated", &self.authenticated)
            .field("secret", &"<redacted>")
            .field("code", &self.code)
            .finish()
    }
}

/// `UserDto` — a Jellyfin user, modelling only the fields Koi uses. Returned
/// by `GET /Users/Me` and embedded in [`AuthenticationResult`].
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
#[non_exhaustive]
pub struct UserDto {
    /// The user's stable id.
    pub id: Option<String>,
    /// The user's display name.
    pub name: Option<String>,
    /// The user's avatar (`Primary` image) tag, if they've set one.
    pub primary_image_tag: Option<String>,
    /// What the user may do (`Policy`); only the administrator flag is read.
    pub policy: Option<UserPolicy>,
    /// When they last signed in, in Jellyfin's UTC form (see
    /// [`crate::time::parse_utc`]).
    pub last_login_date: Option<String>,
}

/// `UserPolicy` — the part of a user's policy Koi reads.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
#[non_exhaustive]
pub struct UserPolicy {
    /// Whether the user administers the server.
    pub is_administrator: bool,
}

/// The `{ "Items": [...] }` envelope most Jellyfin list endpoints return
/// (`/UserViews`, `/UserItems/Resume`, `/Shows/NextUp`). We read only the page of
/// items; the count/paging fields are ignored. (`/Items/Latest` is the exception —
/// it returns a bare array, decoded straight into `Vec<BaseItemDto>`.)
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct QueryResult {
    #[serde(default)]
    pub(crate) items: Vec<BaseItemDto>,
    /// How many items match in all (when asked for), not just this page.
    #[serde(default)]
    pub(crate) total_record_count: u32,
}

/// `GET /MediaSegments/{itemId}`'s answer.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct SegmentList {
    #[serde(default)]
    pub(crate) items: Vec<MediaSegmentDto>,
}

/// What part of a video a [`MediaSegmentDto`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum SegmentKind {
    Intro,
    Outro,
    Recap,
    Preview,
    Commercial,
    /// `Unknown`, or a kind added after this client.
    #[serde(other)]
    Unknown,
}

/// One part of a video the server knows (`MediaSegmentDto`, Jellyfin 10.10
/// and later): an intro, the credits, a recap… — from whichever provider
/// found it (Intro Skipper, chapter names, EDL files).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
#[non_exhaustive]
pub struct MediaSegmentDto {
    #[serde(rename = "Type")]
    pub kind: SegmentKind,
    pub start_ticks: i64,
    pub end_ticks: i64,
}

impl MediaSegmentDto {
    /// A segment for tests and the dev preview.
    pub fn new(kind: SegmentKind, start_ticks: i64, end_ticks: i64) -> Self {
        Self {
            kind,
            start_ticks,
            end_ticks,
        }
    }
}

/// What narrows an item query beyond its words and kinds — `GET /Items`'s
/// own filters. The default narrows nothing and keeps the server's order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools, reason = "independent filter switches")]
pub struct ItemFilter {
    /// Released in one of these years (`years`).
    pub years: Vec<u32>,
    /// In any of these genres (`genres`, `|`-separated).
    pub genres: Vec<String>,
    /// Watched, or not (`isPlayed`).
    pub played: Option<bool>,
    /// Only those part watched (`filters=IsResumable`).
    pub resumable: bool,
    /// Only the user's favourites (`isFavorite`).
    pub favourite: bool,
    /// The order; `None` keeps the server's own (best match first).
    pub sort: Option<Sort>,
    /// With any of these parental ratings (`officialRatings`).
    pub official_ratings: Vec<String>,
    /// With any of these tags (`tags`).
    pub tags: Vec<String>,
    /// Having every one of these (`hasSubtitles` …).
    pub features: Vec<ItemFeature>,
    /// Of these kinds of video (`isHd`, `is4K`, `is3D`, `videoTypes`).
    pub video: Vec<VideoFilter>,
    /// A series that is continuing, or has ended (`seriesStatus`).
    pub series_status: Option<SeriesStatus>,
    /// Liked, or disliked, by the user (`filters=Likes`, `Dislikes`).
    pub liked: bool,
    pub disliked: bool,
}

impl ItemFilter {
    /// Whether it narrows or orders anything.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// Something an item can have, to filter by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemFeature {
    Subtitles,
    Trailer,
    SpecialFeatures,
    ThemeSong,
    ThemeVideo,
}

/// A kind of video, to filter by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoFilter {
    Hd,
    FourK,
    /// Not HD.
    Sd,
    ThreeD,
    BluRay,
    Dvd,
}

/// Whether a series is still being made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeriesStatus {
    Continuing,
    Ended,
}

/// An order for an item query (`sortBy`, `sortOrder`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sort {
    pub by: SortBy,
    pub descending: bool,
}

/// What to order items by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortBy {
    Name,
    /// The release date.
    Released,
    /// When it was added to the library.
    Added,
    /// The community rating.
    Rating,
}

impl SortBy {
    pub(crate) fn as_query(self) -> &'static str {
        match self {
            Self::Name => "SortName",
            Self::Released => "PremiereDate,SortName",
            Self::Added => "DateCreated,SortName",
            Self::Rating => "CommunityRating,SortName",
        }
    }
}

/// The genres and years the user's items of some kinds have — what a
/// filter can usefully offer (`GET /Items/Filters`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct FilterOptions {
    #[serde(default)]
    pub genres: Vec<String>,
    #[serde(default)]
    pub years: Vec<u32>,
    /// Parental ratings ("PG-13", "TV-MA").
    #[serde(default)]
    pub official_ratings: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

/// A library item — a movie, series, episode, or a user view/library — as
/// returned by the browse endpoints. Models only the fields Koi renders;
/// serde ignores the rest (`docs/03 §3.3`).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
#[non_exhaustive]
pub struct BaseItemDto {
    /// The item's stable id — used to build image URLs and to open the item.
    pub id: Option<String>,
    /// The display name (a movie/series title, or an episode title).
    pub name: Option<String>,
    /// The item kind, e.g. `"Movie"`, `"Series"`, `"Episode"` (JSON key `Type`).
    #[serde(rename = "Type")]
    pub item_type: Option<String>,
    /// For episodes: the parent series' name.
    pub series_name: Option<String>,
    /// For episodes: the parent series' id.
    pub series_id: Option<String>,
    /// For an episode: its season's name ("Season 2", "Specials").
    pub season_name: Option<String>,
    /// For an episode: its season's id.
    pub season_id: Option<String>,
    /// For an episode or a season: its series' poster tag.
    pub series_primary_image_tag: Option<String>,
    /// The release / production year.
    pub production_year: Option<i32>,
    /// For episodes: the episode number within its season.
    pub index_number: Option<i32>,
    /// For episodes: the season number.
    pub parent_index_number: Option<i32>,
    /// Total runtime in 100-ns "ticks" (10,000,000 per second).
    pub run_time_ticks: Option<i64>,
    /// The library kind for a user view, e.g. `"movies"`, `"tvshows"`.
    pub collection_type: Option<String>,
    /// Image tags keyed by kind; the `Primary` tag builds the poster URL.
    pub image_tags: Option<ImageTags>,
    /// Cache-busting tags for the item's backdrop (wide) images.
    #[serde(default)]
    pub backdrop_image_tags: Vec<String>,
    /// Per-user playback state (resume position, played flag).
    pub user_data: Option<UserItemDataDto>,
    /// A plot synopsis, when requested via `fields=Overview` (not returned by
    /// default — Jellyfin omits it from list responses unless asked for).
    pub overview: Option<String>,
    /// Genre names, when requested via `fields=Genres`.
    #[serde(default)]
    pub genres: Vec<String>,
    /// The content rating (e.g. `"TV-MA"`, `"16"`), when requested via
    /// `fields=OfficialRating`.
    pub official_rating: Option<String>,
    /// The audience score out of 10 — `IMDb`'s when the server takes its
    /// metadata from `OMDb`, otherwise `TMDb`'s.
    pub community_rating: Option<f32>,
    /// The critics' score, 0 to 100 — Rotten Tomatoes', from `OMDb`.
    pub critic_rating: Option<f32>,
    /// How many local trailer files Jellyfin has indexed for this item.
    /// Returned by default (no `fields=` needed) — unlike `remote_trailers`,
    /// this is just a count, not the trailer items themselves; fetch those
    /// via `GET /Items/{id}/LocalTrailers` once this is nonzero.
    #[serde(default)]
    pub local_trailer_count: u32,
    /// Remote (typically `YouTube`) trailer links, when requested via
    /// `fields=RemoteTrailers`.
    #[serde(default)]
    pub remote_trailers: Vec<RemoteTrailerDto>,
    /// A `BlurHash` per image — a few dozen characters each that decode to a
    /// blurred likeness of it, shown while the real image loads.
    pub image_blur_hashes: Option<ImageBlurHashes>,
    /// The item's files — one, usually — with their streams. Sent with a
    /// single item (`GET /Items/{id}`), or when asked for via
    /// `fields=MediaSources`.
    #[serde(default)]
    pub media_sources: Vec<MediaSourceInfo>,
    /// Cast and crew — with a single item, or `fields=People`.
    #[serde(default)]
    pub people: Vec<BaseItemPerson>,
    /// Chapters (scenes) — with a single item, or `fields=Chapters`.
    #[serde(default)]
    pub chapters: Vec<ChapterInfo>,
    /// Studios — with a single item, or `fields=Studios`.
    #[serde(default)]
    pub studios: Vec<NameIdPair>,
    /// When it first aired or came out, ISO 8601.
    pub premiere_date: Option<String>,
    /// For a series: `"Continuing"` or `"Ended"`.
    pub status: Option<String>,
    /// For a series: how many seasons and episodes the user can see.
    pub child_count: Option<i32>,
    /// A one-line tagline, when the metadata has one.
    #[serde(default)]
    pub taglines: Vec<String>,
    /// Trickplay (scrubbing thumbnails), per media source id, then per
    /// thumbnail width — with a single item, when the server made them.
    #[serde(default)]
    pub trickplay:
        std::collections::HashMap<String, std::collections::HashMap<String, TrickplayInfo>>,
}

/// One size of an item's trickplay thumbnails (`TrickplayInfo`): tile
/// sheets of `tile_width` × `tile_height` thumbnails, one every `interval`
/// milliseconds.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
#[non_exhaustive]
pub struct TrickplayInfo {
    pub width: u32,
    pub height: u32,
    pub tile_width: u32,
    pub tile_height: u32,
    pub thumbnail_count: u32,
    pub interval: u32,
}

/// A person on an item (`BaseItemPerson`): an actor and the part they
/// play, or a director, writer…
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
#[non_exhaustive]
pub struct BaseItemPerson {
    pub name: Option<String>,
    pub id: Option<String>,
    /// The part played, for an actor.
    pub role: Option<String>,
    /// `"Actor"`, `"Director"`, `"Writer"`, `"Producer"`, `"GuestStar"`…
    #[serde(rename = "Type")]
    pub kind: Option<String>,
    pub primary_image_tag: Option<String>,
}

/// A chapter of a video (`ChapterInfo`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
#[non_exhaustive]
pub struct ChapterInfo {
    pub start_position_ticks: i64,
    pub name: Option<String>,
    /// Set when the server has extracted a still for it.
    pub image_tag: Option<String>,
}

/// A name and an id (a studio, a genre item).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
#[non_exhaustive]
pub struct NameIdPair {
    pub name: Option<String>,
    pub id: Option<String>,
}

/// One playable file of an item (`MediaSourceInfo`): its id and its
/// streams, and the audio and subtitle streams the server would pick for
/// this user (by their language preferences).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
#[non_exhaustive]
pub struct MediaSourceInfo {
    pub id: Option<String>,
    #[serde(default)]
    pub media_streams: Vec<MediaStreamDto>,
    pub default_audio_stream_index: Option<i32>,
    /// `-1` or absent: no subtitles.
    pub default_subtitle_stream_index: Option<i32>,
    /// The file's container: `"matroska,webm"`, `"mov,mp4,m4a"`, …
    pub container: Option<String>,
    /// The whole file's bits per second.
    pub bitrate: Option<i64>,
    /// Bytes.
    pub size: Option<i64>,
}

/// One stream of a file (`MediaStream`): video, audio or subtitles.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
#[non_exhaustive]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Jellyfin's own flags on a stream"
)]
pub struct MediaStreamDto {
    /// `"Video"`, `"Audio"`, `"Subtitle"`, … (JSON key `Type`).
    #[serde(rename = "Type")]
    pub kind: Option<String>,
    /// The stream's index — in the file for an embedded stream; the server's
    /// own numbering for an external subtitle file.
    pub index: Option<i32>,
    pub codec: Option<String>,
    pub language: Option<String>,
    /// The server's name for it, e.g. `"English - Dolby TrueHD 7.1 - Default"`.
    pub display_title: Option<String>,
    /// The name inside the file, e.g. `"Commentary"`.
    pub title: Option<String>,
    pub profile: Option<String>,
    #[serde(default)]
    pub is_default: bool,
    #[serde(default)]
    pub is_forced: bool,
    /// Subtitles for the deaf and hard of hearing (SDH): Jellyfin 10.9 and
    /// later mark them; older servers say so only in the title.
    #[serde(default)]
    pub is_hearing_impaired: bool,
    /// A subtitle file beside the video rather than inside it.
    #[serde(default)]
    pub is_external: bool,
    pub width: Option<i32>,
    pub height: Option<i32>,
    /// `"SDR"`, `"HDR10"`, `"HDR10Plus"`, `"DOVI"`, `"DOVIWithHDR10"`, `"HLG"`…
    pub video_range_type: Option<String>,
    pub channels: Option<i32>,
    /// Bits per second.
    pub bit_rate: Option<i64>,
    /// Frames per second (video).
    pub average_frame_rate: Option<f32>,
    pub real_frame_rate: Option<f32>,
    /// Hz (audio).
    pub sample_rate: Option<i32>,
    pub bit_depth: Option<i32>,
    /// `"yuv420p10le"`, …
    pub pixel_format: Option<String>,
    /// `"5.1"`, `"stereo"`, …
    pub channel_layout: Option<String>,
    /// `"bt709"`, `"bt2020nc"`, …
    pub color_space: Option<String>,
    pub level: Option<f64>,
}

impl BaseItemDto {
    /// The `BlurHash` of the item's primary image (its poster), if the server
    /// sent one.
    pub fn primary_blur_hash(&self) -> Option<&str> {
        let tag = self.image_tags.as_ref()?.primary.as_deref()?;
        self.blur_hash(ImageType::Primary, tag)
    }

    /// The `BlurHash` of the item's image of `kind` with `tag`, if the
    /// server sent one.
    pub fn blur_hash(&self, kind: ImageType, tag: &str) -> Option<&str> {
        let hashes = self.image_blur_hashes.as_ref()?;
        let by_tag = match kind {
            ImageType::Primary => &hashes.primary,
            ImageType::Backdrop => &hashes.backdrop,
            ImageType::Thumb => &hashes.thumb,
            ImageType::Logo | ImageType::Chapter(_) | ImageType::Trickplay { .. } => return None,
        };
        by_tag.get(tag).map(String::as_str)
    }
}

/// `BlurHashes` by image kind, then by the image's tag.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
#[non_exhaustive]
pub struct ImageBlurHashes {
    #[serde(default)]
    pub primary: std::collections::HashMap<String, String>,
    #[serde(default)]
    pub backdrop: std::collections::HashMap<String, String>,
    #[serde(default)]
    pub thumb: std::collections::HashMap<String, String>,
}

/// One remote trailer entry (`BaseItemDto.RemoteTrailers`) — almost always a
/// `YouTube` URL for movies with no local trailer file.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
#[non_exhaustive]
pub struct RemoteTrailerDto {
    pub url: Option<String>,
    pub name: Option<String>,
}

/// Cache-busting image tags for an item, keyed by image kind. Only the kinds
/// Koi uses are modelled.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
#[non_exhaustive]
pub struct ImageTags {
    /// The primary image (poster) tag.
    pub primary: Option<String>,
    /// The thumb (landscape) image tag.
    pub thumb: Option<String>,
    /// The transparent title-logo tag, if the item has one.
    pub logo: Option<String>,
}

/// Per-user state for an item — the bits the home screen needs to show
/// "continue watching" progress.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
#[non_exhaustive]
pub struct UserItemDataDto {
    /// The item this is about — sent with live updates (`UserDataChanged`).
    pub item_id: Option<String>,
    /// How far through the item the user is, as a server-computed 0–100 percent.
    pub played_percentage: Option<f64>,
    /// The resume position, in 100-ns ticks.
    pub playback_position_ticks: Option<i64>,
    /// Whether the item is marked fully played.
    #[serde(default)]
    pub played: bool,
    /// Whether the user has made it one of their favourites.
    #[serde(default)]
    pub is_favorite: bool,
    /// How many times it has been played.
    #[serde(default)]
    pub play_count: i64,
    /// When it was last played (the server's UTC time, `YYYY-MM-DDT…`).
    pub last_played_date: Option<String>,
}

/// The kinds of item image Koi requests from
/// `GET /Items/{id}/Images/{type}` (`docs/04`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImageType {
    /// Poster / cover art (portrait).
    Primary,
    /// Backdrop / fanart (landscape).
    Backdrop,
    /// Thumb (landscape, often used for episodes).
    Thumb,
    /// Transparent title-treatment logo — not every item has one.
    Logo,
    /// A still of chapter `n` (a scene), the server's own extract.
    Chapter(u16),
    /// Tile sheet `sheet` of the trickplay thumbnails `width` px wide — not
    /// an item image as such (`/Videos/{id}/Trickplay/{width}/{sheet}.jpg`).
    Trickplay { width: u32, sheet: u32 },
}

impl ImageType {
    /// The path segment Jellyfin expects (`Primary`, `Backdrop`, `Thumb`, `Logo`,
    /// `Chapter/{n}`).
    pub(crate) fn as_path(self) -> std::borrow::Cow<'static, str> {
        match self {
            ImageType::Primary => "Primary".into(),
            ImageType::Backdrop => "Backdrop".into(),
            ImageType::Thumb => "Thumb".into(),
            ImageType::Logo => "Logo".into(),
            ImageType::Chapter(n) => format!("Chapter/{n}").into(),
            ImageType::Trickplay { width, sheet } => format!("{width}/{sheet}.jpg").into(),
        }
    }
}
