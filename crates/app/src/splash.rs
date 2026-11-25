//! Splash: what the window shows while the app starts.
//!
//! Over a wall of poster cards drifting slowly past — the user's own
//! library, from posters an earlier run saved (`posters`), or grey cards
//! when there are none — a drop of perfectly clear glass forms in the middle. It never keeps still: it turns, steadily, and every two thirds
//! of a second it snaps to another outline — a soft burst, a nine-sided
//! cookie, a pentagon, a rounded square, a sun, a four-sided cookie, a
//! six-sided one, a rounded triangle, a plain circle; all of them the same
//! from every side. That is the
//! shape-changing loading indicator of Google's Material 3, which is what
//! the owner asked for after two slower versions (2026-11-25); five of the
//! outlines and their order are Google's, the glass is ours.
//!
//! Round it, droplets leave the drop, travel one place round it the other
//! way from its turning — each to where its neighbour was — and go back
//! in, again and again, bridging as they leave and as they land. The
//! pointer is a droplet too and joins whatever glass it comes near; a
//! press makes the drop swell and wobble.
//!
//! A thin line under the name fills with each step of loading and says in
//! words what is being loaded; the drop is a little larger for each. When
//! the last is in, the drop becomes a plain circle and the droplets stop
//! circling — each snapping to the nearest place — and go into it one after
//! another. Then the drop opens over the whole
//! window — and what is seen
//! through it is the app, already there behind the dark. The glass thins
//! to nothing and the splash is gone.
//!
//! The glass is `widgets::glass::drops`: as clear as glass gets whatever the
//! app's glass setting, and with no outline — it is seen only by what it
//! does to the light behind it, which is what the wall of cards is for.
//!
//! The steps are the caller's to count: [`Splash::show`] is told how many of
//! [`STEPS`] are done. They are *shown* one at a time, a moment apart, so
//! each is seen even when the app was ready at once — which is also what
//! gives the splash its least length, about two seconds.
//!
//! Motion policy: under *reduced* nothing moves — one still drop, the line
//! filling, then a cross-fade to the app; under *off* there is no splash.
//!
//! `JELLYRS_SPLASH=off` skips it (the dev scripts set this); `=hold` keeps
//! it loading for ever, for looking at it. In a dev build F4 shows it and
//! sends it away, and a held splash has two sliders — how fast the drop
//! turns and changes, and how fast the droplets go round — for finding the
//! paces to put in `splash::DROP_SPEED` and `splash::DROPLETS_SPEED`.

mod backdrop;
pub(crate) mod posters;

use eframe::egui::{
    self, Align, Align2, Area, Color32, Id, LayerId, Layout, Order, Pos2, Rect, Sense, UiBuilder,
    Vec2,
};

use crate::ui::components::Slider;
use crate::ui::label;
use crate::ui::motion::{self, Policy, Preset};
use crate::ui::tokens::{Size, color, splash, text};
use crate::widgets::glass::drops::{self, Bead, Look};
use backdrop::Tone;
use posters::{Posters, Wall};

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
    /// The droplets are going round; steps are still being shown as they
    /// finish.
    Loading,
    /// Every step is in: the drop is a circle, and the droplets snap to
    /// the nearest place and go into it one after another, since this
    /// moment.
    Gathering { since: f64 },
    /// The last droplet is in and the drop is opening over the window,
    /// since this moment.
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
    /// How long after the splash appeared it was last pressed.
    poked_at: Option<f32>,
    /// Its two paces, and how far each has run.
    pace: Pace,
    /// The motion clock at the last frame.
    last: Option<f64>,
    /// The library's posters, for the wall behind the glass.
    posters: Posters,
}

/// The splash's two paces — the drop in the middle (its turning and its
/// changes of outline) and the droplets round it — and how far each has
/// run, in seconds of its own. Kept as time run so far, not as time times
/// speed, so that moving a slider changes how fast things go from here on
/// and does not make them jump.
#[derive(Clone, Copy, Debug)]
struct Pace {
    drop: f32,
    droplets: f32,
    drop_time: f32,
    droplets_time: f32,
}

