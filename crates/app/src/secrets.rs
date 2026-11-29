//! Access-token storage in the OS keychain (`docs/02 §2.6`, `docs/06 §6.8`).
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
/// The app's name before it was Koi: tokens saved then are under it, and
/// are moved to [`SERVICE`] the first time they are read.
const OLD_SERVICE: &str = "JellyRS";
/// The pre-multi-account fixed key; read only during one-time migration.
const LEGACY_ACCOUNT: &str = "access-token";

fn entry(account_id: &str) -> keyring::Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, account_id)
}

fn read(account_id: &str) -> Option<AccessToken> {
    crate::ui_thread::must_not_block("reading the OS credential store");
    match entry(account_id).and_then(|e| e.get_password()) {
        Ok(secret) => Some(AccessToken::new(secret)),
        Err(keyring::Error::NoEntry) if crate::config::OFFICIAL => read_old(account_id),
        Err(keyring::Error::NoEntry) => None,
        Err(error) => {
            tracing::warn!(%error, "could not read a token from the keychain");
            None
        }
    }
}

/// A token saved under the app's old name: moved to the new one (and the
/// old entry removed), so signing in survives the rename.
fn read_old(account_id: &str) -> Option<AccessToken> {
    let old = keyring::Entry::new(OLD_SERVICE, account_id).ok()?;
    let secret = old.get_password().ok()?;
    match entry(account_id).and_then(|e| e.set_password(&secret)) {
        Ok(()) => {
            let _ = old.delete_credential();
            tracing::info!("moved a saved sign-in to the app's new name");
        }
        Err(error) => tracing::warn!(%error, "could not move a saved sign-in to the new name"),
    }
    Some(AccessToken::new(secret))
}

/// Store `token` for the account keyed by `account_id`.
pub(crate) fn store_token(account_id: &str, token: &AccessToken) -> Result<()> {
    crate::ui_thread::must_not_block("writing the OS credential store");
    entry(account_id)?.set_password(token.expose_secret())?;
    Ok(())
}

/// Load `account_id`'s token, or `None` if it's absent or the keychain is down.
pub(crate) fn load_token(account_id: &str) -> Option<AccessToken> {
    read(account_id)
}

/// Delete `account_id`'s token (on logout). An already-absent token is success.
pub(crate) fn delete_token(account_id: &str) -> Result<()> {
    crate::ui_thread::must_not_block("deleting from the OS credential store");
    match entry(account_id)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(error.into()),
    }
}

/// Read the legacy single-account token (pre-multi-account) for migration.
pub(crate) fn load_legacy_token() -> Option<AccessToken> {
    read(LEGACY_ACCOUNT)
}

/// Best-effort removal of the legacy token once it has been migrated.
pub(crate) fn delete_legacy_token() {
    if let Ok(entry) = entry(LEGACY_ACCOUNT) {
        let _ = entry.delete_credential();
    }
}
