//! Opening a link outside the app, in the user's own browser (a trailer).
//!
//! No new dependency: Windows' `explorer.exe`, macOS's `open`, or
//! `xdg-open` elsewhere, started off the UI thread. The link
//! comes from the server's metadata, so only a plain `http(s)` address is
//! passed on — never a file, a program, or another scheme.

use eframe::egui;
use tokio::runtime::Handle;

fn asked_key() -> egui::Id {
    egui::Id::unique("open-link")
}

/// Asks for `url` to be opened, from deep in a screen that has no way to
/// the runtime (a rating's site): the app opens it after the frame.
pub(crate) fn ask_to_open(ctx: &egui::Context, url: &str) {
    ctx.data_mut(|d| d.insert_temp(asked_key(), url.to_owned()));
}

/// The link asked for this frame, once.
pub(crate) fn take_asked(ctx: &egui::Context) -> Option<String> {
    ctx.data_mut(|d| d.remove_temp::<String>(asked_key()))
}

/// Whether `url` is a plain web address that is safe to hand to the
/// system: `http://` or `https://`, with no spaces or control characters.
fn is_web_address(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    (lower.starts_with("https://") || lower.starts_with("http://"))
        && url.len() > "https://".len()
        && !url
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == '"')
}

/// Opens `url` in the user's browser. Returns whether it was a web
/// address and was handed on; the browser's own success isn't known.
pub(crate) fn open_in_browser(runtime: &Handle, url: &str) -> bool {
    if !is_web_address(url) {
        tracing::warn!(url, "not a web address; not opening it");
        return false;
    }
    let url = url.to_owned();
    drop(runtime.spawn_blocking(move || {
        crate::ui_thread::must_not_block("starting the browser");
        let mut command = browser_command();
        command.arg(&url);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt as _;
            /// `CREATE_NO_WINDOW`: no console window for the launcher.
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        if let Err(error) = command.spawn() {
            tracing::warn!(%error, "couldn't start the browser");
        }
    }));
    true
}

/// Opens `folder` in the system's file manager (Settings → About's log
/// folder). Off this thread; a failure is logged.
pub(crate) fn open_folder(runtime: &Handle, folder: std::path::PathBuf) {
    drop(runtime.spawn_blocking(move || {
        crate::ui_thread::must_not_block("opening a folder");
        let program = if cfg!(windows) {
            "explorer"
        } else if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        if let Err(error) = std::process::Command::new(program).arg(&folder).spawn() {
            tracing::warn!(%error, folder = %folder.display(), "couldn't open the folder");
        }
    }));
}

/// Starts another Koi window: this same program, as window
/// `window`, signed in as the saved account `account` (or on sign-in, with
/// none). Told through its environment — a release build takes no
/// arguments. Off the UI thread; a failure is logged.
pub(crate) fn open_window(runtime: &Handle, window: u32, account: Option<String>) {
    drop(runtime.spawn_blocking(move || {
        crate::ui_thread::must_not_block("starting another Koi window");
        let exe = match std::env::current_exe() {
            Ok(exe) => exe,
            Err(error) => {
                tracing::warn!(%error, "couldn't find Koi's own program to open a window");
                return;
            }
        };
        let mut command = std::process::Command::new(exe);
        command.env(crate::config::WINDOW_VAR, window.to_string());
        // Empty: no other account to be, so the window opens on sign-in.
        command.env(crate::config::ACCOUNT_VAR, account.unwrap_or_default());
        match command.spawn() {
            Ok(_) => tracing::info!(window, "opened another Koi window"),
            Err(error) => tracing::warn!(%error, "couldn't open another Koi window"),
        }
    }));
}

fn browser_command() -> std::process::Command {
    if cfg!(windows) {
        std::process::Command::new("explorer.exe")
    } else if cfg!(target_os = "macos") {
        std::process::Command::new("open")
    } else {
        std::process::Command::new("xdg-open")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_web_addresses_are_opened() {
        assert!(is_web_address("https://www.youtube.com/watch?v=abc"));
        assert!(is_web_address("HTTP://example.com"));
        assert!(!is_web_address("file:///C:/Windows/System32/calc.exe"));
        assert!(!is_web_address("C:\\Windows\\System32\\calc.exe"));
        assert!(!is_web_address("https://"));
        assert!(!is_web_address("https://a.com\" --other"));
        assert!(!is_web_address("https://a.com\nfoo"));
    }
}
