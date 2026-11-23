//! Scenarios — tier two of the agent test harness (features/0007, docs/14
//! §14.7): the app is started with a scenario file, runs it against its own
//! real window, writes what happened to one directory and exits with a
//! pass/fail exit code. One command, no script, nothing to drive it from
//! outside:
//!
//! ```text
//! cargo run -p jellyrs -- --scenario smoke
//! cargo run -p jellyrs --profile perf -- --scenario perf-standard
//! ```
//!
//! `--scenario` takes a path, or the bare name of a file in
//! `crates/app/scenarios/`. Results go to `target/scenario-runs/<name>/`
//! (or `--out <dir>`): read `summary.txt` first. Exit codes: 0 every check
//! passed, 1 a step or check failed, 2 the scenario could not be run or the
//! window was closed first, 3 the app hung and the watchdog ended it.
//!
//! Dev-tools builds only (`cfg(debug_assertions)`: `cargo build` and
//! `--profile perf`); a release build refuses the flag.
//!
//! # A scenario is data
//!
//! A TOML file: some settings, then `steps`, run in order. Unknown keys are
//! errors, so a typo cannot quietly do nothing.
//!
//! ```toml
//! description = "Open a card and check it against the profiler"
//! data = "preview"                 # "session" (default): the saved login and the real server;
//!                                  # "preview": built-in placeholder items, no network
//! window.position = [-2400, 100]   # where the window opens (screen coordinates)
//! window.size = [1600, 1000]
//! timeout_s = 120                  # the whole run's limit (default 300)
//! dev_overlays = false             # profiler readout + glass panel in the picture? (default false)
//!
//! expect.ui_thread_violations = 0  # default 0 (ADR-0006)
//! expect.errors = 0                # error-level log lines allowed (default 0)
//! expect.allow_errors = ["HTTP 403"]         # ...not counting lines containing these
//! expect.late_frames = 0           # most late frames of the app's own doing in any one
//!                                  # named segment (default: unchecked)
//! expect.late_frames_in.open = 3   # ...or in the segment called "open"
//!
//! steps = [
//!   { do = "wait_for", condition = "home_loaded", timeout_s = 30 },
//!   { do = "segment", label = "open" },
//!   { do = "open_card", title = "Glasswing 3" },
//!   { do = "wait_for", condition = "card_open" },
//!   { do = "screenshot", name = "card" },
//! ]
//! ```
//!
//! | `do` | Arguments | What it does |
//! | --- | --- | --- |
//! | `wait_for` | `condition`, `timeout_s` (10) | Waits until it holds; fails the run if it never does. Conditions: `home_loaded`, `card_open`, `card_closed`, `player_open`, `player_closed`, `picture_on_screen` (the loaded video has drawn a frame), `images_loaded`, and `widget` with `label = "…"`. |
//! | `wait` | `seconds` | Lets the app run: a measurement window. Not for waiting on something — that is `wait_for`. |
//! | `segment` | `label` | Starts a named profiler segment, up to the next one. |
//! | `click` | `label`, `timeout_s` (5) | Clicks the widget with that name. |
//! | `open_card` | `title` | Clicks the card with that title. |
//! | `press_play`, `close_card`, `close_player`, `toggle_pause` | — | Click the open card's Play / its close button / the player's close button / the video. |
//! | `scroll` | `delta = [x, y]` | Turns the wheel over the middle of the window. |
//! | `resize` | `size = [w, h]` | Resizes the window from inside the app and waits for it. |
//! | `resize_sweep` | `seconds`, `from`, `to`, `period_s` (2) | Resizes continuously between two sizes. |
//! | `screenshot` | `name` | Saves the rendered window as `<name>.png`. |
//! | `mute` | `mute` | Lifts or restores the standing mute (dev builds start muted). |
//!
//! # How it clicks, and why nobody is disturbed
//!
//! Clicks are real input to egui — a move, press and release fed in through
//! `eframe::App::raw_input_hook` (`input.rs`) — aimed at a widget found by
//! **name** in egui's accessibility tree (`widgets.rs`), never at a pixel
//! position. A name is a widget's whole name, ignoring case — never
//! part of one, so "Play" cannot find "Close player". A widget has a name
//! when it says what it is: stock egui widgets do; a custom-painted one
//! calls `response.widget_info(|| WidgetInfo::labeled(WidgetType::Button,
//! true, "Play"))`. The headless tests (`ui_test`) find widgets the same
//! way, so a new screen — or a page of the component gallery — needs
//! nothing extra to be drivable by both.
//!
//! None of it involves the OS. The window is created without being
//! activated and is never given focus; the real cursor never moves;
//! resizing goes through an egui viewport command. And while a scenario
//! runs, input from the *real* mouse and keyboard is dropped before egui
//! sees it — so a person clicking in the test window cannot change what the
//! scenario does. The summary says whether anyone did.
//!
//! # What "late" is held against
//!
//! A late frame counts against a limit only when the app's own measured
//! work in it was over the 4 ms budget (ADR-0006) — `ours` in the summary.
//! The machine this runs on is in use, and a frame can be late because the
//! compositor or the GPU was busy with something else; those are reported,
//! not counted, or the same build would pass and fail by the minute.
//!
//! # What the runner costs
//!
//! It runs on the UI thread at the start of each frame, and never waits
//! (ADR-0006): it polls. Its own time is the profiler's `scenario` slice;
//! a screenshot's readback is the `screenshot` slice, and late frames that
//! carry one are reported separately instead of counted against a limit.
//! The accessibility tree is only built while a step is looking for a
//! widget.

