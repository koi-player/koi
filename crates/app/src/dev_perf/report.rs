//! The profiler's JSON report: statistics over the frame history, overall
//! and per marked segment, and the worst frames with what they spent their
//! time on. Written to be read cold — by a person or by an agent that has
//! never seen this code — so it carries its own field descriptions.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::time::Duration;

use serde::Serialize;

use super::{Frame, LATE_FACTOR, Perf, Slice, ms};

/// How many of the slowest active frames the report lists individually.
const WORST_FRAMES: usize = 40;

const GUIDE: &[(&str, &str)] = &[
    (
        "model",
        "The app draws only when something asks (animation, video, input), paced to the display by vsync. \
         An 'active' frame is one the previous frame asked for immediately: its gap should be one refresh \
         interval. 'Idle' frames just mean the app was asleep; their long gaps are not lag.",
    ),
    (
        "gap_ms",
        "Time from a frame beginning to the next frame beginning. Includes waiting for vsync, so it is never all work.",
    ),
    (
        "late",
        "An active frame whose gap exceeded late_threshold_ms: a visible hitch. These are what to fix.",
    ),
    (
        "ui_ms",
        "Time inside App::ui (building the interface). egui's tessellation/painting and the buffer swap happen after it.",
    ),
    (
        "gpu_ms",
        "The graphics card's time on the frame: from its first drawing reaching the GPU to its last (OpenGL timestamp queries). \
         Includes anything else's GPU work that cut in while it ran.",
    ),
    (
        "gpu_wait_ms",
        "How long the frame waited, after the app handed it over, for the GPU to start on it: queued behind other programs' \
         work. High with a game running; near zero otherwise.",
    ),
    (
        "slices",
        "Named UI-thread time recorded with dev_perf::scope/add during the frame, e.g. mpv_render (mpv's render call), \
         ui_screen (the current screen's layout and logic), mpv_init (creating the player, once, at startup), mpv_update (mpv's per-frame housekeeping call), \
         egui_pre_paint (egui's own work between App::ui returning and painting: tessellation plus uploading new textures and font glyphs), \
         and the dev tooling's own: screenshot (a GL readback), perf_dump (building this report) and scenario (the scenario runner's per-frame step). \
         Slices can nest, so do not add them up. \
         Whatever no slice covers is egui painting, the swap, or the OS.",
    ),
    (
        "unpaced_hz",
        "Present only when something is wrong with the run: a stretch of frames came at this rate, faster than any display refreshes, \
         so vsync was not pacing the app (the compositor decides; seen to come and go on the dev machine with nothing of ours changed). \
         refresh_hz_estimate, late and on_time_percent are then meaningless: rerun rather than read them.",
    ),
    (
        "work_ms",
        "All the UI-thread work the profiler measured in the frame: App::ui plus every slice recorded after it (egui's pre-paint step and the \n         paint callbacks, mpv's render among them). gap_ms minus work_ms is egui's own painting, the buffer swap with its wait for vsync, \n         and time the thread was not running at all.",
    ),
    (
        "late_own_frames",
        "Late frames whose work_ms was over the 4 ms budget (ADR-0006) and that carried no tooling slice: the app's own doing, \n         and what a scenario's late-frame limits count. The other late frames (late_frames - late_own_frames - late_tool_frames) spent \n         their time outside the app's measured code: the compositor, a GPU busy with something else, the OS. Many of those means \n         the machine was busy during the run, not that the app is slow.",
    ),
    (
        "late_tool_frames",
        "Late frames that carried a screenshot or perf_dump slice: the hitch was (at least partly) the tooling's own work, \
         so a scenario does not count them against a late-frame limit. They are included in late_frames.",
    ),
    (
        "texture_kb / texture_mb",
        "Pixel data handed to egui as new textures in that frame / segment. egui uploads it to the GPU during egui_pre_paint, on the UI thread.",
    ),
    (
        "active_fps",
        "Active frames divided by the time they covered — the frame rate while the app was trying to draw. \
         Compare it with refresh_hz_estimate. Plain 'fps' also counts idle time and is only there for reference.",
    ),
    (
        "refresh_hz_estimate",
        "Inferred from the best average gap over a run of consecutive active frames (vsync caps that at the display rate). \
         Set JELLYRS_DEV_REFRESH_HZ to override if it looks wrong; refresh_known=false means too few frames were seen and 60Hz was assumed.",
    ),
];

