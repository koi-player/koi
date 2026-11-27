//! The scenario's step machine: one step at a time, polled at the top of
//! every frame from inside the app's own frame loop. It never waits
//! (ADR-0006) — a step that is not finished says when to look again, and
//! the runner asks egui for a frame then.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use eframe::egui;

use super::format::{Condition, Scenario, Step};
use super::results::{self, StepOutcome, StepRecord};
use super::{Launch, World, capture, input, log_watch, verdict, widgets};

/// How often a step that is waiting for something looks again.
const POLL: Duration = Duration::from_millis(50);
/// A widget must be in the same place on two consecutive frames before it
/// is clicked, so a click is not aimed at something still animating in.
const STILL_WITHIN: f32 = 0.5;
/// How long `resize` waits for the window to reach the size it asked for.
const RESIZE_TIMEOUT: Duration = Duration::from_secs(3);
/// Frames drawn after the last step before the results are written — so a
/// screenshot asked for by the final step has been taken.
const CLOSING_FRAMES: u8 = 2;

enum Poll {
    Done,
    /// Not yet: look again after this long (`None`: next frame).
    Pending(Option<Duration>),
    Failed(String),
}

enum State {
    Running,
    /// Every step is over; a few more frames, then the results.
    Closing(u8),
    Closed,
}

/// What a step that spans frames remembers between them.
#[derive(Default)]
struct StepMemory {
    /// The click / scroll / resize has been issued.
    sent: bool,
    /// Where the widget to click was on the last frame it was seen.
    last_rect: Option<egui::Rect>,
    /// The last widget capture that has been looked at.
    seen_frame: u64,
}

/// Runs a scenario from inside the app.
pub(crate) struct Runner {
    scenario: Scenario,
    file: PathBuf,
    shared: Arc<results::Shared>,
    writer: results::Writer,
    app_log: PathBuf,
    started: Instant,
    started_wall: SystemTime,
    state: State,
    index: usize,
    entered: Option<Instant>,
    memory: StepMemory,
    records: Vec<StepRecord>,
    input: input::Synthetic,
    widgets: widgets::Widgets,
    /// Screenshots to take at the end of the frame being built.
    shots_due: Vec<String>,
    shots_taken: Vec<String>,
}

impl Runner {
    pub(crate) fn new(launch: Launch, ctx: &egui::Context, app_log: PathBuf) -> Self {
        let Launch {
            scenario,
            file,
            shared,
            writer,
        } = launch;
        tracing::info!(
            scenario = scenario.name,
            file = %file.display(),
            results = %shared.out_dir.display(),
            "scenario: starting"
        );
        crate::dev_chrome::set_hidden(!scenario.dev_overlays);
        shared.step_may_take(Duration::from_secs_f32(scenario.timeout_s));
        Self {
            widgets: widgets::Widgets::new(ctx),
            scenario,
            file,
            shared,
            writer,
            app_log,
            started: Instant::now(),
            started_wall: SystemTime::now(),
            state: State::Running,
            index: 0,
            entered: None,
            memory: StepMemory::default(),
            records: Vec::new(),
            input: input::Synthetic::default(),
            shots_due: Vec::new(),
            shots_taken: Vec::new(),
        }
    }

    /// Call from `eframe::App::raw_input_hook`.
    pub(crate) fn filter_input(&mut self, raw_input: &mut egui::RawInput) {
        if !matches!(self.state, State::Closed) {
            self.input.apply(raw_input);
        }
    }

    /// Asks eframe to run the ui and paint on the next frame even if the
    /// window is hidden, covered, or Windows holds back its redraw. Without
    /// this eframe runs only `App::logic` then (no egui pass at all), the
    /// steps — driven from the ui — stop, and the watchdog took the stall
    /// for a hung app (docs/13 L-0033). Holds for one frame: send it from
    /// every `ui` and every `logic` while the scenario runs.
    pub(crate) fn keep_painting(&self, ctx: &egui::Context) {
        if !matches!(self.state, State::Closed) {
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
        }
    }

    /// Call once per frame, before the screen is built.
    pub(crate) fn tick(
        &mut self,
        ctx: &egui::Context,
        world: &World,
        perf: &mut crate::dev_perf::Perf,
    ) {
        let _scope = crate::dev_perf::scope("scenario");
        match self.state {
            State::Running => self.run_steps(ctx, world, perf),
            State::Closing(0) => self.finish(ctx, perf),
            State::Closing(frames) => {
                self.state = State::Closing(frames - 1);
                ctx.request_repaint();
            }
            State::Closed => {}
        }
    }

