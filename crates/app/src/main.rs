//! JellyRS — a native Rust desktop Jellyfin client. Process entry point and setup.
//!
//! Wiring only: initialise logging, load config, build the tokio runtime, and run
//! the eframe app. The walking skeleton (connect → connected → logout) lives in
//! [`app`]; see `features/0001-server-connection-and-login.md`.

// Tests legitimately use `unwrap`/`expect`; the ban is for non-test code only
// (docs/06 §6.3).
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]
// Don't pop a console window alongside the GUI on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod home;
mod images;
mod media;
mod motion;
mod secrets;
mod session;
mod shell;
mod tasks;
mod theme;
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
    init_tracing(&paths.log_dir);
    tracing::info!(version = VERSION, "JellyRS starting");

    let config = Config::load_or_init(&paths.config_file)?;

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("building the tokio runtime")?;

    let native_options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "JellyRS",
        native_options,
        Box::new(move |cc| Ok(Box::new(JellyrsApp::new(cc, runtime, paths, config)))),
    )
    .map_err(|e| anyhow::anyhow!("eframe failed: {e}"))
}

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Initialise `tracing` to both stderr and a `jellyrs.log` file in the cache dir.
/// `RUST_LOG` overrides the default `info` level.
fn init_tracing(log_dir: &Path) {
    let file = tracing_appender::rolling::never(log_dir, "jellyrs.log");
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(false)
        .with_writer(file.and(std::io::stderr))
        .init();
}
