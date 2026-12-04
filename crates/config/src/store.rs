//! Reading and writing Koi's files so that nothing is ever half-written or
//! lost (docs/16 §16.3).
//!
//! - **Writing** goes to a file of its own beside the real one, is flushed
//!   to the disk, then renamed over it: a crash, a power cut or a full disk
//!   leaves the old file or the new one, never part of one. A copy of what
//!   was written is kept as `<name>.bak`.
//! - **Reading** migrates the file to this build's format (`migrations`).
//!   A value that isn't valid goes back to its default and the rest are kept
//!   (`repair`). A file that isn't TOML at all is kept aside, never
//!   overwritten, and the `.bak` is used instead, else the defaults.
//! - A file from an **other version** of Koi is copied to
//!   `<name>.v<version>.toml` before it is read: after going back from a
//!   beta to a release, the beta's settings are still there.
//!
//! Every function here waits on the disk: the app calls them from its
//! persist thread or at start-up, never the UI thread (ADR-0006).

#![expect(
    clippy::disallowed_methods,
    reason = "this module's whole job is the disk; the app never calls it from the UI thread"
)]

use std::ffi::OsString;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::migrations::{self, CURRENT, Others};
use crate::{Error, Kind, Result};

/// `path` with `suffix` added to its file name: `config.toml.bak`.
fn beside(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().map_or_else(OsString::new, OsString::from);
    name.push(suffix);
    path.with_file_name(name)
}

/// The file `path` holds, migrated to this build's format; `None` if there
/// is none (or nothing in it could be used), so the caller starts fresh.
/// `other` is the other file, which its migration may read
/// (`migrations::Others`): the accounts for a config, the config for the
/// accounts.
///
/// # Errors
/// Only if the file is there but can't be read: starting fresh then would
/// save over it.
pub(crate) fn load<T: DeserializeOwned + Serialize + Default>(
    path: &Path,
    kind: Kind,
    other: &Path,
) -> Result<Option<T>> {
    let others = || {
        let table = fs::read_to_string(other)
            .ok()
            .and_then(|text| toml::from_str(&text).ok());
        match kind {
            Kind::Config => Others {
                accounts: table,
                config: None,
            },
            Kind::Accounts => Others {
                accounts: None,
                config: table,
            },
        }
    };
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(Error::Io {
                what: "reading",
                path: path.to_owned(),
                source,
            });
        }
    };
    match parse(&text, kind, &others) {
        Ok((value, version)) => {
            if version != CURRENT {
                keep_version(path, version);
            }
            Ok(Some(value))
        }
        Err(why) => {
            let kept = beside(path, &format!(".unreadable-{}", crate::now()));
            match fs::rename(path, &kept) {
                Ok(()) => {
                    tracing::warn!(%why, kept = %kept.display(), "a file couldn't be understood; kept it aside");
                }
                Err(error) => {
                    tracing::warn!(%why, %error, "a file couldn't be understood, nor kept aside");
                }
            }
            let backup = fs::read_to_string(beside(path, ".bak"))
                .ok()
                .and_then(|text| parse(&text, kind, &others).ok());
            if backup.is_some() {
                tracing::warn!(path = %path.display(), "using the last copy Koi wrote");
            }
            Ok(backup.map(|(value, _)| value))
        }
    }
}

/// The value in `text`, migrated, with any value that isn't valid back at
/// its default (`repair`), and the version it was written as. An error
/// only when it isn't TOML at all.
fn parse<T: DeserializeOwned + Serialize + Default>(
    text: &str,
    kind: Kind,
    others: &dyn Fn() -> Others,
) -> std::result::Result<(T, u32), String> {
    let mut table: toml::Table = toml::from_str(text).map_err(|e| e.to_string())?;
    let version = migrations::migrate(&mut table, kind, others);
    Ok((crate::repair::read(table)?, version))
}

/// Copies the file as another version wrote it to
/// `<name>.v<version>.toml`, before this build saves over it. An earlier
/// copy is never overwritten: one that differs is kept and this one goes to
/// `<name>.v<version>-<time>.toml` (after going back to 0.0.2 and up again,
/// the first copy is the one with the settings); the same copy again is
/// not made twice.
fn keep_version(path: &Path, version: u32) {
    let mut copy = path.with_extension(format!("v{version}.toml"));
    if let Ok(kept) = fs::read(&copy) {
        if fs::read(path).is_ok_and(|now| now == kept) {
            return;
        }
        copy = path.with_extension(format!("v{version}-{}.toml", crate::now()));
    }
    match fs::copy(path, &copy) {
        Ok(_) => {
            tracing::info!(version, copy = %copy.display(), "kept a copy of a file another version of Koi wrote");
        }
        Err(error) => {
            tracing::warn!(%error, version, "couldn't keep a copy of a file another version of Koi wrote");
        }
    }
}

