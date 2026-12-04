//! `accounts.toml`: the saved accounts, shared by every Koi window
//! (features/0021).
//!
//! Each window has its own config (its device id, its settings, which
//! account it is on), but the list of accounts is one file beside the main
//! window's config. Several windows run at once, so it is never written
//! whole from memory: each change is read, merged and written back
//! ([`apply`]) under a lock.
//!
//! The tokens are not here: they are in the OS credential store under each
//! account's id (ADR-0004), which every window shares already.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::{Error, Kind, Result, store};

/// The file's name, beside the main config.
pub const FILE: &str = "accounts.toml";

/// One signed-in account on one server. The `id` is a stable UUID minted
/// when the account is first added; it also keys its token in the keychain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub server_url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_name: Option<String>,
    pub user_id: String,
    pub user_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar_tag: Option<String>,
    /// When it last signed in, in any window (Unix seconds).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_used: Option<i64>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct File {
    #[serde(default)]
    accounts: Vec<Account>,
}

/// A change to the list.
#[derive(Debug, Clone)]
pub enum Change {
    /// Add the account, or update the one with its id.
    Upsert(Account),
    /// Remove the account with this id.
    Remove(String),
}

/// The saved accounts; none if the file isn't there yet. Blocks on the
/// disk.
///
/// # Errors
/// If the file is there but can't be read.
pub fn load(path: &Path) -> Result<Vec<Account>> {
    Ok(
        store::load::<File>(path, Kind::Accounts, &path.with_file_name("config.toml"))?
            .unwrap_or_default()
            .accounts,
    )
}

/// Writes `accounts` whole. Blocks on the disk.
///
/// # Errors
/// If it can't be written; the file on disk is then as it was.
pub fn save(path: &Path, accounts: &[Account]) -> Result<()> {
    store::save(
        path,
        &File {
            accounts: accounts.to_vec(),
        },
    )
}

/// Applies `change` to the list as it is on disk now — another window may
/// have changed it since this one read it. Each window is its own process,
/// so a lock file keeps two windows from reading the same list and the
/// second write undoing the first. Blocks on the disk and on the lock.
///
/// # Errors
/// If the file can't be read or written.
pub fn apply(path: &Path, change: &Change) -> Result<Vec<Account>> {
    let lock_path = path.with_extension("toml.lock");
    let io = |source| Error::Io {
        what: "locking",
        path: lock_path.clone(),
        source,
    };
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(io)?;
    }
    let lock = fs::File::create(&lock_path).map_err(io)?;
    // Released when `lock` is dropped, at the end of this function.
    lock.lock().map_err(io)?;
    let mut accounts = load(path)?;
    merge(&mut accounts, change);
    save(path, &accounts)?;
    Ok(accounts)
}

/// `change`, on a list in memory.
pub fn merge(accounts: &mut Vec<Account>, change: &Change) {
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
        let dir = crate::testing::scratch("accounts");
        let path = dir.join(FILE);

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
