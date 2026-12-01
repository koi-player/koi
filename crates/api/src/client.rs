//! The async Jellyfin HTTP client (`reqwest`) and server discovery.
//!
//! Every request carries the `Authorization: MediaBrowser …` header
//! (`docs/04 §4.1`) via [`AuthContext`]. TLS uses rustls with the `ring` crypto
//! provider — installed once here — to avoid the `aws-lc-rs` build dependency on
//! the windows-gnu toolchain (ADR-0003).

use std::sync::Once;
use std::time::Duration;

use reqwest::{Method, StatusCode};
use serde::Serialize;
use url::Url;

/// What a server said about a picture it sent, to ask later whether it
/// changed (`ETag`, `Last-Modified`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Validators {
    pub etag: Option<String>,
    pub last_modified: Option<String>,
}

/// The answer to [`Client::image_if_changed`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageFetch {
    /// The copy asked about is still the picture.
    NotModified,
    /// The picture, and what to ask about it next time.
    Fresh {
        bytes: Vec<u8>,
        validators: Validators,
    },
}

use crate::auth::{AccessToken, AuthContext};
use crate::error::{Error, Result};
use crate::models::{
    AuthenticationResult, BaseItemDto, FilterOptions, ImageType, ItemFeature, ItemFilter,
    MediaSegmentDto, PublicSystemInfo, QueryResult, QuickConnectResult, SegmentList, SeriesStatus,
    UserDto, VideoFilter,
};
use crate::server_url::{candidate_base_urls, endpoint_url};

