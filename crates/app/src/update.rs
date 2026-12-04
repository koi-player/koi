//! Updating Koi from its GitHub releases (features/0019).
//!
//! On start (unless switched off in Settings → Updates), a release build
//! asks GitHub for the newest release of [`REPO`]. If it is newer than this
//! build and has a Windows installer, nothing pops up over what the user is
//! doing: a notice says so once, the avatar gets a dot, the account menu an
//! "Update to Koi …" row, and Settings → Updates shows the release with
//! its notes and Update now. On Update now the installer is downloaded
//! (a dialog shows its progress), checked against the release's SHA-256,
//! started quietly (`/VERYSILENT`) with `/RELAUNCH=1`, and Koi closes — the
//! installer replaces it and starts the new one
//! (`packaging/windows/koi.iss`). A portable Koi opens the release's page
//! instead.
//!
//! While the repository is private GitHub answers "not found", which reads
//! as "no update": nothing is shown and nothing is logged as an error.
//!
//! `KOI_UPDATE=off` turns the check off. A dev build checks only with
//! `KOI_UPDATE=check`, and can be pointed at another API with
//! `KOI_UPDATE_API` (for trying the whole flow against a local server).
//! Everything waits off the UI thread (ADR-0006): the check, the download,
//! writing the file and starting the installer.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

use api::releases::{self, Asset, Channel, Release, Version};
use eframe::egui;
use tokio::runtime::Handle;

use crate::ui::components::{ButtonKind, Dialog, Progress};

/// How long Check now's spinner shows at least, in seconds.
const CHECKING_AT_LEAST: f64 = 0.9;

/// Where Koi's releases are published.
pub(crate) const REPO: &str = "koi-player/koi";
/// What the installer is told: install without a window or questions, and
/// start Koi again when done.
const INSTALLER_ARGS: [&str; 4] = [
    "/VERYSILENT",
    "/SUPPRESSMSGBOXES",
    "/NORESTART",
    "/RELAUNCH=1",
];
/// Room in the download dialog for its progress bar.
const PROGRESS_HEIGHT: f32 = 24.0;

/// What the last check for an update found — for Settings → Updates.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Status {
    /// Not checked yet.
    #[default]
    Unchecked,
    /// This build doesn't update itself (a dev build).
    Off,
    Checking,
    UpToDate,
    /// A newer release was found (and offered).
    Available,
    /// GitHub couldn't be reached.
    Unreachable,
}

/// What Settings → Updates and the account menu show of the updater: built
/// each frame by [`Updater::view`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct View {
    pub(crate) status: Status,
    /// The newer release found, while it is on offer.
    pub(crate) found: Option<Found>,
    /// How this build takes an update.
    pub(crate) installs: Installs,
    /// Whole minutes since GitHub last answered; `None` before it has.
    pub(crate) checked_minutes_ago: Option<u64>,
    /// The download under way, of 1000.
    pub(crate) downloading: Option<u16>,
}

impl View {
    /// The version to nudge about at the avatar and in the account menu:
    /// a release on offer that this build can take.
    pub(crate) fn nudge(&self) -> Option<&str> {
        self.found
            .as_ref()
            .filter(|_| self.installs != Installs::Never)
            .map(|found| found.version.as_str())
    }
}

/// A newer release, as Settings shows it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Found {
    /// "0.0.2", or "0.0.2-a1b2c3d" for a beta.
    pub(crate) version: String,
    pub(crate) beta: bool,
    /// The day it came out, "2026-11-29".
    pub(crate) published: String,
    /// The installer's size, in bytes (0 when unknown).
    pub(crate) size: u64,
    /// Its notes, a line each (Markdown's marks taken off: [`notes`]).
    pub(crate) notes: Vec<String>,
    /// Its page on GitHub.
    pub(crate) page: String,
}

/// How a build takes an update.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Installs {
    /// It downloads the installer and runs it.
    #[default]
    Itself,
    /// A portable Koi: the zip is unpacked over its folder by hand.
    ByHand,
    /// A dev build: it only says what it found.
    Never,
}

/// The update, from being found to being installed.
pub(crate) struct Updater {
    runtime: Handle,
    tx: Sender<Message>,
    rx: Receiver<Message>,
    step: Step,
    status: Status,
    /// When the user last pressed Check now (the clock's seconds): the
    /// spinner shows at least [`CHECKING_AT_LEAST`] from then, so a quick
    /// answer is still seen to be looked for.
    checking_since: Option<f64>,
    /// When GitHub last answered (or couldn't be reached).
    checked_at: Option<std::time::Instant>,
    /// Whether the dialog of the current step is open.
    open: bool,
    /// The notes of the release on offer, read once when it is found
    /// rather than every frame Settings draws them.
    notes: Vec<String>,
}

