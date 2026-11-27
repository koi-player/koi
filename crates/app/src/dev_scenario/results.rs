//! Where a scenario's results go, and how the process ends: one directory
//! holding `summary.txt` (plain text, written to be read cold), `perf.json`
//! (the frame profiler's report), `app.log` (this run's log lines) and the
//! screenshots — and an exit code.
//!
//! Nothing here runs on the UI thread except handing a job to the writer
//! thread (ADR-0006): encoding PNGs and touching the disk happen there, and
//! `main` waits for it once the window has closed.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::log_watch;
use crate::dev_perf::report::Summary as PerfSummary;

/// Every check passed.
pub(crate) const EXIT_PASS: i32 = 0;
/// The scenario ran and a step or a check failed.
pub(crate) const EXIT_FAIL: i32 = 1;
/// The scenario could not be run (bad file, bad arguments), or the window
/// was closed before it finished.
pub(crate) const EXIT_NOT_RUN: i32 = 2;
/// The app stopped producing frames; the watchdog ended it.
pub(crate) const EXIT_HUNG: i32 = 3;

pub(super) const SUMMARY_FILE: &str = "summary.txt";
pub(super) const PERF_FILE: &str = "perf.json";
pub(crate) const LOG_FILE: &str = "app.log";
/// How every summary starts — also how a results directory is recognised
/// as ours before anything in it is replaced.
const SUMMARY_HEADING: &str = "Koi scenario";
/// How summaries started before the app was renamed (features/0018): a
/// results directory from then is ours too, and may be replaced.
const OLD_SUMMARY_HEADING: &str = "JellyRS scenario";

/// How long past a step's own time limit the watchdog waits before deciding
/// the UI thread is stuck rather than slow.
const HUNG_GRACE: Duration = Duration::from_secs(15);

const NOT_FINISHED: i32 = -1;

/// What the UI thread, the watchdog and `main` all look at.
pub(super) struct Shared {
    pub(super) out_dir: PathBuf,
    exit_code: AtomicI32,
    /// Unix milliseconds by which the current step must be over; 0 = none.
    deadline_ms: AtomicU64,
    /// The steps so far, as they will appear in the summary — for the
    /// watchdog and for a run cut short, which cannot ask the UI thread.
    progress: Mutex<String>,
}

impl Shared {
    fn new(out_dir: PathBuf) -> Self {
        Self {
            out_dir,
            exit_code: AtomicI32::new(NOT_FINISHED),
            deadline_ms: AtomicU64::new(0),
            progress: Mutex::new(String::new()),
        }
    }

    pub(super) fn finished(&self, exit_code: i32) {
        self.exit_code.store(exit_code, Ordering::SeqCst);
    }

    fn exit_code(&self) -> Option<i32> {
        let code = self.exit_code.load(Ordering::SeqCst);
        (code != NOT_FINISHED).then_some(code)
    }

    /// The current step may take `budget` from now.
    pub(super) fn step_may_take(&self, budget: Duration) {
        let deadline = SystemTime::now() + budget + HUNG_GRACE;
        self.deadline_ms.store(unix_ms(deadline), Ordering::Relaxed);
    }

    pub(super) fn set_progress(&self, steps_so_far: String) {
        *self.progress.lock().unwrap_or_else(PoisonError::into_inner) = steps_so_far;
    }

    fn progress(&self) -> String {
        self.progress
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

fn unix_ms(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| u64::try_from(d.as_millis()).ok())
        .unwrap_or(0)
}

enum Job {
    File {
        name: &'static str,
        bytes: Vec<u8>,
    },
    /// A bottom-up RGBA readback of the window, to become `<name>.png`.
    Screenshot {
        name: String,
        pixels: Vec<u8>,
        width: u32,
        height: u32,
    },
}

/// A handle for giving the writer thread work. Cheap to clone; usable from
/// inside a paint callback.
#[derive(Clone)]
pub(super) struct Writer {
    jobs: mpsc::Sender<Job>,
}

impl Writer {
    pub(super) fn file(&self, name: &'static str, bytes: Vec<u8>) {
        let _ = self.jobs.send(Job::File { name, bytes });
    }

