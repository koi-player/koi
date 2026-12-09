//! Koi — a native Rust desktop Jellyfin client. Process entry point and setup.
//!
//! Wiring only: initialise logging, load config, build the tokio runtime, and run
//! the eframe app. The app itself lives in [`app`].
//!
//! A dev-tools build also takes `--scenario <file>`: run that scenario
//! against the app and exit with its verdict (see `dev_scenario`).

// Tests legitimately use `unwrap`/`expect`, and block freely (there is no UI
// thread in a test); both bans are for non-test code only.
#![cfg_attr(
    test,
    allow(clippy::unwrap_used, clippy::expect_used, clippy::disallowed_methods)
)]
// Don't pop a console window alongside the GUI on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// The design system and the video engine are crates of their own
// (koi-ui, koi-player): their paths stay `crate::ui`, `crate::widgets`, `crate::player`.
use koi_player::player;
use koi_ui::{ui, widgets};

mod about;
mod account_pictures;
mod accounts;
mod app;
mod appearance;
mod blurhash;
mod brand;
mod config;
mod demo;
mod detail;
mod dev_art;
mod dev_chrome;
mod dev_gallery;
mod dev_loading;
mod dev_memory;
mod dev_menu;
mod dev_net;
mod dev_perf;
mod dev_scenario;
mod dev_tag;
mod discord;
mod enhanced;
mod external;
mod first_setup;
mod home;
mod images;
mod keys;
mod languages;
mod library;
mod media;
mod notice;
mod os_media;
mod persist;
mod player_screen;
mod playstate;
mod poster_size;
mod quality;
mod ratings;
mod reset;
mod secrets;
mod segments;
mod series;
mod server_events;
mod session;
mod setup;
mod shell;
mod spatial;
mod splash;
mod storage;
mod tasks;
mod text_size;
mod together;
mod together_bar;
mod together_ui;
mod tracks;
mod trickplay;
#[cfg(test)]
mod type_guard;
mod ui_test;
mod ui_thread;
mod update;
mod watched;
mod welcome;
mod whats_new;

use std::path::Path;

use anyhow::{Context as _, Result};
use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::writer::MakeWriterExt as _;
use tracing_subscriber::layer::SubscriberExt as _;
use tracing_subscriber::util::SubscriberInitExt as _;

use crate::app::KoiApp;
use crate::config::{AppPaths, Config};

/// The app's log, in the cache dir's `logs` folder.
pub(crate) const LOG_FILE_NAME: &str = "koi.log";

/// This window's config, with the accounts every window shares
/// Before the window exists: it waits on the disk.
fn load_config(paths: &AppPaths) -> Result<Config> {
    let mut config = Config::load_or_init(&paths.config_file, &paths.accounts_file)?;
    // A copy of the installed Koi's settings signs in as a device of its own.
    // Only the main window: each window Koi opens has its own device id, or
    // its sign-in would end the main window's.
    if paths.window.is_none()
        && let Some(id) = paths
            .device_id
            .as_ref()
            .filter(|id| **id != config.device.id)
    {
        config.device.id.clone_from(id);
        config.save(&paths.config_file)?;
    }
    // Every shortcut in the file, defaults too: what the config crate can't
    // fill in, since the commands are the app's.
    let keys = keys::Keymap::from_config(&config.keys).to_config();
    if keys != config.keys {
        config.keys = keys;
        config.save(&paths.config_file)?;
    }
    match accounts::load(&paths.accounts_file) {
        Ok(shared) => config.take_shared_accounts(shared, &paths.accounts_file),
        Err(error) => tracing::warn!(%error, "couldn't read the saved accounts"),
    }
    // A window Koi opened: its own folder, and the account it was opened for.
    if paths.window.is_some() {
        let account = std::env::var(config::ACCOUNT_VAR).ok();
        config = config.for_window(account.as_deref());
        config.save(&paths.config_file)?;
        tracing::info!(window = ?paths.window, "Koi window with its own folder");
    }
    Ok(config)
}

/// Where this Koi keeps its things. A dev build runs on a copy of the
/// installed Koi's settings, one per build name, so it is tried on real
/// accounts and choices without touching them. A portable build, a scenario
/// (`scripted`, which needs the same state every run), the Koi started by
/// Reset Koi and a dev build with no installed Koi beside it use their own
/// folders. Every dev build but a portable one (whose folder is already its
/// own) logs to a folder of its build name. Its sign-ins are kept under
/// its build name too (`secrets.rs`).
fn discover_paths(scripted: bool) -> Result<AppPaths> {
    // Read here, before the window exists, for the tag to show it later.
    let name = dev_tag::name().unwrap_or_default();
    secrets::use_service(config::credential_service(name));
    let portable = config::portable_data();
    let installed = portable.is_none();
    // Just reset: start empty, not on a copy of the installed Koi's.
    let fresh = std::env::var_os(reset::FRESH_VAR).is_some();
    let copy = if installed && !scripted && !fresh {
        AppPaths::discover_live_copy(name)?
    } else {
        None
    };
    let paths = match copy {
        Some(paths) => paths,
        None => AppPaths::discover(portable)?,
    };
    Ok(if installed {
        paths.with_build_logs(name)
    } else {
        paths
    })
}