    /// Call last thing in the frame, after everything else has painted.
    pub(crate) fn end_frame(&mut self, ui: &egui::Ui) {
        for name in self.shots_due.drain(..) {
            capture::queue(ui, name.clone(), self.writer.clone());
            self.shots_taken.push(name);
        }
    }

    fn run_steps(&mut self, ctx: &egui::Context, world: &World, perf: &mut crate::dev_perf::Perf) {
        loop {
            let Some(step) = self.scenario.steps.get(self.index).cloned() else {
                self.widgets.watch(ctx, false);
                self.state = State::Closing(CLOSING_FRAMES);
                return ctx.request_repaint();
            };
            let entered = match self.entered {
                Some(entered) => entered,
                None => self.enter(&step),
            };
            let poll = if self.started.elapsed().as_secs_f32() > self.scenario.timeout_s {
                Poll::Failed(format!(
                    "the scenario's own time limit ran out (timeout_s = {})",
                    self.scenario.timeout_s
                ))
            } else {
                self.poll(&step, entered, ctx, world, perf)
            };
            match poll {
                Poll::Done => {
                    self.leave(&step, entered, StepOutcome::Ok);
                    self.index += 1;
                }
                Poll::Pending(None) => return ctx.request_repaint(),
                Poll::Pending(Some(after)) => return ctx.request_repaint_after(after),
                Poll::Failed(reason) => {
                    tracing::error!(step = %step.describe(), reason, "scenario: step failed");
                    self.leave(&step, entered, StepOutcome::Failed(reason));
                    self.widgets.watch(ctx, false);
                    self.shots_due.push(verdict::FAILURE_SHOT.to_owned());
                    self.state = State::Closing(CLOSING_FRAMES);
                    return ctx.request_repaint();
                }
            }
        }
    }

    /// Start of a step: tell the watchdog how long it may take, and anyone
    /// reading over the UI thread's shoulder what is running.
    fn enter(&mut self, step: &Step) -> Instant {
        let now = Instant::now();
        self.entered = Some(now);
        self.memory = StepMemory::default();
        let budget = match step {
            Step::Wait { seconds } | Step::ResizeSweep { seconds, .. } => *seconds,
            Step::WaitFor { timeout_s, .. }
            | Step::Click { timeout_s, .. }
            | Step::OpenCard { timeout_s, .. }
            | Step::PressPlay { timeout_s }
            | Step::CloseCard { timeout_s }
            | Step::ClosePlayer { timeout_s }
            | Step::TogglePause { timeout_s } => *timeout_s,
            Step::Resize { .. } => RESIZE_TIMEOUT.as_secs_f32(),
            Step::Segment { .. }
            | Step::Scroll { .. }
            | Step::Screenshot { .. }
            | Step::Mute { .. }
            | Step::Seek { .. } => 1.0,
        };
        let left = (self.scenario.timeout_s - self.started.elapsed().as_secs_f32()).max(0.0);
        self.shared
            .step_may_take(Duration::from_secs_f32(budget.min(left).max(0.0)));
        tracing::info!(step = self.index + 1, what = %step.describe(), "scenario: step");
        self.publish_progress(Some(step));
        now
    }

    fn leave(&mut self, step: &Step, entered: Instant, outcome: StepOutcome) {
        self.records.push(StepRecord {
            description: step.describe(),
            outcome,
            at_s: entered.duration_since(self.started).as_secs_f32(),
            took_s: entered.elapsed().as_secs_f32(),
        });
        self.entered = None;
        self.publish_progress(None);
    }

    fn publish_progress(&self, running: Option<&Step>) {
        let mut steps = self.records.clone();
        if let Some(step) = running {
            steps.push(StepRecord {
                description: step.describe(),
                outcome: StepOutcome::Running,
                at_s: self.started.elapsed().as_secs_f32(),
                took_s: 0.0,
            });
        }
        self.shared.set_progress(results::steps_table(&steps));
    }