#[derive(Serialize)]
struct Report<'a> {
    guide: BTreeMap<&'static str, &'static str>,
    refresh_hz_estimate: f32,
    refresh_known: bool,
    /// Set when frames came faster than any display refreshes: see the guide.
    #[serde(skip_serializing_if = "Option::is_none")]
    unpaced_hz: Option<f32>,
    late_threshold_ms: f32,
    history_capacity_frames: usize,
    /// True when older frames had already been dropped to make room.
    history_truncated: bool,
    overall: Stats,
    segments: Vec<Segment<'a>>,
    worst_frames: Vec<FrameOut<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    frames: Option<Vec<FrameOut<'a>>>,
}

#[derive(Serialize)]
struct Segment<'a> {
    label: &'a str,
    #[serde(flatten)]
    stats: Stats,
}

#[derive(Serialize, Default)]
struct Stats {
    frames: usize,
    seconds: f32,
    fps: f32,
    active_frames: usize,
    active_fps: f32,
    late_frames: usize,
    late_own_frames: usize,
    late_tool_frames: usize,
    /// Texture data handed to egui for upload, in megabytes.
    texture_mb: f32,
    /// Share of active frames that arrived on time, in percent.
    on_time_percent: f32,
    active_gap_ms: Percentiles,
    ui_ms: Percentiles,
    /// The GPU's side of the frames it answered for (`gpu`).
    gpu_ms: Percentiles,
    gpu_wait_ms: Percentiles,
    slices: Vec<SliceStats>,
}

#[derive(Serialize, Default)]
struct Percentiles {
    p50: f32,
    p95: f32,
    p99: f32,
    max: f32,
}

#[derive(Serialize)]
struct SliceStats {
    name: &'static str,
    calls: u32,
    total_ms: f32,
    avg_ms: f32,
    max_ms: f32,
}

#[derive(Serialize)]
struct FrameOut<'a> {
    seq: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    segment: Option<&'a str>,
    at_ms: f32,
    unix_ms: u64,
    gap_ms: f32,
    ui_ms: f32,
    work_ms: f32,
    /// The GPU's time on the frame, and the frame's wait for it to start,
    /// once it has answered (see `dev_perf::gpu`).
    #[serde(skip_serializing_if = "Option::is_none")]
    gpu_ms: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gpu_wait_ms: Option<f32>,
    active: bool,
    late: bool,
    texture_kb: u64,
    slices: Vec<SliceOut>,
}

#[derive(Serialize)]
struct SliceOut {
    name: &'static str,
    ms: f32,
    calls: u32,
}

fn percentiles(mut values: Vec<f32>) -> Percentiles {
    if values.is_empty() {
        return Percentiles::default();
    }
    values.sort_by(f32::total_cmp);
    let at = |q: usize| values[(values.len() * q / 100).min(values.len() - 1)];
    Percentiles {
        p50: at(50),
        p95: at(95),
        p99: at(99),
        max: values[values.len() - 1],
    }
}

