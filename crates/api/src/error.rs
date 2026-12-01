//! The `api` crate's typed error (`docs/06 §6.3`).
//!
//! Variants are meaningful so callers can `match` and react — most importantly
//! [`Error::Unauthorized`], which the app turns into a re-login prompt.

use thiserror::Error;

/// Errors returned by the Jellyfin [`crate`] client.
///
/// Deliberately *not* `#[non_exhaustive]`: this is an internal workspace crate
/// (not published), so exhaustive matching is wanted — adding a variant should
/// force every consumer (e.g. the UI's error→message mapping) to handle it.
#[derive(Debug, Error)]
pub enum Error {
    /// The server could not be reached, timed out, or the transport failed.
    #[error("network error")]
    Network(#[source] reqwest::Error),

    /// The server rejected our credentials (HTTP 401) — re-authentication needed.
    #[error("authentication failed (HTTP 401)")]
    Unauthorized,

    /// The server returned an unexpected, non-success HTTP status.
    #[error("unexpected HTTP status {status}")]
    Http {
        /// The status code the server returned.
        status: u16,
    },

    /// A response body could not be decoded into the expected shape.
    #[error("could not decode the server response")]
    Decode(#[source] reqwest::Error),

    /// The provided server URL/address could not be parsed.
    #[error("invalid server URL: {0}")]
    InvalidUrl(String),

    /// The URL was reachable but did not respond like a Jellyfin server.
    #[error("not a Jellyfin server: {url}")]
    NotJellyfin {
        /// The base URL that responded but wasn't Jellyfin.
        url: String,
    },

    /// The server's WebSocket could not be opened, or broke.
    #[error("server connection: {0}")]
    Socket(String),

    /// The server answered, but not with what was asked for (it would not
    /// transcode, or offered no stream).
    #[error("the server can't do that: {0}")]
    Unsupported(String),
}

impl From<reqwest::Error> for Error {
    fn from(error: reqwest::Error) -> Self {
        if error.is_decode() {
            Self::Decode(error)
        } else {
            Self::Network(error)
        }
    }
}

/// Result alias for the `api` crate.
pub type Result<T> = std::result::Result<T, Error>;
