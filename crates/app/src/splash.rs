//! Splash: what the window shows while the app starts.
//!
//! A piece of fully clear glass floats over slow, coloured light and keeps
//! changing shape — a circle, a rounded square, a capsule lying down, one
//! standing up, a soft blob — for as long as the app is loading. When the
//! app is ready the glass opens until it covers the whole window, and the
//! splash fades to the app's first screen. (The owner's idea, 2026-11-25.)
//!
//! Every one of those shapes is the glass shader's one shape, a rounded box,
//! at a different width, height and corner. What makes it look liquid is
//! that the three travel on their own springs and so never arrive together.
//! Clear glass can only be seen by what it bends, which is what the light
//! behind it is for.
//!
//! "Loading" is the caller's to say: the splash stays until it is told the
//! app is ready, and never less than [`splash::MIN`] seconds, so that a
//! fast start still shows it.
//!
//! Motion policy: under *reduced* nothing moves — a still circle, then a
//! cross-fade to the app; under *off* there is no splash at all.
//!
//! `JELLYRS_SPLASH=off` skips it (the dev scripts set this); `=hold` keeps
//! it loading for ever, for looking at it. In a dev build F4 shows it and
//! sends it away.

use eframe::egui::{
    self, Align2, Area, Color32, Id, Mesh, Order, Painter, Pos2, Rect, Sense, Stroke, StrokeKind,
    Vec2,
};

use crate::ui::label;
use crate::ui::material::{Glass, Liquid};
use crate::ui::motion::{self, Policy, Preset};
use crate::ui::state::Interaction;
use crate::ui::tokens::{color, liquid, splash, text};

/// The app's name, as the splash shows it. Temporary — the owner asked for
/// a working name on 2026-11-25. *Aurelia* is the moon jellyfish: a jelly
/// that is as good as clear glass.
pub(crate) const NAME: &str = "Aurelia";

/// Where the splash is in its life.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    /// The glass is changing shape; the app is not ready, or the splash has
    /// not been up for long enough yet.
    Loading,
    /// The glass is opening to cover the window, since this moment.
    Opening { since: f64 },
    /// The glass covers the window and the splash is fading to the app.
    Leaving,
    /// Gone: nothing is drawn and nothing is asked of the app.
    Done,
}

/// The splash screen. Make one when the app starts and [`show`](Self::show)
/// it at the end of every frame until it is [`done`](Self::done).
#[derive(Debug)]
pub(crate) struct Splash {
    phase: Phase,
    /// When it was first shown, on the motion clock.
    started: Option<f64>,
    /// Kept up whatever the app says: `JELLYRS_SPLASH=hold`, or brought
    /// back by hand to be looked at.
    hold: bool,
    /// Sent away by hand: it goes now, whether or not the app is ready or
    /// its least time is up.
    dismissed: bool,
}

impl Splash {
    /// The splash for this start of the app.
    pub(crate) fn new() -> Self {
        let setting = std::env::var("JELLYRS_SPLASH").unwrap_or_default();
        Self {
            phase: if setting == "off" {
                Phase::Done
            } else {
                Phase::Loading
            },
            started: None,
            hold: setting == "hold",
            dismissed: false,
        }
    }

    /// Shows the splash or sends it away — for looking at it (F4 in a dev
    /// build). Over, it comes back from its start and stays, changing
    /// shape, until this is called again; showing, it opens over the
    /// window and fades to the app at once.
    #[cfg(debug_assertions)]
    pub(crate) fn toggle(&mut self) {
        if self.done() {
            *self = Self {
                phase: Phase::Loading,
                started: None,
                hold: true,
                dismissed: false,
            };
        } else {
            self.dismissed = true;
        }
    }

    /// Whether the splash is over.
    pub(crate) fn done(&self) -> bool {
        self.phase == Phase::Done
    }