impl Splash {
    /// The splash for this start of the app.
    pub(crate) fn new(
        runtime: &tokio::runtime::Handle,
        cache_dir: &std::path::Path,
        ctx: &egui::Context,
    ) -> Self {
        let setting = std::env::var("JELLYRS_SPLASH").unwrap_or_default();
        if setting == "off" {
            return Self::skipped();
        }
        Self {
            hold: setting == "hold",
            // What an earlier run left of the library's posters, read off
            // this thread; they arrive a frame or two in.
            posters: Posters::load(runtime, cache_dir, ctx),
            ..Self::fresh()
        }
    }

    /// A splash that is over before it starts: nothing is ever drawn. What
    /// `JELLYRS_SPLASH=off` gives, and what a scenario run starts with.
    pub(crate) fn skipped() -> Self {
        Self {
            phase: Phase::Done,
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
            poked_at: None,
            pace: Pace {
                drop: splash::DROP_SPEED,
                droplets: splash::DROPLETS_SPEED,
                drop_time: 0.0,
                droplets_time: 0.0,
            },
            last: None,
            posters: Posters::default(),
        }
    }

    /// Shows the splash or sends it away — for looking at it (F4 in a dev
    /// build). Over, it comes back from its start and stays, its beads
    /// circling, until this is called again; showing, it gathers, opens
    /// over the window and is gone.
    #[cfg(debug_assertions)]
    pub(crate) fn toggle(&mut self) {
        if self.done() {
            // Back at the paces it was left at: the sliders' settings stay.
            *self = Self {
                hold: true,
                pace: Pace {
                    drop_time: 0.0,
                    droplets_time: 0.0,
                    ..self.pace
                },
                posters: std::mem::take(&mut self.posters),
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
        // Each pace runs on its own time, for as long as the app loads.
        let passed = seconds(now - self.last.replace(now).unwrap_or(now));
        let loading = self.phase == Phase::Loading;
        if moving && (loading || matches!(self.phase, Phase::Gathering { .. })) {
            // The drop keeps turning while the droplets come in; their
            // own round is over by then.
            self.pace.drop_time += passed * self.pace.drop;
            if loading && elapsed >= splash::ROUND_FROM {
                self.pace.droplets_time += passed * self.pace.droplets;
            }
        }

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
            loading: matches!(self.phase, Phase::Loading | Phase::Gathering { .. }),
            gathered: match self.phase {
                Phase::Gathering { since } => Some(seconds(now - since)),
                _ => None,
            },
            staying,
            scale: scale_for(screen),
            shown: self.shown,
            turned: self.pace.drop_time,
            rounded: self.pace.droplets_time,
            droplets_pace: self.pace.droplets,
            // The pointer plays no part when nothing may move.
            pointer: ctx.pointer_hover_pos().filter(|_| moving),
            wall: self.posters.take_in(ctx),
            poked: self
                .poked_at
                .is_some_and(|at| elapsed - at < splash::POKE_FOR),
        };
        let mut pressed = false;
        // For finding the paces by hand: two sliders, on a splash that is
        // being held up to be looked at, in a dev build.
        let tuning = cfg!(debug_assertions) && self.hold && !self.dismissed;
        let mut pace = self.pace;
        let _ = Area::new(id.with("area"))
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                ui.set_clip_rect(screen);
                // Nothing under the splash can be pressed through it — and a
                // press on the splash itself pokes the drop.
                pressed = ui
                    .allocate_rect(screen, Sense::click_and_drag())
                    .is_pointer_button_down_on();
                scene.paint(ui, screen);
                if tuning {
                    pace_sliders(ui, screen, &mut pace);
                }
            });
        self.pace = pace;
        if pressed && moving {
            self.poked_at = Some(elapsed);
        }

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
    /// loading to gathering once all are shown, then on to opening and to
    /// leaving.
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
                // With nothing allowed to move there is no gathering and no
                // opening: straight to the cross-fade.
                self.phase = if moving {
                    Phase::Gathering { since: now }
                } else {
                    Phase::Leaving
                };
            }
        }
        if let Phase::Gathering { since } = self.phase
            && seconds(now - since) >= gather_length()
        {
            self.phase = Phase::Opening { since: now };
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
    /// Whether the drop is not yet opening: steps are still being shown,
    /// or the droplets are coming in.
    loading: bool,
    /// How long the droplets have been on their last lap and going in, at
    /// the end, if they are.
    gathered: Option<f32>,
    /// `1.0` until the splash is leaving, then down to `0.0`.
    staying: f32,
    /// How much larger than written everything is, for this window.
    scale: f32,
    /// How many steps are shown as finished.
    shown: u8,
    /// How long the drop has been turning and changing, and the droplets
    /// going round, each in seconds at its own pace; and the droplets'
    /// pace.
    turned: f32,
    rounded: f32,
    droplets_pace: f32,
    /// Where the pointer is, if it is over the window.
    pointer: Option<Pos2>,
    /// Whether the splash is being pressed, or was a moment ago.
    poked: bool,
    /// The library's posters, as far as they are ready, for the wall.
    wall: Wall,
}

