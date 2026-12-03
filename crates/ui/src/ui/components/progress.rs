//! Progress: how far along something is — a bar when that is known, a
//! spinner when it is not (Apple's two progress indicators), and a thin
//! sweeping bar for a wait of unknown length that sits in a line, along the
//! top of a list that is loading (Apple's indeterminate linear indicator).
//!
//! Neither is glass. The bar's fill glides to a new value rather than
//! jumping. The spinner turns for as long as it is on screen, which keeps
//! the app drawing frames — so show one only while something is really
//! happening. With motion switched off it is a still ring.

use std::f32::consts::TAU;

use eframe::egui::{
    self, Pos2, Rect, Response, Role, Sense, Shape, Stroke, Vec2, Widget, WidgetInfo,
};

use crate::ui::motion::{self, Policy, Preset};
use crate::ui::tokens::{color, progress};

/// What a [`Progress`] shows.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// A bar filled to a fraction, `0.0..=1.0`, in a track this wide.
    Bar { fraction: f32, width: f32 },
    /// A ring that turns, this many points across.
    Spinner { size: f32 },
    /// A thin track this wide with a part sweeping along it — the track
    /// itself drawn or not.
    Sweep { width: f32, track: bool },
}

/// A progress indicator. `ui.add(Progress::bar(download.fraction, "Download"))`
/// or `ui.add(Progress::spinner("Connecting"))`.
///
/// The label names it for accessibility and tests; it is not drawn.
#[must_use = "a Progress does nothing until it is added to a Ui"]
pub struct Progress<'a> {
    kind: Kind,
    label: &'a str,
}

impl<'a> Progress<'a> {
    /// A bar filled to `fraction` (`0.0..=1.0`).
    pub fn bar(fraction: f32, label: &'a str) -> Self {
        Self {
            kind: Kind::Bar {
                fraction: fraction.clamp(0.0, 1.0),
                width: progress::BAR_WIDTH,
            },
            label,
        }
    }

    /// A spinner, for a wait of unknown length.
    pub fn spinner(label: &'a str) -> Self {
        Self {
            kind: Kind::Spinner {
                size: progress::SPINNER,
            },
            label,
        }
    }

    /// A thin bar with a part sweeping along it, for a wait of unknown
    /// length — searching, loading a list.
    pub fn sweep(label: &'a str) -> Self {
        Self {
            kind: Kind::Sweep {
                width: progress::BAR_WIDTH,
                track: true,
            },
            label,
        }
    }

    /// A sweep with no track, only the moving part — for one laid along
    /// the edge of something, a light running along it (a sweep only).
    pub fn without_track(mut self) -> Self {
        if let Kind::Sweep { track, .. } = &mut self.kind {
            *track = false;
        }
        self
    }

    /// A bar's width (a spinner ignores it).
    pub fn width(mut self, width: f32) -> Self {
        if let Kind::Bar { width: current, .. } | Kind::Sweep { width: current, .. } =
            &mut self.kind
        {
            *current = width;
        }
        self
    }
}

/// How far round a spinner is, in turns (`0.0..1.0`), at `seconds`.
#[must_use]
fn turn(seconds: f64) -> f32 {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a fraction of a turn, between 0 and 1"
    )]
    let turns = (seconds / f64::from(progress::SPIN_SECONDS)).fract() as f32;
    turns
}

/// Where the sweeping part is along a track `width` wide at `seconds`:
/// its left and right edges, kept on the track (it slides in from the left
/// edge and out at the right).
#[must_use]
fn sweep_span(seconds: f64, width: f32) -> (f32, f32) {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a fraction of a sweep, between 0 and 1"
    )]
    let t = (seconds / f64::from(progress::SWEEP_SECONDS)).fract() as f32;
    let part = width * progress::SWEEP_PART;
    let left = -part + t * (width + part);
    (left.max(0.0), (left + part).min(width))
}