    /// Draws the splash over the whole window, above everything else, and
    /// moves it along. `ready` is whether the app has what it needs to show
    /// its first screen.
    pub(crate) fn show(&mut self, ctx: &egui::Context, ready: bool) {
        if self.done() {
            return;
        }
        let policy = motion::policy(ctx);
        if policy == Policy::Off {
            self.phase = Phase::Done;
            return;
        }
        let moving = policy == Policy::Full;
        let now = motion::now(ctx);
        let started = *self.started.get_or_insert(now);
        let elapsed = seconds(now - started);
        self.advance(now, elapsed, ready, moving);

        // A replayed splash is a new one: its animations start afresh.
        let id = Id::unique("jellyrs.splash").with(started.to_bits());
        let leaving = self.phase == Phase::Leaving;
        let fade = motion::animate(
            ctx,
            id.with("fade"),
            if leaving { 0.0 } else { 1.0 },
            Preset::Fade,
        );
        if leaving && fade <= 0.01 {
            self.phase = Phase::Done;
            return;
        }

        let scene = Scene {
            id,
            elapsed,
            moving,
            loading: self.phase == Phase::Loading,
        };
        let screen = ctx.content_rect();
        let _ = Area::new(id.with("area"))
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                ui.set_clip_rect(screen);
                // Nothing under the splash can be pressed through it.
                let _ = ui.allocate_rect(screen, Sense::click_and_drag());
                ui.set_opacity(fade);
                scene.paint(ui, screen);
            });

        // The light drifts and the shapes change by the clock, not by any
        // input: keep the frames coming while that is so. With nothing
        // moving, look in now and then for the app becoming ready.
        if moving {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    /// Moves from loading to opening once the app is ready and the splash
    /// has been up for long enough, and from opening to leaving once the
    /// glass has had time to cover the window.
    fn advance(&mut self, now: f64, elapsed: f32, ready: bool, moving: bool) {
        let due = ready && !self.hold && elapsed >= splash::MIN;
        if self.phase == Phase::Loading && (due || self.dismissed) {
            // With nothing allowed to move there is no opening: straight to
            // the cross-fade.
            self.phase = if moving {
                Phase::Opening { since: now }
            } else {
                Phase::Leaving
            };
        }
        if let Phase::Opening { since } = self.phase
            && seconds(now - since) >= splash::OPEN
        {
            self.phase = Phase::Leaving;
        }
    }
}

/// One frame of the splash to draw.
struct Scene {
    id: Id,
    /// Seconds since the splash appeared.
    elapsed: f32,
    /// Whether anything may move (the full motion policy).
    moving: bool,
    /// Whether the glass is still changing shape, not yet opening.
    loading: bool,
}

impl Scene {
    /// The lights, the name, and over them the glass.
    fn paint(&self, ui: &mut egui::Ui, screen: Rect) {
        let ctx = ui.ctx().clone();
        let id = self.id;
        let drift = if self.moving { self.elapsed } else { 0.0 };
        backdrop(ui.painter(), screen, drift);

        let arrive = motion::presence(&ctx, id.with("arrive"), true, Preset::Bouncy);
        let named = motion::animate(
            &ctx,
            id.with("name"),
            if self.loading { 1.0 } else { 0.0 },
            Preset::FadeQuick,
        );
        // Under the glass, so the glass bends it as it opens over it.
        let _ = label::draw(
            ui.painter(),
            screen.center() + Vec2::new(0.0, splash::NAME_BELOW),
            Align2::CENTER_CENTER,
            NAME,
            text::title(),
            color::TEXT.gamma_multiply(named * arrive.opacity),
        );

        let (target, preset) = if self.loading {
            (shape_at(drift), Preset::Bouncy)
        } else {
            (cover(screen), Preset::Expand)
        };
        let mut size = Vec2::new(
            motion::animate(&ctx, id.with("w"), target.0, preset),
            motion::animate(&ctx, id.with("h"), target.1, preset),
        );
        let corner = motion::animate(&ctx, id.with("r"), target.2, preset);
        if self.moving {
            size = breathe(size, self.elapsed);
        }
        // Arriving, it comes up to size as its lensing comes up.
        let grown = splash::ARRIVE_SCALE + (1.0 - splash::ARRIVE_SCALE) * arrive.progress;
        let rect = Rect::from_center_size(screen.center(), size * grown.max(0.0));
        // Room for the largest it will be, so its texture is made once for
        // the shapes and once for the opening — not at every step between.
        let room = if self.loading {
            Vec2::splat(splash::ROOM)
        } else {
            let (width, height, _) = cover(screen);
            Vec2::new(width, height)
        };
        let body = Liquid::new(Glass::Clear)
            .radius(corner.max(0.0))
            .lens(splash::MAGNIFY)
            .shadow(splash::SHADOW)
            .appear(arrive.progress)
            .opacity(arrive.opacity)
            .room(room)
            .paint(ui, id.with("glass"), rect, &Interaction::rest());
        // The bright edge that makes a clear lens read as glass.
        ui.painter().rect_stroke(
            body.rect,
            body.radius,
            Stroke::new(
                1.0,
                Color32::WHITE.gamma_multiply(liquid::LENS_RIM * arrive.progress.clamp(0.0, 1.0)),
            ),
            StrokeKind::Inside,
        );
    }
}