impl Scene {
    /// The wall of posters; the name and the line; and over them the glass.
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
        // The glass is drawn across the whole window once it opens — and
        // whenever the pointer is over it, since the pointer's droplet may
        // be anywhere; otherwise only round the drop.
        let whole = open > 0.001 || opening || self.pointer.is_some();
        let area = if whole {
            screen
        } else {
            Rect::from_center_size(screen.center(), Vec2::splat(splash::STAGE * self.scale))
                .intersect(screen)
        };

        // The wall is grey; what the glass shows is the wall in colour. So
        // the colour is drawn first and remembered for the glass, and the
        // grey is drawn over it for everything else. As the drop opens,
        // the colour gives way to the app that is under the splash — which
        // is then what the glass shows, and at last all there is.
        let through = if self.moving { 1.0 } else { 0.0 };
        if self.moving {
            let app = motion::animate(
                &ctx,
                id.with("reveal"),
                if opening { 1.0 } else { 0.0 },
                Preset::Fade,
            );
            ui.set_opacity(layer * (1.0 - app.clamp(0.0, 1.0)));
            backdrop::wall(ui, id, screen, drift, &self.wall, Tone::Colour);
            drops::capture_under(ui, area);
        }
        ui.set_opacity(layer);
        backdrop::wall(ui, id, screen, drift, &self.wall, Tone::Grey);
        backdrop::shade(ui.painter(), screen);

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
        let unit = |amount: f32| amount.clamp(0.0, 1.0);
        drops::drops(
            ui,
            area,
            beads.get(..count).unwrap_or(&beads),
            Look {
                reach: splash::REACH * self.scale,
                bevel: splash::BEVEL * self.scale,
                bend: splash::BEND * self.scale,
                dispersion: splash::DISPERSION,
                // Opened wide, a glint would be a long bright line along
                // the rim: it goes as the drop opens.
                glint: splash::GLINT * (1.0 - unit(open)),
                caustic: splash::CAUSTIC,
                rim: splash::RIM,
                shadow: splash::SHADOW,
                shadow_blur: splash::SHADOW_BLUR * self.scale,
                // It arrives by its lensing coming up, and leaves by it
                // going.
                strength: unit(strength) * unit(arrive.progress),
                reveal: through,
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
        let mut beads = [Bead::round(middle, 0.0); drops::MAX];

        // The drop is a little larger for each step that is in, and for a
        // moment when it is pressed — on a spring, so it wobbles.
        let share = f32::from(self.shown) / f32::from(STEP_COUNT);
        let poke = if self.poked {
            1.0 + splash::POKE_SWELL
        } else {
            1.0
        };
        // And for each droplet that has gone in at the end.
        let landed = self.gathered.map_or(0, landed);
        let fed = 1.0 + splash::GATHER_SWELL * f32::from(landed) / f32::from(splash::DROPLETS);
        let bulk = motion::animate(
            ctx,
            id.with("bulk"),
            (splash::DROP_SMALL + (splash::DROP - splash::DROP_SMALL) * share)
                * self.scale
                * poke
                * fed,
            Preset::Wobble,
        );
        let breath = if self.moving && self.loading {
            1.0 + splash::BREATHE * (drift * 2.1).sin()
        } else {
            1.0
        };
        let grown = splash::ARRIVE_SCALE + (1.0 - splash::ARRIVE_SCALE) * arrived;
        let resting = bulk * breath * grown.max(0.0);
        let radius = (resting + (cover(screen, self.scale) - resting) * open).max(0.0);
        if let Some(first) = beads.first_mut() {
            *first = self.drop(ctx, middle, radius);
        }
        let mut count = 1;

        // The droplets' round: out, one place round the drop, back in.
        // How far each has got round the drop, in places — the same for
        // all, so each lands where its neighbour was — and how fast they
        // are going round.
        let (rounding, place, rate) = self.round();
        // At the end they go no further round: wherever they have got to,
        // each snaps to the nearest place — the short way, so it is quick
        // and never the same twice — and then they go into the drop one
        // after another.
        let (place, place_speed) = if self.gathered.is_some() {
            let snap = id.with("snap");
            let at = motion::animate_from(ctx, snap, place, place.round(), Preset::Pop);
            (
                at,
                motion::current(ctx, snap).map_or(0.0, |(_, speed)| speed),
            )
        } else {
            (place, rate * self.droplets_pace)
        };
        let slot = std::f32::consts::TAU / f32::from(splash::DROPLETS);
        let reach = bulk * splash::FLING;
        for index in 0..splash::DROPLETS {
            let nth = f32::from(index);
            // Out for their round — or, at the end, until its turn to go in.
            let out = match self.gathered {
                Some(since) => since < splash::GATHER_SNAP + splash::DRIP_GAP * nth,
                None => rounding,
            };
            let out_id = id.with(("out", index));
            let away = motion::animate(
                ctx,
                out_id,
                if out { 1.0 } else { 0.0 },
                if out || self.gathered.is_some() {
                    Preset::Pop
                } else {
                    Preset::Smooth
                },
            );
            if away <= 0.001 {
                continue;
            }
            // The drop turns one way; they go round it the other.
            let to = Vec2::angled(slot * (nth - place)) * reach;
            let size = splash::DROPLET * self.scale;
            // A circle, which does not spin. In flight it is drawn out
            // along the way it is going — outward, round, or back — and is
            // round again when it stops.
            let outward = motion::current(ctx, out_id).map_or(0.0, |(_, speed)| speed);
            let round_about = -place_speed * slot * away;
            let speed = outward.hypot(round_about);
            let stretch = (speed * splash::STRETCH).min(splash::STRETCH_MOST);
            let across = size * (1.0 - stretch * 0.5);
            if let Some(bead) = beads.get_mut(count) {
                *bead = Bead {
                    centre: middle + to * away,
                    half: Vec2::new(size * (1.0 + stretch), across),
                    corner: across,
                    turn: to.angle() + round_about.atan2(outward),
                    waves: [(0.0, 0.0); 2],
                };
                count += 1;
            }
        }

        if let Some(bead) = self.pointer_droplet(ctx)
            && let Some(slot) = beads.get_mut(count)
        {
            *slot = bead;
            count += 1;
        }
        (beads, count)
    }

    /// The pointer's own droplet, if the pointer is over the window: it
    /// follows a little behind, as liquid would, and the glass it comes
    /// near reaches for it.
    fn pointer_droplet(&self, ctx: &egui::Context) -> Option<Bead> {
        let id = self.id;
        let here = motion::animate(
            ctx,
            id.with("pointer"),
            if self.pointer.is_some() && self.loading {
                1.0
            } else {
                0.0
            },
            Preset::Pop,
        );
        let at = self.pointer?;
        let follow = |name: &str, to: f32| motion::animate(ctx, id.with(name), to, Preset::Pop);
        let centre = Pos2::new(follow("pointer-x", at.x), follow("pointer-y", at.y));
        (here > 0.01).then(|| Bead::round(centre, splash::POINTER_DROP * self.scale * here))
    }

    /// Where the droplets are in their round: whether they are out of the
    /// drop; how many places round it they have got, in all; and how fast
    /// they are going round, in places for each second of their own time.
    /// They leave, travel one place — easing away and easing in — and are
    /// called back; and the next round starts from where they landed.
    fn round(&self) -> (bool, f32, f32) {
        let rounds = (self.rounded / splash::ROUND_EVERY).floor();
        let into = self.rounded - rounds * splash::ROUND_EVERY;
        let travel = splash::ROUND_BACK_AT - splash::ROUND_HOP_AT;
        let gone = ((into - splash::ROUND_HOP_AT) / travel).clamp(0.0, 1.0);
        let place = rounds + gone * gone * (3.0 - 2.0 * gone);
        // Stopped for the ending, they are not going round at all — even
        // if the ending caught them part-way.
        let rate = if self.gathered.is_some() {
            0.0
        } else {
            6.0 * gone * (1.0 - gone) / travel
        };
        let out = self.moving
            && self.loading
            && self.gathered.is_none()
            && self.rounded > 0.0
            && into < splash::ROUND_BACK_AT;
        (out, place, rate)
    }

    /// The drop in the middle, of this `radius`. While
    /// the app loads it snaps from one outline to the next — quickly, and
    /// past the mark and back, as liquid does — and all the while it
    /// turns, steadily. To open over the window it is a plain circle
    /// again.
    fn drop(&self, ctx: &egui::Context, centre: Pos2, radius: f32) -> Bead {
        let id = self.id.with("drop");
        // For the ending it is a plain circle for the droplets to go into.
        let changing = self.moving && self.loading && self.gathered.is_none();
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "floored and not below 0.0; a count of steps"
        )]
        let step = (self.turned.max(0.0) / splash::SHAPE_STEP).floor() as usize;
        let outline = |step: usize| &splash::SHAPES[step % splash::SHAPES.len()];
        let preset = if changing {
            Preset::Wobble
        } else {
            Preset::Smooth
        };
        // Two sets of waves, taking turns: the set this outline does not
        // use ebbs away as the other rises. Going from nine waves to five
        // is then nine fading while five grow — never a jump, and never a
        // passage through eight, seven and six.
        let mut waves = [(0.0, 0.0); 2];
        for (set, slot) in waves.iter_mut().enumerate() {
            let mine = step % 2 == set;
            // The last outline that used this set.
            let owner = if mine { step } else { step.saturating_sub(1) };
            let depth = motion::animate(
                ctx,
                id.with(("waves", set)),
                if changing && mine {
                    outline(step).depth
                } else {
                    0.0
                },
                preset,
            );
            *slot = (outline(owner).waves, depth * radius);
        }
        // Its size and its corner — a circle's, or a rounded square's.
        let shape = if changing {
            outline(step)
        } else {
            &splash::ROUND
        };
        let size = motion::animate(ctx, id.with("size"), shape.size, preset);
        let corner = motion::animate(ctx, id.with("corner"), shape.corner, preset);
        Bead {
            centre,
            half: Vec2::splat(size.max(0.0) * radius),
            corner: corner.max(0.0) * radius,
            turn: self.turned * splash::TURN_SPEED,
            waves,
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
        let scale = self.scale;
        // Their type grows with the window as the glass does.
        let sized = |font: egui::FontId| egui::FontId::new(font.size * scale, font.family);
        let name_at = screen.center() + Vec2::new(0.0, splash::NAME_BELOW * scale);
        let _ = label::draw(
            painter,
            name_at,
            Align2::CENTER_CENTER,
            NAME,
            sized(text::title()),
            color::TEXT.gamma_multiply(opacity),
        );

        let filled = motion::animate(
            ctx,
            self.id.with("line"),
            f32::from(self.shown) / f32::from(STEP_COUNT),
            Preset::Smooth,
        );
        let track = Rect::from_center_size(
            name_at + Vec2::new(0.0, splash::LINE_BELOW * scale),
            Vec2::new(splash::LINE_WIDTH, splash::LINE_HEIGHT) * scale,
        );
        let round = track.height() * 0.5;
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
            track.center() + Vec2::new(0.0, splash::STEP_BELOW * scale),
            Align2::CENTER_CENTER,
            step,
            sized(text::caption()),
            color::TEXT_SECONDARY.gamma_multiply(opacity),
        );
    }
}

