//! A dev build runs on a copy of the installed Koi's settings, so it is
//! tried on what someone really has: their accounts, their choices and their
//! file's format, the migrations included. The installed Koi's files are
//! only read. Each build name has its own copy (`Koi Dev\<name>\`), so builds
//! of different branches never save over each other. The copy is made the
//! first time a build name starts and kept after that, so what is set up in
//! a dev build stays for its next start; Reset Koi empties it, and the next
//! start copies again.

#![expect(
    clippy::disallowed_methods,
    reason = "copying files is this module's job; it runs at start-up, before the window exists"
)]

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use uuid::Uuid;

use crate::{Error, Result, accounts};

/// Where a copy's device id is kept, in the copy's folder.
const DEVICE_FILE: &str = "device-id";

/// The folder that holds the copies, one per build name: Koi Dev's own
/// folder (`%APPDATA%\Koi Dev`), beside its `config` folder. Where the system puts the settings straight in the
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

/// Makes the copy in `copy` from the settings in `live`, if it has none
/// yet; one it has is left as it is. `true` when there is a copy to run on;
/// `false`, touching nothing, when there is none and `live` has no
/// `config.toml` to make one from: there is no installed Koi here.
pub(super) fn seed(live: &Path, copy: &Path) -> Result<bool> {
    if copy.join(super::CONFIG_FILE).is_file() {
        return Ok(true);
    }
    if !live.join(super::CONFIG_FILE).is_file() {
        return Ok(false);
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

/// The device id a copy signs in with, kept in its folder `dir` and made the
/// first time. Never the installed Koi's, and never another copy's:
/// Jellyfin ends a device's other sign-ins when it signs in again, so two
/// builds sharing one would keep signing each other out.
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
    fn the_copy_is_made_once_and_then_kept() {
        let dir = crate::testing::scratch("live-copy");
        let (live, copy) = (dir.join("live"), dir.join("copy"));
        std::fs::create_dir_all(&live).unwrap();
        assert!(!seed(&live, &copy).unwrap(), "no installed Koi: no copy");

        std::fs::write(live.join("config.toml"), "first").unwrap();
        std::fs::write(live.join("config.toml.bak"), "a copy").unwrap();
        std::fs::write(live.join("accounts.toml"), "them").unwrap();
        assert!(seed(&live, &copy).unwrap());
        let mut made: Vec<_> = std::fs::read_dir(&copy)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        made.sort();
        assert_eq!(made, ["accounts.toml", "config.toml"], "not the backups");

        std::fs::write(copy.join("config.toml"), "changed by the dev build").unwrap();
        std::fs::write(live.join("config.toml"), "changed by the installed Koi").unwrap();
        assert!(seed(&live, &copy).unwrap());
        let read = std::fs::read_to_string(copy.join("config.toml")).unwrap();
        assert_eq!(read, "changed by the dev build", "a second start keeps it");

        std::fs::remove_dir_all(&live).unwrap();
        assert!(
            seed(&live, &copy).unwrap(),
            "the copy outlives the installed Koi"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn every_copy_signs_in_as_a_device_of_its_own() {
        let dir = crate::testing::scratch("live-device");
        let (one, two) = (dir.join("one"), dir.join("two"));
        std::fs::create_dir_all(&one).unwrap();
        std::fs::create_dir_all(&two).unwrap();
        let id = device_id(&one).unwrap();
        assert_eq!(device_id(&one).unwrap(), id, "kept across starts");
        assert_ne!(device_id(&two).unwrap(), id, "another build's is its own");
        assert_eq!(folder(" Toolbar: redesign/2 "), "Toolbar- redesign-2");
        assert_eq!(folder(""), "unnamed");
        assert_eq!(folder("Config"), "Config build", "never Koi Dev's own");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
