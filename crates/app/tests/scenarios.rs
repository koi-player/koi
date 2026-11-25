//! Runs scenarios (`crates/app/scenarios/`, see `src/dev_scenario.rs`) from
//! `cargo test`: starts the real app with `--scenario`, waits for it to
//! exit, and fails with the run's own `summary.txt` if it did not pass.
//!
//! ```text
//! cargo test -p jellyrs --test scenarios -- --ignored smoke
//! cargo test -p jellyrs --profile perf --test scenarios -- --ignored perf_standard
//! ```
//!
//! Both are `#[ignore]`d, so a plain `cargo test` never runs them: they
//! open the app's window (not activated, but real), need a GPU, and the
//! second one needs the saved login and the real server — none of which a
//! default test run may assume (docs/12 §12.8).
//!
//! Results land where `cargo run -- --scenario <name>` puts them:
//! `target/scenario-runs/<name>/`.

#![allow(
    clippy::disallowed_methods,
    reason = "a test: there is no UI thread here, and waiting for the app to exit is the point"
)]

use std::path::Path;
use std::process::Command;

/// Runs the bundled scenario `name` and fails unless the app exits 0.
fn run(name: &str) {
    let results = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/scenario-runs")
        .join(name);
    let status = match Command::new(env!("CARGO_BIN_EXE_jellyrs"))
        .args(["--scenario", name])
        .status()
    {
        Ok(status) => status,
        Err(error) => panic!("couldn't start the app: {error}"),
    };
    let summary = std::fs::read_to_string(results.join("summary.txt"))
        .unwrap_or_else(|error| format!("(no summary.txt was written: {error})"));
    assert!(
        status.success(),
        "scenario {name:?} ended with {status} — results in {}\n\n{summary}",
        results.display()
    );
}

#[test]
#[ignore = "opens the app's window: cargo test -p jellyrs --test scenarios -- --ignored smoke"]
fn smoke() {
    run("smoke");
}

#[test]
#[ignore = "needs the saved login, the real server and the perf profile: cargo test -p jellyrs --profile perf --test scenarios -- --ignored perf_standard"]
fn perf_standard() {
    run("perf-standard");
}
