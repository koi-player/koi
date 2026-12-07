//! Access-token storage in the OS keychain.
//!
//! Tokens are the one real secret; they never touch the config file or logs. Each
//! account's token is stored under that account's stable id (see
//! [`crate::config::Account`]), so multiple signed-in accounts coexist. Keychain
//! failures degrade gracefully — a missing/unavailable token just means "not
//! signed in", so the user logs in again.

use anyhow::Result;
use api::AccessToken;

/// The credential store's name for this build's entries: "Koi", or for a dev
/// build "Koi Dev" and its build name, so it never signs the installed Koi
/// or another dev build out (`config::credential_service`). Set once in
/// `main`, before the window exists.
static SERVICE: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Keeps this build's sign-ins under `service` from now on.
pub(crate) fn use_service(service: String) {
    if SERVICE.set(service).is_err() {
        tracing::warn!("the credential store's name was already set");
    }
}

fn entry(account_id: &str) -> keyring::Result<keyring::Entry> {
    let service = SERVICE
        .get()
        .map_or(crate::config::APP_NAME, String::as_str);
    keyring::Entry::new(service, account_id)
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

/// Delete `account_id`'s token (on logout). An already-absent token is success.
pub(crate) fn delete_token(account_id: &str) -> Result<()> {
    crate::ui_thread::must_not_block("deleting from the OS credential store");
    match entry(account_id)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(error.into()),
    }
}