    fn poll(
        &mut self,
        step: &Step,
        entered: Instant,
        ctx: &egui::Context,
        world: &World,
        perf: &mut crate::dev_perf::Perf,
    ) -> Poll {
        let waited = entered.elapsed().as_secs_f32();
        match step {
            Step::WaitFor {
                condition,
                label,
                timeout_s,
            } => self.wait_for(*condition, label.as_deref(), *timeout_s, waited, ctx, world),
            Step::Wait { seconds } => {
                if waited >= *seconds {
                    Poll::Done
                } else {
                    Poll::Pending(Some(Duration::from_secs_f32(seconds - waited)))
                }
            }
            Step::Segment { label } => {
                perf.mark(label);
                Poll::Done
            }
            Step::Click { label, timeout_s } => self.click(label, *timeout_s, waited, ctx),
            Step::OpenCard { title, timeout_s } => self.click(title, *timeout_s, waited, ctx),
            Step::PressPlay { timeout_s } => {
                // The detail card's button: Resume for an item already
                // started, Play otherwise.
                let (_, on_screen) = self.widgets.frame();
                let name = if widgets::find(&on_screen, "Resume", true).is_some() {
                    "Resume"
                } else {
                    "Play"
                };
                self.click(name, *timeout_s, waited, ctx)
            }
            Step::CloseCard { timeout_s } => {
                self.click(crate::home::zoom::CLOSE, *timeout_s, waited, ctx)
            }
            Step::ClosePlayer { timeout_s } => {
                self.click(crate::player_screen::CLOSE_LABEL, *timeout_s, waited, ctx)
            }
            Step::TogglePause { timeout_s } => {
                self.click(crate::player_screen::VIDEO_LABEL, *timeout_s, waited, ctx)
            }
            Step::Scroll { delta, at } => {
                if !self.memory.sent {
                    self.memory.sent = true;
                    self.input.scroll(
                        at.map_or_else(|| ctx.content_rect().center(), egui::Pos2::from),
                        egui::Vec2::from(*delta),
                    );
                    Poll::Pending(None)
                } else if self.input.is_idle() {
                    Poll::Done
                } else {
                    Poll::Pending(None)
                }
            }
            Step::Resize { size } => self.resize(egui::Vec2::from(*size), entered, ctx),
            Step::ResizeSweep {
                seconds,
                from,
                to,
                period_s,
            } => {
                if waited >= *seconds {
                    return Poll::Done;
                }
                // A triangle wave: `from` to `to` and back, once per period.
                let phase = (waited / period_s.max(0.1)).fract();
                let along = if phase < 0.5 {
                    phase * 2.0
                } else {
                    2.0 - phase * 2.0
                };
                let (from, to) = (egui::Vec2::from(*from), egui::Vec2::from(*to));
                let size = (from + (to - from) * along).round();
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
                Poll::Pending(None)
            }
            Step::Screenshot { name } => {
                self.shots_due.push(name.clone());
                Poll::Done
            }
            Step::Mute { mute } => {
                crate::player::force_mute(*mute);
                Poll::Done
            }
            Step::Seek { before_end, exact } => {
                if let Some((playback, _)) = crate::player::playback() {
                    let to = (playback.duration - before_end).max(0.0);
                    crate::player::seek(to, *exact);
                    Poll::Done
                } else {
                    Poll::Failed("nothing is playing to seek".to_owned())
                }
            }
        }
    }

    fn wait_for(
        &mut self,
        condition: Condition,
        label: Option<&str>,
        timeout_s: f32,
        waited: f32,
        ctx: &egui::Context,
        world: &World,
    ) -> Poll {
        let holds = match condition {
            Condition::HomeLoaded => world.home_loaded,
            Condition::CardOpen => world.card_open,
            Condition::CardClosed => world.card_closed,
            Condition::PlayerOpen => world.player_open,
            Condition::PlayerClosed => !world.player_open,
            Condition::PictureOnScreen => world.picture_on_screen,
            Condition::ImagesLoaded => world.images_loading == 0,
            Condition::Widget => {
                self.widgets.watch(ctx, true);
                let (_, on_screen) = self.widgets.frame();
                widgets::find(&on_screen, label.unwrap_or(""), false).is_some()
            }
        };
        if holds {
            self.widgets.watch(ctx, false);
            Poll::Done
        } else if waited > timeout_s {
            Poll::Failed(format!(
                "still not true after {timeout_s}s — {}",
                world.describe()
            ))
        } else {
            Poll::Pending(Some(POLL))
        }
    }

