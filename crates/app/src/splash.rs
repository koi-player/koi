//! Splash: what the window shows while the app starts.
//!
//! Lights rise in the dark. A drop of perfectly clear glass forms in the
//! middle and divides: smaller beads bud off it and circle it, and when two
//! come close they reach for each other, bridge and part again — liquid
//! glass meeting liquid glass. None of them keeps its shape: each goes from
//! circle to rounded square to capsule to pebble and round again, turning
//! as it changes, in its own time. Each step of loading that finishes pulls one
//! bead back into the drop, which grows; a thin line under the name fills
//! with it and says in words what is being loaded. When the last is in, the
//! drop opens over the whole window — and what is seen through it is the
//! app, already there behind the dark. The glass thins to nothing and the
//! splash is gone. (The owner's idea and storyboard, 2026-11-25.)
//!
//! The glass is `widgets::glass::drops`: as clear as glass gets whatever the
//! app's glass setting, and with no outline — it is seen only by what it
//! does to the light behind it, which is what the lights are for.
//!
//! The steps are the caller's to count: [`Splash::show`] is told how many of
//! [`STEPS`] are done. They are *shown* one at a time, a moment apart, so
//! each bead is seen going in even when the app was ready at once — which
//! is also what gives the splash its least length, about two seconds.
//!
//! Motion policy: under *reduced* nothing moves — one still drop, the line
//! filling, then a cross-fade to the app; under *off* there is no splash.
//!
//! `JELLYRS_SPLASH=off` skips it (the dev scripts set this); `=hold` keeps
//! it loading for ever, for looking at it. In a dev build F4 shows it and
//! sends it away.

mod backdrop;

use eframe::egui::{self, Align2, Area, Color32, Id, LayerId, Order, Pos2, Rect, Sense, Vec2};

use crate::ui::label;
use crate::ui::motion::{self, Policy, Preset};
use crate::ui::tokens::{color, splash, text};
use crate::widgets::glass::drops::{self, Bead, Look};

/// The app's name, as the splash shows it. Temporary — the owner asked for
/// a working name on 2026-11-25. *Aurelia* is the moon jellyfish: a jelly
/// that is as good as clear glass.
pub(crate) const NAME: &str = "Aurelia";

/// The steps of loading, in the order they finish, as the splash names
/// them while each is under way. One bead circles the drop for each.
pub(crate) const STEPS: [&str; 3] = ["Starting up", "Signing in", "Loading your library"];

/// How many steps there are.
#[allow(
    clippy::cast_possible_truncation,
    reason = "a handful of steps, known at compile time"
)]
const STEP_COUNT: u8 = STEPS.len() as u8;