/// Connect timeout — short enough that an unreachable server surfaces an error
/// rather than hanging the UI's in-flight task.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Overall per-request timeout — generous for slow home servers.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Install the rustls `ring` crypto provider as the process default, once.
///
/// `reqwest` is built with `rustls-no-provider`, so it relies on a process
/// default provider being installed; `ring` avoids the `aws-lc-rs` cmake/NASM
/// build dependency (ADR-0003).
pub(crate) fn install_crypto_provider() {
    static INIT: Once = Once::new();
    INIT.call_once(|| {
        // A prior install by another component is fine — ignore the result.
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}

fn build_http_client() -> Result<reqwest::Client> {
    install_crypto_provider();
    reqwest::Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(REQUEST_TIMEOUT)
        .build()
        .map_err(Error::Network)
}

/// A handle to one Jellyfin server. Holds a `reqwest::Client` (cheap to clone —
/// `Arc` inside), the validated base URL, and the [`AuthContext`].
///
/// Construct with [`Client::new`] for a known base URL (e.g. restoring a saved
/// session) or [`connect`] to discover one from user input.
#[derive(Debug, Clone)]
pub struct Client {
    http: reqwest::Client,
    base: Url,
    auth: AuthContext,
}

impl Client {
    /// Build a client bound to an already-validated base URL.
    ///
    /// # Errors
    /// Returns [`Error::InvalidUrl`] if `base_url` doesn't parse, or
    /// [`Error::Network`] if the HTTP client can't be constructed.
    pub fn new(base_url: &str, auth: AuthContext) -> Result<Self> {
        let base =
            Url::parse(base_url).map_err(|e| Error::InvalidUrl(format!("{base_url}: {e}")))?;
        Ok(Self {
            http: build_http_client()?,
            base,
            auth,
        })
    }

    /// The validated base URL this client talks to.
    pub fn base_url(&self) -> &str {
        self.base.as_str()
    }

    /// The authentication context (read-only).
    pub fn auth(&self) -> &AuthContext {
        &self.auth
    }

    /// The server's address as a [`Url`], base path included.
    pub(crate) fn base(&self) -> &Url {
        &self.base
    }

    /// Mutable access to the auth context — e.g. to set the token after login.
    pub fn auth_mut(&mut self) -> &mut AuthContext {
        &mut self.auth
    }

    /// Start a request to `path` (must start with `/`) with the `Authorization`
    /// header attached. Every request routes through here (`docs/04 §4.1`).
    pub(crate) fn request(&self, method: Method, path: &str) -> reqwest::RequestBuilder {
        self.request_with_query(method, path, &[])
    }

    /// Like [`Client::request`] but appends percent-encoded `query` pairs to the
    /// URL (via the `url` crate, so values are escaped correctly).
    pub(crate) fn request_with_query(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, &str)],
    ) -> reqwest::RequestBuilder {
        let mut url = endpoint_url(&self.base, path);
        if !query.is_empty() {
            let mut pairs = url.query_pairs_mut();
            for (key, value) in query {
                pairs.append_pair(key, value);
            }
        }
        self.http
            .request(method, url)
            .header(reqwest::header::AUTHORIZATION, self.auth.header_value())
    }

    /// `GET /System/Info/Public` — the unauthenticated server descriptor;
    /// confirms the URL is a Jellyfin server and reports its name/version
    /// (`docs/04 §4.2`).
    ///
    /// # Errors
    /// [`Error::Network`] if the server is unreachable, [`Error::Unauthorized`]
    /// on 401, [`Error::Http`] on other non-success statuses, or
    /// [`Error::Decode`] if the body isn't valid `PublicSystemInfo`.
    pub async fn public_system_info(&self) -> Result<PublicSystemInfo> {
        let response = self
            .request(Method::GET, "/System/Info/Public")
            .send()
            .await?;
        read_json(response).await
    }

    /// `POST /Users/AuthenticateByName` — log in with username + password
    /// (`docs/04 §4.1`). The body uses `Pw` (not `Password`); passwordless users
    /// pass an empty `password`. The returned [`AuthenticationResult`] carries the
    /// access token to install with [`Client::auth_mut`] for subsequent requests.
    ///
    /// # Errors
    /// [`Error::Unauthorized`] on bad credentials (401), [`Error::Network`] if
    /// unreachable, [`Error::Http`] on other statuses, [`Error::Decode`] on a bad
    /// body.
    pub async fn authenticate_by_name(
        &self,
        username: &str,
        password: &str,
    ) -> Result<AuthenticationResult> {
        let body = AuthenticateByNameRequest {
            username,
            pw: password,
        };
        let response = self
            .request(Method::POST, "/Users/AuthenticateByName")
            .json(&body)
            .send()
            .await?;
        read_json(response).await
    }

    /// Whether this client talks to its server over HTTPS. A password sent
    /// over a client where this is `false` can be read on the network.
    pub fn is_secure(&self) -> bool {
        self.base.scheme() == "https"
    }

    /// `GET /QuickConnect/Enabled` — whether the server allows Quick Connect.
    /// Needs no sign-in.
    ///
    /// # Errors
    /// [`Error::Network`] if unreachable, [`Error::Http`] / [`Error::Decode`]
    /// otherwise.
    pub async fn quick_connect_enabled(&self) -> Result<bool> {
        let response = self
            .request(Method::GET, "/QuickConnect/Enabled")
            .send()
            .await?;
        read_json(response).await
    }

    /// `POST /QuickConnect/Initiate` — start a Quick Connect request. The
    /// server takes this device's name and id from the `Authorization`
    /// header; the result carries the code to show and the secret to poll
    /// with. Requests expire after ten minutes (server-side).
    ///
    /// # Errors
    /// [`Error::Unauthorized`] if Quick Connect is switched off on the server;
    /// otherwise as for the other calls.
    pub async fn quick_connect_initiate(&self) -> Result<QuickConnectResult> {
        let response = self
            .request(Method::POST, "/QuickConnect/Initiate")
            .send()
            .await?;
        read_json(response).await
    }

    /// `GET /QuickConnect/Connect?secret=…` — the current state of a Quick
    /// Connect request: has it been approved yet?
    ///
    /// # Errors
    /// [`Error::Http`] with status 404 once the request has expired (or the
    /// secret is unknown); [`Error::Unauthorized`] if Quick Connect was
    /// switched off meanwhile.
    pub async fn quick_connect_state(&self, secret: &str) -> Result<QuickConnectResult> {
        let response = self
            .request_with_query(Method::GET, "/QuickConnect/Connect", &[("secret", secret)])
            .send()
            .await?;
        read_json(response).await
    }

    /// `POST /Users/AuthenticateWithQuickConnect` — sign in with an approved
    /// Quick Connect request's secret. Answers like
    /// [`Client::authenticate_by_name`].
    ///
    /// # Errors
    /// [`Error::Http`] 404 if the request is unknown, expired or not approved;
    /// otherwise as for the other calls.
    pub async fn authenticate_with_quick_connect(
        &self,
        secret: &str,
    ) -> Result<AuthenticationResult> {
        let body = QuickConnectRequest { secret };
        let response = self
            .request(Method::POST, "/Users/AuthenticateWithQuickConnect")
            .json(&body)
            .send()
            .await?;
        read_json(response).await
    }

    /// `POST /Sessions/Capabilities/Full`: what this session can do, so the
    /// server lists it properly under its devices — with `icon_url` as its
    /// picture — and lets its dashboard use `commands` on it (e.g.
    /// `DisplayMessage`, "Send message").
    ///
    /// `SupportsMediaControl` must be `true` for the dashboard to show the
    /// session's controls, "Send message" among them: the server counts a
    /// session as remote-controllable only then (`SessionInfo.cs`). It
    /// also makes Koi a target other apps can send `Play`/`Playstate` to;
    /// those are not handled yet and are ignored.
    ///
    /// # Errors
    /// The usual network and HTTP errors.
    pub async fn report_capabilities(&self, icon_url: &str, commands: &[&str]) -> Result<()> {
        let body = serde_json::json!({
            "PlayableMediaTypes": ["Video", "Audio"],
            "SupportedCommands": commands,
            "SupportsMediaControl": true,
            "SupportsPersistentIdentifier": true,
            "IconUrl": icon_url,
            "DeviceProfile": device_profile(),
        });
        let response = self
            .request(Method::POST, "/Sessions/Capabilities/Full")
            .json(&body)
            .send()
            .await?;
        check(response).await?;
        Ok(())
    }

    /// `POST /Sessions/Logout` — ends this session on the server, so its
    /// access token stops working there too (not only forgotten here).
    ///
    /// # Errors
    /// [`Error::Network`] if unreachable, [`Error::Unauthorized`] if the
    /// token had already expired, [`Error::Http`] otherwise.
    pub async fn logout(&self) -> Result<()> {
        let response = self
            .request(Method::POST, "/Sessions/Logout")
            .send()
            .await?;
        check(response).await.map(drop)
    }

    /// `GET /Users/Me` — the current user for the active token (`docs/04 §4.1`).
    /// Used to restore a session: a saved token that still resolves to a user is
    /// valid; a 401 means it expired and the user must log in again.
    ///
    /// # Errors
    /// [`Error::Unauthorized`] if the token is missing/expired (401); otherwise as
    /// for the other calls.
    pub async fn current_user(&self) -> Result<UserDto> {
        let response = self.request(Method::GET, "/Users/Me").send().await?;
        read_json(response).await
    }

    /// The server's users this user may see, with their pictures — for
    /// putting faces to the names a watch-together group lists
    /// (features/0010). `GET /Users` for an administrator; anyone else gets
    /// `GET /Users/Public`, the users shown on the server's sign-in page.
    ///
    /// # Errors
    /// The usual network, HTTP and decode errors (of `/Users/Public`).
    pub async fn users(&self) -> Result<Vec<UserDto>> {
        let all = self.request(Method::GET, "/Users").send().await?;
        if all.status().is_success() {
            return read_json(all).await;
        }
        let public = self.request(Method::GET, "/Users/Public").send().await?;
        read_json(public).await
    }
}

