//! The profiler's on-screen readout: the frame rate while the app is
//! actually drawing (or "idle" when it is asleep), recent hitches, and a
//! strip chart of the last few hundred frame gaps.

use std::time::Duration;

use eframe::egui::{self, Color32, Rect, Sense, pos2, vec2};

use super::{Perf, ms};

/// How far back the "late"/"worst" figures look.
const RECENT: Duration = Duration::from_secs(5);
/// Frames in the strip chart, one bar each.
const BARS: usize = 220;
const BAR_W: f32 = 1.0;
const CHART_H: f32 = 36.0;
/// The chart's full height, in refresh intervals — a bar reaching the top is
/// a frame that took this many times longer than it should have.
const CHART_INTERVALS: f32 = 4.0;

const TEXT: Color32 = Color32::from_gray(230);
const DIM: Color32 = Color32::from_gray(150);
const ON_TIME: Color32 = Color32::from_rgb(90, 200, 120);
const LATE: Color32 = Color32::from_rgb(240, 80, 70);
const IDLE: Color32 = Color32::from_gray(70);

/// Draws the readout; it can be dragged anywhere. Returns its new top-right
/// corner while it is being dragged.
pub(super) fn show(ctx: &egui::Context, perf: &Perf, with_graph: bool) -> Option<egui::Pos2> {
    let interval_ms = perf.refresh.interval_ms();
    let newest = perf.history.back().map_or(Duration::ZERO, |f| f.at);
    let recent = perf
        .history
        .iter()
        .rev()
        .take_while(|f| newest.saturating_sub(f.at) <= RECENT)
        .filter(|f| f.active);
    let (mut late, mut worst) = (0_u32, Duration::ZERO);
    for frame in recent {
        late += u32::from(frame.late);
        worst = worst.max(frame.gap);
    }

    let r = perf.readout;
    let corner = perf
        .overlay_at
        .unwrap_or_else(|| ctx.content_rect().right_top() + vec2(-8.0, 8.0));
    let shown = crate::ui::popup::area(egui::Id::unique("dev_perf_overlay"))
        .pivot(egui::Align2::RIGHT_TOP)
        // Placed from the profiler's own record every frame (so the dev
        // menu can put it back); a drag moves that record.
        .current_pos(corner)
        .order(egui::Order::Tooltip)
        .movable(true)
        .constrain(true)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_black_alpha(200))
                .corner_radius(6.0)
                .inner_margin(egui::Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let line = |ui: &mut egui::Ui, text: String, color: Color32| {
                        ui.label(
                            egui::RichText::new(text)
                                .monospace()
                                .color(color)
                                .size(12.0),
                        );
                    };
                    // Mostly asleep: a frame rate would be meaningless (and
                    // alarming — see the module doc), so say what it is.
                    if r.active_share < 0.5 {
                        line(ui, "idle (drawing on demand)".to_owned(), DIM);
                    } else {
                        let display = if perf.refresh.known() {
                            format!("{:.0} Hz display", 1000.0 / interval_ms)
                        } else {
                            "display rate not known yet".to_owned()
                        };
                        line(ui, format!("{:>5.1} fps   {display}", r.active_fps), TEXT);
                    }
                    line(
                        ui,
                        format!("late {late:>3} in 5s   worst {:>5.1} ms", ms(worst)),
                        if late == 0 { DIM } else { LATE },
                    );
                    // The graphics card's side: its time on a frame, and the
                    // frame's wait for it to start — high when something
                    // else (a game) keeps the GPU busy.
                    if let Some(gpu) = r.gpu {
                        line(
                            ui,
                            format!(
                                "gpu {:>4.1} ms (max {:>4.1})  wait {:>4.1} ms (max {:>4.1})",
                                gpu.busy_avg, gpu.busy_max, gpu.wait_avg, gpu.wait_max
                            ),
                            if gpu.wait_avg + gpu.busy_avg > interval_ms {
                                LATE
                            } else {
                                DIM
                            },
                        );
                    }
                    if r.video_fps > 0.0 {
                        line(
                            ui,
                            format!(
                                "video {:>4.1} fps   render {:.1} ms",
                                r.video_fps, r.render_avg_ms
                            ),
                            DIM,
                        );
                    }
                    if with_graph {
                        chart(ui, perf, interval_ms);
                    }
                });
        });
    let response = shown.response;
    if !response.dragged() {
        return None;
    }
    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
    // Kept on the window.
    let moved = corner + response.drag_delta();
    Some(moved.clamp(ctx.content_rect().min, ctx.content_rect().max))
}

/// One bar per frame, newest on the right: height is the gap to the next
/// frame in refresh intervals, green on time, red late, grey idle.
fn chart(ui: &mut egui::Ui, perf: &Perf, interval_ms: f32) {
    #[allow(
        clippy::cast_precision_loss,
        reason = "a bar count of a few hundred is exact in f32"
    )]
    let size = vec2(BARS as f32 * BAR_W, CHART_H);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter_at(rect);
    // A faint line at one refresh interval: where every active bar should end.
    let on_time_y = rect.bottom() - CHART_H / CHART_INTERVALS;
    painter.hline(
        rect.x_range(),
        on_time_y,
        egui::Stroke::new(1.0, Color32::from_white_alpha(40)),
    );
    let skip = perf.history.len().saturating_sub(BARS);
    for (i, frame) in perf.history.iter().skip(skip).enumerate() {
        let intervals = (ms(frame.gap) / interval_ms).min(CHART_INTERVALS);
        let height = (intervals / CHART_INTERVALS * CHART_H).max(1.0);
        #[allow(
            clippy::cast_precision_loss,
            reason = "a bar index of a few hundred is exact in f32"
        )]
        let x = rect.left() + i as f32 * BAR_W;
        let color = match (frame.active, frame.late) {
            (true, true) => LATE,
            (true, false) => ON_TIME,
            (false, _) => IDLE,
        };
        painter.rect_filled(
            Rect::from_min_max(
                pos2(x, rect.bottom() - height),
                pos2(x + BAR_W, rect.bottom()),
            ),
            0.0,
            color,
        );
    }
}