impl std::fmt::Debug for Updater {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Updater")
            .field("step", &self.step)
            .finish_non_exhaustive()
    }
}

#[derive(Debug)]
enum Step {
    /// Nothing found: not checked, checking, or up to date.
    Idle,
    /// A newer release, on offer until the user takes it (no dialog: the
    /// nudges and Settings show it).
    Offered { release: Release, installer: Asset },
    /// Downloading it: how much has arrived, of how much.
    Downloading {
        release: Release,
        arrived: Arc<AtomicU64>,
        size: u64,
        task: tokio::task::JoinHandle<()>,
    },
    /// The installer has started; the window is closing.
    Installing,
    /// It went wrong, and why — with the release's page to fall back on.
    Failed { reason: String, release: Release },
}

#[derive(Debug)]
enum Message {
    Found {
        release: Box<Release>,
        installer: Asset,
    },
    Started,
    Failed {
        reason: String,
    },
    /// A check found nothing newer.
    UpToDate,
    /// A check couldn't reach GitHub.
    Unreachable,
}

impl Updater {
    /// Starts the check in the background, if this build checks and
    /// `automatic` (Settings → Updates' "Check on start") says to.
    pub(crate) fn start(
        runtime: &Handle,
        ctx: &egui::Context,
        offered: Channel,
        automatic: bool,
    ) -> Self {
        let (tx, rx) = channel();
        let mut updater = Self {
            runtime: runtime.clone(),
            tx,
            rx,
            step: Step::Idle,
            status: Status::Unchecked,
            checking_since: None,
            checked_at: None,
            open: false,
            notes: Vec::new(),
        };
        if !checks() {
            updater.status = Status::Off;
        } else if automatic {
            updater.check(ctx, offered);
        }
        updater
    }

    /// What Settings and the account menu show, as of `now` (the clock's
    /// seconds).
    pub(crate) fn view(&self, now: f64) -> View {
        let found = match &self.step {
            Step::Offered { release, .. } | Step::Downloading { release, .. } => Some(Found {
                version: release.version.to_string(),
                beta: release.version.is_beta(),
                published: release.published.chars().take(10).collect(),
                size: installer_size(release),
                notes: self.notes.clone(),
                page: release.page.clone(),
            }),
            _ => None,
        };
        let downloading = match &self.step {
            Step::Downloading { arrived, size, .. } => {
                let of = arrived.load(Ordering::Relaxed).saturating_mul(1000) / (*size).max(1);
                Some(u16::try_from(of.min(1000)).unwrap_or(1000))
            }
            _ => None,
        };
        let installs = if !checks() {
            Installs::Never
        } else if crate::config::portable_data().is_some() {
            Installs::ByHand
        } else {
            Installs::Itself
        };
        View {
            status: self.status(now),
            found,
            installs,
            checked_minutes_ago: self.checked_at.map(|at| at.elapsed().as_secs() / 60),
            downloading,
        }
    }

    /// Update now (Settings → Updates): downloads and installs the release
    /// on offer, or for a portable Koi opens its page.
    pub(crate) fn install(&mut self, ctx: &egui::Context) {
        let Step::Offered { release, installer } = &self.step else {
            return;
        };
        if !checks() {
            return;
        }
        if crate::config::portable_data().is_some() {
            let _ = crate::external::open_in_browser(&self.runtime, &release.page);
            return;
        }
        let (release, installer) = (release.clone(), installer.clone());
        self.download(ctx, release, installer);
    }

    /// What the last check found, as of `now` (the clock's seconds).
    pub(crate) fn status(&self, now: f64) -> Status {
        if self
            .checking_since
            .is_some_and(|since| now - since < CHECKING_AT_LEAST)
        {
            Status::Checking
        } else {
            self.status
        }
    }