    pub(super) fn screenshot(&self, name: String, pixels: Vec<u8>, width: u32, height: u32) {
        let _ = self.jobs.send(Job::Screenshot {
            name,
            pixels,
            width,
            height,
        });
    }
}

/// `main`'s end of a run: waits for the files and names the exit code.
pub(crate) struct Finisher {
    shared: Arc<Shared>,
    writer: std::thread::JoinHandle<()>,
    jobs: mpsc::Sender<Job>,
}

/// Makes the results directory ready and starts the writer thread and the
/// watchdog. Called from `main`, before the window exists.
pub(super) fn start(out_dir: &Path) -> Result<(Arc<Shared>, Writer, Finisher), String> {
    prepare_dir(out_dir)?;
    let shared = Arc::new(Shared::new(out_dir.to_path_buf()));
    let (jobs, rx) = mpsc::channel();
    let dir = out_dir.to_path_buf();
    let writer = std::thread::Builder::new()
        .name("scenario-results".to_owned())
        .spawn(move || write_jobs(&dir, &rx))
        .map_err(|e| format!("couldn't start the results thread: {e}"))?;
    let watched = shared.clone();
    std::thread::Builder::new()
        .name("scenario-watchdog".to_owned())
        .spawn(move || watchdog(&watched))
        .map_err(|e| format!("couldn't start the watchdog thread: {e}"))?;
    Ok((
        shared.clone(),
        Writer { jobs: jobs.clone() },
        Finisher {
            shared,
            writer,
            jobs,
        },
    ))
}

/// Creates `dir`, or empties it of a previous run's files. A directory
/// that has other things in it is left alone and refused: `--out` can point
/// anywhere, and this must never delete something it did not write.
#[expect(
    clippy::disallowed_methods,
    reason = "runs in main(), before the window exists: there is no frame to hold up yet"
)]
fn prepare_dir(dir: &Path) -> Result<(), String> {
    let describe = |e: std::io::Error| format!("results directory {}: {e}", dir.display());
    if !dir.exists() {
        return std::fs::create_dir_all(dir).map_err(describe);
    }
    let entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(describe)?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .collect();
    if entries.is_empty() {
        return Ok(());
    }
    let ours = std::fs::read_to_string(dir.join(SUMMARY_FILE)).is_ok_and(|summary| {
        summary.starts_with(SUMMARY_HEADING) || summary.starts_with(OLD_SUMMARY_HEADING)
    });
    let only_results = entries.iter().all(|path| {
        path.is_file()
            && path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| matches!(e, "txt" | "json" | "png" | "log"))
    });
    if !(ours && only_results) {
        return Err(format!(
            "results directory {} already has files that are not a previous scenario's \
             results; it has been left untouched — pass an empty or new directory to --out",
            dir.display()
        ));
    }
    for path in entries {
        std::fs::remove_file(&path).map_err(describe)?;
    }
    Ok(())
}

#[expect(
    clippy::disallowed_methods,
    reason = "runs on the scenario-results thread, whose whole job is to wait for files and write them"
)]
fn write_jobs(dir: &Path, jobs: &mpsc::Receiver<Job>) {
    crate::ui_thread::must_not_block("writing scenario results");
    while let Ok(job) = jobs.recv() {
        match job {
            Job::File { name, bytes } => {
                if let Err(error) = std::fs::write(dir.join(name), bytes) {
                    tracing::error!(name, %error, "scenario: couldn't write a result file");
                }
            }
            Job::Screenshot {
                name,
                pixels,
                width,
                height,
            } => {
                let path = dir.join(format!("{name}.png"));
                let image = upright_opaque(&pixels, width, height);
                match image::save_buffer(&path, &image, width, height, image::ColorType::Rgba8) {
                    Ok(()) => tracing::info!(path = %path.display(), "scenario: screenshot saved"),
                    Err(error) => {
                        tracing::error!(path = %path.display(), %error, "scenario: screenshot save failed");
                    }
                }
            }
        }
    }
}

/// GL reads rows bottom to top and leaves whatever alpha blending produced;
/// an image file wants top to bottom, and a window is opaque.
fn upright_opaque(pixels: &[u8], width: u32, height: u32) -> Vec<u8> {
    let row = width as usize * 4;
    let mut image = Vec::with_capacity(pixels.len());
    for source in pixels.chunks_exact(row).take(height as usize).rev() {
        image.extend_from_slice(source);
    }
    for pixel in image.as_chunks_mut::<4>().0 {
        pixel[3] = 255;
    }
    image
}

