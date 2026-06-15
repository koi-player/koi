//! App configuration (non-secret session metadata) and per-OS paths.
//!
//! The access token is a secret and lives in the OS keychain (see [`crate::secrets`]),
//! never here. This file persists only the server URL, the signed-in user's
//! id/name, and the stable device id — as TOML in the per-OS config dir
//! (`docs/02 §2.6`).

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
}

impl AppPaths {
    /// Discover the per-OS config/cache locations for JellyRS.
    pub(crate) fn discover() -> Result<Self> {
        let dirs = ProjectDirs::from("rs", "JellyRS", "JellyRS")
            .context("could not determine a home directory for config/cache")?;
        Ok(Self {
            config_file: dirs.config_dir().join("config.toml"),
            log_dir: dirs.cache_dir().join("logs"),
        })
    }
}

/// Persisted, non-secret session metadata.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Config {
    /// Stable device id (a UUID), generated once on first run.
    pub device_id: String,
    /// The last validated server base URL.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server_url: Option<String>,
    /// The signed-in user's id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    /// The signed-in user's display name (also used to prefill the login form).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_name: Option<String>,
}

impl Config {
    /// Load the config, creating it (and a fresh device id) if absent. A corrupt
    /// file is logged and replaced with defaults rather than aborting startup.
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
    pub(crate) fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("creating config dir {}", parent.display()))?;
        }
        let text = toml::to_string_pretty(self).context("serializing config")?;
        fs::write(path, text).with_context(|| format!("writing config {}", path.display()))?;
        Ok(())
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

    #[test]
    fn config_round_trips_through_toml() {
        let config = Config {
            device_id: "11111111-2222-3333-4444-555555555555".to_owned(),
            server_url: Some("https://jelly.example.com".to_owned()),
            user_id: Some("user-1".to_owned()),
            user_name: Some("alice".to_owned()),
        };
        let text = toml::to_string_pretty(&config).unwrap();
        let parsed: Config = toml::from_str(&text).unwrap();
        assert_eq!(parsed.device_id, config.device_id);
        assert_eq!(parsed.server_url, config.server_url);
        assert_eq!(parsed.user_name, config.user_name);
    }

    #[test]
    fn partial_config_loads_with_defaults() {
        // An older/partial file (only a device id) must still load cleanly.
        let parsed: Config = toml::from_str("device_id = \"abc\"").unwrap();
        assert_eq!(parsed.device_id, "abc");
        assert!(parsed.server_url.is_none());
    }
}