    /// Settings → Updates' Check now: asks GitHub now, whatever this build
    /// — a dev build too, which then only says what it found and never
    /// offers to install it.
    pub(crate) fn check_now(&mut self, ctx: &egui::Context, channel: Channel) {
        if !matches!(self.step, Step::Idle | Step::Offered { .. }) {
            return;
        }
        self.checking_since = Some(ctx.input(|i| i.time));
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(CHECKING_AT_LEAST));
        self.query(ctx, channel);
    }

    /// Takes in what the background work has said: the check's answer, the
    /// download's end. Call once a frame.
    pub(crate) fn poll(&mut self, ctx: &egui::Context) {
        while let Ok(message) = self.rx.try_recv() {
            self.receive(ctx, message);
        }
    }

    /// Checks `channel` for an update in the background, if this build
    /// checks — at start, and again when the channel is changed in Settings.
    pub(crate) fn check(&mut self, ctx: &egui::Context, channel: Channel) {
        if !checks() {
            self.status = Status::Off;
            return;
        }
        if !matches!(self.step, Step::Idle | Step::Offered { .. }) {
            return;
        }
        self.query(ctx, channel);
    }

    /// Asks GitHub in the background; the answer comes to [`Self::poll`].
    fn query(&mut self, ctx: &egui::Context, channel: Channel) {
        self.status = Status::Checking;
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        drop(self.runtime.spawn(async move {
            let _ = tx.send(check(channel).await);
            ctx.request_repaint();
        }));
    }

    /// Shows the step under way, if it shows anything, and acts on the
    /// user's answer. Call where a dialog may cover the page — not over
    /// playing video.
    pub(crate) fn show(&mut self, ui: &egui::Ui) {
        self.poll(ui.ctx());
        match &self.step {
            // On offer: the nudges and Settings show it, not a dialog over
            // whatever the user is doing.
            Step::Idle | Step::Installing | Step::Offered { .. } => {}
            Step::Downloading {
                release,
                arrived,
                size,
                ..
            } => {
                #[allow(clippy::cast_precision_loss, reason = "a fraction of a file")]
                let fraction = arrived.load(Ordering::Relaxed) as f32 / (*size).max(1) as f32;
                let message = format!("Downloading Koi {}…", release.version);
                let buttons = [("Cancel", ButtonKind::Plain)];
                let answer = Dialog::new("Updating Koi")
                    .message(&message)
                    .buttons(&buttons)
                    .show_with(ui, &mut self.open, PROGRESS_HEIGHT, |ui| {
                        ui.add(Progress::bar(fraction, "Download").width(ui.available_width()));
                    });
                if answer.is_some() || !self.open {
                    if let Step::Downloading { task, .. } = &self.step {
                        task.abort();
                    }
                    self.offer_again();
                }
            }
            Step::Failed { reason, release } => {
                let page = &release.page;
                let message = format!("Koi couldn't update: {reason}.");
                let buttons = [
                    ("Close", ButtonKind::Plain),
                    ("Open the release", ButtonKind::Tinted),
                ];
                let answer = Dialog::new("Update failed")
                    .message(&message)
                    .buttons(&buttons)
                    .show(ui, &mut self.open);
                if answer == Some(1) {
                    let _ = crate::external::open_in_browser(&self.runtime, page);
                }
                if !self.open {
                    self.offer_again();
                }
            }
        }
    }

    /// A download cancelled or failed: the release is on offer again, as
    /// before Update now.
    fn offer_again(&mut self) {
        let step = std::mem::replace(&mut self.step, Step::Idle);
        if let Step::Downloading { release, .. } | Step::Failed { release, .. } = step
            && let Some(installer) = release.installer.clone()
        {
            self.step = Step::Offered { release, installer };
        }
    }

    fn receive(&mut self, ctx: &egui::Context, message: Message) {
        match message {
            Message::Found { release, installer } => {
                tracing::info!(version = %release.version, "an update is available");
                self.status = Status::Available;
                self.checked_at = Some(std::time::Instant::now());
                // A dev build shows it too; only `install` checks whether
                // this build may take it.
                if !matches!(self.step, Step::Downloading { .. } | Step::Installing) {
                    self.notes = notes(&release.notes);
                    self.step = Step::Offered {
                        release: *release,
                        installer,
                    };
                }
            }
            Message::Started => {
                tracing::info!("the update's installer has started; closing");
                self.step = Step::Installing;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Message::Failed { reason } => {
                // Only a download the user is still waiting for reports.
                if matches!(self.step, Step::Downloading { .. }) {
                    tracing::warn!(%reason, "the update failed");
                    let step = std::mem::replace(&mut self.step, Step::Idle);
                    if let Step::Downloading { release, .. } = step {
                        self.step = Step::Failed { reason, release };
                    }
                    self.open = true;
                }
            }
            Message::UpToDate => {
                self.status = Status::UpToDate;
                self.checked_at = Some(std::time::Instant::now());
                // Nothing newer on this channel now (Beta back to Stable):
                // what was on offer is no longer.
                if matches!(self.step, Step::Offered { .. }) {
                    self.step = Step::Idle;
                }
            }
            Message::Unreachable => {
                self.status = Status::Unreachable;
                self.checked_at = Some(std::time::Instant::now());
            }
        }
    }

    /// Downloads `installer`, saves it and starts it, in the background.
    fn download(&mut self, ctx: &egui::Context, release: Release, installer: Asset) {
        let arrived = Arc::new(AtomicU64::new(0));
        let tx = self.tx.clone();
        let task = self.runtime.spawn({
            let (ctx, arrived) = (ctx.clone(), arrived.clone());
            async move {
                let message = match install(&installer, &arrived, &ctx).await {
                    Ok(()) => Message::Started,
                    Err(reason) => Message::Failed { reason },
                };
                let _ = tx.send(message);
                ctx.request_repaint();
            }
        });
        self.step = Step::Downloading {
            size: installer_size(&release),
            release,
            arrived,
            task,
        };
        self.open = true;
    }
}