/// Ends the process if the UI thread stops making progress: a scenario must
/// always come back with an answer, and a hung app cannot write its own.
#[expect(
    clippy::disallowed_methods,
    reason = "runs on the scenario-watchdog thread, whose whole job is to wait"
)]
fn watchdog(shared: &Shared) {
    loop {
        std::thread::sleep(Duration::from_millis(250));
        if shared.exit_code().is_some() {
            return;
        }
        let deadline = shared.deadline_ms.load(Ordering::Relaxed);
        if deadline == 0 || unix_ms(SystemTime::now()) < deadline {
            continue;
        }
        let stacks = save_stacks(&shared.out_dir);
        let summary = format!(
            "{SUMMARY_HEADING}: HUNG (exit code {EXIT_HUNG})\n\n\
             The app stopped producing frames: the step marked `...` below was still running \
             {}s after its own time limit, so the watchdog ended the process. The UI thread \
             was most likely blocked (ADR-0006) or the app deadlocked. The last lines of \
             {LOG_FILE} in this directory say what it was doing. {stacks}\n\n{}",
            HUNG_GRACE.as_secs(),
            shared.progress(),
        );
        let _ = std::fs::write(shared.out_dir.join(SUMMARY_FILE), summary);
        eprintln!("koi: scenario hung; see {}", shared.out_dir.display());
        std::process::exit(EXIT_HUNG);
    }
}

/// Where a hung app's threads were stuck: `gdb` (MinGW's, on `PATH` with
/// the toolchain — docs/14) attaches to this process and writes every
/// thread's stack to [`STACKS_FILE`]. Returns a sentence for the summary.
#[expect(
    clippy::disallowed_methods,
    reason = "runs on the scenario-watchdog thread, after the UI thread has stopped"
)]
fn save_stacks(dir: &Path) -> String {
    let mut command = std::process::Command::new("gdb");
    command.args([
        "-batch",
        "-p",
        &std::process::id().to_string(),
        "-ex",
        "set pagination off",
        "-ex",
        "thread apply all bt 40",
    ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        /// `CREATE_NO_WINDOW`: no console window for the debugger.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    match command.output() {
        Ok(out) if out.status.success() || !out.stdout.is_empty() => {
            let _ = std::fs::write(dir.join(STACKS_FILE), [out.stdout, out.stderr].concat());
            format!("Every thread's stack when it was ended is in {STACKS_FILE}.")
        }
        Ok(_) | Err(_) => format!("(No {STACKS_FILE}: gdb could not be run.)"),
    }
}

/// Where the watchdog writes a hung app's thread stacks.
const STACKS_FILE: &str = "stacks.txt";

impl Finisher {
    /// Call once the event loop has returned (so the app, and with it the
    /// UI thread's writer handle, is gone): waits for every file to be on
    /// disk and returns the process's exit code.
    #[expect(
        clippy::disallowed_methods,
        reason = "runs in main() after the window has closed: there are no more frames"
    )]
    pub(crate) fn finish(self) -> i32 {
        let Self {
            shared,
            writer,
            jobs,
        } = self;
        let exit_code = shared.exit_code().unwrap_or_else(|| {
            let summary = format!(
                "{SUMMARY_HEADING}: NOT FINISHED (exit code {EXIT_NOT_RUN})\n\n\
                 The window was closed, or the app exited, before the scenario ended — \
                 by a person, or by a crash (see {LOG_FILE} in this directory).\n\n{}",
                shared.progress(),
            );
            let _ = jobs.send(Job::File {
                name: SUMMARY_FILE,
                bytes: summary.into_bytes(),
            });
            EXIT_NOT_RUN
        });
        drop(jobs);
        let _ = writer.join();
        eprintln!(
            "koi: scenario {} — results in {}",
            match exit_code {
                EXIT_PASS => "passed",
                EXIT_FAIL => "FAILED",
                _ => "did NOT finish",
            },
            shared.out_dir.display()
        );
        exit_code
    }
}