/// Browse endpoints that feed the home screen (`docs/04`). Each is best-effort
/// from the caller's view: an empty list is a valid, common result.
impl Client {
    /// `GET /UserViews` — the user's libraries ("Movies", "TV Shows", …). Each
    /// returned [`BaseItemDto`] carries a `collection_type`.
    ///
    /// # Errors
    /// [`Error::Unauthorized`] on 401, [`Error::Network`] if unreachable,
    /// [`Error::Http`] / [`Error::Decode`] otherwise.
    pub async fn user_views(&self, user_id: &str) -> Result<Vec<BaseItemDto>> {
        let response = self
            .request_with_query(Method::GET, "/UserViews", &[("userId", user_id)])
            .send()
            .await?;
        let result: QueryResult = read_json(response).await?;
        Ok(result.items)
    }

    /// `GET /UserItems/Resume` — "Continue Watching": in-progress video items,
    /// most-recently-played first, capped at `limit`.
    ///
    /// # Errors
    /// As for [`Client::user_views`].
    pub async fn resume_items(&self, user_id: &str, limit: u32) -> Result<Vec<BaseItemDto>> {
        let limit = limit.to_string();
        let response = self
            .request_with_query(
                Method::GET,
                "/UserItems/Resume",
                &[
                    ("userId", user_id),
                    ("limit", limit.as_str()),
                    ("mediaTypes", "Video"),
                    ("fields", "Overview,Genres,OfficialRating,RemoteTrailers"),
                ],
            )
            .send()
            .await?;
        let result: QueryResult = read_json(response).await?;
        Ok(result.items)
    }

    /// `GET /Shows/NextUp` — the next unwatched episode for each in-progress
    /// series, capped at `limit`.
    ///
    /// # Errors
    /// As for [`Client::user_views`].
    pub async fn next_up(&self, user_id: &str, limit: u32) -> Result<Vec<BaseItemDto>> {
        let limit = limit.to_string();
        let response = self
            .request_with_query(
                Method::GET,
                "/Shows/NextUp",
                &[
                    ("userId", user_id),
                    ("limit", limit.as_str()),
                    ("fields", "Overview,Genres,OfficialRating,RemoteTrailers"),
                ],
            )
            .send()
            .await?;
        let result: QueryResult = read_json(response).await?;
        Ok(result.items)
    }

    /// `GET /Shows/{series_id}/Seasons` — a series' seasons, in order, with
    /// the user's own data (watched, unplayed counts).
    ///
    /// # Errors
    /// As for [`Client::user_views`].
    pub async fn seasons(&self, user_id: &str, series_id: &str) -> Result<Vec<BaseItemDto>> {
        let path = format!("/Shows/{series_id}/Seasons");
        let response = self
            .request_with_query(Method::GET, &path, &[("userId", user_id)])
            .send()
            .await?;
        let result: QueryResult = read_json(response).await?;
        Ok(result.items)
    }

    /// `GET /Shows/{series_id}/Episodes` — every episode of a series, in
    /// order, each with its season, synopsis, picture and the user's
    /// progress. With `missing`, only the episodes the server knows of but
    /// has no file for — among them those not aired yet (`PremiereDate` in
    /// the future), which is what the detail card shows as upcoming. They
    /// exist when the server's metadata source lists them.
    ///
    /// # Errors
    /// As for [`Client::user_views`].
    pub async fn episodes(
        &self,
        user_id: &str,
        series_id: &str,
        missing: bool,
    ) -> Result<Vec<BaseItemDto>> {
        let path = format!("/Shows/{series_id}/Episodes");
        let response = self
            .request_with_query(
                Method::GET,
                &path,
                &[
                    ("userId", user_id),
                    ("fields", "Overview"),
                    ("enableImageTypes", "Primary,Thumb"),
                    ("isMissing", if missing { "true" } else { "false" }),
                ],
            )
            .send()
            .await?;
        let result: QueryResult = read_json(response).await?;
        Ok(result.items)
    }

