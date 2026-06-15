//! Authentication context and the `Authorization: MediaBrowser …` header.
//!
//! Jellyfin 10.11 expects the session credentials in the standard `Authorization`
//! header using the custom `MediaBrowser` scheme — never `X-Emby-Authorization`,
//! which 10.11.x rejects (`docs/04 §4.1`). Every request routes through
//! [`AuthContext::header_value`].

use std::fmt::{self, Write as _};

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use serde::Deserialize;

/// Characters left unescaped when encoding header values, matching JavaScript's
/// `encodeURIComponent` (`A-Za-z0-9` plus `-_.!~*'()`).
///
/// Jellyfin's own web client encodes these values this way, so we mirror it:
/// structural characters (quotes, commas, spaces) and non-ASCII are
/// percent-encoded, while the hyphens in a UUID `DeviceId` stay readable.
const HEADER_VALUE_ENCODE_SET: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'!')
    .remove(b'~')
    .remove(b'*')
    .remove(b'\'')
    .remove(b'(')
    .remove(b')');

/// A Jellyfin user access token.
///
/// The `Debug` impl redacts the value so tokens never leak into logs or error
/// dumps (`docs/06 §6.8`). Read the raw value only to build a request header or
/// to persist it to the OS keychain, via [`AccessToken::expose_secret`].
///
/// As a serde newtype it deserializes transparently from a JSON string (e.g. the
/// `AccessToken` field of an `AuthenticationResult`).
#[derive(Clone, PartialEq, Eq, Deserialize)]
pub struct AccessToken(String);

impl AccessToken {
    /// Wrap a raw access-token string (e.g. the `AccessToken` from a login
    /// response, or one restored from the keychain).
    pub fn new(token: impl Into<String>) -> Self {
        Self(token.into())
    }

    /// The raw token value. Handle with care: this is a secret — never log it.
    pub fn expose_secret(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for AccessToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Redacted on purpose — see the type docs.
        f.write_str("AccessToken(\"***\")")
    }
}

/// The per-session identity sent on every Jellyfin request (`docs/04 §4.1`).
///
/// `client`, `device`, `device_id`, and `version` are sent on *every* request;
/// the server builds the session from them and the dashboard displays them.
/// `token` is present only once authenticated and is omitted on the login call.
#[derive(Debug, Clone)]
pub struct AuthContext {
    client: String,
    device: String,
    device_id: String,
    version: String,
    token: Option<AccessToken>,
}

impl AuthContext {
    /// Create an unauthenticated context (no token yet) — the state used for the
    /// `AuthenticateByName` login call.
    ///
    /// - `client`: the application name shown in the dashboard (e.g. `"JellyRS"`).
    /// - `device`: a human-readable device name (e.g. the host name).
    /// - `device_id`: the stable, persisted UUID identifying this install.
    /// - `version`: the application version.
    pub fn new(
        client: impl Into<String>,
        device: impl Into<String>,
        device_id: impl Into<String>,
        version: impl Into<String>,
    ) -> Self {
        Self {
            client: client.into(),
            device: device.into(),
            device_id: device_id.into(),
            version: version.into(),
            token: None,
        }
    }

    /// Consume the context and attach an access token (builder style).
    #[must_use]
    pub fn with_token(mut self, token: AccessToken) -> Self {
        self.token = Some(token);
        self
    }

    /// Set (or clear) the access token after login / logout.
    pub fn set_token(&mut self, token: Option<AccessToken>) {
        self.token = token;
    }

    /// The current access token, if authenticated.
    pub fn token(&self) -> Option<&AccessToken> {
        self.token.as_ref()
    }

    /// The stable device id sent to the server.
    pub fn device_id(&self) -> &str {
        &self.device_id
    }

    /// Build the full `Authorization` header value:
    /// `MediaBrowser Client="…", Device="…", DeviceId="…", Version="…"[, Token="…"]`.
    ///
    /// Values are percent-encoded (see [`HEADER_VALUE_ENCODE_SET`]). The `Token`
    /// parameter is omitted entirely while unauthenticated.
    pub fn header_value(&self) -> String {
        let encode = |value: &str| utf8_percent_encode(value, HEADER_VALUE_ENCODE_SET).to_string();

        let client = encode(&self.client);
        let device = encode(&self.device);
        let device_id = encode(&self.device_id);
        let version = encode(&self.version);

        let mut value = format!(
            "MediaBrowser Client=\"{client}\", Device=\"{device}\", DeviceId=\"{device_id}\", Version=\"{version}\""
        );
        if let Some(token) = &self.token {
            let token = encode(token.expose_secret());
            // Writing to a `String` is infallible; discard the formatter Result.
            let _ = write!(value, ", Token=\"{token}\"");
        }
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> AuthContext {
        AuthContext::new(
            "JellyRS",
            "Test Device",
            "11111111-2222-3333-4444-555555555555",
            "0.1.0",
        )
    }

    #[test]
    fn login_header_omits_token() {
        let header = ctx().header_value();
        assert_eq!(
            header,
            "MediaBrowser Client=\"JellyRS\", Device=\"Test%20Device\", \
             DeviceId=\"11111111-2222-3333-4444-555555555555\", Version=\"0.1.0\""
        );
        assert!(
            !header.contains("Token="),
            "no Token param before authentication"
        );
    }

    #[test]
    fn authenticated_header_appends_token() {
        let header = ctx()
            .with_token(AccessToken::new("abc123def456"))
            .header_value();
        assert!(
            header.ends_with(", Token=\"abc123def456\""),
            "got: {header}"
        );
    }

    #[test]
    fn structural_characters_are_percent_encoded() {
        // A device name with a quote, comma and space must not break the
        // comma-separated, double-quoted parameter syntax.
        let header = AuthContext::new("JellyRS", "a, b\"c", "dev-id", "0.1.0").header_value();
        assert!(header.contains("Device=\"a%2C%20b%22c\""), "got: {header}");
        // The UUID hyphens stay literal (encodeURIComponent semantics).
        assert!(header.contains("DeviceId=\"dev-id\""), "got: {header}");
    }

    #[test]
    fn access_token_debug_is_redacted() {
        let token = AccessToken::new("super-secret-token");
        assert_eq!(format!("{token:?}"), "AccessToken(\"***\")");
        // And it must not leak when nested in the context's Debug output.
        let dump = format!("{:?}", ctx().with_token(token));
        assert!(
            !dump.contains("super-secret-token"),
            "token leaked in Debug: {dump}"
        );
    }
}