/// Writes a summary for a scenario that never started, where one can be
/// written at all, so the results directory explains itself either way.
#[expect(
    clippy::disallowed_methods,
    reason = "runs in main(), before the window exists: there is no frame to hold up yet"
)]
pub(super) fn could_not_run(out_dir: &Path, problem: &str) {
    if prepare_dir(out_dir).is_ok() {
        let summary =
            format!("{SUMMARY_HEADING}: COULD NOT RUN (exit code {EXIT_NOT_RUN})\n\n{problem}\n");
        let _ = std::fs::write(out_dir.join(SUMMARY_FILE), summary);
    }
}

// ---------------------------------------------------------------------------
// The summary.

#[derive(Debug, Clone, PartialEq)]
pub(super) enum StepOutcome {
    Ok,
    Failed(String),
    Skipped,
    /// Still going when the summary was written (the watchdog's view).
    Running,
}

#[derive(Debug, Clone)]
pub(super) struct StepRecord {
    pub(super) description: String,
    pub(super) outcome: StepOutcome,
    /// Seconds from the scenario's start to the step's, and its duration.
    pub(super) at_s: f32,
    pub(super) took_s: f32,
}

/// One end-of-run check.
#[derive(Debug, Clone)]
pub(super) struct Check {
    pub(super) passed: bool,
    pub(super) text: String,
    pub(super) details: Vec<String>,
}

/// Everything the summary says, as plain data.
pub(super) struct Report<'a> {
    pub(super) name: &'a str,
    pub(super) description: &'a str,
    pub(super) file: &'a Path,
    pub(super) started: SystemTime,
    pub(super) duration_s: f32,
    pub(super) window: String,
    pub(super) ignored: super::input::Ignored,
    pub(super) steps: &'a [StepRecord],
    pub(super) checks: &'a [Check],
    pub(super) perf: Option<&'a PerfSummary>,
    /// The late-frame limit that applied to each segment, by label.
    pub(super) late_limits: &'a dyn Fn(&str) -> Option<u32>,
    pub(super) log: &'a [log_watch::Kind],
    pub(super) screenshots: &'a [String],
    pub(super) app_log: &'a Path,
}

impl Report<'_> {
    pub(super) fn passed(&self) -> bool {
        self.checks.iter().all(|check| check.passed)
    }
}

/// The steps as a table — shared by the summary and by what the watchdog
/// prints for a run that never got to write one.
pub(super) fn steps_table(steps: &[StepRecord]) -> String {
    let mut out = String::from("STEPS\n    #  result    at     took  step\n");
    for (index, step) in steps.iter().enumerate() {
        let (result, reason) = match &step.outcome {
            StepOutcome::Ok => ("ok", None),
            StepOutcome::Failed(reason) => ("FAIL", Some(reason)),
            StepOutcome::Skipped => ("skipped", None),
            StepOutcome::Running => ("...", None),
        };
        let _ = write!(out, "  {:>3}  {result:<7}", index + 1);
        if step.outcome == StepOutcome::Skipped {
            let _ = writeln!(out, "{:17}{}", "", step.description);
        } else {
            let _ = writeln!(
                out,
                "{:>6.1}s {:>6.2}s  {}",
                step.at_s, step.took_s, step.description
            );
        }
        if let Some(reason) = reason {
            let _ = writeln!(out, "       -> {reason}");
        }
    }
    out
}

