//! A dev build runs on a fresh copy of the installed Koi's settings, so it is
//! tried on what someone really has: their accounts, their choices and their
//! file's format, the migrations included. The installed Koi's files are
//! only read. Each build name has its own copy (`Koi Dev\<name>\`), so builds of
//! different branches never save over each other, and every start copies
//! again: what a dev build changed is gone at its next start.

#![expect(
    clippy::disallowed_methods,
    reason = "copying files is this module's job; it runs at start-up, before the window exists"
)]

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use uuid::Uuid;

use crate::{Error, Result, accounts};

/// Where the copies' device id is kept, in [`home`].
const DEVICE_FILE: &str = "device-id";

/// The folder that holds the copies, one per build name, and the device id
/// they share: Koi Dev's own folder (`%APPDATA%\Koi Dev`), beside its
/// `config` folder. Where the system puts the settings straight in the
/// app's folder (`~/.config/koidev`), that folder.
pub(super) fn home(config_dir: &Path) -> PathBuf {
    match config_dir.parent() {
        Some(parent) if config_dir.ends_with("config") => parent.to_path_buf(),
        _ => config_dir.to_path_buf(),
    }
}

/// What is copied: the two settings files, not the copies Koi keeps beside
/// them (`.bak`, `.v<N>.toml`).
const FILES: [&str; 2] = [super::CONFIG_FILE, accounts::FILE];

/// The folder for the build named `name`: a name the file system takes, or
/// `unnamed` for a build without one. A name that is already something in
/// [`home`] (`config`, `device-id`, and `windows` where `home` is the
/// config folder itself) gets ` build` added, so emptying the copy never
/// empties Koi Dev's own settings.
pub(super) fn folder(name: &str) -> String {
    let folder = safe_name(name);
    if ["config", "cache", "data", "windows", DEVICE_FILE]
        .iter()
        .any(|taken| folder.eq_ignore_ascii_case(taken))
    {
        format!("{folder} build")
    } else {
        folder
    }
}

fn safe_name(name: &str) -> String {
    let safe: String = name
        .chars()
        .map(|c| match c {
            c if c.is_alphanumeric() => c,
            ' ' | '-' | '_' => c,
            _ => '-',
        })
        .collect();
    match safe.trim() {
        "" => "unnamed".to_owned(),
        safe => safe.to_owned(),
    }
}

/// Claims the copy in `copy` for this process, until it ends: a lock on
/// `<copy>.lock` beside it. `false` when another Koi of the same build name
/// holds it: that one is running on the copy, so it is used as it is, not
/// emptied under it. A lock that can't be taken at all doesn't stop the
/// copy.
pub(super) fn claim(copy: &Path) -> bool {
    static HELD: std::sync::Mutex<Vec<std::fs::File>> = std::sync::Mutex::new(Vec::new());
    let path = copy.with_extension("lock");
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let Ok(file) = std::fs::File::create(&path) else {
        return true;
    };
    match file.try_lock() {
        Ok(()) => {
            HELD.lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(file);
            true
        }
        Err(std::fs::TryLockError::WouldBlock) => false,
        Err(std::fs::TryLockError::Error(_)) => true,
    }
}

/// Empty `copy` and copy the settings in `live` into it, so nothing from an
/// earlier start is left. `false`, touching nothing, if `live` has no
/// `config.toml`: there is no installed Koi here.
pub(super) fn refresh(live: &Path, copy: &Path) -> Result<bool> {
    if !live.join(super::CONFIG_FILE).is_file() {
        return Ok(false);
    }
    match std::fs::remove_dir_all(copy) {
        Err(error) if error.kind() != ErrorKind::NotFound => {
            return Err(io("couldn't empty", copy)(error));
        }
        _ => {}
    }
    std::fs::create_dir_all(copy).map_err(io("couldn't create", copy))?;
    for name in FILES {
        let from = live.join(name);
        if from.is_file() {
            std::fs::copy(&from, copy.join(name))
                .map_err(io("couldn't copy the installed Koi's", &from))?;
        }
    }
    Ok(true)
}

/// The device id every copy signs in with, kept in `dir` and made the first
/// time. Never the installed Koi's: Jellyfin ends a device's other sign-ins
/// when it signs in again, so a copy using it would sign the installed Koi
/// out.
pub(super) fn device_id(dir: &Path) -> Result<String> {
    let file = dir.join(DEVICE_FILE);
    match std::fs::read_to_string(&file) {
        Ok(id) if !id.trim().is_empty() => return Ok(id.trim().to_owned()),
        Ok(_) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(io("couldn't read", &file)(error)),
    }
    let id = Uuid::new_v4().to_string();
    crate::store::write(&file, id.as_bytes()).map_err(io("couldn't write", &file))?;
    Ok(id)
}

fn io(what: &'static str, path: &Path) -> impl FnOnce(std::io::Error) -> Error {
    let path = path.to_path_buf();
    move |source| Error::Io { what, path, source }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_is_the_installed_files_and_nothing_older() {
        let dir = crate::testing::scratch("live-copy");
        let (live, copy) = (dir.join("live"), dir.join("copy"));
        std::fs::create_dir_all(&live).unwrap();
        assert!(!refresh(&live, &copy).unwrap(), "no installed Koi: no copy");

        std::fs::write(live.join("config.toml"), "first").unwrap();
        std::fs::write(live.join("config.toml.bak"), "a copy").unwrap();
        std::fs::write(live.join("accounts.toml"), "them").unwrap();
        assert!(refresh(&live, &copy).unwrap());
        std::fs::write(copy.join("config.toml"), "changed by the dev build").unwrap();
        std::fs::write(copy.join("config.v0.toml"), "kept by a migration").unwrap();
        std::fs::remove_file(live.join("accounts.toml")).unwrap();
        assert!(refresh(&live, &copy).unwrap());

        let mut left: Vec<_> = std::fs::read_dir(&copy)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        assert_eq!(left, ["config.toml"], "only what the installed Koi has now");
        let read = std::fs::read_to_string(copy.join("config.toml")).unwrap();
        assert_eq!(read, "first");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn every_copy_signs_in_as_one_device_of_its_own() {
        let dir = crate::testing::scratch("live-device");
        let id = device_id(&dir).unwrap();
        assert_eq!(device_id(&dir).unwrap(), id);
        assert_eq!(folder(" Toolbar: redesign/2 "), "Toolbar- redesign-2");
        assert_eq!(folder(""), "unnamed");
        assert_eq!(folder("Config"), "Config build", "never Koi Dev's own");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
