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

use crate::auth::AuthContext;
use crate::error::{Error, Result};
use crate::models::{AuthenticationResult, PublicSystemInfo, UserDto};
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
        let url = endpoint_url(&self.base, path);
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

/// The body of `POST /Users/AuthenticateByName`. The password field is **`Pw`**,
/// not `Password` (`docs/04 §4.1`). Private and never logged — no `Debug` derive.
#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct AuthenticateByNameRequest<'a> {
    username: &'a str,
    pw: &'a str,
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