    /// `GET /Shows/NextUp?seriesId=` — the episode to watch next in one
    /// series, if there is one.
    ///
    /// # Errors
    /// As for [`Client::user_views`].
    pub async fn next_up_in(&self, user_id: &str, series_id: &str) -> Result<Option<BaseItemDto>> {
        let response = self
            .request_with_query(
                Method::GET,
                "/Shows/NextUp",
                &[
                    ("userId", user_id),
                    ("seriesId", series_id),
                    ("limit", "1"),
                    // However long ago it was watched: by default the server
                    // leaves out a series not watched within the user's
                    // "max days in Next Up" (a year).
                    ("nextUpDateCutoff", "1900-01-01T00:00:00Z"),
                    // An episode left part-way counts as next.
                    ("enableResumable", "true"),
                ],
            )
            .send()
            .await?;
        let result: QueryResult = read_json(response).await?;
        Ok(result.items.into_iter().next())
    }

    /// `GET /Items` — the user's actual movies, newest-added first, capped at
    /// `limit`. Uses the generic item query (`Recursive`, `IncludeItemTypes`,
    /// `SortBy=DateCreated`; docs/04 §4.3) rather than `/Items/Latest`: that
    /// endpoint's own "latest" grouping is per-library and didn't reliably
    /// honor `IncludeItemTypes` (returned zero results against a real
    /// server that does have movies), while `/Items` is the documented,
    /// reliable way to ask "all movies, recursively, sorted by date added".
    ///
    /// # Errors
    /// As for [`Client::user_views`].
    pub async fn latest_items(&self, user_id: &str, limit: u32) -> Result<Vec<BaseItemDto>> {
        let limit = limit.to_string();
        let response = self
            .request_with_query(
                Method::GET,
                "/Items",
                &[
                    ("userId", user_id),
                    ("limit", limit.as_str()),
                    ("recursive", "true"),
                    ("includeItemTypes", "Movie"),
                    ("sortBy", "DateCreated"),
                    ("sortOrder", "Descending"),
                    ("fields", "Overview,Genres,OfficialRating,RemoteTrailers"),
                ],
            )
            .send()
            .await?;
        let result: QueryResult = read_json(response).await?;
        Ok(result.items)
    }

    /// `GET /Items/Latest?parentId=` — what was added to one library most
    /// recently, newest first, at most `limit`. Episodes come grouped into
    /// their series, as the server groups them.
    ///
    /// # Errors
    /// As for [`Client::user_views`].
    pub async fn latest_in(
        &self,
        user_id: &str,
        library_id: &str,
        limit: u32,
    ) -> Result<Vec<BaseItemDto>> {
        let limit = limit.to_string();
        let response = self
            .request_with_query(
                Method::GET,
                "/Items/Latest",
                &[
                    ("userId", user_id),
                    ("parentId", library_id),
                    ("limit", limit.as_str()),
                    ("fields", "Overview,Genres,OfficialRating,RemoteTrailers"),
                ],
            )
            .send()
            .await?;
        read_json(response).await
    }

    /// `GET /Items` — the user's newest films by release date, released by
    /// `today` (`YYYY-MM-DD`; a film announced for later is left out), with
    /// a backdrop, at most `limit`: what Home features.
    ///
    /// # Errors
    /// As for [`Client::user_views`].
    pub async fn newest_films(
        &self,
        user_id: &str,
        today: &str,
        limit: u32,
    ) -> Result<Vec<BaseItemDto>> {
        let limit = limit.to_string();
        let response = self
            .request_with_query(
                Method::GET,
                "/Items",
                &[
                    ("userId", user_id),
                    ("limit", limit.as_str()),
                    ("recursive", "true"),
                    ("includeItemTypes", "Movie"),
                    ("imageTypes", "Backdrop"),
                    ("sortBy", "PremiereDate,SortName"),
                    ("sortOrder", "Descending"),
                    ("maxPremiereDate", today),
                    ("fields", "Overview,Genres,OfficialRating,RemoteTrailers"),
                    ("enableTotalRecordCount", "false"),
                ],
            )
            .send()
            .await?;
        let result: QueryResult = read_json(response).await?;
        Ok(result.items)
    }

    /// `GET /Items/{item_id}/Similar` — what the server finds most like
    /// `item_id` for this user, at most `limit`, with what a card needs:
    /// the end-of-film picks (features/0024). Films the user has played are
    /// left in; the caller decides.
    ///
    /// # Errors
    /// As for [`Client::user_views`].
    pub async fn similar(
        &self,
        user_id: &str,
        item_id: &str,
        limit: u32,
    ) -> Result<Vec<BaseItemDto>> {
        let path = format!("/Items/{item_id}/Similar");
        let limit = limit.to_string();
        let response = self
            .request_with_query(
                Method::GET,
                &path,
                &[
                    ("userId", user_id),
                    ("limit", limit.as_str()),
                    ("fields", "Overview,Genres,OfficialRating,RemoteTrailers"),
                ],
            )
            .send()
            .await?;
        let result: QueryResult = read_json(response).await?;
        Ok(result.items)
    }

