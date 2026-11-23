//! App configuration (non-secret session metadata) and per-OS paths.
//!
//! Access tokens are secrets and live in the OS keychain (see [`crate::secrets`]),
//! one per account, never here. This file persists the stable device id plus the
//! set of signed-in [`Account`]s and which one is active — as TOML in the per-OS
//! config dir (`docs/02 §2.6`).

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Resolved per-OS file locations.
#[derive(Debug, Clone)]
pub(crate) struct AppPaths {
    pub config_file: PathBuf,
    pub log_dir: PathBuf,
    /// The cache dir itself (not a subfolder) — `dev_automation` builds its
    /// own `automation/` subfolder under this. Debug-only consumer, hence
    /// unused in a release build.
    #[allow(dead_code, reason = "only read by dev_automation, debug-only")]
    pub cache_dir: PathBuf,
}

impl AppPaths {
    /// Discover the per-OS config/cache locations for JellyRS.
    pub(crate) fn discover() -> Result<Self> {
        let dirs = ProjectDirs::from("rs", "JellyRS", "JellyRS")
            .context("could not determine a home directory for config/cache")?;
        Ok(Self {
            config_file: dirs.config_dir().join("config.toml"),
            log_dir: dirs.cache_dir().join("logs"),
            cache_dir: dirs.cache_dir().to_path_buf(),
        })
    }
}

/// One signed-in account on one server. The `id` is a stable UUID minted when the
/// account is first added; it also keys this account's token in the keychain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Account {
    pub id: String,
    pub server_url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_name: Option<String>,
    pub user_id: String,
    pub user_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar_tag: Option<String>,
}

/// Persisted, non-secret session metadata.
///
/// Scalars are listed before `accounts` (an array-of-tables) so the serialized
/// TOML stays valid (values must precede tables within a table).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Config {
    /// Stable device id (a UUID), generated once on first run.
    pub device_id: String,
    /// The active account's [`Account::id`], if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active: Option<String>,
    /// Every signed-in account.
    pub accounts: Vec<Account>,
    /// How "frosted" the Liquid Glass chrome looks, `0.0` (Clear — near-sharp,
    /// almost no blur/color shift) to `1.0` (Regular — blur-dominant,
    /// strongly desaturated/darkened). Interpolates between
    /// `widgets::glass`'s two real Apple material presets
    /// (`clear_style()`/`regular_style()`), not an arbitrary blur slider.
    /// Defaults to `0.0` (derived `Default`) — Clear, per the project's own
    /// established preference (features/0003's "Regular read as frosted/
    /// horrible on these surfaces").
    pub glass_intensity: f32,
    /// How much the app animates: `"system"` (follow the operating system's
    /// animation setting — the default), `"full"`, `"reduced"` or `"off"`
    /// (ADR-0008). `JELLYRS_MOTION` overrides it for one run.
    pub motion: crate::ui::motion::Setting,

    // --- legacy single-account fields (pre-multi-account) ---
    // Read once for migration into `accounts`, then dropped; never re-serialized.
    #[serde(skip_serializing)]
    server_url: Option<String>,
    #[serde(skip_serializing)]
    user_id: Option<String>,
    #[serde(skip_serializing)]
    user_name: Option<String>,
}

impl Config {
    /// Load the config, creating it (and a fresh device id) if absent. A corrupt
    /// file is logged and replaced with defaults rather than aborting startup.
    #[expect(
        clippy::disallowed_methods,
        reason = "runs in main(), before the window exists: there is no frame to hold up yet"
    )]
    pub(crate) fn load_or_init(path: &Path) -> Result<Self> {
        let mut config = match fs::read_to_string(path) {
            Ok(text) => toml::from_str(&text).unwrap_or_else(|error| {
                tracing::warn!(%error, path = %path.display(), "config unreadable; resetting");
                Self::default()
            }),
            Err(_) => Self::default(),
        };
        if config.device_id.is_empty() {
            config.device_id = Uuid::new_v4().to_string();
            config.save(path)?;
            tracing::info!("generated a new device id");
        }
        Ok(config)
    }

    /// Persist the config as TOML, creating parent directories as needed.
    #[expect(
        clippy::disallowed_methods,
        reason = "runs on the persist thread (or at startup, before the first frame); `must_not_block` below enforces it"
    )]
    pub(crate) fn save(&self, path: &Path) -> Result<()> {
        crate::ui_thread::must_not_block("writing the config file");
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("creating config dir {}", parent.display()))?;
        }
        let text = toml::to_string_pretty(self).context("serializing config")?;
        fs::write(path, text).with_context(|| format!("writing config {}", path.display()))?;
        Ok(())
    }

    /// The active account, if one is selected.
    pub(crate) fn active_account(&self) -> Option<&Account> {
        let id = self.active.as_ref()?;
        self.accounts.iter().find(|account| &account.id == id)
    }

    /// Insert or update the account for `(server_url, user_id)` and make it
    /// active, returning its stable id (the keychain key for its token).
    pub(crate) fn upsert_account(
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
            account.server_name = server_name;
            account.avatar_tag = avatar_tag;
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
            });
            id
        };
        self.active = Some(id.clone());
        id
    }

    /// Make `id` the active account (no-op if it isn't a known account).
    /// Unused since the account-switcher UI went with `shell.rs`
    /// (AGENTS.md §7, 2026-11-23) — kept for when multi-account UI returns.
    #[allow(dead_code, reason = "see doc comment")]
    pub(crate) fn set_active(&mut self, id: &str) {
        if self.accounts.iter().any(|account| account.id == id) {
            self.active = Some(id.to_owned());
        }
    }

    /// Remove account `id`; if it was active, fall back to the first remaining one.
    pub(crate) fn remove_account(&mut self, id: &str) {
        self.accounts.retain(|account| account.id != id);
        if self.active.as_deref() == Some(id) {
            self.active = self.accounts.first().map(|account| account.id.clone());
        }
    }

    /// One-time migration: if there are no accounts yet but a legacy single-account
    /// record is present, fold it into a new [`Account`] (made active) and return
    /// it so the caller can re-key its token. Returns `None` when nothing to do.
    pub(crate) fn take_legacy_account(&mut self) -> Option<Account> {
        if !self.accounts.is_empty() {
            return None;
        }
        let server_url = self.server_url.take()?;
        let account = Account {
            id: Uuid::new_v4().to_string(),
            server_url,
            server_name: None,
            user_id: self.user_id.take().unwrap_or_default(),
            user_name: self.user_name.take().unwrap_or_default(),
            avatar_tag: None,
        };
        self.active = Some(account.id.clone());
        self.accounts.push(account.clone());
        Some(account)
    }
}

