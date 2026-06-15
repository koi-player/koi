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
}
