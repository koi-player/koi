//! What decides whether a run passed: the checks made once the last step is
//! over, against the scenario's `expect` table.

use super::format::Expect;
use super::log_watch;
use super::results::{self, Check, StepOutcome, StepRecord};
use crate::dev_perf::report::{BEFORE_FIRST_MARK, Summary as PerfSummary};

/// The name of the screenshot taken when a step fails.
pub(super) const FAILURE_SHOT: &str = "failure";

/// The most late frames (of the app's own doing) `segment` may have, if it
/// has a limit: its own from `expect.late_frames_in`, else
/// `expect.late_frames` — which is for the segments a scenario names, not
/// for whatever ran before the first of them.
pub(super) fn late_limit(expect: &Expect, segment: &str) -> Option<u32> {
    expect.late_frames_in.get(segment).copied().or_else(|| {
        (segment != BEFORE_FIRST_MARK)
            .then_some(expect.late_frames)
            .flatten()
    })
}

/// Every check, in the order the summary lists them. The run passed when
/// all of them did.
pub(super) fn checks(
    expect: &Expect,
    steps: &[StepRecord],
    perf: &PerfSummary,
    log: &[log_watch::Kind],
) -> Vec<Check> {
    vec![
        steps_ran(steps),
        ui_thread_rule(expect),
        error_lines(expect, log),
        late_frames(expect, perf),
    ]
}

fn steps_ran(steps: &[StepRecord]) -> Check {
    let done = steps
        .iter()
        .filter(|r| r.outcome == StepOutcome::Ok)
        .count();
    let failed = steps
        .iter()
        .position(|r| matches!(r.outcome, StepOutcome::Failed(_)));
    Check {
        passed: failed.is_none(),
        text: match failed {
            None => format!("steps: all {done} ran to completion"),
            Some(index) => format!(
                "steps: step {} failed; {done} of {} ran to completion \
                 (see STEPS, and {FAILURE_SHOT}.png for what was on screen)",
                index + 1,
                steps.len()
            ),
        },
        details: Vec::new(),
    }
}

fn ui_thread_rule(expect: &Expect) -> Check {
    let (violations, in_functions) = crate::ui_thread::violations();
    Check {
        passed: violations <= expect.ui_thread_violations,
        text: format!(
            "UI-thread rule (ADR-0006): blocking work ran on the UI thread {violations} \
             time(s) (limit {})",
            expect.ui_thread_violations
        ),
        details: in_functions
            .iter()
            .map(|what| format!("in: {what}"))
            .collect(),
    }
}

fn error_lines(expect: &Expect, log: &[log_watch::Kind]) -> Check {
    let (counted, allowed): (Vec<_>, Vec<_>) = log.iter().filter(|k| k.is_error).partition(|k| {
        !expect
            .allow_errors
            .iter()
            .any(|allowed| k.message.contains(allowed) || k.first_fields.contains(allowed))
    });
    let total = |kinds: &[&log_watch::Kind]| kinds.iter().map(|k| k.count).sum::<u32>();
    Check {
        passed: total(&counted) <= expect.errors,
        text: format!(
            "error log lines: {} (limit {}){}",
            total(&counted),
            expect.errors,
            if allowed.is_empty() {
                String::new()
            } else {
                format!(", plus {} allowed by expect.allow_errors", total(&allowed))
            }
        ),
        details: counted
            .iter()
            .map(|k| {
                format!(
                    "{}x {}: {}   {}",
                    k.count,
                    k.target,
                    k.message,
                    results::one_line(&k.first_fields)
                )
            })
            .collect(),
    }
}