/// A length of time on the motion clock, as the `f32` seconds animation
/// maths uses.
#[allow(
    clippy::cast_possible_truncation,
    reason = "seconds since the splash appeared: small"
)]
fn seconds(span: f64) -> f32 {
    span as f32
}

/// The shape the glass is making for `elapsed` seconds into loading: its
/// width, height and corner.
#[must_use]
fn shape_at(elapsed: f32) -> (f32, f32, f32) {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "floored and clamped to 0.0 or above; a step count"
    )]
    let step = (elapsed.max(0.0) / splash::STEP).floor() as usize;
    splash::SHAPES[step % splash::SHAPES.len()]
}

/// The shape that covers `screen` whole: the window's own shape, larger on
/// every side, so its four edges leave the window together. (Not a circle:
/// a lens bends light in a band as wide as half its corner, and a circle
/// big enough to cover a window would bend most of what it showed.)
#[must_use]
fn cover(screen: Rect) -> (f32, f32, f32) {
    let size = screen.size() + Vec2::splat(2.0 * splash::OVER);
    (size.x, size.y, splash::COVER_CORNER)
}

/// `size`, swelling and settling a little as a held drop of liquid does —
/// its width and its height out of step.
#[must_use]
fn breathe(size: Vec2, elapsed: f32) -> Vec2 {
    Vec2::new(
        size.x * (1.0 + splash::BREATHE * (elapsed * 2.3).sin()),
        size.y * (1.0 + splash::BREATHE * (elapsed * 1.9 + 1.3).sin()),
    )
}

/// The dark behind the splash, and the soft lights drifting in it — what
/// the glass has to bend.
fn backdrop(painter: &Painter, screen: Rect, elapsed: f32) {
    painter.rect_filled(screen, 0.0, splash::BACKGROUND);
    let reach = screen.width().min(screen.height());
    for light in &splash::LIGHTS {
        let angle = elapsed * light.speed + light.phase;
        let centre = screen.center()
            + Vec2::new(
                angle.cos() * light.orbit.0 * reach,
                (angle * 0.8).sin() * light.orbit.1 * reach,
            );
        glow(painter, centre, light.radius * reach, light.colour, 48);
    }
    // The small ones: spread by the golden angle so they never line up,
    // each at its own distance, size and pace.
    for mote in 0..splash::MOTES {
        let n = f32::from(mote);
        let part = |salt: f32| (n * salt).fract();
        let (near, far) = splash::MOTE_REACH;
        let (small, large) = splash::MOTE_RADIUS;
        let angle = n * 2.399_963 + elapsed * splash::MOTE_SPEED * (0.6 + part(0.37));
        let away = (near + (far - near) * part(0.618_034)) * reach;
        let centre = screen.center() + Vec2::new(angle.cos() * away * 1.5, angle.sin() * away);
        let radius = (small + (large - small) * part(0.754_877)) * reach;
        glow(painter, centre, radius, splash::MOTE_COLOUR, 20);
    }
}

