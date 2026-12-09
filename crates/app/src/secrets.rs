//! Access-token storage in the OS keychain.
//!
//! Tokens are the one real secret; they never touch the config file or logs. Each
//! account's token is stored under that account's stable id (see
//! [`crate::config::Account`]), so multiple signed-in accounts coexist. Keychain
//! failures degrade gracefully — a missing/unavailable token just means "not
//! signed in", so the user logs in again.

use anyhow::Result;
use api::AccessToken;

/// The credential store's name for Koi's entries: "Koi", or "Koi Dev" for a
/// dev build, so it never signs the installed Koi out (`config::APP_NAME`).
const SERVICE: &str = crate::config::APP_NAME;

fn entry(account_id: &str) -> keyring::Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, account_id)
}

/// Store `token` for the account keyed by `account_id`.
pub(crate) fn store_token(account_id: &str, token: &AccessToken) -> Result<()> {
    crate::ui_thread::must_not_block("writing the OS credential store");
    entry(account_id)?.set_password(token.expose_secret())?;
    Ok(())
}

/// Load `account_id`'s token, or `None` if it's absent or the keychain is down.
pub(crate) fn load_token(account_id: &str) -> Option<AccessToken> {
    crate::ui_thread::must_not_block("reading the OS credential store");
    match entry(account_id).and_then(|e| e.get_password()) {
        Ok(secret) => Some(AccessToken::new(secret)),
        Err(keyring::Error::NoEntry) => None,
        Err(error) => {
            tracing::warn!(%error, "could not read a token from the keychain");
            None
        }
    }
}

/// Delete `account_id`'s token only if it is still `stale`, the one the
/// server refused: dev builds share their sign-ins, and another build may
/// have saved a fresh one since.
pub(crate) fn delete_token_if(account_id: &str, stale: &AccessToken) -> Result<()> {
    if load_token(account_id).is_some_and(|saved| saved.expose_secret() == stale.expose_secret()) {
        delete_token(account_id)?;
    }
    Ok(())
}

/// Delete `account_id`'s token (on logout). An already-absent token is success.
pub(crate) fn delete_token(account_id: &str) -> Result<()> {
    crate::ui_thread::must_not_block("deleting from the OS credential store");
    match entry(account_id)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(error.into()),
    }
}
