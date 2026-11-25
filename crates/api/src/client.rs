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

use crate::auth::{AccessToken, AuthContext};
use crate::error::{Error, Result};
use crate::models::{
    AuthenticationResult, BaseItemDto, ImageType, PublicSystemInfo, QueryResult,
    QuickConnectResult, UserDto,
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
fn install_crypto_provider() {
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

    /// Mutable access to the auth context — e.g. to set the token after login.
    pub fn auth_mut(&mut self) -> &mut AuthContext {
        &mut self.auth
    }

    /// Start a request to `path` (must start with `/`) with the `Authorization`
    /// header attached. Every request routes through here (`docs/04 §4.1`).
    fn request(&self, method: Method, path: &str) -> reqwest::RequestBuilder {
        self.request_with_query(method, path, &[])
    }

    /// Like [`Client::request`] but appends percent-encoded `query` pairs to the
    /// URL (via the `url` crate, so values are escaped correctly).
    fn request_with_query(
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
        let status = response.status();
        if status.is_success() {
            Ok(())
        } else {
            Err(status_to_error(status))
        }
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
        let path = format!("/Items/{item_id}/Images/{}", image_type.as_path());
        let max_width = max_width.to_string();
        let mut query = vec![("maxWidth", max_width.as_str())];
        if let Some(tag) = tag {
            query.push(("tag", tag));
        }
        let response = self
            .request_with_query(Method::GET, &path, &query)
            .send()
            .await?;
        let status = response.status();
        if !status.is_success() {
            return Err(status_to_error(status));
        }
        Ok(response.bytes().await?.to_vec())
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
        let status = response.status();
        if !status.is_success() {
            return Err(status_to_error(status));
        }
        Ok(response.bytes().await?.to_vec())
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
async fn read_json<T: serde::de::DeserializeOwned>(response: reqwest::Response) -> Result<T> {
    let status = response.status();
    if !status.is_success() {
        return Err(status_to_error(status));
    }
    Ok(response.json::<T>().await?)
}

/// Map a non-success HTTP status to a typed error, distinguishing 401 so the app
/// can prompt for re-authentication (`docs/06 §6.3`).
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
        let mut auth = AuthContext::new("JellyRS", "test-device", "device-id".to_owned(), "0.0.0");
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

    #[test]
    fn direct_stream_url_omits_no_token_rather_than_panicking() {
        let client = client_with_token(None);
        let url = client.direct_stream_url("item-123");
        assert!(url.contains("api_key="));
        assert!(!url.contains("secret-token"));
    }
}