/// A human-readable device name for the dashboard (e.g. the host name).
pub(crate) fn device_name() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "JellyRS Desktop".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(id: &str, user: &str) -> Account {
        Account {
            id: id.to_owned(),
            server_url: "https://jelly.example.com".to_owned(),
            server_name: Some("My Jellyfin".to_owned()),
            user_id: format!("{user}-id"),
            user_name: user.to_owned(),
            avatar_tag: None,
        }
    }

    #[test]
    fn config_round_trips_through_toml() {
        let config = Config {
            device_id: "11111111-2222-3333-4444-555555555555".to_owned(),
            active: Some("a1".to_owned()),
            accounts: vec![account("a1", "alice"), account("a2", "bob")],
            ..Config::default()
        };
        let text = toml::to_string_pretty(&config).unwrap();
        let parsed: Config = toml::from_str(&text).unwrap();
        assert_eq!(parsed.device_id, config.device_id);
        assert_eq!(parsed.active.as_deref(), Some("a1"));
        assert_eq!(parsed.accounts, config.accounts);
        assert_eq!(
            parsed.active_account().map(|a| a.user_name.as_str()),
            Some("alice")
        );
    }

    #[test]
    fn partial_config_loads_with_defaults() {
        // An older/partial file (only a device id) must still load cleanly.
        let parsed: Config = toml::from_str("device_id = \"abc\"").unwrap();
        assert_eq!(parsed.device_id, "abc");
        assert!(parsed.accounts.is_empty());
        assert!(parsed.active.is_none());
    }

    #[test]
    fn legacy_single_account_migrates() {
        let mut config: Config = toml::from_str(
            "device_id = \"abc\"\n\
             server_url = \"https://old.example.com\"\n\
             user_id = \"u-1\"\n\
             user_name = \"alice\"\n",
        )
        .unwrap();
        let migrated = config.take_legacy_account().expect("a legacy account");
        assert_eq!(migrated.server_url, "https://old.example.com");
        assert_eq!(migrated.user_name, "alice");
        assert_eq!(config.active.as_deref(), Some(migrated.id.as_str()));
        assert_eq!(config.accounts.len(), 1);
        // Idempotent: nothing left to migrate once accounts exist.
        assert!(config.take_legacy_account().is_none());
    }

    #[test]
    fn upsert_updates_in_place_and_remove_repoints_active() {
        let mut config = Config::default();
        let id1 = config.upsert_account(
            "https://s".to_owned(),
            "u1".to_owned(),
            "Alice".to_owned(),
            None,
            None,
        );
        let id1_again = config.upsert_account(
            "https://s".to_owned(),
            "u1".to_owned(),
            "Alice Renamed".to_owned(),
            None,
            Some("tag".to_owned()),
        );
        assert_eq!(id1, id1_again, "same (server,user) updates in place");
        assert_eq!(config.accounts.len(), 1);
        assert_eq!(config.accounts[0].user_name, "Alice Renamed");

        let id2 = config.upsert_account(
            "https://s".to_owned(),
            "u2".to_owned(),
            "Bob".to_owned(),
            None,
            None,
        );
        assert_eq!(config.accounts.len(), 2);
        assert_eq!(config.active.as_deref(), Some(id2.as_str()));

        config.remove_account(&id2);
        assert_eq!(config.accounts.len(), 1);
        assert_eq!(
            config.active.as_deref(),
            Some(id1.as_str()),
            "active repoints"
        );
    }
}
