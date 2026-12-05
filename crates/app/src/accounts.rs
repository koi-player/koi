//! The saved accounts every window shares. The file is
//! `koi_config::accounts`; these wait on the disk, so each says so first
//! and never runs on the UI thread.

use std::path::Path;

pub(crate) use koi_config::accounts::Change;

use crate::config::Account;

/// The saved accounts; none if the file isn't there yet.
pub(crate) fn load(path: &Path) -> koi_config::Result<Vec<Account>> {
    crate::ui_thread::must_not_block("reading the saved accounts");
    koi_config::accounts::load(path)
}

/// Applies `change` to the list as it is on disk now.
pub(crate) fn apply(path: &Path, change: &Change) -> koi_config::Result<Vec<Account>> {
    crate::ui_thread::must_not_block("writing the saved accounts");
    koi_config::accounts::apply(path, change)
}
