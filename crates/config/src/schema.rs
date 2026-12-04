//! `config.toml`: one window's settings (`docs/02 §2.6`), in a table for
//! each part of the app ([`sections`]). Every setting is written, defaults
//! included. Each field's name and kind is the file's format: renaming one,
//! or changing what its values mean, needs a new migration (`migrations.rs`).
//!
//! Access tokens are secrets and live in the OS credential store, one per
//! account, never here. The accounts themselves are in the file every
//! window shares (`accounts.rs`).

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::accounts::{self, Account, Change};
use crate::{Kind, Result, now, store};

pub(crate) mod sections;

use sections::{
    AccountPrefs, Appearance, Browsing, Connection, Device, Discord, Playback, Seen, Subtitles,
    Updates,
};

/// The countdown Settings → Playback offers, in seconds: from none (the
/// next episode starts at once) to half a minute, in steps of five.
pub const AUTOPLAY_MAX: u32 = 30;
pub const AUTOPLAY_STEP: u32 = 5;

/// One window's settings.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub device: Device,
    pub appearance: Appearance,
    pub browsing: Browsing,
    pub playback: Playback,
    pub subtitles: Subtitles,
    pub updates: Updates,
    pub connection: Connection,
    pub seen: Seen,
    /// Discord Rich Presence (features/0020).
    pub discord: Discord,
    /// Every keyboard shortcut, by command (features/0038):
    /// `mute = ["M", "Ctrl+M"]`. The app fills in every command.
    pub keys: BTreeMap<String, Vec<String>>,
    /// What each account chose, by the account's id: `[account."<id>"]`.
    /// (Singular: `accounts` is the list an older config still carries.)
    pub account: BTreeMap<String, AccountPrefs>,

    /// Every signed-in account — in memory, from the shared
    /// `accounts.toml` (features/0021). Only read from the config file, to
    /// move an older one's accounts over.
    #[serde(skip_serializing)]
    pub accounts: Vec<Account>,
}

impl Config {
    /// Loads the config, or makes one (with a fresh device id) if there is
    /// none, and writes it back whole: migrated, with any value that wasn't
    /// valid back at its default, and every setting there, so a default
    /// changed in a later Koi doesn't change what the user has. A file that
    /// can't be understood at all is kept aside and the last good copy
    /// used, else defaults (`store::load`). `accounts` is the shared
    /// accounts file, which a migration may read for the saved servers.
    /// Blocks on the disk.
    ///
    /// # Errors
    /// If the file is there but can't be read (locked, no permission):
    /// starting fresh would save over it and lose every account.
    pub fn load_or_init(path: &Path, accounts: &Path) -> Result<Self> {
        let mut config: Self = store::load(path, Kind::Config, accounts)?.unwrap_or_default();
        if config.device.id.is_empty() {
            config.device.id = Uuid::new_v4().to_string();
            tracing::info!("generated a new device id");
        }
        config.save(path)?;
        Ok(config)
    }

    /// Saves the config whole (`store::save`). Blocks on the disk.
    ///
    /// # Errors
    /// If it can't be written; the file on disk is then as it was.
    pub fn save(&self, path: &Path) -> Result<()> {
        store::save(path, self)
    }

    /// The next episode's countdown, in seconds, on the stepper's steps.
    pub fn autoplay_secs(&self) -> u32 {
        let seconds = self.playback.autoplay.countdown;
        (seconds.min(AUTOPLAY_MAX) + AUTOPLAY_STEP / 2) / AUTOPLAY_STEP * AUTOPLAY_STEP
    }

    /// The saved accounts, from the file all windows share. A config from
    /// before that file kept its own: any of those the shared file lacks
    /// are added to it, once. Blocks on the disk when there are some.
    pub fn take_shared_accounts(&mut self, shared: Vec<Account>, path: &Path) {
        let older = std::mem::take(&mut self.accounts);
        self.accounts = shared;
        let missing: Vec<Account> = older
            .into_iter()
            .filter(|old| !self.accounts.iter().any(|saved| saved.id == old.id))
            .collect();
        if missing.is_empty() {
            return;
        }
        // One at a time, under the file's lock: another window may be
        // changing it now, and a whole list written over it would undo that.
        for account in missing {
            let change = Change::Upsert(account);
            match accounts::apply(path, &change) {
                Ok(saved) => self.accounts = saved,
                Err(error) => {
                    accounts::merge(&mut self.accounts, &change);
                    tracing::warn!(%error, "couldn't move a saved account to the shared file");
                }
            }
        }
    }

    /// A window opened for `account` (features/0021) signs in as it; one
    /// opened with none keeps its own choice from its last start.
    #[must_use]
    pub fn for_window(mut self, account: Option<&str>) -> Self {
        if let Some(account) = account.filter(|account| !account.is_empty()) {
            self.set_active(account);
        }
        self
    }

    /// What the account this window is on chose; the defaults before it
    /// chose anything, or with none.
    pub fn account_prefs(&self) -> &AccountPrefs {
        static NONE: AccountPrefs = AccountPrefs {
            libraries: sections::Libraries {
                hidden: Vec::new(),
                order: Vec::new(),
            },
            discord: sections::AccountDiscord { posters: false },
        };
        self.active()
            .and_then(|id| self.account.get(id))
            .unwrap_or(&NONE)
    }

    /// Changes what the account this window is on chose; nothing without
    /// one.
    pub fn set_account_prefs(&mut self, change: impl FnOnce(&mut AccountPrefs)) {
        if let Some(id) = self.device.active_account.clone() {
            change(self.account.entry(id).or_default());
        }
    }

    /// The id of the account this window is on, if any.
    pub fn active(&self) -> Option<&str> {
        self.device.active_account.as_deref()
    }

    /// The active account, if one is selected.
    pub fn active_account(&self) -> Option<&Account> {
        let id = self.active()?;
        self.accounts.iter().find(|account| account.id == id)
    }

    /// Insert or update the account for `(server_url, user_id)` and make it
    /// active, returning its stable id (the keychain key for its token).
    pub fn upsert_account(
        &mut self,
        server_url: String,
        user_id: String,
        user_name: String,
        server_name: Option<String>,
        avatar_tag: Option<String>,
    ) -> String {
        let id = if let Some(account) = self
            .accounts
            .iter_mut()
            .find(|a| a.user_id == user_id && a.server_url == server_url)
        {
            account.user_name = user_name;
            // A restored session doesn't learn the server's name: keep the
            // one saved, rather than forget it (docs/16 §16.3).
            if server_name.is_some() {
                account.server_name = server_name;
            }
            account.avatar_tag = avatar_tag;
            account.last_used = Some(now());
            account.id.clone()
        } else {
            let id = Uuid::new_v4().to_string();
            self.accounts.push(Account {
                id: id.clone(),
                server_url,
                server_name,
                user_id,
                user_name,
                avatar_tag,
                last_used: Some(now()),
            });
            id
        };
        self.device.active_account = Some(id.clone());
        id
    }

    /// Make `id` the active account (no-op if it isn't a known account).
    pub fn set_active(&mut self, id: &str) {
        if self.accounts.iter().any(|account| account.id == id) {
            self.device.active_account = Some(id.to_owned());
        }
    }

    /// Remove account `id`; if it was active, fall back to the first remaining one.
    pub fn remove_account(&mut self, id: &str) {
        self.accounts.retain(|account| account.id != id);
        self.account.remove(id);
        if self.active() == Some(id) {
            self.device.active_account = self.accounts.first().map(|account| account.id.clone());
        }
    }
}

#[cfg(test)]
mod tests;
