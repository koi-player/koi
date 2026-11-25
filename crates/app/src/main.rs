//! JellyRS — a native Rust desktop Jellyfin client. Process entry point and setup.
//!
//! Wiring only: initialise logging, load config, build the tokio runtime, and run
//! the eframe app. The walking skeleton (connect → connected → logout) lives in
//! [`app`]; see `features/0001-server-connection-and-login.md`.

// Tests legitimately use `unwrap`/`expect`, and block freely (there is no UI
// thread in a test); both bans are for non-test code only (docs/06 §6.3, §6.4).
#![cfg_attr(
    test,
    allow(clippy::unwrap_used, clippy::expect_used, clippy::disallowed_methods)
)]
// Don't pop a console window alongside the GUI on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod dev_art;
mod dev_automation;
mod dev_gallery;
mod dev_glass_panel;
mod dev_perf;
mod images;
mod library;
mod media;
mod motion;
mod persist;
mod player;
mod secrets;
mod session;
mod splash;
mod tasks;
mod trailer;
mod ui;
mod ui_thread;
mod widgets;

use std::path::Path;

use anyhow::{Context as _, Result};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::writer::MakeWriterExt as _;

use crate::app::JellyrsApp;
use crate::config::{AppPaths, Config};

fn main() -> Result<()> {
    let paths = AppPaths::discover()?;
    std::fs::create_dir_all(&paths.log_dir)
        .with_context(|| format!("creating log dir {}", paths.log_dir.display()))?;
    // Held until `main` returns: dropping them flushes what is still queued.
    let _log_guards = init_tracing(&paths.log_dir);
    tracing::info!(version = VERSION, "JellyRS starting");

    let config = Config::load_or_init(&paths.config_file)?;

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("building the tokio runtime")?;

    // Decorated with the plain OS titlebar for now — the custom glass
    // titlebar/toolbar chrome (features/0004) was dropped along with the
    // rest of the old shell (AGENTS.md §7, 2026-11-23) and will come back
    // once the new chrome is designed; until then the window needs a real
    // titlebar to be movable/closable at all.
    let viewport = eframe::egui::ViewportBuilder::default().with_min_inner_size([480.0, 360.0]);
    #[cfg(debug_assertions)]
    let viewport = dev_window_overrides(viewport);
    let native_options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport,
        // Explicit (this is also eframe's own default): swap is paced to
        // the monitor's own vblank, so the UI naturally tracks the real
        // refresh rate rather than running uncapped or free-running. Made
        // explicit here because the owner's next ask is exactly "the app
        // should always be at refresh rate" — this is the actual mechanism
        // that provides that, *given* nothing upstream of the swap (like a
        // slow mpv render/decode call) is itself the bottleneck instead.
        glow_options: egui_glow::GlowConfiguration {
            vsync: true,
            ..Default::default()
        },
        ..Default::default()
    };
    eframe::run_native(
        "JellyRS",
        native_options,
        Box::new(move |cc| Ok(Box::new(JellyrsApp::new(cc, runtime, paths, config)))),
    )
    .map_err(|e| anyhow::anyhow!("eframe failed: {e}"))
}

/// Debug-only launch overrides for automated testing, so a test driver can
/// start the app without it taking OS focus from whatever the owner is doing
/// (the standing "never steal focus" rule — see `dev_automation`'s module
/// doc). Both are opt-in via environment variables; unset, the window opens
/// exactly as it always has.
///
/// - `JELLYRS_DEV_NO_ACTIVATE=1` — create the window *without* activating
///   it. This has to happen at creation: winit otherwise force-activates a
///   new window itself (with a synthetic Alt key press, to get around
///   Windows' foreground lock), so moving it away or handing focus back
///   afterwards is already too late.
/// - `JELLYRS_DEV_WINDOW_POS=x,y` — initial outer position in physical-ish
///   screen points (e.g. `-2400,100` for a monitor to the left of the
///   primary one).
#[cfg(debug_assertions)]
fn dev_window_overrides(
    mut viewport: eframe::egui::ViewportBuilder,
) -> eframe::egui::ViewportBuilder {
    if std::env::var_os("JELLYRS_DEV_NO_ACTIVATE").is_some() {
        viewport = viewport.with_active(false);
    }
    if let Ok(pos) = std::env::var("JELLYRS_DEV_WINDOW_POS")
        && let Some((x, y)) = pos.split_once(',')
        && let (Ok(x), Ok(y)) = (x.trim().parse::<f32>(), y.trim().parse::<f32>())
    {
        viewport = viewport.with_position([x, y]);
    }
    viewport
}

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Initialise `tracing` to both stderr and a `jellyrs.log` file in the cache dir.
/// `RUST_LOG` overrides the default `info` level.
///
/// Both go through a writer thread: a log line written from the UI thread is
/// otherwise a disk write (and a write to whatever stderr is attached to) made
/// from the UI thread, once per line (ADR-0006). The returned guards flush
/// that thread's queue when dropped — keep them alive for the whole run.
fn init_tracing(log_dir: &Path) -> [tracing_appender::non_blocking::WorkerGuard; 2] {
    let file = tracing_appender::rolling::never(log_dir, "jellyrs.log");
    let (file, file_guard) = tracing_appender::non_blocking(file);
    let (stderr, stderr_guard) = tracing_appender::non_blocking(std::io::stderr());
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(false)
        .with_writer(file.and(stderr))
        .init();
    [file_guard, stderr_guard]
}