/// Where the splash is in its life.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    /// The beads are circling; steps are still being shown as they finish.
    Loading,
    /// Every step is in and the drop is opening over the window, since
    /// this moment.
    Opening { since: f64 },
    /// The drop covers the window and the glass is thinning away (or, with
    /// nothing allowed to move, the splash is fading).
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
    /// Sent away by hand: it goes now, whether or not the app is ready.
    dismissed: bool,
    /// How many steps have been shown as finished, and how long after the
    /// splash appeared the last of them was.
    shown: u8,
    shown_at: f32,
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
            hold: setting == "hold",
            ..Self::fresh()
        }
    }

    /// A splash that has not been shown yet.
    fn fresh() -> Self {
        Self {
            phase: Phase::Loading,
            started: None,
            hold: false,
            dismissed: false,
            shown: 0,
            shown_at: 0.0,
        }
    }

    /// Shows the splash or sends it away — for looking at it (F4 in a dev
    /// build). Over, it comes back from its start and stays, its beads
    /// circling, until this is called again; showing, it gathers, opens
    /// over the window and is gone.
    #[cfg(debug_assertions)]
    pub(crate) fn toggle(&mut self) {
        if self.done() {
            *self = Self {
                hold: true,
                ..Self::fresh()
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
    /// moves it along. `steps_done` is how many of [`STEPS`] the app has
    /// finished; with all of them done the app has its first screen.
    pub(crate) fn show(&mut self, ctx: &egui::Context, steps_done: u8) {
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
        self.advance(now, elapsed, steps_done, moving);

        // A splash brought back is a new one: its animations start afresh.
        let id = Id::unique("jellyrs.splash").with(started.to_bits());
        let leaving = self.phase == Phase::Leaving;
        let staying = motion::animate(
            ctx,
            id.with("staying"),
            if leaving { 0.0 } else { 1.0 },
            Preset::Fade,
        );
        let screen = ctx.content_rect();
        if leaving && staying <= 0.01 {
            self.phase = Phase::Done;
            // The captures are as large as the window: give them back.
            let painter = ctx.layer_painter(LayerId::new(Order::Foreground, id.with("release")));
            drops::release(&painter, Rect::from_min_size(screen.min, Vec2::splat(1.0)));
            return;
        }

        let scene = Scene {
            id,
            elapsed,
            moving,
            loading: self.phase == Phase::Loading,
            staying,
            shown: self.shown,
        };
        let _ = Area::new(id.with("area"))
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                ui.set_clip_rect(screen);
                // Nothing under the splash can be pressed through it.
                let _ = ui.allocate_rect(screen, Sense::click_and_drag());
                scene.paint(ui, screen);
            });

        // The lights drift and the beads circle by the clock, not by any
        // input: keep the frames coming while that is so. With nothing
        // moving, look in now and then for the next step.
        if moving {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    /// Shows the next finished step when it is time to, and moves from
    /// loading to opening once all are shown, then on to leaving.
    fn advance(&mut self, now: f64, elapsed: f32, steps_done: u8, moving: bool) {
        if self.phase == Phase::Loading {
            // Held, it never gets past the first step; sent away, it is
            // through all of them at once.
            let done = if self.dismissed {
                STEP_COUNT
            } else if self.hold {
                steps_done.min(1)
            } else {
                steps_done.min(STEP_COUNT)
            };
            if self.dismissed {
                self.shown = STEP_COUNT;
            } else if self.shown < done
                && elapsed >= splash::FIRST_STEP_AT
                && elapsed - self.shown_at >= splash::STEP_GAP
            {
                self.shown += 1;
                self.shown_at = elapsed;
            }
            let settled = elapsed - self.shown_at >= splash::SETTLE;
            if self.shown >= STEP_COUNT && (settled || self.dismissed) {
                // With nothing allowed to move there is no opening:
                // straight to the cross-fade.
                self.phase = if moving {
                    Phase::Opening { since: now }
                } else {
                    Phase::Leaving
                };
            }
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
    /// Whether steps are still being shown, the drop not yet opening.
    loading: bool,
    /// `1.0` until the splash is leaving, then down to `0.0`.
    staying: f32,
    /// How many steps are shown as finished.
    shown: u8,
}

impl Scene {
    /// The lights; the name and the line; and over them the glass.
    fn paint(&self, ui: &mut egui::Ui, screen: Rect) {
        let ctx = ui.ctx().clone();
        let id = self.id;
        let drift = if self.moving { self.elapsed } else { 0.0 };
        let opening = !self.loading;
        // With motion, leaving is the glass thinning away over the app.
        // Without, it is the whole splash fading.
        let (strength, layer) = if self.moving {
            (self.staying, 1.0)
        } else {
            (1.0, self.staying)
        };
        let open = if self.moving {
            motion::animate(
                &ctx,
                id.with("open"),
                if opening { 1.0 } else { 0.0 },
                Preset::Expand,
            )
        } else {
            0.0
        };
        // What is seen through the drop turns from the lights to the app
        // as it opens.
        let reveal = if self.moving {
            motion::animate(
                &ctx,
                id.with("reveal"),
                if opening { 1.0 } else { 0.0 },
                Preset::Fade,
            )
        } else {
            0.0
        };

        // The app, as it is under the splash — remembered before the dark
        // is drawn over it.
        if reveal > 0.0 {
            drops::capture_under(ui, screen);
        }
        ui.set_opacity(layer);
        backdrop::backdrop(ui.painter(), screen, drift);

        let arrive = motion::presence(&ctx, id.with("arrive"), true, Preset::Bouncy);
        let chrome = motion::animate(
            &ctx,
            id.with("chrome"),
            if self.loading { 1.0 } else { 0.0 },
            Preset::FadeQuick,
        );
        // Under the glass, so the glass bends them as it opens over them.
        self.words(ui, screen, chrome * arrive.opacity);

        let (beads, count) = self.beads(&ctx, screen, open, arrive.progress);
        let whole = open > 0.001 || opening;
        let area = if whole {
            screen
        } else {
            Rect::from_center_size(screen.center(), Vec2::splat(splash::STAGE)).intersect(screen)
        };
        let unit = |amount: f32| amount.clamp(0.0, 1.0);
        drops::drops(
            ui,
            area,
            beads.get(..count).unwrap_or(&beads),
            Look {
                reach: splash::REACH,
                bevel: splash::BEVEL,
                bend: splash::BEND,
                dispersion: splash::DISPERSION,
                // Opened wide, a glint would be a long bright line along
                // the rim: it goes as the drop opens.
                glint: splash::GLINT * (1.0 - unit(open)),
                caustic: splash::CAUSTIC,
                rim: splash::RIM,
                shadow: splash::SHADOW,
                shadow_blur: splash::SHADOW_BLUR,
                // It arrives by its lensing coming up, and leaves by it
                // going.
                strength: unit(strength) * unit(arrive.progress),
                reveal: unit(reveal),
                zoom: 1.0 + splash::ZOOM * unit(open) * unit(strength),
                opacity: unit(layer) * unit(arrive.opacity),
            },
        );
    }

    /// The drop in the middle and the beads round it, and how many.
    fn beads(
        &self,
        ctx: &egui::Context,
        screen: Rect,
        open: f32,
        arrived: f32,
    ) -> ([Bead; drops::MAX], usize) {
        let id = self.id;
        let middle = screen.center();
        let drift = if self.moving { self.elapsed } else { 0.0 };
        let mut beads = [Bead {
            centre: middle,
            half: Vec2::ZERO,
            corner: 0.0,
            turn: 0.0,
        }; drops::MAX];
        let mut count = 1;
        let mut away_now = [false; splash::SATELLITES.len()];

        for (index, bead) in splash::SATELLITES.iter().enumerate() {
            // Out from its turn to leave until its step is shown finished.
            let its_turn = splash::DIVIDE_AT + splash::STAGGER * as_f32(index);
            let away = self.moving
                && self.loading
                && self.elapsed >= its_turn
                && index >= usize::from(self.shown);
            if let Some(slot) = away_now.get_mut(index) {
                *slot = away;
            }
            let out = motion::animate(
                ctx,
                id.with(("out", index)),
                if away { 1.0 } else { 0.0 },
                if away { Preset::Bouncy } else { Preset::Smooth },
            );
            if out <= 0.001 {
                continue;
            }
            // It circles, and swings nearer and further as it goes — near
            // enough, now and then, for the glass to bridge.
            let angle = bead.phase + bead.speed * drift;
            let swing = 1.0 + splash::SWAY * (drift * splash::SWAY_SPEED + bead.phase * 1.7).sin();
            if let Some(slot) = beads.get_mut(count) {
                // Each keeps its own time, so no two change shape together.
                *slot = self.shaped(
                    ctx,
                    index + 1,
                    middle + Vec2::angled(angle) * (bead.orbit * swing * out),
                    bead.radius,
                    Some(drift + bead.phase),
                );
                count += 1;
            }
        }

        // The drop gives up what its beads take and has it back when they
        // return — on a spring, so it wobbles as each goes in.
        let bulk = motion::animate(ctx, id.with("bulk"), drop_radius(&away_now), Preset::Wobble);
        let breath = if self.moving && self.loading {
            1.0 + splash::BREATHE * (drift * 2.1).sin()
        } else {
            1.0
        };
        let grown = splash::ARRIVE_SCALE + (1.0 - splash::ARRIVE_SCALE) * arrived;
        let resting = bulk * breath * grown.max(0.0);
        let radius = (resting + (cover(screen) - resting) * open).max(0.0);
        // Opening, it is a circle again: the one shape that reaches every
        // corner of the window at once.
        let changing = (self.moving && self.loading).then_some(drift);
        if let Some(first) = beads.first_mut() {
            *first = self.shaped(ctx, 0, middle, radius, changing);
        }
        (beads, count)
    }

    /// The drop numbered `which`, of this `radius`, in the shape it has
    /// reached `at` this many seconds into its own round of shapes — or a
    /// circle, with no time given. Half its width, half its height and its
    /// corner each travel to the next shape on their own spring, so they
    /// do not arrive together, and it turns as it changes.
    fn shaped(
        &self,
        ctx: &egui::Context,
        which: usize,
        centre: Pos2,
        radius: f32,
        at: Option<f32>,
    ) -> Bead {
        let id = self.id.with(("shape", which));
        let step = at.map_or(0.0, |seconds| {
            (seconds.max(0.0) / splash::SHAPE_STEP).floor()
        });
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "floored and not below 0.0; a count of steps"
        )]
        let shape = if at.is_some() {
            splash::SHAPES[step as usize % splash::SHAPES.len()]
        } else {
            (1.0, 1.0, 1.0)
        };
        // Changing shape it overshoots, as liquid does; going back to a
        // circle to open, it goes straight there.
        let preset = if at.is_some() {
            Preset::Bouncy
        } else {
            Preset::Smooth
        };
        let part = |name: &str, target: f32| motion::animate(ctx, id.with(name), target, preset);
        let half = Vec2::new(part("w", shape.0), part("h", shape.1));
        let corner = part("r", shape.2);
        // A quarter-turn or so with each change, on the same spring, over a
        // slow steady turn — alternate drops the other way round.
        let way = if which.is_multiple_of(2) { 1.0 } else { -1.0 };
        let turn = way
            * (part("turn", step * splash::TURN_STEP)
                + at.map_or(0.0, |seconds| seconds * splash::TURN_SPEED));
        Bead {
            centre,
            half: half.max(Vec2::ZERO) * radius,
            corner: corner.max(0.0) * radius,
            turn,
        }
    }

    /// The name, the line that fills as steps finish, and the step under
    /// way in words.
    fn words(&self, ui: &egui::Ui, screen: Rect, opacity: f32) {
        if opacity <= 0.003 {
            return;
        }
        let painter = ui.painter();
        let ctx = ui.ctx();
        let name_at = screen.center() + Vec2::new(0.0, splash::NAME_BELOW);
        let _ = label::draw(
            painter,
            name_at,
            Align2::CENTER_CENTER,
            NAME,
            text::title(),
            color::TEXT.gamma_multiply(opacity),
        );

        let filled = motion::animate(
            ctx,
            self.id.with("line"),
            f32::from(self.shown) / f32::from(STEP_COUNT),
            Preset::Smooth,
        );
        let track = Rect::from_center_size(
            name_at + Vec2::new(0.0, splash::LINE_BELOW),
            Vec2::new(splash::LINE_WIDTH, splash::LINE_HEIGHT),
        );
        let round = splash::LINE_HEIGHT * 0.5;
        painter.rect_filled(
            track,
            round,
            Color32::WHITE.gamma_multiply(splash::LINE_TRACK * opacity),
        );
        let mut fill = track;
        fill.set_width(track.width() * filled.clamp(0.0, 1.0));
        if fill.width() > 0.5 {
            painter.rect_filled(fill, round, color::TEXT.gamma_multiply(opacity));
        }

        let step = STEPS
            .get(usize::from(self.shown))
            .copied()
            .unwrap_or("Ready");
        let _ = label::draw(
            painter,
            track.center() + Vec2::new(0.0, splash::STEP_BELOW),
            Align2::CENTER_CENTER,
            step,
            text::caption(),
            color::TEXT_SECONDARY.gamma_multiply(opacity),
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

/// A bead's place in the row, as a number to multiply by.
#[allow(clippy::cast_precision_loss, reason = "a handful of beads")]
fn as_f32(index: usize) -> f32 {
    index as f32
}

/// The drop's radius with these beads away from it: glass is neither made
/// nor lost, so what a bead takes with it the drop gives up.
#[must_use]
fn drop_radius(away: &[bool]) -> f32 {
    let taken: f32 = splash::SATELLITES
        .iter()
        .zip(away)
        .filter(|&(_, &gone)| gone)
        .map(|(bead, _)| bead.radius * bead.radius)
        .sum();
    (splash::DROP * splash::DROP - taken).max(1.0).sqrt()
}

/// The radius at which the drop covers `screen` whole, with the band along
/// its edge that bends light, and its shadow, off screen too.
#[must_use]
fn cover(screen: Rect) -> f32 {
    screen.size().length() * 0.5 + splash::BEVEL + splash::OVER
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::testing::Stage;
    use eframe::egui::pos2;

    #[test]
    fn the_drop_gives_up_what_its_beads_take() {
        let all_in = drop_radius(&[false, false, false]);
        let all_out = drop_radius(&[true, true, true]);
        assert!((all_in - splash::DROP).abs() < 1e-4);
        assert!(all_out < all_in);
        // It stays the largest of them: the beads circle a drop, not each
        // other.
        for bead in &splash::SATELLITES {
            assert!(all_out > bead.radius, "{all_out} against {}", bead.radius);
        }
        // And each bead, at its nearest, is still clear of it — so the
        // glass bridges and parts, and never simply stays joined.
        for bead in &splash::SATELLITES {
            let nearest = bead.orbit * (1.0 - splash::SWAY) - bead.radius - all_out;
            assert!(nearest > 0.0, "a bead never leaves the drop: {nearest}");
            let furthest = bead.orbit * (1.0 + splash::SWAY) - bead.radius - all_out;
            assert!(furthest > splash::REACH, "a bead never lets go: {furthest}");
        }
    }

    #[test]
    fn opened_the_drop_keeps_its_edge_off_screen() {
        let screen = Rect::from_min_size(pos2(0.0, 0.0), Vec2::new(600.0, 400.0));
        let to_corner = (screen.max - screen.center()).length();
        assert!(cover(screen) - to_corner >= splash::BEVEL);
    }

    #[test]
    fn it_stays_while_the_app_loads_and_goes_once_it_is_ready() {
        let mut stage = Stage::new();
        let mut it = Splash::fresh();
        // Five seconds with only the first step done: still there, the one
        // step shown, one piece of glass.
        for _ in 0..300 {
            stage.frame(vec![], |ui| it.show(ui.ctx(), 1));
        }
        assert_eq!(it.phase, Phase::Loading);
        assert_eq!(it.shown, 1);
        assert_eq!(stage.glass.len(), 1);

        // Everything done: it opens, thins and is gone — and then draws
        // nothing.
        let mut frames = 0;
        while !it.done() {
            stage.frame(vec![], |ui| it.show(ui.ctx(), STEP_COUNT));
            frames += 1;
            assert!(frames < 400, "the splash never left");
        }
        stage.frame(vec![], |ui| it.show(ui.ctx(), STEP_COUNT));
        assert!(stage.glass.is_empty());
    }

    /// Ready from the first frame, the steps are still shown one at a time
    /// — which is what makes a fast start show the splash at all.
    #[test]
    fn steps_are_shown_one_at_a_time_however_fast_the_app_is() {
        let mut stage = Stage::new();
        let mut it = Splash::fresh();
        let mut seen = Vec::new();
        for _ in 0..90 {
            stage.frame(vec![], |ui| it.show(ui.ctx(), STEP_COUNT));
            if seen.last() != Some(&it.shown) {
                seen.push(it.shown);
            }
        }
        // A second and a half in: under way, not over.
        assert_eq!(it.phase, Phase::Loading);
        assert!(
            seen.windows(2).all(|pair| pair[1] == pair[0] + 1),
            "{seen:?}"
        );
        assert!(seen.len() >= 2, "{seen:?}");
    }

    /// The dev key: it brings a finished splash back and keeps it up, and
    /// pressed again sends it away without waiting for anything.
    #[test]
    fn toggling_brings_it_back_to_stay_and_then_sends_it_away() {
        let mut stage = Stage::new();
        let mut it = Splash::fresh();
        it.phase = Phase::Done;
        it.toggle();
        // The app is ready all along; it stays regardless, a step short.
        for _ in 0..300 {
            stage.frame(vec![], |ui| it.show(ui.ctx(), STEP_COUNT));
        }
        assert_eq!(it.phase, Phase::Loading);
        assert_eq!(it.shown, 1);

        it.toggle();
        stage.frame(vec![], |ui| it.show(ui.ctx(), 0));
        assert!(matches!(it.phase, Phase::Opening { .. }), "{:?}", it.phase);
        let mut frames = 0;
        while !it.done() {
            stage.frame(vec![], |ui| it.show(ui.ctx(), 0));
            frames += 1;
            assert!(frames < 300, "the splash never left");
        }
    }

    #[test]
    fn with_nothing_allowed_to_move_it_is_still_and_fades() {
        let mut stage = Stage::new();
        motion::update_settings(&stage.ctx, |s| s.forced = Some(Policy::Reduced));
        let mut it = Splash::fresh();
        let mut frames = 0;
        while !it.done() {
            stage.frame(vec![], |ui| it.show(ui.ctx(), STEP_COUNT));
            assert!(
                !matches!(it.phase, Phase::Opening { .. }),
                "nothing opens when nothing may move"
            );
            frames += 1;
            assert!(frames < 400, "the splash never left");
        }
    }

    #[test]
    fn with_motion_off_there_is_no_splash() {
        let mut stage = Stage::new();
        motion::update_settings(&stage.ctx, |s| s.forced = Some(Policy::Off));
        let mut it = Splash::fresh();
        stage.frame(vec![], |ui| it.show(ui.ctx(), 0));
        stage.frame(vec![], |ui| it.show(ui.ctx(), 0));
        assert!(it.done());
        assert!(stage.glass.is_empty());
    }
}
