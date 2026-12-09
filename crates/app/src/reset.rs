//! Reset Koi (Settings → About): forget every saved sign-in and erase
//! everything Koi keeps — settings, accounts, pictures, logs, downloads —
//! then start again as on a new computer.
//!
//! Asked for in the window, done once it has closed (`main.rs`): until then
//! the settings writer and the log still have files open, and a save as the
//! window closes would bring a settings file back.

use std::sync::Mutex;

use tracing_appender::non_blocking::WorkerGuard;

use crate::config::AppPaths;

/// Set on the Koi started after a reset: it starts on its own empty
/// folders, not a dev build's copy of the installed Koi's settings.
pub(crate) const FRESH_VAR: &str = "KOI_FRESH";

/// The saved accounts whose sign-ins to forget, once a reset is asked for.
static ASKED: Mutex<Option<Vec<String>>> = Mutex::new(None);

/// Ask for a reset when the window closes, forgetting the sign-ins of
/// `accounts` (their ids).
pub(crate) fn ask(accounts: Vec<String>) {
    *ASKED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(accounts);
}

/// Stops the background work once the window has closed, without waiting
/// for it: a plain drop of the runtime waits for every blocking task — a
/// trailer's yt-dlp run, before that went, took seconds — and Windows
/// reported the app as hanging. Before a
/// reset it waits a moment, so a picture being saved isn't written into a
/// folder just erased.
pub(crate) fn stop_runtime(runtime: tokio::runtime::Runtime) {
    let asked = ASKED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .is_some();
    if asked {
        runtime.shutdown_timeout(std::time::Duration::from_secs(2));
    } else {
        runtime.shutdown_background();
    }
}

/// The accounts to forget, if a reset was asked for.
fn asked() -> Option<Vec<String>> {
    ASKED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
}

/// Once the window has closed and nothing writes any more: close the log
/// (`log_guards`), and if a reset was asked for, do it.
pub(crate) fn after_window(paths: &AppPaths, log_guards: Vec<WorkerGuard>) {
    let reset = asked();
    if let Some(accounts) = &reset {
        forget_sign_ins(accounts, paths);
    }
    drop(log_guards);
    if reset.is_some() {
        erase_and_restart(paths);
    }
}

/// Forget the sign-in of each of `accounts` and of every account saved in
/// the folders about to be erased: a dev build on a copy of the installed
/// Koi's settings erases Koi Dev's own accounts too, whose sign-ins would
/// otherwise be left with nothing pointing at them. Before the log closes,
/// so a failure is in it. On a thread of its own, waited for: the thread
/// that drew the window is still the UI thread to the credential store's
/// guard, though nothing is drawn any more.
fn forget_sign_ins(accounts: &[String], paths: &AppPaths) {
    // A dev build on a copy of the installed Koi's settings shares its
    // sign-ins with every other dev build: resetting one mustn't sign the
    // others out. Its copy is erased; the sign-ins are found again by the
    // next copy's accounts.
    if paths.device_id.is_some() {
        tracing::info!("resetting Koi; the dev builds' shared sign-ins are kept");
        return;
    }
    let mut ids = accounts.to_vec();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            for root in &paths.roots {
                let saved = crate::accounts::load(&root.join(koi_config::accounts::FILE));
                for account in saved.unwrap_or_default() {
                    if !ids.contains(&account.id) {
                        ids.push(account.id);
                    }
                }
            }
            for id in &ids {
                if let Err(error) = crate::secrets::delete_token(id) {
                    tracing::warn!(%error, "couldn't forget a sign-in while resetting Koi");
                }
            }
            tracing::info!(accounts = ids.len(), "resetting Koi");
        });
    });
}

/// Erase every folder Koi keeps things in and start Koi again. After the
/// log has closed: its file is in one of them.
fn erase_and_restart(paths: &AppPaths) {
    for root in &paths.roots {
        if let Err(error) = std::fs::remove_dir_all(root)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            eprintln!("koi: couldn't erase {}: {error}", root.display());
        }
    }
    match std::env::current_exe() {
        Ok(exe) => {
            if let Err(error) = std::process::Command::new(exe).env(FRESH_VAR, "1").spawn() {
                eprintln!("koi: couldn't start again after the reset: {error}");
            }
        }
        Err(error) => eprintln!("koi: couldn't find its own program to start again: {error}"),
    }
}