    /// Asks the window to become `target` (points) and waits until it is.
    fn resize(&mut self, target: egui::Vec2, entered: Instant, ctx: &egui::Context) -> Poll {
        if !self.memory.sent {
            self.memory.sent = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(target));
            return Poll::Pending(None);
        }
        let actual = ctx.content_rect().size();
        if (actual - target).abs().max_elem() <= 1.0 {
            Poll::Done
        } else if entered.elapsed() > RESIZE_TIMEOUT {
            Poll::Failed(format!(
                "the window is {}x{} after asking for {}x{} — the OS may not allow that size \
                 on this display",
                actual.x, actual.y, target.x, target.y
            ))
        } else {
            Poll::Pending(Some(Duration::from_millis(20)))
        }
    }

    /// Finds the widget called `name`, waits for it to hold still, clicks
    /// its centre, and is done once egui has seen the whole click.
    fn click(&mut self, name: &str, timeout_s: f32, waited: f32, ctx: &egui::Context) -> Poll {
        if self.memory.sent {
            if self.input.is_idle() {
                self.widgets.watch(ctx, false);
                return Poll::Done;
            }
            return Poll::Pending(None);
        }
        self.widgets.watch(ctx, true);
        let (frame, on_screen) = self.widgets.frame();
        let timed_out = waited > timeout_s;
        if frame == self.memory.seen_frame {
            // Nothing new has been drawn since the last look.
            return if timed_out {
                Poll::Failed(format!("no frame was drawn to look for {name:?} in"))
            } else {
                Poll::Pending(None)
            };
        }
        self.memory.seen_frame = frame;
        let Some(widget) = widgets::find(&on_screen, name, true) else {
            self.memory.last_rect = None;
            return if timed_out {
                Poll::Failed(format!(
                    "nothing clickable called {name:?} appeared within {timeout_s}s; {}",
                    widgets::clickable_names(&on_screen)
                ))
            } else {
                Poll::Pending(Some(POLL))
            };
        };
        let rect = widget.rect;
        let still = self.memory.last_rect.is_some_and(|last| {
            (last.min - rect.min).abs().max_elem() <= STILL_WITHIN
                && (last.max - rect.max).abs().max_elem() <= STILL_WITHIN
        });
        self.memory.last_rect = Some(rect);
        if still && !ctx.content_rect().contains(rect.center()) {
            return Poll::Failed(format!(
                "{name:?} is outside the window (at {:?}); scroll to it first",
                rect.center()
            ));
        }
        if still {
            self.memory.sent = true;
            self.input.click(rect.center());
            tracing::info!(name, at = ?rect.center(), "scenario: clicking");
            Poll::Pending(None)
        } else if timed_out {
            Poll::Failed(format!(
                "{name:?} was still moving after {timeout_s}s, so it was not clicked"
            ))
        } else {
            Poll::Pending(None)
        }
    }

    /// The end: work out the verdict, hand the report and the summary to
    /// the results thread, and close the window.
    fn finish(&mut self, ctx: &egui::Context, perf: &crate::dev_perf::Perf) {
        self.state = State::Closed;
        let perf_summary = perf.summary();
        if let Some(json) = perf.report_json(false) {
            self.writer.file(results::PERF_FILE, json);
        }

        let mut records = self.records.clone();
        records.extend(
            self.scenario
                .steps
                .iter()
                .skip(records.len())
                .map(|step| StepRecord {
                    description: step.describe(),
                    outcome: StepOutcome::Skipped,
                    at_s: 0.0,
                    took_s: 0.0,
                }),
        );
        let log = log_watch::seen();
        let expect = &self.scenario.expect;
        let checks = verdict::checks(expect, &records, &perf_summary, &log);
        let late_limit = |segment: &str| verdict::late_limit(expect, segment);
        let report = results::Report {
            name: &self.scenario.name,
            description: &self.scenario.description,
            file: &self.file,
            started: self.started_wall,
            duration_s: self.started.elapsed().as_secs_f32(),
            window: describe_window(ctx),
            ignored: self.input.ignored,
            steps: &records,
            checks: &checks,
            perf: Some(&perf_summary),
            late_limits: &late_limit,
            log: &log,
            screenshots: &self.shots_taken,
            app_log: &self.app_log,
        };
        let passed = report.passed();
        self.writer.file(
            results::SUMMARY_FILE,
            results::summary(&report).into_bytes(),
        );
        tracing::info!(passed, "scenario: finished");
        self.shared.finished(if passed {
            results::EXIT_PASS
        } else {
            results::EXIT_FAIL
        });
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }
}

/// The window's size, place and monitor, for the summary.
fn describe_window(ctx: &egui::Context) -> String {
    let size = ctx.content_rect().size();
    let place = ctx.input(|input| {
        let viewport = input.viewport();
        format!(
            "at {}, on a {} monitor{}",
            viewport.outer_rect.map_or_else(
                || "an unknown position".to_owned(),
                |rect| format!("{:.0},{:.0}", rect.left(), rect.top())
            ),
            viewport.monitor_size.map_or_else(
                || "unknown".to_owned(),
                |monitor| format!("{:.0}x{:.0}", monitor.x, monitor.y)
            ),
            if viewport.occluded == Some(true) {
                ", reported as covered up (occluded)"
            } else {
                ""
            }
        )
    });
    format!(
        "{}x{} points ({:.2} pixels per point) {place}; opened without being activated",
        size.x,
        size.y,
        ctx.pixels_per_point()
    )
}