#![cfg(debug_assertions)]

mod capture;
mod format;
mod input;
pub(crate) mod log_watch;
mod results;
mod runner;
mod verdict;
mod widgets;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui;

use format::{Data, Scenario};

pub(crate) use results::{EXIT_NOT_RUN, Finisher, LOG_FILE};
pub(crate) use runner::Runner;

/// Where the repository is, baked in at compile time — dev builds are only
/// ever run from the checkout that built them.
fn repo_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap_or(Path::new("."))
}

/// A scenario read from disk and ready to run, made by `main` before the
/// window exists.
pub(crate) struct Launch {
    scenario: Scenario,
    file: PathBuf,
    shared: Arc<results::Shared>,
    writer: results::Writer,
}

impl Launch {
    /// Whether the app should show placeholder items instead of restoring
    /// the saved session.
    pub(crate) fn preview_data(&self) -> bool {
        self.scenario.data == Data::Preview
    }

    /// The results directory.
    pub(crate) fn out_dir(&self) -> &Path {
        &self.shared.out_dir
    }

    /// The window a scenario runs in: never activated, placed and sized as
    /// the scenario says.
    pub(crate) fn viewport(&self, mut viewport: egui::ViewportBuilder) -> egui::ViewportBuilder {
        viewport = viewport.with_active(false);
        if let Some(position) = self.scenario.window.position {
            viewport = viewport.with_position(position);
        }
        if let Some(size) = self.scenario.window.size {
            viewport = viewport.with_inner_size(size);
        }
        viewport
    }
}

/// Reads the command line. `Ok(None)`: no scenario was asked for. `Err`: one
/// was, and cannot be run — the message is for stderr, and where possible
/// the results directory has a `summary.txt` saying the same.
#[expect(
    clippy::disallowed_methods,
    reason = "runs in main(), before the window exists: there is no frame to hold up yet"
)]
pub(crate) fn from_args(
    args: impl Iterator<Item = String>,
) -> Result<Option<(Launch, Finisher)>, String> {
    let mut scenario_arg = None;
    let mut out_arg = None;
    let mut args = args;
    while let Some(arg) = args.next() {
        let target = match arg.as_str() {
            "--scenario" => &mut scenario_arg,
            "--out" => &mut out_arg,
            other => return Err(format!("unknown argument {other:?} (see dev_scenario.rs)")),
        };
        *target = Some(args.next().ok_or(format!("{arg} needs a value"))?);
    }
    let Some(scenario_arg) = scenario_arg else {
        return match out_arg {
            Some(_) => Err("--out only makes sense with --scenario".to_owned()),
            None => Ok(None),
        };
    };

    let file = find_scenario(&scenario_arg);
    let stem = file
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("scenario")
        .to_owned();
    let out_dir = out_arg.map_or_else(
        || repo_root().join("target").join("scenario-runs").join(&stem),
        PathBuf::from,
    );
    let scenario = std::fs::read_to_string(&file)
        .map_err(|e| format!("can't read scenario {}: {e}", file.display()))
        .and_then(|text| {
            Scenario::parse(&text, &stem)
                .map_err(|e| format!("scenario {} is not valid: {e}", file.display()))
        })
        .inspect_err(|problem| results::could_not_run(&out_dir, problem))?;
    let (shared, writer, finisher) = results::start(&out_dir)?;
    Ok(Some((
        Launch {
            scenario,
            file,
            shared,
            writer,
        },
        finisher,
    )))
}

/// A path as given, or — for a bare name — the file of that name in
/// `crates/app/scenarios/`.
fn find_scenario(arg: &str) -> PathBuf {
    let as_given = PathBuf::from(arg);
    if as_given.exists() {
        return as_given;
    }
    let bundled = repo_root()
        .join("crates")
        .join("app")
        .join("scenarios")
        .join(format!("{arg}.toml"));
    if bundled.exists() { bundled } else { as_given }
}

/// What the app can say about itself this frame — all a `wait_for` needs.
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts about the app, one per `wait_for` condition — not a state machine"
)]
pub(crate) struct World {
    pub(crate) screen: &'static str,
    pub(crate) home_loaded: bool,
    pub(crate) card_open: bool,
    pub(crate) card_closed: bool,
    pub(crate) player_open: bool,
    pub(crate) picture_on_screen: bool,
    pub(crate) images_loading: usize,
}

impl World {
    fn describe(&self) -> String {
        format!(
            "the app is showing {}; home loaded: {}; card: {}; player open: {}; \
             picture on screen: {}; images still loading: {}",
            self.screen,
            self.home_loaded,
            if self.card_open {
                "open"
            } else if self.card_closed {
                "closed"
            } else {
                "opening or closing"
            },
            self.player_open,
            self.picture_on_screen,
            self.images_loading
        )
    }
}