#[allow(
    clippy::cast_precision_loss,
    reason = "frame and call counts are far below f32's exact-integer range"
)]
fn stats<'a>(frames: impl Iterator<Item = &'a Frame> + Clone) -> Stats {
    let count = frames.clone().count();
    if count == 0 {
        return Stats::default();
    }
    let total: Duration = frames.clone().map(|f| f.gap).sum();
    let active: Vec<&Frame> = frames.clone().filter(|f| f.active).collect();
    let active_time: Duration = active.iter().map(|f| f.gap).sum();
    let late = active.iter().filter(|f| f.late).count();
    let late_tool = active.iter().filter(|f| f.late && is_tool(f)).count();
    let late_own = active
        .iter()
        .filter(|f| f.late && !is_tool(f) && f.over_budget())
        .count();

    let mut by_name: Vec<Slice> = Vec::new();
    for slice in frames.clone().flat_map(|f| f.slices.iter()) {
        if let Some(sum) = by_name.iter_mut().find(|s| s.name == slice.name) {
            sum.total += slice.total;
            sum.max = sum.max.max(slice.max);
            sum.calls += slice.calls;
        } else {
            by_name.push(*slice);
        }
    }
    by_name.sort_by_key(|slice| std::cmp::Reverse(slice.total));

    Stats {
        frames: count,
        seconds: total.as_secs_f32(),
        fps: count as f32 / total.as_secs_f32().max(f32::EPSILON),
        active_frames: active.len(),
        active_fps: if active_time.is_zero() {
            0.0
        } else {
            active.len() as f32 / active_time.as_secs_f32()
        },
        late_frames: late,
        late_own_frames: late_own,
        late_tool_frames: late_tool,
        texture_mb: frames.clone().map(|f| f.texture_bytes).sum::<u64>() as f32 / (1024.0 * 1024.0),
        on_time_percent: if active.is_empty() {
            100.0
        } else {
            100.0 * (active.len() - late) as f32 / active.len() as f32
        },
        active_gap_ms: percentiles(active.iter().map(|f| ms(f.gap)).collect()),
        gpu_ms: percentiles(frames.clone().filter_map(|f| f.gpu.map(ms)).collect()),
        gpu_wait_ms: percentiles(frames.clone().filter_map(|f| f.gpu_wait.map(ms)).collect()),
        ui_ms: percentiles(frames.map(|f| ms(f.ui)).collect()),
        slices: by_name
            .iter()
            .map(|s| SliceStats {
                name: s.name,
                calls: s.calls,
                total_ms: ms(s.total),
                avg_ms: ms(s.total) / s.calls.max(1) as f32,
                max_ms: ms(s.max),
            })
            .collect(),
    }
}

fn frame_out<'a>(frame: &Frame, segment: Option<&'a str>) -> FrameOut<'a> {
    FrameOut {
        seq: frame.seq,
        segment,
        at_ms: ms(frame.at),
        unix_ms: frame.unix_ms,
        gap_ms: ms(frame.gap),
        ui_ms: ms(frame.ui),
        work_ms: ms(frame.work),
        gpu_ms: frame.gpu.map(ms),
        gpu_wait_ms: frame.gpu_wait.map(ms),
        active: frame.active,
        late: frame.late,
        texture_kb: frame.texture_bytes / 1024,
        slices: frame
            .slices
            .iter()
            .map(|s| SliceOut {
                name: s.name,
                ms: ms(s.total),
                calls: s.calls,
            })
            .collect(),
    }
}

/// `"mpv_render=29.8ms library=1.2ms"`, biggest first — for the `jank:` log
/// line. `"-"` when the frame recorded none (the time went to egui's own
/// painting, the swap, or the OS).
pub(super) fn describe_slices(slices: &[Slice]) -> String {
    let mut sorted: Vec<&Slice> = slices.iter().collect();
    sorted.sort_by_key(|slice| std::cmp::Reverse(slice.total));
    let mut out = String::new();
    for slice in sorted {
        if !out.is_empty() {
            out.push(' ');
        }
        let _ = write!(out, "{}={:.1}ms", slice.name, ms(slice.total));
    }
    if out.is_empty() {
        out.push('-');
    }
    out
}

/// The slices that are the dev tooling's own heavy work rather than the
/// app's. (`scenario`, the runner's per-frame step, is not among them: it is
/// microseconds, and a frame is not excused for carrying it.)
const TOOL_SLICES: [&str; 2] = ["screenshot", "perf_dump"];

/// Whether `frame` carried tooling work — see `late_tool_frames` in [`GUIDE`].
fn is_tool(frame: &Frame) -> bool {
    frame.slices.iter().any(|s| TOOL_SLICES.contains(&s.name))
}

/// What the frames before the first mark are reported as, when there are
/// marks at all — startup, typically.
pub(crate) const BEFORE_FIRST_MARK: &str = "(before first mark)";

/// Every segment as `(label, first frame, one past its last frame)`: the
/// frames before the first mark (when there are marks, and such frames),
/// then one per mark.
fn segment_ranges(perf: &Perf) -> Vec<(&str, u64, u64)> {
    let first_mark = perf.marks.first().map_or(u64::MAX, |m| m.seq);
    let unmarked = (!perf.marks.is_empty() && perf.history.iter().any(|f| f.seq < first_mark))
        .then_some((BEFORE_FIRST_MARK, 0, first_mark));
    unmarked
        .into_iter()
        .chain(perf.marks.iter().enumerate().map(|(i, mark)| {
            let end = perf.marks.get(i + 1).map_or(u64::MAX, |next| next.seq);
            (mark.label.as_str(), mark.seq, end)
        }))
        .collect()
}