pub(super) fn summary(report: &Report<'_>) -> String {
    let mut out = String::new();
    let (verdict, exit_code) = if report.passed() {
        ("PASS", EXIT_PASS)
    } else {
        ("FAIL", EXIT_FAIL)
    };
    let _ = writeln!(
        out,
        "{SUMMARY_HEADING}: {} — {verdict} (exit code {exit_code})",
        report.name
    );
    if !report.description.is_empty() {
        let _ = writeln!(out, "{}", report.description);
    }
    let _ = writeln!(out);
    let _ = writeln!(out, "file:      {}", report.file.display());
    let _ = writeln!(out, "build:     {}", build_description());
    let _ = writeln!(
        out,
        "started:   {}, ran {:.1}s",
        utc(report.started),
        report.duration_s
    );
    let _ = writeln!(out, "window:    {}", report.window);
    let ignored = report.ignored;
    let _ = writeln!(
        out,
        "disturbed: {}",
        if ignored.events == 0 && ignored.focus_gained == 0 {
            "no — nobody touched the window and it never had keyboard focus".to_owned()
        } else {
            format!(
                "the window became the focused one {} time(s); {} real mouse/keyboard event(s) \
                 ({} click(s), {} key press(es)) arrived and were ignored — the scenario's own \
                 input is unaffected, but timings may not be clean",
                ignored.focus_gained, ignored.events, ignored.clicks, ignored.key_presses
            )
        }
    );

    let _ = writeln!(out, "\n{}", steps_table(report.steps));

    let _ = writeln!(out, "CHECKS");
    for check in report.checks {
        let mark = if check.passed { "ok  " } else { "FAIL" };
        let _ = writeln!(out, "  {mark}  {}", check.text);
        for detail in &check.details {
            let _ = writeln!(out, "          {detail}");
        }
    }

    if let Some(perf) = report.perf {
        let _ = writeln!(out, "\n{}", frame_profile(perf, report.late_limits));
    }

    let _ = writeln!(
        out,
        "LOG  warnings and errors since launch, errors first ({} kind(s))",
        report.log.len()
    );
    if report.log.is_empty() {
        let _ = writeln!(out, "  none");
    }
    for kind in report.log {
        let level = if kind.is_error { "ERROR" } else { "WARN " };
        let _ = writeln!(
            out,
            "  {:>4}x {level} {}: {}   {}",
            kind.count,
            kind.target,
            kind.message,
            one_line(&kind.first_fields)
        );
    }

    let _ = writeln!(out, "\nFILES  in this directory");
    let _ = writeln!(out, "  {SUMMARY_FILE}   this file");
    let _ = writeln!(
        out,
        "  {PERF_FILE}     the frame profiler's full report; its \"guide\" block explains every field"
    );
    let _ = writeln!(
        out,
        "  {LOG_FILE}       this run's log lines (the app's own log is {})",
        report.app_log.display()
    );
    for name in report.screenshots {
        let _ = writeln!(out, "  {name}.png");
    }
    out
}

fn frame_profile(perf: &PerfSummary, limit_for: &dyn Fn(&str) -> Option<u32>) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "FRAME PROFILE  display ~{:.0} Hz{}",
        perf.refresh_hz,
        if perf.refresh_known {
            ""
        } else {
            " (assumed: too few frames to measure)"
        },
    );
    if let Some(hz) = perf.unpaced_hz {
        let _ = writeln!(
            out,
            "  !! NOT PACED BY THE DISPLAY: a stretch of frames came at ~{hz:.0} a second, so vsync was not \
             holding the app to the display's rate. Every late / on_time / gap figure below is \
             meaningless for this run. It comes and goes with what else the machine is doing: rerun."
        );
    }
    let _ = writeln!(
        out,
        "  late  = frames the app was trying to draw that took over {:.1} ms (a visible hitch)\n  \
           ours  = late frames with more than 4 ms of the app's own measured work in them: the \
         app's doing, and what `limit` applies to\n  \
           tool  = late frames carrying this tool's own work (a screenshot, the report); never counted\n  \
           the rest of `late` spent their time outside the app's code (compositor, GPU, OS): many of \
         those means the machine was busy, not that the app is slow",
        perf.late_threshold_ms
    );
    let _ = writeln!(
        out,
        "  {:<22} {:>6} {:>10} {:>5} {:>5} {:>5} {:>5} {:>8} {:>8} {:>8} {:>7}  worst slice",
        "segment",
        "secs",
        "active_fps",
        "late",
        "ours",
        "limit",
        "tool",
        "on_time%",
        "gap_p95",
        "gap_max",
        "tex_MB"
    );
    for segment in &perf.segments {
        let limit = limit_for(&segment.label).map_or_else(|| "-".to_owned(), |l| l.to_string());
        let worst = segment
            .worst_slice
            .map_or_else(|| "-".to_owned(), |(name, ms)| format!("{name} {ms:.1} ms"));
        let _ = writeln!(
            out,
            "  {:<22} {:>6.1} {:>10.1} {:>5} {:>5} {:>5} {:>5} {:>8.1} {:>8.1} {:>8.1} {:>7.1}  {worst}",
            segment.label,
            segment.seconds,
            segment.active_fps,
            segment.late_frames,
            segment.late_own_frames,
            limit,
            segment.late_tool_frames,
            segment.on_time_percent,
            segment.gap_p95_ms,
            segment.gap_max_ms,
            segment.texture_mb,
        );
    }
    let _ = writeln!(
        out,
        "  worst frames (work = the app's measured UI-thread time in that frame):"
    );
    for frame in &perf.worst_frames {
        let _ = writeln!(
            out,
            "    {:<22} gap {:>6.1} ms  work {:>5.1} ms  tex {:>5} KB  {}",
            frame.segment.as_deref().unwrap_or("-"),
            frame.gap_ms,
            frame.work_ms,
            frame.texture_kb,
            frame.slices
        );
    }
    out
}

