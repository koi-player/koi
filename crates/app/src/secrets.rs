//! Access-token storage in the OS keychain (`docs/02 §2.6`, `docs/06 §6.8`).
//!
//! The token is the one real secret; it never touches the config file or logs.
//! Keychain failures degrade gracefully — a missing or unavailable keychain just
//! means "not signed in", so the user logs in again.

use anyhow::Result;
use api::AccessToken;

const SERVICE: &str = "JellyRS";
const ACCOUNT: &str = "access-token";

fn entry() -> keyring::Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, ACCOUNT)
}

/// Store the access token in the OS keychain.
pub(crate) fn store_token(token: &AccessToken) -> Result<()> {
    entry()?.set_password(token.expose_secret())?;
    Ok(())
}

/// Load the access token, or `None` if it's absent or the keychain is unavailable.
pub(crate) fn load_token() -> Option<AccessToken> {
    match entry().and_then(|e| e.get_password()) {
        Ok(secret) => Some(AccessToken::new(secret)),
        Err(keyring::Error::NoEntry) => None,
        Err(error) => {
            tracing::warn!(%error, "could not read the access token from the keychain");
            None
        }
    }
}

/// Delete the stored token (on logout). An already-absent token counts as success.
pub(crate) fn delete_token() -> Result<()> {
    match entry()?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(error.into()),
    }
}