/// One soft light: brightest at `centre`, gone at `radius`.
fn glow(painter: &Painter, centre: Pos2, radius: f32, colour: Color32, spokes: u32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(centre, colour);
    // Two rings: a straight fade from the middle to the edge shows as a
    // cone with a point; a bend half-way out makes it a soft falloff.
    let half = colour.gamma_multiply(splash::LIGHT_HALFWAY);
    for spoke in 0..spokes {
        #[allow(clippy::cast_precision_loss, reason = "a few dozen spokes")]
        let angle = std::f32::consts::TAU * spoke as f32 / spokes as f32;
        let out = Vec2::new(angle.cos(), angle.sin()) * radius;
        mesh.colored_vertex(centre + out * 0.5, half);
        mesh.colored_vertex(centre + out, Color32::TRANSPARENT);
    }
    for spoke in 0..spokes {
        let next = (spoke + 1) % spokes;
        let (inner, outer) = (1 + 2 * spoke, 2 + 2 * spoke);
        let (next_inner, next_outer) = (1 + 2 * next, 2 + 2 * next);
        mesh.add_triangle(0, inner, next_inner);
        mesh.add_triangle(inner, outer, next_outer);
        mesh.add_triangle(inner, next_outer, next_inner);
    }
    painter.add(mesh);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::testing::Stage;
    use eframe::egui::pos2;

    fn splash() -> Splash {
        Splash {
            phase: Phase::Loading,
            started: None,
            hold: false,
            dismissed: false,
        }
    }

    /// The dev key: it brings a finished splash back and keeps it up, and
    /// pressed again sends it away without waiting for anything.
    #[test]
    fn toggling_brings_it_back_to_stay_and_then_sends_it_away() {
        let mut stage = Stage::new();
        let mut it = splash();
        it.phase = Phase::Done;
        it.toggle();
        // The app is ready all along; it stays regardless.
        for _ in 0..300 {
            stage.frame(vec![], |ui| it.show(ui.ctx(), true));
        }
        assert_eq!(it.phase, Phase::Loading);
        assert_eq!(stage.glass.len(), 1);

        it.toggle();
        stage.frame(vec![], |ui| it.show(ui.ctx(), false));
        assert!(matches!(it.phase, Phase::Opening { .. }), "{:?}", it.phase);
        let mut frames = 0;
        while !it.done() {
            stage.frame(vec![], |ui| it.show(ui.ctx(), false));
            frames += 1;
            assert!(frames < 300, "the splash never left");
        }
    }

    #[test]
    fn the_glass_goes_through_every_shape_and_starts_over() {
        let count = splash::SHAPES.len();
        for step in 0..count * 2 {
            #[allow(clippy::cast_precision_loss, reason = "a handful of steps")]
            let elapsed = (step as f32 + 0.5) * splash::STEP;
            assert_eq!(shape_at(elapsed), splash::SHAPES[step % count]);
        }
        assert_eq!(shape_at(-3.0), splash::SHAPES[0], "before it began");
    }

    #[test]
    fn the_cover_reaches_past_the_windows_corners() {
        let screen = Rect::from_min_size(pos2(0.0, 0.0), Vec2::new(600.0, 400.0));
        let (width, height, corner) = cover(screen);
        // The window's corner is where the rounded corner cuts in the most.
        // It has to be inside the glass by more than the band along the
        // edge that bends light, so none of that band is on screen.
        let corner_centre = Vec2::new(width, height) * 0.5 - Vec2::splat(corner);
        let window_corner = screen.size() * 0.5;
        let inside_by = corner - (window_corner - corner_centre).length();
        assert!(inside_by > corner * liquid::LENS_BEVEL, "{inside_by}");
    }

    #[test]
    fn it_stays_while_the_app_loads_and_goes_once_it_is_ready() {
        let mut stage = Stage::new();
        let mut it = splash();
        // Five seconds of loading: still there, one piece of glass.
        for _ in 0..300 {
            stage.frame(vec![], |ui| it.show(ui.ctx(), false));
        }
        assert!(!it.done());
        assert_eq!(it.phase, Phase::Loading);
        assert_eq!(stage.glass.len(), 1);

        // Ready: it opens, fades and is gone — and then draws nothing.
        let mut frames = 0;
        while !it.done() {
            stage.frame(vec![], |ui| it.show(ui.ctx(), true));
            frames += 1;
            assert!(frames < 300, "the splash never left");
        }
        stage.frame(vec![], |ui| it.show(ui.ctx(), true));
        assert!(stage.glass.is_empty());
    }

    #[test]
    fn a_fast_start_still_shows_it_for_its_least_time() {
        let mut stage = Stage::new();
        let mut it = splash();
        // Ready from the first frame; half a second later it is still up.
        for _ in 0..30 {
            stage.frame(vec![], |ui| it.show(ui.ctx(), true));
        }
        assert_eq!(it.phase, Phase::Loading);
    }

    #[test]
    fn with_motion_off_there_is_no_splash() {
        let stage = Stage::new();
        motion::update_settings(&stage.ctx, |s| s.forced = Some(Policy::Off));
        let mut stage = stage;
        let mut it = splash();
        stage.frame(vec![], |ui| it.show(ui.ctx(), false));
        stage.frame(vec![], |ui| it.show(ui.ctx(), false));
        assert!(it.done());
        assert!(stage.glass.is_empty());
    }
}