    /// `GET /Items/{item_id}?userId=` — one item, with everything the server
    /// knows about it (a single item comes with all its fields, and with the
    /// user's own data — progress, played — when `userId` is given). For the
    /// detail page.
    ///
    /// # Errors
    /// [`Error::Http`] with 404 for an item that doesn't exist or this user
    /// can't see; otherwise as for [`Client::user_views`].
    pub async fn item(&self, user_id: &str, item_id: &str) -> Result<BaseItemDto> {
        let path = format!("/Items/{item_id}");
        let response = self
            .request_with_query(Method::GET, &path, &[("userId", user_id)])
            .send()
            .await?;
        read_json(response).await
    }

    /// `GET /MediaSegments/{item_id}` — the parts of a video the server
    /// knows: intro, credits, recap, preview, commercials. Any signed-in
    /// user may ask (unlike Intro Skipper's own routes, which are for
    /// administrators), and the answer is the same whichever provider found
    /// them. A server without the endpoint (before 10.10) has none to give:
    /// its 404 is an empty list.
    ///
    /// # Errors
    /// As for [`Client::user_views`].
    pub async fn media_segments(&self, item_id: &str) -> Result<Vec<MediaSegmentDto>> {
        let path = format!("/MediaSegments/{item_id}");
        let response = self.request(Method::GET, &path).send().await?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(Vec::new());
        }
        let list: SegmentList = read_json(response).await?;
        Ok(list.items)
    }

    /// `GET /Items?searchTerm=` — the user's items of the kinds in `types`
    /// (Jellyfin's item types, comma-separated: `"Movie,Series"`,
    /// `"Episode"`) whose name matches `term`, narrowed and ordered by
    /// `filter`, at most `limit` (docs/04 "Search": the generic item query
    /// is the documented way, and it answers with the same items as every
    /// other row). An empty `term` matches every name — the filter alone
    /// decides.
    ///
    /// # Errors
    /// As for [`Client::user_views`].
    pub async fn search(
        &self,
        user_id: &str,
        term: &str,
        types: &str,
        limit: u32,
        filter: &ItemFilter,
    ) -> Result<Vec<BaseItemDto>> {
        let limit = limit.to_string();
        let mut query: Vec<(&str, String)> = vec![
            ("userId", user_id.to_owned()),
            ("limit", limit),
            ("recursive", "true".to_owned()),
            ("includeItemTypes", types.to_owned()),
            (
                "fields",
                "Overview,Genres,OfficialRating,RemoteTrailers".to_owned(),
            ),
            ("enableTotalRecordCount", "false".to_owned()),
        ];
        if !term.is_empty() {
            query.push(("searchTerm", term.to_owned()));
        }
        filter_query(filter, &mut query);
        let pairs: Vec<(&str, &str)> = query.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let response = self
            .request_with_query(Method::GET, "/Items", &pairs)
            .send()
            .await?;
        let result: QueryResult = read_json(response).await?;
        Ok(result.items)
    }

    /// `GET /Items/Filters` — the genres and years among the user's items
    /// of the kinds in `types`, for offering as filters.
    ///
    /// # Errors
    /// As for [`Client::user_views`].
    pub async fn filter_options(&self, user_id: &str, types: &str) -> Result<FilterOptions> {
        let response = self
            .request_with_query(
                Method::GET,
                "/Items/Filters",
                &[
                    ("userId", user_id),
                    ("includeItemTypes", types),
                    ("recursive", "true"),
                ],
            )
            .send()
            .await?;
        read_json(response).await
    }

    /// Makes `item_id` one of the user's favourites (`POST
    /// /UserFavoriteItems/{id}`), or not (`DELETE`) — Jellyfin 10.9's
    /// routes, with the user as a query parameter.
    ///
    /// # Errors
    /// As for [`Client::user_views`].
    pub async fn set_favorite(&self, user_id: &str, item_id: &str, favorite: bool) -> Result<()> {
        self.mark("/UserFavoriteItems", user_id, item_id, favorite)
            .await
    }

    /// Marks `item_id` as watched (`POST /UserPlayedItems/{id}`) or not
    /// (`DELETE`). For a series it marks every episode.
    ///
    /// # Errors
    /// As for [`Client::user_views`].
    pub async fn set_played(&self, user_id: &str, item_id: &str, played: bool) -> Result<()> {
        self.mark("/UserPlayedItems", user_id, item_id, played)
            .await
    }

    /// `POST` (`on`) or `DELETE` `{route}/{item_id}?userId=`.
    async fn mark(&self, route: &str, user_id: &str, item_id: &str, on: bool) -> Result<()> {
        let method = if on { Method::POST } else { Method::DELETE };
        let path = format!("{route}/{item_id}");
        let response = self
            .request_with_query(method, &path, &[("userId", user_id)])
            .send()
            .await?;
        check(response).await.map(drop)
    }

    /// `GET /Items/{item_id}/Images/{type}` — the encoded image bytes for an
    /// item, scaled server-side to at most `max_width` px wide. `tag` is the
    /// cache-busting image tag from the item's [`ImageTags`].
    ///
    /// Returns the raw bytes (JPEG/PNG/WebP); decoding and GPU upload happen
    /// above this async layer (`docs/02 §2.7`).
    ///
    /// # Errors
    /// [`Error::Http`] if the image is missing (404) or the server errors,
    /// [`Error::Network`] if unreachable.
    pub async fn image_bytes(
        &self,
        item_id: &str,
        image_type: ImageType,
        tag: Option<&str>,
        max_width: u32,
    ) -> Result<Vec<u8>> {
        match self
            .image_if_changed(item_id, image_type, tag, max_width, None)
            .await?
        {
            ImageFetch::Fresh { bytes, .. } => Ok(bytes),
            ImageFetch::NotModified => Err(status_to_error(StatusCode::NOT_MODIFIED)),
        }
    }

    /// Like [`Client::image_bytes`], but asks the server only to send the
    /// picture if it differs from the copy `known` describes (`If-None-Match`
    /// and `If-Modified-Since`): a picture that hasn't changed costs a
    /// header, not a download.
    ///
    /// # Errors
    /// As for [`Client::image_bytes`].
    pub async fn image_if_changed(
        &self,
        item_id: &str,
        image_type: ImageType,
        tag: Option<&str>,
        max_width: u32,
        known: Option<&Validators>,
    ) -> Result<ImageFetch> {
        let trickplay = matches!(image_type, ImageType::Trickplay { .. });
        let path = if trickplay {
            format!("/Videos/{item_id}/Trickplay/{}", image_type.as_path())
        } else {
            format!("/Items/{item_id}/Images/{}", image_type.as_path())
        };
        let max_width = max_width.to_string();
        // A tile sheet comes at the size it was made: scaling it would move
        // its tiles.
        let mut query = if trickplay {
            Vec::new()
        } else {
            vec![("maxWidth", max_width.as_str())]
        };
        if let Some(tag) = tag {
            query.push(("tag", tag));
        }
        let mut request = self.request_with_query(Method::GET, &path, &query);
        if let Some(known) = known {
            if let Some(etag) = &known.etag {
                request = request.header(reqwest::header::IF_NONE_MATCH, etag);
            }
            if let Some(modified) = &known.last_modified {
                request = request.header(reqwest::header::IF_MODIFIED_SINCE, modified);
            }
        }
        let response = request.send().await?;
        let status = response.status();
        if status == StatusCode::NOT_MODIFIED {
            return Ok(ImageFetch::NotModified);
        }
        let response = check(response).await?;
        let header = |name| {
            response
                .headers()
                .get(name)
                .and_then(|value| value.to_str().ok())
                .map(str::to_owned)
        };
        let validators = Validators {
            etag: header(reqwest::header::ETAG),
            last_modified: header(reqwest::header::LAST_MODIFIED),
        };
        Ok(ImageFetch::Fresh {
            bytes: response.bytes().await?.to_vec(),
            validators,
        })
    }

    /// The URL of an item's picture *without* the access token — for
    /// handing to someone else to fetch (Discord shows the poster of what is
    /// playing, features/0020). Jellyfin serves item images without
    /// authentication.
    #[must_use]
    pub fn public_image_url(
        &self,
        item_id: &str,
        image_type: ImageType,
        tag: Option<&str>,
        max_width: u32,
    ) -> String {
        let path = format!("/Items/{item_id}/Images/{}", image_type.as_path());
        let mut url = endpoint_url(&self.base, &path);
        {
            let mut query = url.query_pairs_mut();
            query.append_pair("maxWidth", &max_width.to_string());
            if let Some(tag) = tag {
                query.append_pair("tag", tag);
            }
        }
        url.into()
    }

    /// Build a **direct-play/stream** URL for `item_id` — handed directly to
    /// a media player (e.g. mpv) as its source, not fetched by this client
    /// itself. Uses `api_key` as a query parameter rather than the
    /// `Authorization` header this client sends on its own requests, since
    /// most media players can't easily attach custom HTTP headers to a
    /// plain source URL.
    ///
    /// Minimal MVP (features/0005): no `PlaybackInfo` negotiation, no
    /// `MediaSourceInfo` selection — always requests `static=true` (direct
    /// stream/remux, no transcode). See docs/05 §5.5 for the real
    /// negotiation this will eventually need. Returns a URL with no token if
    /// unauthenticated — callers should not reach this state in practice.
    #[must_use]
    pub fn direct_stream_url(&self, item_id: &str) -> String {
        let path = format!("/Videos/{item_id}/stream");
        let mut url = endpoint_url(&self.base, &path);
        let token = self.auth.token().map_or("", AccessToken::expose_secret);
        url.query_pairs_mut()
            .append_pair("static", "true")
            .append_pair("api_key", token);
        url.into()
    }

    /// The URL of an external subtitle file — stream `index` of the file
    /// `source_id` of item `item_id`, as `format` (`"srt"`, `"ass"`, `"vtt"`)
    /// — for the player to fetch itself. Carries the token, as
    /// [`Client::direct_stream_url`] does.
    #[must_use]
    pub fn subtitle_url(&self, item_id: &str, source_id: &str, index: i32, format: &str) -> String {
        let path = format!("/Videos/{item_id}/{source_id}/Subtitles/{index}/0/Stream.{format}");
        let mut url = endpoint_url(&self.base, &path);
        let token = self.auth.token().map_or("", AccessToken::expose_secret);
        url.query_pairs_mut().append_pair("api_key", token);
        url.into()
    }

    /// `GET /Users/{user_id}/Images/Primary` — the user's avatar bytes, scaled
    /// server-side to at most `max_width` px. `tag` is the avatar's cache-busting
    /// image tag (from [`UserDto::primary_image_tag`]).
    ///
    /// # Errors
    /// [`Error::Http`] (notably 404 when the user has no avatar set),
    /// [`Error::Network`] if unreachable.
    pub async fn user_image_bytes(
        &self,
        user_id: &str,
        tag: Option<&str>,
        max_width: u32,
    ) -> Result<Vec<u8>> {
        let path = format!("/Users/{user_id}/Images/Primary");
        let max_width = max_width.to_string();
        let mut query = vec![("maxWidth", max_width.as_str())];
        if let Some(tag) = tag {
            query.push(("tag", tag));
        }
        let response = self
            .request_with_query(Method::GET, &path, &query)
            .send()
            .await?;
        Ok(check(response).await?.bytes().await?.to_vec())
    }
}