fn segment_of(perf: &Perf, seq: u64) -> Option<&str> {
    perf.marks
        .iter()
        .rev()
        .find(|m| m.seq <= seq)
        .map(|m| m.label.as_str())
}

fn worst_frames(perf: &Perf, count: usize) -> Vec<&Frame> {
    let mut worst: Vec<&Frame> = perf.history.iter().filter(|f| f.active).collect();
    worst.sort_by_key(|frame| std::cmp::Reverse(frame.gap));
    worst.truncate(count);
    worst
}

/// The report's headline figures as plain data — what the scenario runner
/// prints in its text summary and checks its late-frame limits against.
#[derive(Debug)]
pub(crate) struct Summary {
    pub(crate) refresh_hz: f32,
    pub(crate) refresh_known: bool,
    /// `Some(rate)` when frames were not being paced by a display (see
    /// `dev_perf::UNPACED_ABOVE_HZ`): no frame-timing figure here means
    /// anything then.
    pub(crate) unpaced_hz: Option<f32>,
    pub(crate) late_threshold_ms: f32,
    pub(crate) segments: Vec<SegmentSummary>,
    /// The slowest active frames, slowest first.
    pub(crate) worst_frames: Vec<WorstFrame>,
}

#[derive(Debug)]
pub(crate) struct SegmentSummary {
    pub(crate) label: String,
    pub(crate) seconds: f32,
    pub(crate) active_fps: f32,
    pub(crate) late_frames: usize,
    /// How many of `late_frames` were the app's own doing: over the work
    /// budget, and not carrying tooling work. Limits apply to these.
    pub(crate) late_own_frames: usize,
    /// How many of `late_frames` carried the tooling's own work.
    pub(crate) late_tool_frames: usize,
    pub(crate) on_time_percent: f32,
    pub(crate) gap_p95_ms: f32,
    pub(crate) gap_max_ms: f32,
    pub(crate) texture_mb: f32,
    /// The slice with the longest single call, tooling aside.
    pub(crate) worst_slice: Option<(&'static str, f32)>,
}

#[derive(Debug)]
pub(crate) struct WorstFrame {
    pub(crate) segment: Option<String>,
    pub(crate) gap_ms: f32,
    pub(crate) work_ms: f32,
    pub(crate) texture_kb: u64,
    /// `"mpv_render=29.8ms ui_screen=1.2ms"`, or `"-"`.
    pub(crate) slices: String,
}

/// How many of the worst frames the text summary lists.
const SUMMARY_WORST_FRAMES: usize = 10;

pub(super) fn summary(perf: &Perf) -> Summary {
    let interval_ms = perf.refresh.interval_ms();
    let segments = segment_ranges(perf)
        .into_iter()
        .map(|(label, start, end)| {
            let s = stats(
                perf.history
                    .iter()
                    .filter(|f| f.seq >= start && f.seq < end),
            );
            SegmentSummary {
                label: label.to_owned(),
                seconds: s.seconds,
                active_fps: s.active_fps,
                late_frames: s.late_frames,
                late_own_frames: s.late_own_frames,
                late_tool_frames: s.late_tool_frames,
                on_time_percent: s.on_time_percent,
                gap_p95_ms: s.active_gap_ms.p95,
                gap_max_ms: s.active_gap_ms.max,
                texture_mb: s.texture_mb,
                worst_slice: s
                    .slices
                    .iter()
                    .filter(|slice| !TOOL_SLICES.contains(&slice.name))
                    .max_by(|a, b| a.max_ms.total_cmp(&b.max_ms))
                    .map(|slice| (slice.name, slice.max_ms)),
            }
        })
        .collect();
    Summary {
        refresh_hz: 1000.0 / interval_ms,
        refresh_known: perf.refresh.known(),
        unpaced_hz: perf.refresh.unpaced_hz(),
        late_threshold_ms: interval_ms * LATE_FACTOR,
        segments,
        worst_frames: worst_frames(perf, SUMMARY_WORST_FRAMES)
            .into_iter()
            .map(|frame| WorstFrame {
                segment: segment_of(perf, frame.seq).map(str::to_owned),
                gap_ms: ms(frame.gap),
                work_ms: ms(frame.work),
                texture_kb: frame.texture_bytes / 1024,
                slices: describe_slices(&frame.slices),
            })
            .collect(),
    }
}

/// The full report as pretty-printed JSON. Building it borrows the history,
/// so it happens on the caller's (the UI) thread; putting it on disk is the
/// caller's to hand to another one.
pub(super) fn json(perf: &Perf, full: bool) -> std::io::Result<Vec<u8>> {
    let history = &perf.history;
    let first_seq = history.front().map_or(perf.next_seq, |f| f.seq);
    let segment_of = |seq: u64| segment_of(perf, seq);
    let segments = segment_ranges(perf)
        .into_iter()
        .map(|(label, start, end)| Segment {
            label,
            stats: stats(history.iter().filter(|f| f.seq >= start && f.seq < end)),
        })
        .collect();
    let worst = worst_frames(perf, WORST_FRAMES);

    let interval_ms = perf.refresh.interval_ms();
    let report = Report {
        guide: GUIDE.iter().copied().collect(),
        refresh_hz_estimate: 1000.0 / interval_ms,
        refresh_known: perf.refresh.known(),
        unpaced_hz: perf.refresh.unpaced_hz(),
        late_threshold_ms: interval_ms * LATE_FACTOR,
        history_capacity_frames: super::HISTORY_CAP,
        history_truncated: first_seq > 0 && history.len() == super::HISTORY_CAP,
        overall: stats(history.iter()),
        segments,
        worst_frames: worst
            .into_iter()
            .map(|f| frame_out(f, segment_of(f.seq)))
            .collect(),
        frames: full.then(|| {
            history
                .iter()
                .map(|f| frame_out(f, segment_of(f.seq)))
                .collect()
        }),
    };
    serde_json::to_vec_pretty(&report).map_err(std::io::Error::other)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(seq: u64, gap_ms: u64, active: bool, late: bool) -> Frame {
        Frame {
            seq,
            at: Duration::from_millis(seq * 7),
            unix_ms: 0,
            gap: Duration::from_millis(gap_ms),
            ui: Duration::from_millis(1),
            work: Duration::from_millis(if late { 20 } else { 1 }),
            active,
            late,
            texture_bytes: 0,
            slices: vec![Slice {
                name: "work",
                total: Duration::from_millis(2),
                max: Duration::from_millis(2),
                calls: 1,
            }],
            gpu: None,
            gpu_wait: None,
        }
    }

    #[test]
    fn idle_time_does_not_drag_the_active_frame_rate_down() {
        // 9 on-time frames, 1 late one, then the app sleeps for a second.
        let mut frames: Vec<Frame> = (0..9).map(|i| frame(i, 10, true, false)).collect();
        frames.push(frame(9, 30, true, true));
        frames.push(frame(10, 1000, false, false));

        let s = stats(frames.iter());

        assert_eq!((s.frames, s.active_frames, s.late_frames), (11, 10, 1));
        assert_eq!(
            s.late_own_frames, 1,
            "20ms of measured work: the app's doing"
        );
        assert!(
            (s.active_fps - 10.0 / 0.120).abs() < 0.1,
            "{}",
            s.active_fps
        );
        assert!(s.fps < 10.0, "plain fps counts the sleep: {}", s.fps);
        assert!((s.on_time_percent - 90.0).abs() < 0.01);
        assert!((s.active_gap_ms.max - 30.0).abs() < 0.01);
        assert_eq!(s.slices[0].calls, 11);
    }

    #[test]
    fn slices_are_described_biggest_first() {
        let slices = [
            Slice {
                name: "small",
                total: Duration::from_millis(1),
                max: Duration::from_millis(1),
                calls: 1,
            },
            Slice {
                name: "big",
                total: Duration::from_millis(30),
                max: Duration::from_millis(30),
                calls: 1,
            },
        ];
        assert_eq!(describe_slices(&slices), "big=30.0ms small=1.0ms");
        assert_eq!(describe_slices(&[]), "-");
    }
}