fn main() -> Result<()> {
    // The libraries time their work; the frame profiler (a dev tool)
    // collects it. A release build has no sink.
    #[cfg(debug_assertions)]
    dev_perf::listen();
    // First, before anything is set up: a scenario that cannot be run should
    // say so and stop, not open a window.
    #[cfg(debug_assertions)]
    let (scenario, scenario_end) = match dev_scenario::from_args(std::env::args().skip(1)) {
        Ok(Some((launch, finisher))) => (Some(launch), Some(finisher)),
        Ok(None) => (None, None),
        Err(problem) => {
            eprintln!("koi: {problem}");
            std::process::exit(dev_scenario::EXIT_NOT_RUN);
        }
    };
    #[cfg(not(debug_assertions))]
    if std::env::args().len() > 1 {
        // No console in a release build, so this is for whoever redirected
        // stderr; the exit code says the same.
        eprintln!("koi: this build takes no arguments (scenarios need a dev-tools build)");
        std::process::exit(2);
    }

    #[cfg(debug_assertions)]
    let scripted = scenario.is_some();
    #[cfg(not(debug_assertions))]
    let scripted = false;
    let paths = discover_paths(scripted)?;
    std::fs::create_dir_all(&paths.log_dir)
        .with_context(|| format!("creating log dir {}", paths.log_dir.display()))?;
    #[cfg(debug_assertions)]
    let run_log_dir = scenario.as_ref().map(dev_scenario::Launch::out_dir);
    #[cfg(not(debug_assertions))]
    let run_log_dir = None;
    keep_previous_log(&paths.log_dir);
    // Held until the end: dropping them flushes what is still queued.
    let log_guards = init_tracing(&paths.log_dir, run_log_dir);
    tracing::info!(
        version = VERSION,
        build = env!("KOI_PROFILE"),
        "Koi starting"
    );
    if paths.device_id.is_some() {
        tracing::info!(
            config = %paths.config_file.display(),
            "on this build's copy of the installed Koi's settings"
        );
    }

    let config = load_config(&paths)?;
    #[cfg(debug_assertions)]
    let dev_settings = dev_menu::DevSettings::load(&paths.cache_dir.join(dev_menu::FILE));

    // How Windows names Koi in its media card, set before the window
    // exists: a window takes the process's id when it is made.
    os_media::set_app_id();

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("building the tokio runtime")?;

    // Decorated with the plain OS titlebar for now — the custom glass
    // titlebar/toolbar chrome isn't built yet; until then the window needs
    // a real titlebar to be movable/closable at all.
    // Starts maximized — the whole screen with the taskbar and the title
    // bar still there.
    let mut viewport = eframe::egui::ViewportBuilder::default().with_min_inner_size([480.0, 360.0]);
    // The logo, for the title bar and the taskbar (the `.exe`'s own icon is
    // linked in by `build.rs`).
    if let Some(icon) = window_icon() {
        viewport = viewport.with_icon(icon);
    }
    // A scenario sets its own window size instead.
    #[cfg(debug_assertions)]
    let viewport = match &scenario {
        Some(launch) => launch.viewport(viewport),
        None => viewport.with_maximized(true),
    };
    #[cfg(not(debug_assertions))]
    let viewport = viewport.with_maximized(true);
    let native_options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport,
        // Explicit (this is also eframe's own default): swap is paced to
        // the monitor's own vblank, so the UI naturally tracks the real
        // refresh rate rather than running uncapped or free-running. Made
        // explicit here because the app should always run at the display's
        // refresh rate, and this is the actual mechanism that provides
        // that, *given* nothing upstream of the swap (like a
        // slow mpv render/decode call) is itself the bottleneck instead.
        glow_options: egui_glow::GlowConfiguration {
            vsync: vsync(),
            ..Default::default()
        },
        ..Default::default()
    };
    let handle = runtime.handle().clone();
    let reset_paths = paths.clone();
    let ran = eframe::run_native(
        config::APP_NAME,
        native_options,
        Box::new(move |cc| {
            Ok(Box::new(KoiApp::new(
                cc,
                handle,
                paths,
                config,
                #[cfg(debug_assertions)]
                scenario,
                #[cfg(debug_assertions)]
                dev_settings,
            )))
        }),
    )
    .map_err(|e| anyhow::anyhow!("eframe failed: {e}"));

    // The window is closed: end without waiting for background work.
    reset::stop_runtime(runtime);

    // A scenario run ends with the scenario's verdict as the exit code, once
    // its results are on disk and the log has been flushed.
    #[cfg(debug_assertions)]
    if let Some(end) = scenario_end {
        if let Err(error) = &ran {
            tracing::error!(%error, "the window could not be run");
        }
        let exit_code = end.finish();
        drop(log_guards);
        std::process::exit(exit_code);
    }
    reset::after_window(&reset_paths, log_guards);
    ran
}