fn late_frames(expect: &Expect, perf: &PerfSummary) -> Check {
    let limited = expect.late_frames.is_some() || !expect.late_frames_in.is_empty();
    if let (true, Some(hz)) = (limited, perf.unpaced_hz) {
        return Check {
            passed: false,
            text: format!(
                "late frames: cannot be judged — the app drew ~{hz:.0} frames a second at some \
                 point, so vsync was not pacing it and \"late\" means nothing for this run. \
                 Nothing in the app causes this; rerun the scenario"
            ),
            details: Vec::new(),
        };
    }
    let over: Vec<String> = perf
        .segments
        .iter()
        .filter_map(|segment| {
            let limit = late_limit(expect, &segment.label)?;
            let late = segment.late_own_frames;
            (late > limit as usize).then(|| {
                format!(
                    "{}: {late} late frame(s) of the app's own doing, limit {limit} \
                     ({} late in all; worst gap {:.1} ms)",
                    segment.label, segment.late_frames, segment.gap_max_ms
                )
            })
        })
        .collect();
    Check {
        passed: over.is_empty(),
        text: if !limited {
            "late frames: not checked (the scenario sets no expect.late_frames)".to_owned()
        } else if over.is_empty() {
            "late frames of the app's own doing: within the limit in every segment that has one"
                .to_owned()
        } else {
            format!(
                "late frames of the app's own doing: over the limit in {} segment(s) \
                 (see FRAME PROFILE)",
                over.len()
            )
        },
        details: over,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dev_perf::report::SegmentSummary;

    fn segment(label: &str, late_own_frames: usize) -> SegmentSummary {
        SegmentSummary {
            label: label.to_owned(),
            seconds: 1.0,
            active_fps: 144.0,
            // Twice as many late frames in all: the rest were not the app's.
            late_frames: late_own_frames * 2,
            late_own_frames,
            late_tool_frames: 0,
            on_time_percent: 99.0,
            gap_p95_ms: 7.0,
            gap_max_ms: 30.0,
            texture_mb: 0.0,
            worst_slice: None,
        }
    }

    fn perf(segments: Vec<SegmentSummary>, unpaced_hz: Option<f32>) -> PerfSummary {
        PerfSummary {
            refresh_hz: 144.0,
            refresh_known: true,
            unpaced_hz,
            late_threshold_ms: 10.4,
            segments,
            worst_frames: Vec::new(),
        }
    }

    fn expect(toml: &str) -> Expect {
        toml::from_str(toml).unwrap()
    }

    #[test]
    fn limits_count_only_the_apps_own_late_frames_segment_by_segment() {
        let limits = expect("late_frames = 0\nlate_frames_in = { resize = 3 }");
        let run = |resize, steady, startup| {
            late_frames(
                &limits,
                &perf(
                    vec![
                        segment(BEFORE_FIRST_MARK, startup),
                        segment("resize", resize),
                        segment("steady", steady),
                    ],
                    None,
                ),
            )
        };

        // Startup is not a named segment: the default limit is not for it.
        assert!(run(3, 0, 50).passed);
        // One over its own limit; one over the default.
        let over = run(4, 0, 0);
        assert!(!over.passed);
        assert!(over.details[0].starts_with("resize: 4 late"));
        assert!(over.details[0].contains("8 late in all"));
        assert_eq!(run(0, 1, 0).details.len(), 1);
    }

    #[test]
    fn an_unpaced_run_cannot_pass_a_late_frame_limit_or_fail_without_one() {
        let unpaced = perf(vec![segment("steady", 0)], Some(1400.0));

        let limited = late_frames(&expect("late_frames = 5"), &unpaced);
        assert!(!limited.passed);
        assert!(limited.text.contains("cannot be judged"));
        assert!(late_frames(&expect(""), &unpaced).passed);
    }

    #[test]
    fn allowed_error_lines_do_not_count() {
        let kind = |message: &str, count| log_watch::Kind {
            is_error: true,
            target: "jellyrs::x".to_owned(),
            message: message.to_owned(),
            first_fields: String::new(),
            count,
        };
        let log = [kind("trailer: HTTP 403", 2), kind("disk full", 1)];

        assert!(!error_lines(&expect(""), &log).passed);
        let allowing = error_lines(&expect("allow_errors = ['HTTP 403']"), &log);
        assert!(!allowing.passed, "the other error still counts");
        assert_eq!(allowing.details.len(), 1);
        assert!(error_lines(&expect("errors = 1\nallow_errors = ['HTTP 403']"), &log).passed);
    }
}