fn installer_size(release: &Release) -> u64 {
    release.installer.as_ref().map_or(0, |asset| asset.size)
}

/// How many lines of a release's notes Settings shows; the rest are on its
/// page.
const NOTES_AT_MOST: usize = 12;

/// A release's notes as plain lines for Settings: headings and list items
/// without their Markdown marks (a list item starts with "• "), links as
/// their words, empty lines and GitHub's "Full Changelog" line left out.
/// The text is drawn as it is, so nothing else needs to go.
pub(crate) fn notes(markdown: &str) -> Vec<String> {
    markdown
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("**Full Changelog**"))
        .map(|line| {
            let line = line.trim_start_matches('#').trim_start();
            let line = match line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
                Some(item) => format!("• {item}"),
                None => line.to_owned(),
            };
            unlink(&line.replace("**", "").replace('`', ""))
        })
        .take(NOTES_AT_MOST)
        .collect()
}

/// `[words](url)` as `words`.
fn unlink(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(open) = rest.find('[') {
        let after = &rest[open + 1..];
        let Some((words, tail)) = after.split_once("](") else {
            break;
        };
        let Some(close) = tail.find(')') else {
            break;
        };
        out.push_str(&rest[..open]);
        out.push_str(words);
        rest = &tail[close + 1..];
    }
    out.push_str(rest);
    out
}

/// Whether this build checks for updates: an official one does
/// (`KOI_UPDATE=off` stops it), a dev build only with `KOI_UPDATE=check`.
fn checks() -> bool {
    let setting = std::env::var("KOI_UPDATE").unwrap_or_default();
    if setting.eq_ignore_ascii_case("off") {
        return false;
    }
    crate::config::OFFICIAL || setting.eq_ignore_ascii_case("check")
}

/// The API to ask: GitHub's, or in a dev build `KOI_UPDATE_API`.
fn api_base() -> String {
    #[cfg(debug_assertions)]
    if let Ok(api) = std::env::var("KOI_UPDATE_API") {
        return api;
    }
    releases::GITHUB_API.to_owned()
}

fn this_version() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or(Version {
        major: 0,
        minor: 0,
        patch: 0,
        commit: None,
    })
}

/// Asks GitHub: an update to offer, nothing newer, or no answer.
async fn check(channel: Channel) -> Message {
    match releases::update(&api_base(), REPO, channel, &this_version()).await {
        Ok(Some(release)) => {
            let installer = release.installer.clone();
            if installer.is_none() {
                tracing::info!(version = %release.version, "a newer release has no installer");
            }
            installer.map_or(Message::UpToDate, |installer| Message::Found {
                release: Box::new(release),
                installer,
            })
        }
        Ok(None) => {
            tracing::info!(?channel, "Koi is up to date (or no release is visible)");
            Message::UpToDate
        }
        // Being offline is no reason to bother anyone: only Settings says.
        Err(error) => {
            tracing::info!(%error, "couldn't check for an update");
            Message::Unreachable
        }
    }
}

/// Downloads and checks `installer`, saves it to the temp folder and starts
/// it. An `Err` is the reason, in words for the user.
async fn install(
    installer: &Asset,
    arrived: &AtomicU64,
    ctx: &egui::Context,
) -> Result<(), String> {
    let bytes = releases::download(installer, |n| {
        arrived.store(n, Ordering::Relaxed);
        ctx.request_repaint();
    })
    .await
    .map_err(|error| error.to_string())?;
    let path = std::env::temp_dir()
        .join("Koi-update")
        .join(&installer.name);
    tokio::task::spawn_blocking(move || run(&path, &bytes))
        .await
        .map_err(|error| error.to_string())?
}

/// Writes the installer to `path` and starts it. Off the UI thread.
#[expect(
    clippy::disallowed_methods,
    reason = "runs in spawn_blocking, whose job is to wait on the disk"
)]
fn run(path: &PathBuf, bytes: &[u8]) -> Result<(), String> {
    crate::ui_thread::must_not_block("saving and starting the update");
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(|error| format!("couldn't save it ({error})"))?;
    }
    std::fs::write(path, bytes).map_err(|error| format!("couldn't save it ({error})"))?;
    std::process::Command::new(path)
        .args(INSTALLER_ARGS)
        .spawn()
        .map(drop)
        .map_err(|error| format!("couldn't start the installer ({error})"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn release_notes_read_as_plain_lines() {
        let notes = super::notes(
            "## What's new\n\n- **Settings** reworked in [#12](https://x/12)\n* `Escape` closes\n\n**Full Changelog**: https://x",
        );
        assert_eq!(
            notes,
            [
                "What's new",
                "• Settings reworked in #12",
                "• Escape closes"
            ]
        );
    }
}