/// The body of `POST /Users/AuthenticateByName`. The password field is **`Pw`**,
/// not `Password` (`docs/04 §4.1`). Private and never logged — no `Debug` derive.
#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct AuthenticateByNameRequest<'a> {
    username: &'a str,
    pw: &'a str,
}

/// The body of `POST /Users/AuthenticateWithQuickConnect`. Private and never
/// logged — the secret signs the user in.
#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct QuickConnectRequest<'a> {
    secret: &'a str,
}

/// Check the status (mapping 401 and other non-success codes to typed errors)
/// and decode a JSON body. Shared by every JSON `GET`/`POST`.
/// `filter`'s query parameters, added to `query`.
pub(crate) fn filter_query(filter: &ItemFilter, query: &mut Vec<(&'static str, String)>) {
    if !filter.years.is_empty() {
        let years: Vec<String> = filter.years.iter().map(u32::to_string).collect();
        query.push(("years", years.join(",")));
    }
    if !filter.genres.is_empty() {
        query.push(("genres", filter.genres.join("|")));
    }
    if let Some(played) = filter.played {
        query.push(("isPlayed", played.to_string()));
    }
    let mut filters = Vec::new();
    if filter.resumable {
        filters.push("IsResumable");
    }
    if filter.liked {
        filters.push("Likes");
    }
    if filter.disliked {
        filters.push("Dislikes");
    }
    if !filters.is_empty() {
        query.push(("filters", filters.join(",")));
    }
    if !filter.official_ratings.is_empty() {
        query.push(("officialRatings", filter.official_ratings.join("|")));
    }
    if !filter.tags.is_empty() {
        query.push(("tags", filter.tags.join("|")));
    }
    for feature in &filter.features {
        let name = match feature {
            ItemFeature::Subtitles => "hasSubtitles",
            ItemFeature::Trailer => "hasTrailer",
            ItemFeature::SpecialFeatures => "hasSpecialFeature",
            ItemFeature::ThemeSong => "hasThemeSong",
            ItemFeature::ThemeVideo => "hasThemeVideo",
        };
        query.push((name, "true".to_owned()));
    }
    let mut disc = Vec::new();
    for video in &filter.video {
        match video {
            VideoFilter::Hd => query.push(("isHd", "true".to_owned())),
            VideoFilter::Sd => query.push(("isHd", "false".to_owned())),
            VideoFilter::FourK => query.push(("is4K", "true".to_owned())),
            VideoFilter::ThreeD => query.push(("is3D", "true".to_owned())),
            VideoFilter::BluRay => disc.push("BluRay"),
            VideoFilter::Dvd => disc.push("Dvd"),
        }
    }
    if !disc.is_empty() {
        query.push(("videoTypes", disc.join(",")));
    }
    if let Some(status) = filter.series_status {
        let word = match status {
            SeriesStatus::Continuing => "Continuing",
            SeriesStatus::Ended => "Ended",
        };
        query.push(("seriesStatus", word.to_owned()));
    }
    if filter.favourite {
        query.push(("isFavorite", "true".to_owned()));
    }
    if let Some(sort) = filter.sort {
        query.push(("sortBy", sort.by.as_query().to_owned()));
        let order = if sort.descending {
            "Descending"
        } else {
            "Ascending"
        };
        query.push(("sortOrder", order.to_owned()));
    }
}

/// What Koi can play, for the server (`DeviceProfile`): everything, as it
/// is. mpv decodes any container and codec, so there are no limits to list
/// and nothing to transcode to; the subtitles come as files or inside the
/// video, in every format mpv reads. A server asked what this device
/// handles (and a dashboard that shows it) gets the whole truth.
fn device_profile() -> serde_json::Value {
    let subtitle_formats = [
        "srt", "subrip", "ass", "ssa", "vtt", "webvtt", "sub", "smi", "pgs", "pgssub", "dvdsub",
        "dvbsub", "idx",
    ];
    let subtitle_profiles: Vec<serde_json::Value> = subtitle_formats
        .iter()
        .flat_map(|format| {
            [
                serde_json::json!({ "Format": format, "Method": "Embed" }),
                serde_json::json!({ "Format": format, "Method": "External" }),
            ]
        })
        .collect();
    serde_json::json!({
        "Name": "Koi",
        "MaxStreamingBitrate": 400_000_000,
        "MaxStaticBitrate": 400_000_000,
        "MusicStreamingTranscodingBitrate": 320_000,
        "DirectPlayProfiles": [
            { "Type": "Video" },
            { "Type": "Audio" }
        ],
        "TranscodingProfiles": [],
        "ContainerProfiles": [],
        "CodecProfiles": [],
        "ResponseProfiles": [],
        "SubtitleProfiles": subtitle_profiles,
    })
}

pub(crate) async fn read_json<T: serde::de::DeserializeOwned>(
    response: reqwest::Response,
) -> Result<T> {
    Ok(check(response).await?.json::<T>().await?)
}

/// The response if it succeeded, else its status as an [`Error`] —
/// distinguishing 401 so the app can prompt for re-authentication
/// (`docs/06 §6.3`) — after logging the failure ([`failure`]).
pub(crate) async fn check(response: reqwest::Response) -> Result<reqwest::Response> {
    if response.status().is_success() {
        Ok(response)
    } else {
        Err(failure(response).await)
    }
}

/// How much of a failed request's answer is logged: enough for ASP.NET's
/// list of the fields it couldn't read, not a page of HTML.
const REASON_AT_MOST: usize = 400;

/// The start of a failed request's answer, on one line, for the log.
pub(crate) fn reason_of(text: &str) -> String {
    let mut reason: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if let Some((cut, _)) = reason.char_indices().nth(REASON_AT_MOST) {
        reason.truncate(cut);
        reason.push('…');
    }
    reason
}

/// A failed response as an [`Error`], logged first, so any HTTP error can
/// be read back from a user's log and fixed: the path (never the query,
/// which can hold a key), the status, and the start of the server's answer
/// on one line — ASP.NET's names the field it couldn't read, which a bare
/// "400" didn't (docs/13 L-0046). A 401 or 404 is often expected (a token
/// that expired, a user without a picture, Quick Connect not yet approved):
/// those are `debug`, everything else a warning.
pub(crate) async fn failure(response: reqwest::Response) -> Error {
    let status = response.status();
    let path = response.url().path().to_owned();
    let reason = reason_of(&response.text().await.unwrap_or_default());
    let code = status.as_u16();
    if matches!(status, StatusCode::UNAUTHORIZED | StatusCode::NOT_FOUND) {
        tracing::debug!(status = code, %path, %reason, "server: request failed");
    } else {
        tracing::warn!(status = code, %path, %reason, "server: request failed");
    }
    status_to_error(status)
}

fn status_to_error(status: StatusCode) -> Error {
    if status == StatusCode::UNAUTHORIZED {
        Error::Unauthorized
    } else {
        Error::Http {
            status: status.as_u16(),
        }
    }
}

/// Discover a Jellyfin server from user input and return a client bound to it.
///
/// Probes the candidate URLs (`https` then `http`, base path preserved —
/// `docs/04 §4.2`) and keeps the first that responds as a Jellyfin server.
///
/// # Errors
/// [`Error::InvalidUrl`] if the input can't form a URL; otherwise the error from
/// the last candidate tried — [`Error::Network`] (unreachable / all candidates
/// failed) or [`Error::NotJellyfin`] (reachable but not a Jellyfin server).
pub async fn connect(input: &str, auth: AuthContext) -> Result<(Client, PublicSystemInfo)> {
    let candidates = candidate_base_urls(input)?;
    let http = build_http_client()?;

    let mut last_error = None;
    for base in candidates {
        let client = Client {
            http: http.clone(),
            base: base.clone(),
            auth: auth.clone(),
        };
        match client.public_system_info().await {
            Ok(info) if info.looks_like_jellyfin() => return Ok((client, info)),
            Ok(_) => {
                last_error = Some(Error::NotJellyfin {
                    url: base.to_string(),
                });
            }
            Err(e) => last_error = Some(e),
        }
    }
    Err(last_error.unwrap_or_else(|| Error::InvalidUrl(input.to_owned())))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn client_with_token(token: Option<&str>) -> Client {
        let mut auth = AuthContext::new("Koi", "test-device", "device-id".to_owned(), "0.0.0");
        if let Some(token) = token {
            auth.set_token(Some(AccessToken::new(token)));
        }
        Client::new("https://example.test", auth).expect("valid base URL")
    }

    #[test]
    fn direct_stream_url_requests_static_direct_play_with_the_token() {
        let client = client_with_token(Some("secret-token"));
        let url = client.direct_stream_url("item-123");
        assert!(url.starts_with("https://example.test/Videos/item-123/stream?"));
        assert!(url.contains("static=true"));
        assert!(url.contains("api_key=secret-token"));
    }
}