/// Writes `value` to `path` whole, in this build's format.
///
/// # Errors
/// If it can't be written; the file on disk is then as it was.
pub(crate) fn save<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let body = toml::to_string_pretty(value)?;
    let text = format!(
        "# Written by Koi: format {CURRENT}. A newer Koi migrates it.\nversion = {CURRENT}\n\n{body}"
    );
    write(path, text.as_bytes()).map_err(|source| Error::Io {
        what: "writing",
        path: path.to_owned(),
        source,
    })?;
    // Only for when the real one breaks: a copy that fails is a warning.
    if let Err(error) = fs::write(beside(path, ".bak"), &text) {
        tracing::warn!(%error, path = %path.display(), "couldn't keep a copy of a saved file");
    }
    Ok(())
}

/// Writes `bytes` to `path` so that it is either the old file or the new
/// one, never part of either: a file of its own (named for this process
/// and this write, so two never share one), flushed to the disk, then
/// renamed over `path`.
///
/// # Errors
/// If any step fails; what was written is then removed.
pub fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let fresh = beside(path, &format!(".{}-{n}.new", std::process::id()));
    let written = (|| {
        let mut file = fs::File::create(&fresh)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&fresh, path)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&fresh);
    }
    written?;
    // The rename itself is on the disk once the folder is (not possible,
    // nor needed, on Windows).
    #[cfg(unix)]
    if let Some(dir) = path.parent() {
        fs::File::open(dir)?.sync_all()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Config;
    use crate::testing::scratch;

    fn load(path: &Path) -> Result<Config> {
        Config::load_or_init(path, &path.with_file_name(crate::accounts::FILE))
    }

    /// A file that reads but can't be understood is kept aside, never lost,
    /// and the last copy written is used; saving leaves nothing half-done.
    #[test]
    fn a_broken_file_is_kept_aside_and_the_last_good_copy_used() {
        let dir = scratch("broken");
        let path = dir.join("config.toml");
        let saved = load(&path).unwrap();
        fs::write(&path, "this is [not toml").unwrap();

        let again = load(&path).unwrap();
        assert_eq!(again.device.id, saved.device.id, "the .bak was used");
        let kept: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|name| name.starts_with("config.toml.unreadable"))
            .collect();
        assert_eq!(kept.len(), 1, "the broken file is kept");
        assert!(
            !fs::read_dir(&dir).unwrap().any(|e| e
                .unwrap()
                .file_name()
                .to_string_lossy()
                .ends_with(".new")),
            "no half-written file left"
        );

        // With no good copy either: a fresh start.
        fs::write(&path, "[[[").unwrap();
        fs::write(beside(&path, ".bak"), "[[[").unwrap();
        let fresh = load(&path).unwrap();
        assert_ne!(fresh.device.id, saved.device.id);
        let _ = fs::remove_dir_all(&dir);
    }

    /// A file that can't be read at all is an error — not an empty config
    /// saved over it.
    #[test]
    fn an_unreadable_file_is_an_error_not_a_reset() {
        let dir = scratch("unreadable");
        // A folder where the file should be: reading it fails, and not with
        // "not found".
        let path = dir.join("config.toml");
        fs::create_dir_all(&path).unwrap();
        assert!(load(&path).is_err());
        assert!(path.is_dir(), "left alone");
        let _ = fs::remove_dir_all(&dir);
    }

    /// A file a newer Koi wrote (after going back from a beta) is copied
    /// aside before this build saves over it, and what is understood of it
    /// is kept.
    #[test]
    fn a_newer_file_is_copied_aside_and_read() {
        let dir = scratch("newer");
        let path = dir.join("config.toml");
        let newer = format!(
            "version = {}\n[device]\nid = \"d\"\nsome_new_setting = true\n",
            CURRENT + 1
        );
        fs::write(&path, &newer).unwrap();
        let config = load(&path).unwrap();
        assert_eq!(config.device.id, "d");
        let copy = path.with_extension(format!("v{}.toml", CURRENT + 1));
        assert_eq!(fs::read_to_string(copy).unwrap(), newer);
        config.save(&path).unwrap();
        assert!(
            fs::read_to_string(&path)
                .unwrap()
                .contains(&format!("version = {CURRENT}"))
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