/// The two sliders that set the splash's paces, in the window's
/// bottom-left corner, each with the number it is at — the numbers to put
/// in `splash::DROP_SPEED` and `splash::DROPLETS_SPEED` once they are
/// liked.
fn pace_sliders(ui: &mut egui::Ui, screen: Rect, pace: &mut Pace) {
    let (slowest, fastest) = splash::SPEED_RANGE;
    let height = Size::Medium.height();
    let row = height + splash::SPEED_GAP;
    let rows = [
        ("Drop: turning and outlines", &mut pace.drop),
        ("Droplets: their round", &mut pace.droplets),
    ];
    let mut top = screen.bottom() - splash::SPEED_INSET - height - row;
    for (name, speed) in rows {
        let at = Rect::from_min_size(
            egui::pos2(screen.left() + splash::SPEED_INSET, top),
            Vec2::new(splash::SPEED_SLIDER, height),
        );
        let mut line = ui.new_child(
            UiBuilder::new()
                .id_salt(("jellyrs.splash.pace", name))
                .max_rect(at)
                .layout(Layout::left_to_right(Align::Center)),
        );
        let _ = line.add(Slider::new(speed, slowest..=fastest, name).width(splash::SPEED_SLIDER));
        let _ = label::draw(
            ui.painter(),
            at.left_top() - Vec2::new(0.0, 4.0),
            Align2::LEFT_BOTTOM,
            &format!("{name}  {speed:.2}×"),
            text::caption(),
            color::TEXT_SECONDARY,
        );
        top += row;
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

/// How long the ending's gathering takes: the droplets snapping to their
/// places, each
/// going in after the one before, and the last one landing.
#[must_use]
fn gather_length() -> f32 {
    splash::GATHER_SNAP + splash::DRIP_GAP * f32::from(splash::DROPLETS) + splash::DRIP_LAND
}

/// How many droplets have gone into the drop, `since` this long into the
/// gathering: none while they snap to their places, then one more for
/// each gap.
#[must_use]
fn landed(since: f32) -> u8 {
    (0..splash::DROPLETS)
        .filter(|&index| since >= splash::GATHER_SNAP + splash::DRIP_GAP * f32::from(index))
        .fold(0, |count, _| count + 1)
}

/// How much larger than written the splash's glass and words are in a
/// window this size: in step with its shorter side, within limits.
#[must_use]
fn scale_for(screen: Rect) -> f32 {
    let (least, most) = splash::SCALE;
    (screen.width().min(screen.height()) / splash::REFERENCE).clamp(least, most)
}

/// The radius at which the drop covers `screen` whole, with the band along
/// its edge that bends light, and its shadow, off screen too.
#[must_use]
fn cover(screen: Rect, scale: f32) -> f32 {
    screen.size().length() * 0.5 + (splash::BEVEL + splash::OVER) * scale
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::testing::Stage;
    use eframe::egui::pos2;

    /// No outline is so waved that the glass between two waves is thinner
    /// than the band that bends light.
    #[test]
    fn every_outline_keeps_a_body_of_glass() {
        for shape in &splash::SHAPES {
            let body = (shape.size - shape.depth) * splash::DROP_SMALL;
            assert!(body > splash::BEVEL, "{body}");
            assert!(shape.corner <= shape.size, "a corner larger than the shape");
        }
    }

    /// Out, then one place round, then back in — and one place further
    /// each round, so in time every droplet has been everywhere.
    #[test]
    fn the_droplets_go_out_round_one_place_and_back_each_round() {
        let at = |rounded: f32| {
            Scene {
                id: Id::unique("round"),
                elapsed: 5.0,
                moving: true,
                loading: true,
                staying: 1.0,
                scale: 1.0,
                shown: 0,
                gathered: None,
                turned: 0.0,
                rounded,
                droplets_pace: 1.0,
                pointer: None,
                poked: false,
                wall: Wall::default(),
            }
            .round()
        };
        let near = |place: f32, to: f32| (place - to).abs() < 1e-4;
        let (out, place, rate) = at(0.0);
        assert!(
            !out && near(place, 0.0) && rate.abs() < 1e-4,
            "not yet begun"
        );
        let (out, place, rate) = at(0.05);
        assert!(
            out && near(place, 0.0) && rate.abs() < 1e-4,
            "out, not yet off"
        );
        let half = (splash::ROUND_HOP_AT + splash::ROUND_BACK_AT) * 0.5;
        let (out, place, rate) = at(half);
        assert!(
            out && near(place, 0.5) && rate > 0.0,
            "half-way round, moving"
        );
        let (out, place, rate) = at(splash::ROUND_BACK_AT + 0.05);
        assert!(
            !out && near(place, 1.0) && rate.abs() < 1e-4,
            "arrived, called back"
        );
        let (out, place, _) = at(splash::ROUND_EVERY + 0.05);
        assert!(out && near(place, 1.0), "out again, from where they landed");
        let (_, place, _) = at(splash::ROUND_EVERY + splash::ROUND_BACK_AT);
        assert!(near(place, 2.0), "a place further");
    }

    /// At the end the droplets go into the drop one at a time, the
    /// first of them first, and only once they have stopped circling; and
    /// the drop does
    /// not open until the last is in.
    #[test]
    fn at_the_end_the_droplets_go_in_one_by_one() {
        assert_eq!(landed(0.0), 0);
        assert_eq!(
            landed(splash::GATHER_SNAP - 0.01),
            0,
            "still snapping to their places"
        );
        let mut before = 0;
        for index in 0..splash::DROPLETS {
            let since = splash::GATHER_SNAP + splash::DRIP_GAP * (f32::from(index) + 0.5);
            let now = landed(since);
            assert_eq!(now, before + 1, "one more, {since} in");
            before = now;
        }
        assert_eq!(
            landed(gather_length()),
            splash::DROPLETS,
            "all in before it opens"
        );
    }

    /// The pointer's droplet may be anywhere in the window, so with the
    /// pointer over it the glass is drawn across all of it, not only round
    /// the drop.
    #[test]
    fn with_the_pointer_over_it_the_glass_takes_the_whole_window() {
        use crate::ui::testing::moved;
        let mut stage = Stage::new();
        let mut it = Splash::fresh();
        for _ in 0..10 {
            stage.frame(vec![], |ui| it.show(ui.ctx(), 1));
        }
        let without = stage.glass[0];
        stage.frame(vec![moved(pos2(40.0, 40.0))], |ui| it.show(ui.ctx(), 1));
        stage.frame(vec![], |ui| it.show(ui.ctx(), 1));
        let with = stage.glass[0];
        assert!(with.width() > without.width() || with.height() > without.height());
        assert!(with.contains(pos2(40.0, 40.0)));
    }

    #[test]
    fn opened_the_drop_keeps_its_edge_off_screen() {
        let screen = Rect::from_min_size(pos2(0.0, 0.0), Vec2::new(600.0, 400.0));
        let to_corner = (screen.max - screen.center()).length();
        for scale in [splash::SCALE.0, 1.0, splash::SCALE.1] {
            assert!(cover(screen, scale) - to_corner >= splash::BEVEL * scale);
        }
    }

    /// The drop is about a third of the window's height: neither lost in
    /// a large window nor crowding a small one.
    #[test]
    fn the_drop_keeps_its_share_of_the_window() {
        for side in [520.0_f32, 800.0, 1000.0, 1300.0] {
            let screen = Rect::from_min_size(pos2(0.0, 0.0), Vec2::new(side * 1.5, side));
            let across = 2.0 * splash::DROP * scale_for(screen);
            let share = across / side;
            assert!((0.25..=0.4).contains(&share), "{side}: {share}");
        }
        // And never past its limits, however small or large the window.
        let tiny = Rect::from_min_size(pos2(0.0, 0.0), Vec2::new(200.0, 100.0));
        let huge = Rect::from_min_size(pos2(0.0, 0.0), Vec2::new(9000.0, 6000.0));
        assert!((scale_for(tiny) - splash::SCALE.0).abs() < f32::EPSILON);
        assert!((scale_for(huge) - splash::SCALE.1).abs() < f32::EPSILON);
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
        // The wall in colour, remembered for the glass; and the glass.
        assert_eq!(stage.glass.len(), 2);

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
        for _ in 0..60 {
            stage.frame(vec![], |ui| it.show(ui.ctx(), STEP_COUNT));
            if seen.last() != Some(&it.shown) {
                seen.push(it.shown);
            }
        }
        // A second in: under way, not over.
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
        assert!(
            matches!(it.phase, Phase::Gathering { .. }),
            "{:?}",
            it.phase
        );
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
                !matches!(it.phase, Phase::Opening { .. } | Phase::Gathering { .. }),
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