/// The app icon (`assets/brand/icon-256.png`, from the logo's package),
/// for the window. `None` if it can't be read — the window
/// then has the system's default icon.
fn window_icon() -> Option<std::sync::Arc<eframe::egui::IconData>> {
    let png = include_bytes!("../assets/brand/icon-256.png");
    let image = image::load_from_memory(png).ok()?.to_rgba8();
    let (width, height) = image.dimensions();
    Some(std::sync::Arc::new(eframe::egui::IconData {
        rgba: image.into_raw(),
        width,
        height,
    }))
}

/// Whether frames are paced to the display. Always, in a release build. A
/// dev-tools build started with `KOI_DEV_VSYNC=off` draws as fast as it
/// can instead — a benchmark's way of seeing how much room a frame has
/// left, which a frame rate held at the display's cannot show. Never for judging smoothness: unpaced frames tear and the
/// profiler's "late" means nothing then.
fn vsync() -> bool {
    #[cfg(debug_assertions)]
    let paced = !std::env::var("KOI_DEV_VSYNC").is_ok_and(|v| {
        let v = v.trim();
        v.eq_ignore_ascii_case("off") || v == "0"
    });
    #[cfg(not(debug_assertions))]
    let paced = true;
    paced
}

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The last run's log, kept beside this run's.
const PREVIOUS_LOG_FILE_NAME: &str = "koi.previous.log";

/// Moves the last run's `koi.log` to [`PREVIOUS_LOG_FILE_NAME`] (over the
/// one before), so each run starts its own file: a bug report holds this
/// run and the one before, not every run since installing (one log had
/// grown to 8.6 MB). Before the window exists, so the disk wait holds up
/// no frame; a failure only means the old log is appended to.
fn keep_previous_log(log_dir: &Path) {
    let current = log_dir.join(LOG_FILE_NAME);
    if current.exists()
        && let Err(error) = std::fs::rename(&current, log_dir.join(PREVIOUS_LOG_FILE_NAME))
    {
        eprintln!("koi: couldn't keep the last log aside ({error}); appending to it");
    }
}

/// Initialise `tracing` to both stderr and a `koi.log` file in the cache
/// dir — and, for a scenario run, to an `app.log` of that run alone in its
/// results directory (`run_log_dir`). `RUST_LOG` overrides the default
/// `info` level.
///
/// Everything goes through a writer thread: a log line written from the UI
/// thread is otherwise a disk write (and a write to whatever stderr is
/// attached to) made from the UI thread, once per line. The
/// returned guards flush those threads' queues when dropped — keep them
/// alive for the whole run.
fn init_tracing(log_dir: &Path, run_log_dir: Option<&Path>) -> Vec<WorkerGuard> {
    let mut guards = Vec::new();
    let mut writer = |target: Box<dyn std::io::Write + Send>| {
        let (writer, guard) = tracing_appender::non_blocking(target);
        guards.push(guard);
        writer
    };
    let file = writer(Box::new(tracing_appender::rolling::never(
        log_dir,
        LOG_FILE_NAME,
    )));
    let stderr = writer(Box::new(std::io::stderr()));
    #[cfg(debug_assertions)]
    let run_log = run_log_dir.map(|dir| {
        let file = writer(Box::new(tracing_appender::rolling::never(
            dir,
            dev_scenario::LOG_FILE,
        )));
        tracing_subscriber::fmt::layer()
            .with_ansi(false)
            .with_writer(file)
    });
    #[cfg(not(debug_assertions))]
    let (run_log, _) = (None::<tracing_subscriber::layer::Identity>, run_log_dir);

    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let subscriber = tracing_subscriber::registry()
        .with(
            tracing_subscriber::fmt::layer()
                .with_ansi(false)
                .with_writer(file.and(stderr)),
        )
        .with(run_log);
    // Counts warnings and errors for the scenario runner's checks.
    #[cfg(debug_assertions)]
    let subscriber = subscriber.with(dev_scenario::log_watch::layer());
    subscriber.with(filter).init();
    guards
}
