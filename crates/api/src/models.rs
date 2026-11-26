//! Wire DTOs for the Jellyfin API.
//!
//! Hand-written serde structs modelling only the fields JellyRS uses; serde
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

/// `UserDto` — a Jellyfin user, modelling only the fields JellyRS uses. Returned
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
}

/// What narrows an item query beyond its words and kinds — `GET /Items`'s
/// own filters. The default narrows nothing and keeps the server's order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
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
}

impl ItemFilter {
    /// Whether it narrows or orders anything.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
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
}

/// A library item — a movie, series, episode, or a user view/library — as
/// returned by the browse endpoints. Models only the fields JellyRS renders;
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
}

impl BaseItemDto {
    /// The `BlurHash` of the item's primary image (its poster), if the server
    /// sent one.
    pub fn primary_blur_hash(&self) -> Option<&str> {
        let tag = self.image_tags.as_ref()?.primary.as_deref()?;
        self.image_blur_hashes
            .as_ref()?
            .primary
            .get(tag)
            .map(String::as_str)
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
/// JellyRS uses are modelled.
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
}

/// The kinds of item image JellyRS requests from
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
}

impl ImageType {
    /// The path segment Jellyfin expects (`Primary` / `Backdrop` / `Thumb` / `Logo`).
    pub(crate) fn as_path(self) -> &'static str {
        match self {
            ImageType::Primary => "Primary",
            ImageType::Backdrop => "Backdrop",
            ImageType::Thumb => "Thumb",
            ImageType::Logo => "Logo",
        }
    }
}