/// A log line's fields, kept to something a table can hold: the first line
/// only, and not all of it if it is long (a subprocess's whole stderr can
/// be in there). The full text is in `app.log`.
pub(super) fn one_line(fields: &str) -> String {
    const MAX_CHARS: usize = 220;
    let first = fields.lines().next().unwrap_or("");
    if first.len() == fields.len() && first.chars().count() <= MAX_CHARS {
        return first.to_owned();
    }
    let cut: String = first.chars().take(MAX_CHARS).collect();
    format!("{cut} […]")
}

/// Which build this is, in the terms docs/14 §14.7 uses — because a number
/// from anything but `perf` is not a performance measurement.
fn build_description() -> String {
    match env!("KOI_PROFILE") {
        "perf" => "perf (optimized, dev tools kept) — performance numbers count".to_owned(),
        "debug" => "dev (our crates unoptimized) — NOT a performance measurement; \
                    use --profile perf for that"
            .to_owned(),
        other => format!("{other} — not one of the two documented dev-tools builds"),
    }
}

/// `2026-11-23 21:14:03 UTC`.
pub(super) fn utc(time: SystemTime) -> String {
    let seconds = time
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs().cast_signed());
    let (days, of_day) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    // Days since 1970-01-01 to a civil date (H. Hinnant's `civil_from_days`).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02} UTC",
        of_day / 3_600,
        of_day % 3_600 / 60,
        of_day % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps_are_civil_utc() {
        let at = |seconds| utc(UNIX_EPOCH + Duration::from_secs(seconds));
        assert_eq!(at(0), "1970-01-01 00:00:00 UTC");
        // A leap day, and the last second of a year.
        assert_eq!(at(1_709_210_096), "2024-02-29 12:34:56 UTC");
        assert_eq!(at(1_798_761_599), "2026-12-31 23:59:59 UTC");
    }

    #[test]
    fn a_failed_step_fails_the_run_and_says_why() {
        let steps = [
            StepRecord {
                description: "open_card \"Drift\"".to_owned(),
                outcome: StepOutcome::Ok,
                at_s: 0.5,
                took_s: 0.1,
            },
            StepRecord {
                description: "press_play".to_owned(),
                outcome: StepOutcome::Failed("no clickable widget called \"Play\"".to_owned()),
                at_s: 0.6,
                took_s: 5.0,
            },
            StepRecord {
                description: "screenshot after.png".to_owned(),
                outcome: StepOutcome::Skipped,
                at_s: 0.0,
                took_s: 0.0,
            },
        ];
        let checks = [Check {
            passed: false,
            text: "steps: 1 of 3 ran to completion; step 2 failed".to_owned(),
            details: Vec::new(),
        }];
        let report = Report {
            name: "demo",
            description: "",
            file: Path::new("demo.toml"),
            started: UNIX_EPOCH,
            duration_s: 5.6,
            window: "1280x800".to_owned(),
            ignored: crate::dev_scenario::input::Ignored::default(),
            steps: &steps,
            checks: &checks,
            perf: None,
            late_limits: &|_| None,
            log: &[],
            screenshots: &[],
            app_log: Path::new("koi.log"),
        };

        let text = summary(&report);

        assert!(text.starts_with("Koi scenario: demo — FAIL (exit code 1)"));
        assert!(text.contains("    2  FAIL   "));
        assert!(text.contains("-> no clickable widget called \"Play\""));
        assert!(text.contains("    3  skipped"));
        assert!(text.contains("disturbed: no"));
    }

    #[test]
    fn a_screenshot_comes_out_upright_and_opaque() {
        // Two pixels, one above the other, as GL returns them: bottom first.
        let bottom_then_top = [1, 1, 1, 0, 2, 2, 2, 180];
        assert_eq!(
            upright_opaque(&bottom_then_top, 1, 2),
            [2, 2, 2, 255, 1, 1, 1, 255]
        );
    }
}
