//! The saved accounts, shared by every Koi window (features/0021).
//!
//! Each window has its own config (its device id, its settings, which
//! account it is on), but the list of accounts is one file,
//! `accounts.toml`, beside the main window's config. Several windows run at
//! once, so it is never written whole from memory: each change is read,
//! merged and written back ([`apply`]), on the persist thread. A window
//! reloads the list when it opens its accounts dialog.
//!
//! The tokens are not here: they are in the OS credential store under each
//! account's id (ADR-0004), which every window shares already.

use std::fs;
use std::path::Path;

use anyhow::{Context as _, Result};
use serde::{Deserialize, Serialize};

use crate::config::Account;

/// The file's name, beside the main config.
pub(crate) const FILE: &str = "accounts.toml";

#[derive(Debug, Default, Serialize, Deserialize)]
struct File {
    #[serde(default)]
    accounts: Vec<Account>,
}

/// A change to the list.
#[derive(Debug, Clone)]
pub(crate) enum Change {
    /// Add the account, or update the one with its id.
    Upsert(Account),
    /// Remove the account with this id.
    Remove(String),
}

/// The saved accounts; none if the file isn't there yet.
///
/// # Errors
/// If the file is there but can't be read.
#[expect(
    clippy::disallowed_methods,
    reason = "at start-up and on the persist or blocking threads; `must_not_block` enforces it"
)]
pub(crate) fn load(path: &Path) -> Result<Vec<Account>> {
    crate::ui_thread::must_not_block("reading the saved accounts");
    match fs::read_to_string(path) {
        Ok(text) => Ok(toml::from_str::<File>(&text)
            .with_context(|| format!("reading {}", path.display()))?
            .accounts),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error).with_context(|| format!("reading {}", path.display())),
    }
}

/// Writes `accounts` whole, through a file beside it.
#[expect(
    clippy::disallowed_methods,
    reason = "at start-up and on the persist thread; `must_not_block` enforces it"
)]
pub(crate) fn save(path: &Path, accounts: &[Account]) -> Result<()> {
    crate::ui_thread::must_not_block("writing the saved accounts");
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let text = toml::to_string_pretty(&File {
        accounts: accounts.to_vec(),
    })?;
    let fresh = path.with_extension("toml.new");
    fs::write(&fresh, text)?;
    fs::rename(&fresh, path)?;
    Ok(())
}

/// Applies `change` to the list as it is on disk now — another window may
/// have changed it since this one read it. Each window is its own process,
/// so a lock file keeps two windows from reading the same list and the
/// second write undoing the first.
///
/// # Errors
/// If the file can't be read or written.
pub(crate) fn apply(path: &Path, change: &Change) -> Result<Vec<Account>> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let lock = fs::File::create(path.with_extension("toml.lock"))?;
    // Released when `lock` is dropped, at the end of this function.
    lock.lock()?;
    let mut accounts = load(path)?;
    merge(&mut accounts, change);
    save(path, &accounts)?;
    Ok(accounts)
}

/// `change`, on a list in memory.
pub(crate) fn merge(accounts: &mut Vec<Account>, change: &Change) {
    match change {
        Change::Upsert(account) => match accounts.iter_mut().find(|saved| saved.id == account.id) {
            Some(saved) => *saved = account.clone(),
            None => accounts.push(account.clone()),
        },
        Change::Remove(id) => accounts.retain(|saved| &saved.id != id),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(id: &str, name: &str) -> Account {
        Account {
            id: id.to_owned(),
            server_url: "https://s".to_owned(),
            server_name: None,
            user_id: id.to_owned(),
            user_name: name.to_owned(),
            avatar_tag: None,
            last_used: None,
        }
    }

    /// Two windows, each with the list as it read it: a change from one
    /// never undoes the other's.
    #[test]
    fn changes_from_two_windows_both_land() {
        let dir = std::env::temp_dir().join(format!("koi-accounts-{}", std::process::id()));
        let path = dir.join(FILE);
        let _ = fs::remove_dir_all(&dir);

        apply(&path, &Change::Upsert(account("a", "Alex"))).unwrap();
        // Window 2 signs in as TestUser; the main window renames Alex.
        apply(&path, &Change::Upsert(account("b", "TestUser"))).unwrap();
        let mut renamed = account("a", "Alex B.");
        renamed.last_used = Some(42);
        let both = apply(&path, &Change::Upsert(renamed)).unwrap();
        let names: Vec<&str> = both.iter().map(|a| a.user_name.as_str()).collect();
        assert_eq!(names, ["Alex B.", "TestUser"]);

        let left = apply(&path, &Change::Remove("b".to_owned())).unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(load(&path).unwrap()[0].last_used, Some(42));
        let _ = fs::remove_dir_all(&dir);
    }
}