/// The points of an arc of a circle from `start` over `sweep` turns.
fn arc(centre: Pos2, radius: f32, start: f32, sweep: f32) -> Vec<Pos2> {
    const STEPS: u8 = 28;
    (0..=STEPS)
        .map(|step| {
            let angle = (start + sweep * f32::from(step) / f32::from(STEPS)) * TAU;
            centre + radius * Vec2::new(angle.cos(), angle.sin())
        })
        .collect()
}

impl Widget for Progress<'_> {
    fn ui(self, ui: &mut egui::Ui) -> Response {
        let enabled = ui.is_enabled();
        let label = self.label;
        match self.kind {
            Kind::Bar { fraction, width } => {
                let width = width
                    .min(ui.available_width())
                    .max(progress::BAR_HEIGHT * 4.0);
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::new(width, progress::BAR_HEIGHT), Sense::hover());
                response.widget_info(|| {
                    WidgetInfo::labeled(
                        Role::ProgressIndicator,
                        enabled,
                        format!("{label}: {:.0}%", fraction * 100.0),
                    )
                });
                // The fill glides to its new length.
                let shown = motion::animate(
                    ui.ctx(),
                    response.id.with("fraction"),
                    fraction,
                    Preset::Smooth,
                )
                .clamp(0.0, 1.0);
                if ui.is_rect_visible(rect) {
                    let radius = rect.height() * 0.5;
                    let painter = ui.painter();
                    painter.rect_filled(rect, radius, color::track());
                    // Never shorter than it is tall: a capsule cannot be.
                    let filled = (rect.width() * shown).max(rect.height());
                    if shown > 0.0 {
                        painter.rect_filled(
                            Rect::from_min_size(rect.min, Vec2::new(filled, rect.height())),
                            radius,
                            color::ACCENT,
                        );
                    }
                }
                response
            }
            Kind::Sweep { width, track } => {
                let width = width.min(ui.available_width()).max(1.0);
                let (rect, response) = ui
                    .allocate_exact_size(Vec2::new(width, progress::SWEEP_HEIGHT), Sense::hover());
                response
                    .widget_info(|| WidgetInfo::labeled(Role::ProgressIndicator, enabled, label));
                if ui.is_rect_visible(rect) {
                    let ctx = ui.ctx();
                    let radius = rect.height() * 0.5;
                    let painter = ui.painter();
                    if track {
                        painter.rect_filled(rect, radius, color::track());
                    }
                    // With motion off the part stands still in the middle,
                    // and asks for no frames.
                    let (left, right) = if motion::policy(ctx) == Policy::Off {
                        let part = width * progress::SWEEP_PART;
                        (f32::midpoint(width, -part), f32::midpoint(width, part))
                    } else {
                        ctx.request_repaint();
                        sweep_span(motion::now(ctx), width)
                    };
                    if right > left {
                        painter.rect_filled(
                            Rect::from_min_max(
                                rect.min + Vec2::new(left, 0.0),
                                egui::pos2(rect.left() + right, rect.bottom()),
                            ),
                            radius,
                            color::ACCENT,
                        );
                    }
                }
                response
            }
            Kind::Spinner { size } => {
                let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
                response
                    .widget_info(|| WidgetInfo::labeled(Role::ProgressIndicator, enabled, label));
                if ui.is_rect_visible(rect) {
                    let ctx = ui.ctx();
                    // With motion off it does not turn, and asks for no
                    // frames.
                    let start = if motion::policy(ctx) == Policy::Off {
                        -0.25
                    } else {
                        ctx.request_repaint();
                        turn(motion::now(ctx)) - 0.25
                    };
                    let radius = (size - progress::SPINNER_STROKE) * 0.5;
                    let painter = ui.painter();
                    painter.circle_stroke(
                        rect.center(),
                        radius,
                        Stroke::new(progress::SPINNER_STROKE, color::track()),
                    );
                    painter.add(Shape::line(
                        arc(rect.center(), radius, start, progress::SPINNER_SWEEP),
                        Stroke::new(progress::SPINNER_STROKE, color::primary()),
                    ));
                }
                response
            }
        }
    }
}
