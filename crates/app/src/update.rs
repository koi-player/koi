//! Updating Koi from its GitHub releases (features/0019).
//!
//! On start, a release build asks GitHub for the newest release of
//! [`REPO`]. If it is newer than this build and has a Windows installer,
//! the user is asked; on "Update" the installer is downloaded, checked
//! against the release's SHA-256, started quietly (`/VERYSILENT`) with
//! `/RELAUNCH=1`, and Koi closes — the installer replaces it and starts the
//! new one (`packaging/windows/koi.iss`).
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
    /// Whether the dialog of the current step is open.
    open: bool,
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
    /// Nothing to show: not checked, checking, up to date, or put off.
    Idle,
    /// A newer release, waiting for the user to say yes.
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
    Failed { reason: String, page: String },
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
    /// Starts the check in the background, if this build checks.
    pub(crate) fn start(runtime: &Handle, ctx: &egui::Context, offered: Channel) -> Self {
        let (tx, rx) = channel();
        let mut updater = Self {
            runtime: runtime.clone(),
            tx,
            rx,
            step: Step::Idle,
            status: Status::Unchecked,
            checking_since: None,
            open: false,
        };
        updater.check(ctx, offered);
        updater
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
        if !matches!(self.step, Step::Idle) {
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
        let current = this_version();
        match &self.step {
            Step::Idle | Step::Installing => {}
            Step::Offered { release, installer } => {
                let beta = if release.version.is_beta() {
                    " (beta)"
                } else {
                    ""
                };
                // A portable Koi isn't installed anywhere the installer
                // could replace it: it points to the release instead.
                let portable = crate::config::portable_data().is_some();
                let message = if portable {
                    format!(
                        "Koi {}{beta} is out — you have {current}. Download the portable \
                         zip and unpack it over this folder.",
                        release.version
                    )
                } else {
                    format!(
                        "Koi {}{beta} is out — you have {current}. It downloads, installs, \
                         and Koi starts again.",
                        release.version
                    )
                };
                let go = if portable {
                    "Open the release"
                } else {
                    "Update"
                };
                let buttons = [("Later", ButtonKind::Plain), (go, ButtonKind::Tinted)];
                let answer = Dialog::new("Update available")
                    .message(&message)
                    .buttons(&buttons)
                    .show(ui, &mut self.open);
                if answer == Some(1) && portable {
                    let _ = crate::external::open_in_browser(&self.runtime, &release.page);
                    self.step = Step::Idle;
                    self.open = false;
                } else if answer == Some(1) {
                    let (release, installer) = (release.clone(), installer.clone());
                    self.download(ui.ctx(), release, installer);
                } else if !self.open {
                    self.step = Step::Idle;
                }
            }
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
                    self.step = Step::Idle;
                }
            }
            Step::Failed { reason, page } => {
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
                    self.step = Step::Idle;
                }
            }
        }
    }

    fn receive(&mut self, ctx: &egui::Context, message: Message) {
        match message {
            Message::Found { release, installer } => {
                tracing::info!(version = %release.version, "an update is available");
                self.status = Status::Available;
                // A dev build only says so (Check now); it installs nothing.
                if !checks() {
                    return;
                }
                self.step = Step::Offered {
                    release: *release,
                    installer,
                };
                self.open = true;
            }
            Message::Started => {
                tracing::info!("the update's installer has started; closing");
                self.step = Step::Installing;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Message::Failed { reason } => {
                // Only a download the user is still waiting for reports.
                if let Step::Downloading { release, .. } = &self.step {
                    tracing::warn!(%reason, "the update failed");
                    self.step = Step::Failed {
                        reason,
                        page: release.page.clone(),
                    };
                    self.open = true;
                }
            }
            Message::UpToDate => self.status = Status::UpToDate,
            Message::Unreachable => self.status = Status::Unreachable,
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
