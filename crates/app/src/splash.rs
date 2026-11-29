//! Splash: the app's one loading page — at start, and again after signing
//! in (features/0011).
//!
//! Over a wall of poster cards drifting slowly past, posters pop into the
//! frames one at a time: the user's own library, from a cache an earlier
//! run saved (`posters`) or, after signing in, straight from the server.
//! In the middle, small and quiet (it replaced a version with a large
//! drop): a round glass badge — the user's avatar once
//! it is known — a title, the step under way in words, and under them a
//! small glass loader (`ui::components::GlassLoader`).
//!
//! The title is the app's name until the app knows who is signing in; then
//! the greeting takes its place ("Welcome back, Alex" at a start, "Welcome,
//! Alex" after signing in). The steps are shown one at a time, a moment
//! apart, so each is seen even when the app was ready at once.
//!
//! The ending: once every step is done **and** the wall is full (or it has
//! waited [`splash::FILL_MAX`]), the loader's droplets go into its drop,
//! the words fade, and the drop grows from where it is until it covers the
//! window — what is seen through it is the app, already there underneath.
//! The glass thins to nothing and the splash is gone.
//!
//! The wall is drawn twice: in **grey**, as the window shows it, and in
//! **colour**, as the glass shows it — clear glass over a busy picture can't
//! be seen; glass that is the only colour in a grey window can't be missed.
//!
//! Motion policy: under *reduced* nothing moves — a still drop, then a
//! cross-fade to the app; under *off* there is no splash.
//!
//! `KOI_SPLASH=off` skips it (the dev scripts set this); `=hold` keeps
//! it loading for ever, for looking at it. In a dev build F4 shows it — as
//! the signed-in user sees it — and sends it away.

pub(crate) mod avatar;
mod backdrop;
pub(crate) mod posters;

use eframe::egui::{
    self, Align2, Color32, Id, LayerId, Mesh, Order, Pos2, Rect, Sense, TextureId, UiBuilder, Vec2,
};

use crate::ui::components::glass_loader;
use crate::ui::label;
use crate::ui::material::{CAPSULE, Glass, Liquid};
use crate::ui::motion::{self, Policy, Preset};
use crate::ui::state::Interaction;
use crate::ui::tokens::{color, setup, space, splash, text};
use crate::widgets::glass::drops;
use crate::widgets::icon::{self, lucide};
use avatar::Avatar;
use backdrop::Tone;
use posters::{Posters, Wall};

/// The steps of loading, in the order they finish, as the splash names
/// them while each is under way.
pub(crate) const STEPS: [&str; 3] = ["Starting up…", "Signing in…", "Loading your library…"];

/// The splash's wall of grey cards and its shade, with no posters, drifted
/// `elapsed` seconds: what the setup screen stands on, so the splash opens
/// onto the same wall it was drawn over (features/0011).
pub(crate) fn plain_wall(ui: &egui::Ui, id: Id, screen: Rect, elapsed: f32) {
    backdrop::wall(ui, id, screen, elapsed, &Wall::default(), Tone::Grey);
    backdrop::shade(ui.painter(), screen);
}

/// How many steps there are.
#[allow(
    clippy::cast_possible_truncation,
    reason = "a handful of steps, known at compile time"
)]
const STEP_COUNT: u8 = STEPS.len() as u8;

/// Where the splash is in its life.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    /// Steps are still being shown as they finish, and the wall filling.
    Loading,
    /// Everything is in: the loader's droplets go into its drop, since this
    /// moment.
    Gathering { since: f64 },
    /// The drop is growing over the window, since this moment.
    Opening { since: f64 },
    /// The drop covers the window; the app comes through it and the glass
    /// thins away (or, with nothing allowed to move, the splash fades),
    /// since this moment. Only once the drop has finished growing — the
    /// growing and the fade are two steps, one after the other, so each
    /// can be seen.
    Leaving { since: f64 },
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
    /// Kept up whatever the app says: `KOI_SPLASH=hold`, or brought
    /// back by hand to be looked at.
    hold: bool,
    /// Sent away by hand: it goes now, whether or not the app is ready.
    dismissed: bool,
    /// How many steps have been shown as finished, and how long after the
    /// splash appeared the last of them was.
    shown: u8,
    shown_at: f32,
    /// The library's posters, for the wall: from the cache at a start, from
    /// the server after signing in.
    posters: Posters,
    /// How many of the arrived posters are on the wall so far: they are let
    /// on one at a time, and pop in; and the earliest the next may.
    on_wall: usize,
    next_pop: f64,
    /// Where the wall's drift starts, in seconds: `0.0` at a start; after
    /// signing in, where the setup screen's wall had got to, so the wall
    /// does not jump when the splash takes over from it.
    drift_from: f32,
    /// Once the app knows who is signing in: the greeting that takes the
    /// name's place, and their avatar for the badge.
    greeting: Option<String>,
    avatar: Avatar,
    /// When the avatar first showed, on the motion clock.
    avatar_at: Option<f64>,
    /// Switching accounts (features/0021): the account being left — its
    /// face, and the words shown until the badge turns over to the new
    /// one; and when it turned (on the motion clock).
    leaving: Option<Leaving>,
    flip_at: Option<f64>,
    /// The new account's initial, for a badge with no picture to turn to.
    initial: Option<String>,
}

/// The account being left, while switching (features/0021).
#[derive(Debug)]
struct Leaving {
    avatar: Avatar,
    initial: String,
    name: String,
}

/// What the badge shows on one side.
#[derive(Clone, Copy)]
enum Face<'a> {
    Picture(TextureId, Vec2),
    Initial(&'a str),
    Film,
}

impl Splash {
    /// The splash for this start of the app.
    pub(crate) fn new(
        runtime: &tokio::runtime::Handle,
        cache_dir: &std::path::Path,
        ctx: &egui::Context,
    ) -> Self {
        let setting = std::env::var("KOI_SPLASH").unwrap_or_default();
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
    /// `KOI_SPLASH=off` gives, and what a scenario run starts with.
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
            posters: Posters::default(),
            on_wall: 0,
            next_pop: 0.0,
            drift_from: 0.0,
            greeting: None,
            avatar: Avatar::default(),
            avatar_at: None,
            leaving: None,
            flip_at: None,
            initial: None,
        }
    }

    /// The splash for switching accounts in this window (features/0021):
    /// the badge shows the account being left — `avatar`, or the initial of
    /// `name` — then turns over to `to_name`'s once it is known, and the
    /// splash goes on as at a start, over the wall in `posters`.
    pub(crate) fn switching(
        avatar: Avatar,
        name: &str,
        to_name: &str,
        posters: Posters,
        ctx: &egui::Context,
    ) -> Self {
        if motion::policy(ctx) == Policy::Off {
            return Self::skipped();
        }
        Self {
            posters,
            // Starting up is behind it: it shows signing in, then loading.
            shown: 1,
            leaving: Some(Leaving {
                avatar,
                initial: initial_of(name),
                name: name.to_owned(),
            }),
            initial: Some(initial_of(to_name)),
            ..Self::fresh()
        }
    }

    /// The splash again, after signing in from the setup screen: over the
    /// same wall the setup stood on — drifted as far, so nothing jumps —
    /// filling with `posters` from the server.
    pub(crate) fn after_sign_in(posters: Posters, ctx: &egui::Context) -> Self {
        if motion::policy(ctx) == Policy::Off {
            return Self::skipped();
        }
        Self {
            posters,
            drift_from: seconds(motion::now(ctx)),
            // Starting up and signing in are behind it already: it opens on
            // loading the library.
            shown: STEP_COUNT - 1,
            ..Self::fresh()
        }
    }

    /// Says who is signing in: `greeting` takes the name's place, and
    /// `avatar` comes into the badge once it has arrived.
    pub(crate) fn greet(&mut self, greeting: String, avatar: Avatar) {
        self.greeting = Some(greeting);
        self.avatar = avatar;
        self.avatar_at = None;
    }

    /// Whether it has greeted someone, and whether their avatar is on
    /// screen already.
    pub(crate) fn greeted(&self) -> bool {
        self.greeting.is_some()
    }
    pub(crate) fn avatar_shown(&self) -> bool {
        self.avatar.shown()
    }

    /// Whether the wall has nothing to show — the cache had no posters —
    /// while the splash is still up: worth fetching them from the server.
    pub(crate) fn wants_posters(&self) -> bool {
        !self.done() && self.posters.empty()
    }

    /// Posters for the wall, in place of what it has (nothing, see
    /// [`wants_posters`](Self::wants_posters)).
    pub(crate) fn fill_with(&mut self, posters: Posters) {
        self.posters = posters;
        self.on_wall = 0;
    }

    /// Shows the splash or sends it away — for looking at it (F4 in a dev
    /// build). Over, it comes back from its start and stays until this is
    /// called again; showing, it gathers, opens over the window and is
    /// gone. Returns whether it brought it back: the caller fills and
    /// greets only a splash brought back, so it looks as the signed-in user
    /// sees it — greeting one being sent away restarted its avatar, which
    /// flashed for a frame as it left.
    #[cfg(debug_assertions)]
    pub(crate) fn toggle(&mut self) -> bool {
        if self.done() {
            *self = Self {
                hold: true,
                ..Self::fresh()
            };
            true
        } else {
            self.dismissed = true;
            false
        }
    }

    /// Whether the splash is over.
    pub(crate) fn done(&self) -> bool {
        self.phase == Phase::Done
    }

    /// Draws the splash over the whole window, above everything else, and
    /// moves it along. `steps_done` is how many of [`STEPS`] the app has
    /// finished; with all of them done the app has its first screen.
    #[allow(clippy::too_many_lines, reason = "the splash's frame, drawn in order")]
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

        // The posters that have arrived go onto the wall one at a time.
        let arrived = self.posters.take_in(ctx);
        // Switching: the new account's posters come on once the badge has
        // turned over to it (owner, 2026-11-28).
        let turned_over = self.leaving.is_none()
            || self
                .flip_at
                .is_some_and(|at| seconds(now - at) >= splash::FLIP);
        if turned_over && self.on_wall < arrived.ready.len() && now >= self.next_pop {
            self.on_wall += 1;
            self.next_pop = now + splash::POP_EVERY;
        }
        // And the avatar: one on its way is waited for, and once here it
        // stays a moment before the splash ends — it used to arrive just as
        // the ending began, popping in and straight out.
        let avatar = self.avatar.take_in(ctx);
        // Switching: the picture of the account being left, too — the bar
        // may not have had it in yet.
        if let Some(leaving) = &mut self.leaving {
            let _ = leaving.avatar.take_in(ctx);
        }
        if avatar.is_some() && self.avatar_at.is_none() {
            self.avatar_at = Some(now);
        }
        // Switching: once the new face is known (or known to be none), and
        // the old one has been seen a moment, the badge turns over.
        if self.leaving.is_some()
            && self.flip_at.is_none()
            && self.greeting.is_some()
            && !self.avatar.pending()
            && elapsed >= splash::FLIP_AFTER
        {
            self.flip_at = Some(now);
        }
        let flip = self.flip_at.map(|at| seconds(now - at) / splash::FLIP);
        let flipped = flip.is_some_and(|flip| flip >= 1.0);
        let avatar_settled = flipped || self.leaving.is_none();
        let avatar_settled = avatar_settled
            && !self.avatar.pending()
            && self
                .avatar_at
                .is_none_or(|at| seconds(now - at) >= splash::AVATAR_HOLD);
        let wall_full =
            (self.posters.complete() && self.on_wall >= arrived.ready.len() && avatar_settled)
                || elapsed >= splash::FILL_MAX;
        let wall = Wall {
            total: arrived.total,
            ready: arrived.ready.iter().take(self.on_wall).copied().collect(),
        };
        self.advance(now, elapsed, steps_done, moving, wall_full);

        // A splash brought back is a new one: its animations start afresh.
        let id = Id::unique("koi.splash").with(started.to_bits());
        // How much of the splash is left: all of it, until it is leaving;
        // then it fades on the clock over `splash::FADE`.
        let faded = match self.phase {
            Phase::Leaving { since } => (seconds(now - since) / splash::FADE).min(1.0),
            _ => 0.0,
        };
        let leaving = matches!(self.phase, Phase::Leaving { .. });
        let staying = 1.0 - ease(faded);
        let screen = ctx.content_rect();
        if leaving && faded >= 1.0 {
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
            gathered: match self.phase {
                Phase::Gathering { since } => Some(seconds(now - since)),
                _ => None,
            },
            opened: match self.phase {
                Phase::Opening { since } => Some(seconds(now - since)),
                Phase::Leaving { .. } => Some(splash::OPEN),
                _ => None,
            },
            staying,
            shown: self.shown,
            wall,
            wall_drift: self.drift_from + elapsed,
            greeting: self.greeting.clone(),
            avatar,
            leaving: self.leaving.as_ref().map(|leaving| {
                (
                    leaving.avatar.picture(),
                    leaving.initial.clone(),
                    leaving.name.clone(),
                )
            }),
            flip,
            initial: self.initial.clone(),
        };
        // Its own layer above everything, drawn from its very first frame.
        // (An `egui::Area` is not: the first time one appears it is laid
        // out invisibly to learn its size, and for that frame whatever is
        // under it shows through, and the library flashed.)
        let mut ui = egui::Ui::new(
            ctx.clone(),
            id.with("area"),
            UiBuilder::new()
                .layer_id(LayerId::new(Order::Foreground, id.with("area")))
                .max_rect(screen),
        );
        ui.set_clip_rect(screen);
        // Nothing under the splash can be pressed through it.
        let _ = ui.allocate_rect(screen, Sense::click_and_drag());
        scene.paint(&mut ui, screen);

        // The wall drifts and the loader turns by the clock, not by any
        // input: keep the frames coming while that is so. With nothing
        // moving, look in now and then for the next step.
        if moving {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    /// Shows the next finished step when it is time to, and moves from
    /// loading to gathering once all are shown and the wall is full, then
    /// on to opening and to leaving.
    fn advance(&mut self, now: f64, elapsed: f32, steps_done: u8, moving: bool, wall_full: bool) {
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
            let settled = elapsed - self.shown_at >= splash::SETTLE && wall_full;
            if self.shown >= STEP_COUNT && (settled || self.dismissed) {
                // With nothing allowed to move there is no gathering and no
                // opening: straight to the cross-fade.
                self.phase = if moving {
                    Phase::Gathering { since: now }
                } else {
                    Phase::Leaving { since: now }
                };
            }
        }
        if let Phase::Gathering { since } = self.phase
            && seconds(now - since) >= splash::GATHER
        {
            self.phase = Phase::Opening { since: now };
        }
        if let Phase::Opening { since } = self.phase
            && seconds(now - since) >= splash::OPEN
        {
            self.phase = Phase::Leaving { since: now };
        }
    }
}

/// Where the splash's parts go, for a window `screen`: a column in the
/// middle — the logo, the badge, the greeting, the step in words — and the
/// loader under it. The column is always the same height, so nothing moves
/// as its words change.
#[derive(Clone, Copy, Debug)]
struct Place {
    column: Rect,
    logo: Rect,
    badge: Rect,
    title: Pos2,
    step: Pos2,
    loader: Pos2,
}

impl Place {
    fn of(screen: Rect) -> Self {
        let title = text::line_height(text::title().size);
        let step = text::line_height(text::body().size);
        let loader = 2.0 * glass_loader::reach(splash::LOADER);
        let height = splash::LOGO.y
            + space::L
            + setup::BADGE
            + space::M
            + title
            + space::XS
            + step
            + space::L
            + loader;
        let column = Rect::from_center_size(screen.center(), Vec2::new(setup::COLUMN, height));
        let mut y = column.top();
        let logo = Rect::from_center_size(
            egui::pos2(column.center().x, y + splash::LOGO.y * 0.5),
            splash::LOGO,
        );
        y += splash::LOGO.y + space::L;
        let badge = Rect::from_center_size(
            egui::pos2(column.center().x, y + setup::BADGE * 0.5),
            Vec2::splat(setup::BADGE),
        );
        y += setup::BADGE + space::M;
        let title_at = egui::pos2(column.center().x, y + title * 0.5);
        y += title + space::XS;
        let step_at = egui::pos2(column.center().x, y + step * 0.5);
        y += step + space::L;
        Self {
            column,
            logo,
            badge,
            title: title_at,
            step: step_at,
            loader: egui::pos2(column.center().x, y + loader * 0.5),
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
    /// Whether it is still loading (not yet gathering or opening).
    loading: bool,
    /// How long the loader's droplets have been going into its drop, at
    /// the end, if they are.
    gathered: Option<f32>,
    /// How long the drop has been growing over the window, at the end, if
    /// it is (the whole of [`splash::OPEN`] once it is leaving).
    opened: Option<f32>,
    /// `1.0` until the splash is leaving, then down to `0.0`.
    staying: f32,
    /// How many steps are shown as finished.
    shown: u8,
    /// The posters on the wall, and how far it has drifted, in seconds.
    wall: Wall,
    wall_drift: f32,
    /// Who is signing in, once known: the words in place of the name, and
    /// their avatar (texture and size), once it has arrived.
    greeting: Option<String>,
    avatar: Option<(TextureId, Vec2)>,
    /// Switching accounts: the account being left (its picture, initial
    /// and name); how far the badge has turned over (0 to 1, once it has
    /// started); and the new account's initial.
    leaving: Option<LeavingBadge>,
    flip: Option<f32>,
    initial: Option<String>,
}

impl Scene {
    /// The wall; the column; and over them the loader's glass, which at the
    /// end grows over the window.
    fn paint(&self, ui: &mut egui::Ui, screen: Rect) {
        let ctx = ui.ctx().clone();
        let id = self.id;
        let place = Place::of(screen);
        let drift = if self.moving { self.wall_drift } else { 0.0 };
        let opening = self.opened.is_some();
        // With motion, leaving is the glass thinning away over the app.
        // Without, it is the whole splash fading.
        let (strength, layer) = if self.moving {
            (self.staying, 1.0)
        } else {
            (1.0, self.staying)
        };
        // The drop grows over the window on the clock, easing in and out
        // over [`splash::OPEN`] — slow enough to watch.
        let grown = self.opened.map_or(0.0, |since| since / splash::OPEN);
        let open = if self.moving { ease(grown) } else { 0.0 };
        let arrive = motion::presence(&ctx, id.with("arrive"), true, Preset::Bouncy);
        let chrome = motion::animate(
            &ctx,
            id.with("chrome"),
            if self.loading { 1.0 } else { 0.0 },
            Preset::Fade,
        );
        let words = (chrome * arrive.opacity).clamp(0.0, 1.0);

        // The drop: the loader's, at first; at the end it grows from where
        // it is until it covers the window, and its glass grows with it.
        let unit = |amount: f32| amount.clamp(0.0, 1.0);
        let small = splash::LOADER;
        let radius = small + (cover_from(place.loader, screen) - small) * unit(open);
        let grain = small / splash::DROP + (scale_for(screen) - small / splash::DROP) * unit(open);
        let area = if open > 0.001 {
            screen
        } else {
            glass_loader::area(place.loader, small).intersect(screen)
        };

        // The wall is grey; what the glass shows is the wall in colour. So
        // the colour is drawn first and remembered for the glass, and the
        // grey is drawn over it for everything else. As the drop opens, the
        // colour gives way to the app under the splash — which is then what
        // the glass shows, and at last all there is.
        let through = if self.moving { 1.0 } else { 0.0 };
        if self.moving {
            // While the drop grows, the glass shows the wall in colour —
            // spreading over the window. Only once it has grown does the app
            // come through, as the glass thins away: two steps, one after
            // the other.
            let app = 1.0 - self.staying;
            ui.set_opacity(layer * (1.0 - unit(app)));
            backdrop::wall(ui, id, screen, drift, &self.wall, Tone::Colour);
            // The loader's light, for its glass to bend; it fades as the
            // drop grows, when there is the whole wall to bend instead.
            glass_loader::backlight(
                ui.painter(),
                place.loader,
                small,
                (1.0 - unit(open)) * unit(arrive.opacity),
            );
            drops::capture_under(ui, area);
        }
        ui.set_opacity(layer);
        backdrop::wall(ui, id, screen, drift, &self.wall, Tone::Grey);
        backdrop::shade(ui.painter(), screen);

        // The column, under the glass, so the drop bends it as it grows
        // over it.
        if words > 0.003 {
            dim_behind(ui.painter(), place.column, words);
            self.badge(ui, place.badge, words);
            self.words(ui, place, words);
        }

        let time = if self.moving { self.elapsed } else { 0.0 };
        let gather = match self.gathered {
            Some(since) => since / splash::GATHER,
            None if opening => 1.0,
            None => 0.0,
        };
        let (beads, count) = glass_loader::beads(
            &ctx,
            id.with("loader"),
            place.loader,
            radius * unit(arrive.progress).max(0.05),
            time,
            gather,
        );
        let mut look = glass_loader::look(splash::DROP * grain);
        // Opened wide, a glint would be a long bright line along the rim:
        // it goes as the drop grows.
        look.glint *= 1.0 - unit(open);
        look.strength = unit(strength) * unit(arrive.progress);
        look.reveal = through;
        look.zoom = 1.0 + splash::ZOOM * unit(open) * unit(strength);
        look.opacity = unit(layer) * unit(arrive.opacity);
        drops::drops(ui, area, beads.get(..count).unwrap_or(&beads), look);
    }

    /// The round glass badge at the column's top: a film icon until the
    /// user's avatar has arrived, which then pops in over it. Switching
    /// accounts, it shows the account being left and turns over to the new
    /// one.
    fn badge(&self, ui: &mut egui::Ui, rect: Rect, opacity: f32) {
        if let Some((picture, initial, _)) = &self.leaving {
            let old = picture.map_or(Face::Initial(initial), |(t, s)| Face::Picture(t, s));
            let new = match (self.avatar, &self.initial) {
                (Some((t, s)), _) => Face::Picture(t, s),
                (None, Some(initial)) => Face::Initial(initial),
                (None, None) => Face::Film,
            };
            self.coin(ui, rect, old, new, opacity);
            return;
        }
        let body = Liquid::new(Glass::Standard)
            .radius(CAPSULE)
            .opacity(opacity)
            .paint(ui, self.id.with("badge"), rect, &Interaction::rest());
        let arrived = self.avatar.map_or(0.0, |_| {
            motion::animate_from(ui.ctx(), self.id.with("avatar"), 0.0, 1.0, Preset::Bouncy)
                .max(0.0)
        });
        let _ = label::draw(
            ui.painter(),
            body.rect.center(),
            Align2::CENTER_CENTER,
            &lucide::FILM.to_string(),
            icon::font(setup::BADGE_ICON),
            color::TEXT.gamma_multiply(opacity * (1.0 - arrived).clamp(0.0, 1.0)),
        );
        if let Some((texture, size)) = self.avatar {
            // Inside the glass's rim, grown in from small.
            let side = (body.rect.width() - 2.0 * splash::AVATAR_INSET) * arrived;
            let disc = Rect::from_center_size(body.rect.center(), Vec2::splat(side));
            ui.painter().add(
                egui::epaint::RectShape::filled(
                    disc,
                    side * 0.5,
                    Color32::WHITE.gamma_multiply((opacity * arrived).clamp(0.0, 1.0)),
                )
                .with_texture(texture, middle_square(size)),
            );
        }
    }

    /// Switching accounts (features/0021): the badge as a coin turning
    /// over, from the `old` face to the `new` — glass and all. It eases in
    /// and out, lifts towards you as it turns, each face darkens as it
    /// turns from the light, and it lands a touch large and settles back.
    fn coin(&self, ui: &mut egui::Ui, rect: Rect, old: Face<'_>, new: Face<'_>, opacity: f32) {
        use std::f32::consts::PI;
        let turned = ease(self.flip.unwrap_or(0.0).clamp(0.0, 1.0));
        let angle = PI * turned;
        // How much of the face is turned towards you: 1 flat on, 0 edge-on.
        let facing = angle.cos().abs();
        let lift = 1.0 + splash::FLIP_LIFT * angle.sin();
        let landed = if self.flip.is_some_and(|flip| flip >= 1.0) {
            motion::animate_from(
                ui.ctx(),
                self.id.with("coin-landed"),
                splash::FLIP_LAND,
                1.0,
                Preset::Bouncy,
            )
        } else {
            1.0
        };
        let scale = lift * landed;
        let width = facing.max(0.04);
        let glass = Rect::from_center_size(
            rect.center(),
            Vec2::new(rect.width() * width, rect.height()) * scale,
        );
        let _ = Liquid::new(Glass::Standard)
            .radius(CAPSULE)
            .opacity(opacity)
            .paint(ui, self.id.with("badge"), glass, &Interaction::rest());
        let side = (rect.width() - 2.0 * splash::AVATAR_INSET) * scale;
        let disc = Rect::from_center_size(rect.center(), Vec2::new(side * width, side));
        let light = splash::FLIP_SHADE + (1.0 - splash::FLIP_SHADE) * facing;
        let face = if turned < 0.5 { old } else { new };
        face_in(ui.painter(), disc, face, width, light, opacity);
    }

    /// The title — the app's name, until the greeting takes its place —
    /// and the step under way, in words. Switching accounts, the name of
    /// the account being left, until the badge has turned halfway.
    fn words(&self, ui: &egui::Ui, place: Place, opacity: f32) {
        let before_turn = self.flip.is_none_or(|flip| flip < 0.5);
        if let (Some((_, _, name)), true) = (&self.leaving, before_turn) {
            let _ = label::draw(
                ui.painter(),
                place.title,
                Align2::CENTER_CENTER,
                name,
                text::title(),
                color::TEXT.gamma_multiply(opacity),
            );
            self.step_and_logo(ui, place, opacity);
            return;
        }
        let painter = ui.painter();
        let greeted = motion::animate(
            ui.ctx(),
            self.id.with("greeted"),
            if self.greeting.is_some() { 1.0 } else { 0.0 },
            Preset::Fade,
        )
        .clamp(0.0, 1.0);
        if let Some(greeting) = &self.greeting {
            let _ = label::draw(
                painter,
                place.title,
                Align2::CENTER_CENTER,
                greeting,
                text::title(),
                color::TEXT.gamma_multiply(opacity * greeted),
            );
        }
        self.step_and_logo(ui, place, opacity);
    }

    /// The logo at the column's top and the step under way, in words.
    fn step_and_logo(&self, ui: &egui::Ui, place: Place, opacity: f32) {
        let painter = ui.painter();
        // The logo, at the column's top, on a `Ui` of its own so it — its
        // glass too — fades with the rest.
        let mut logo = egui::Ui::new(
            ui.ctx().clone(),
            self.id.with("logo"),
            egui::UiBuilder::new()
                .layer_id(ui.layer_id())
                .max_rect(place.logo),
        );
        logo.set_opacity(opacity);
        crate::brand::koi(&mut logo, place.logo);
        let step = STEPS
            .get(usize::from(self.shown))
            .copied()
            .unwrap_or("Ready");
        let _ = label::draw(
            painter,
            place.step,
            Align2::CENTER_CENTER,
            step,
            text::body(),
            color::TEXT_SECONDARY.gamma_multiply(opacity),
        );
    }
}

/// A soft dark pool behind the column, so its words read over the wall,
/// fading out round it — as on the setup screen.
fn dim_behind(painter: &egui::Painter, column: Rect, opacity: f32) {
    const SPOKES: u32 = 48;
    let centre = column.center();
    let radii = column.size() * 0.5 + Vec2::splat(setup::DIM_REACH);
    let mut mesh = Mesh::default();
    mesh.colored_vertex(centre, Color32::BLACK.gamma_multiply(setup::DIM * opacity));
    for spoke in 0..SPOKES {
        #[allow(clippy::cast_precision_loss, reason = "a few dozen spokes")]
        let angle = std::f32::consts::TAU * spoke as f32 / SPOKES as f32;
        let at = centre + Vec2::new(angle.cos() * radii.x, angle.sin() * radii.y);
        mesh.colored_vertex(at, Color32::TRANSPARENT);
    }
    for spoke in 0..SPOKES {
        mesh.add_triangle(0, 1 + spoke, 1 + (spoke + 1) % SPOKES);
    }
    painter.add(mesh);
}

/// One side of the switching badge in `disc` (already squeezed to
/// `width` of its round, 1 flat on), lit by `light` (1: full).
fn face_in(
    painter: &egui::Painter,
    disc: Rect,
    face: Face<'_>,
    width: f32,
    light: f32,
    opacity: f32,
) {
    let width = width.clamp(0.0, 1.0);
    if width <= 0.05 {
        return;
    }
    let lit = |color: Color32| {
        let dim = |c: u8| {
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a channel times a light in 0..=1"
            )]
            let lit = (f32::from(c) * light.clamp(0.0, 1.0)).round() as u8;
            lit
        };
        Color32::from_rgba_premultiplied(dim(color.r()), dim(color.g()), dim(color.b()), color.a())
            .gamma_multiply(opacity)
    };
    let glass = disc;
    match face {
        Face::Picture(texture, size) => {
            painter.add(
                egui::epaint::RectShape::filled(
                    disc,
                    egui::CornerRadius::same(255),
                    lit(Color32::WHITE),
                )
                .with_texture(texture, middle_square(size)),
            );
        }
        Face::Initial(initial) => {
            // On the glass itself, squeezed with the card: drawn at its width.
            let font = egui::FontId::new(text::title().size * width.max(0.2), text::title().family);
            label::draw_centred_ink(painter, glass.center(), initial, font, lit(color::TEXT));
        }
        Face::Film => {
            label::draw_centred_ink(
                painter,
                glass.center(),
                &lucide::FILM.to_string(),
                icon::font(setup::BADGE_ICON * width.max(0.2)),
                lit(color::TEXT),
            );
        }
    }
}

/// A name's initial, in capitals.
fn initial_of(name: &str) -> String {
    name.trim()
        .chars()
        .next()
        .map_or_default(|c| c.to_uppercase().collect())
}

/// The middle square of a picture `size` big, as texture coordinates — so
/// a picture that isn't square fills a circle without being squeezed.
#[must_use]
pub(crate) fn middle_square(size: Vec2) -> Rect {
    if size.x <= 0.0 || size.y <= 0.0 {
        return Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0));
    }
    let shorter = size.x.min(size.y);
    Rect::from_center_size(
        egui::pos2(0.5, 0.5),
        Vec2::new(shorter / size.x, shorter / size.y),
    )
}

/// Smoothstep: eases in and out, `0.0..=1.0` in and out.
#[must_use]
fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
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

/// How the opened drop's glass is scaled for a window this size: in step
/// with its shorter side, within limits.
#[must_use]
fn scale_for(screen: Rect) -> f32 {
    let (least, most) = splash::SCALE;
    (screen.width().min(screen.height()) / splash::REFERENCE).clamp(least, most)
}

/// The radius at which a drop round `centre` covers `screen` whole — to its
/// furthest corner, with the band along its edge that bends light, and its
/// shadow, off screen too.
#[must_use]
fn cover_from(centre: Pos2, screen: Rect) -> f32 {
    let furthest = [
        screen.left_top(),
        screen.right_top(),
        screen.left_bottom(),
        screen.right_bottom(),
    ]
    .into_iter()
    .map(|corner| (corner - centre).length())
    .fold(0.0_f32, f32::max);
    furthest + (splash::BEVEL + splash::OVER) * scale_for(screen)
}

/// The account being left while switching: its picture, initial and name.
type LeavingBadge = (Option<(TextureId, Vec2)>, String, String);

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
            let body = (shape.size - shape.depth) * splash::DROP;
            assert!(body > splash::BEVEL, "{body}");
            assert!(shape.corner <= shape.size, "a corner larger than the shape");
        }
    }

    /// Opened from wherever the loader is, the drop's edge is off screen.
    #[test]
    fn opened_the_drop_covers_the_window_from_the_loader() {
        let screen = Rect::from_min_size(pos2(0.0, 0.0), Vec2::new(1100.0, 720.0));
        let place = Place::of(screen);
        assert!(
            place.loader.y > screen.center().y,
            "the loader is below the middle"
        );
        let radius = cover_from(place.loader, screen);
        for corner in [screen.left_top(), screen.right_top(), screen.left_bottom()] {
            assert!(radius - (corner - place.loader).length() >= splash::BEVEL);
        }
    }

    /// The column's parts are in order, inside it, and the loader under
    /// the words.
    #[test]
    fn the_column_holds_logo_badge_title_step_and_loader_in_order() {
        let screen = Rect::from_min_size(pos2(0.0, 0.0), Vec2::new(1100.0, 720.0));
        let place = Place::of(screen);
        assert!(place.logo.bottom() < place.badge.top());
        assert!(place.column.contains_rect(place.logo));
        assert!(place.badge.bottom() < place.title.y);
        assert!(place.title.y < place.step.y);
        assert!(place.step.y < place.loader.y);
        assert!(place.column.contains(place.loader));
        assert!(place.column.contains(place.badge.center()));
    }

    #[test]
    fn it_stays_while_the_app_loads_and_goes_once_it_is_ready() {
        let mut stage = Stage::new();
        let mut it = Splash::fresh();
        // Five seconds with only the first step done: still there, the one
        // step shown.
        for _ in 0..300 {
            stage.frame(vec![], |ui| it.show(ui.ctx(), 1));
        }
        assert_eq!(it.phase, Phase::Loading);
        assert_eq!(it.shown, 1);
        // The wall in colour, remembered for the glass; the badge's glass;
        // the logo's lens; and the loader's.
        assert_eq!(stage.glass.len(), 4);

        // Everything done: it opens, thins and is gone — and then draws
        // nothing.
        let mut frames = 0;
        while !it.done() {
            stage.frame(vec![], |ui| it.show(ui.ctx(), STEP_COUNT));
            frames += 1;
            assert!(frames < 400, "the splash never left");
        }
        stage.frame(vec![], |ui| it.show(ui.ctx(), STEP_COUNT));
        assert_eq!(stage.glass, Vec::<Rect>::new());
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
        assert!(it.toggle(), "brought back");
        // The app is ready all along; it stays regardless, a step short.
        for _ in 0..300 {
            stage.frame(vec![], |ui| it.show(ui.ctx(), STEP_COUNT));
        }
        assert_eq!(it.phase, Phase::Loading);
        assert_eq!(it.shown, 1);

        assert!(!it.toggle(), "sent away, not brought back");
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

    /// The ending is two steps, one after the other (they used to run
    /// together): the drop grows over the window for `OPEN`, and only then
    /// does it fade, for `FADE`.
    #[test]
    fn the_drop_grows_first_and_fades_after() {
        let mut stage = Stage::new();
        let mut it = Splash::fresh();
        let (mut growing, mut fading) = (0_u32, 0_u32);
        let mut frames = 0;
        while !it.done() {
            stage.frame(vec![], |ui| it.show(ui.ctx(), STEP_COUNT));
            match it.phase {
                Phase::Opening { .. } => {
                    assert_eq!(fading, 0, "growing again after the fade began");
                    growing += 1;
                }
                Phase::Leaving { .. } => fading += 1,
                _ => {}
            }
            frames += 1;
            assert!(frames < 600, "the splash never left");
        }
        // At 60 frames a second, each for about as long as it should.
        let close =
            |frames: u32, seconds: f32| (f64::from(frames) / 60.0 - f64::from(seconds)).abs() < 0.1;
        assert!(close(growing, splash::OPEN), "grew for {growing} frames");
        assert!(close(fading, splash::FADE), "faded for {fading} frames");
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

    /// A poster in one flat colour, and a stand-in avatar wider than tall.
    fn poster(hue: u8) -> egui::ColorImage {
        egui::ColorImage::new(
            [24, 36],
            vec![Color32::from_rgb(hue, 255 - hue, 128); 24 * 36],
        )
    }
    fn avatar_picture() -> egui::ColorImage {
        let (width, height) = (80_usize, 56_usize);
        let mut pixels = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                #[allow(clippy::cast_precision_loss, reason = "a tiny test picture")]
                let (dx, dy) = (x as f32 - 40.0, y as f32 - 28.0);
                pixels.push(if dx.hypot(dy) < 12.0 {
                    Color32::from_rgb(240, 225, 200)
                } else if y < height / 2 {
                    Color32::from_rgb(214, 120, 64)
                } else {
                    Color32::from_rgb(52, 92, 160)
                });
            }
        }
        egui::ColorImage::new([width, height], pixels)
    }

    /// After signing in: twelve posters on their way, greeted, an avatar.
    fn signed_in(ctx: &egui::Context) -> Splash {
        let pictures: Vec<_> = (0..12).map(|n| poster(n * 20)).collect();
        let mut it = Splash::after_sign_in(Posters::from_pictures(ctx, &pictures), ctx);
        it.greet("Welcome, Alex".to_owned(), Avatar::ready(avatar_picture()));
        it
    }

    /// After signing in the posters go onto the wall one at a time, and
    /// the drop doesn't open until every one is on — even with the app
    /// ready from the first frame.
    #[test]
    fn after_signing_in_it_fills_the_wall_before_it_opens() {
        let mut stage = Stage::new();
        let mut it = signed_in(&stage.ctx);
        // Half the time twelve posters take to go on, at 60 frames a second.
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a few dozen frames"
        )]
        let half_way = (splash::POP_EVERY * 6.0 * 60.0).round() as usize;
        for _ in 0..half_way {
            stage.frame(vec![], |ui| it.show(ui.ctx(), STEP_COUNT));
        }
        assert_eq!(it.phase, Phase::Loading, "half-way, still filling");
        assert!(
            it.on_wall > 0 && it.on_wall < 12,
            "one at a time: {}",
            it.on_wall
        );
        let mut frames = 0;
        while it.phase == Phase::Loading {
            stage.frame(vec![], |ui| it.show(ui.ctx(), STEP_COUNT));
            frames += 1;
            assert!(frames < 600, "never opened");
        }
        assert_eq!(it.on_wall, 12, "opens only once the wall is full");
        while !it.done() {
            stage.frame(vec![], |ui| it.show(ui.ctx(), STEP_COUNT));
            frames += 1;
            assert!(frames < 1000, "never left");
        }
    }

    /// What it looks like part-way: posters popping in, the greeting in the
    /// name's place, the avatar in the badge, the loader under the words.
    #[test]
    fn after_signing_in_it_greets_the_user() {
        use crate::ui_test;
        let mut harness = ui_test::harness([1100.0, 720.0], None::<Splash>, |ui, it| {
            let ctx = ui.ctx().clone();
            it.get_or_insert_with(|| signed_in(&ctx))
                .show(&ctx, STEP_COUNT);
        });
        ui_test::settle(&mut harness, 0.55);
        ui_test::snapshot(&mut harness, "splash_after_sign_in");
    }

    /// Switching accounts (features/0021): the badge shows the account
    /// being left and its name, then turns over to the new one — here
    /// without a picture, so its initial — and the greeting.
    #[test]
    fn switching_turns_the_badge_from_the_old_account_to_the_new() {
        use crate::ui_test;
        let mut harness = ui_test::harness([1100.0, 720.0], None::<Splash>, |ui, it| {
            let ctx = ui.ctx().clone();
            it.get_or_insert_with(|| {
                let pictures: Vec<_> = (0..12).map(|n| poster(n * 20)).collect();
                let mut it = Splash::switching(
                    Avatar::ready(avatar_picture()),
                    "Martijn",
                    "TestUser",
                    Posters::from_pictures(&ctx, &pictures),
                    &ctx,
                );
                it.greet("Welcome back, TestUser".to_owned(), Avatar::default());
                it
            })
            .show(&ctx, 1);
        });
        ui_test::settle(&mut harness, 0.4);
        ui_test::snapshot(&mut harness, "splash_switching_from");
        // A third of the way through the turn: the coin narrowed, lifted,
        // the old face dimmed; no posters yet.
        ui_test::settle(&mut harness, splash::FLIP_AFTER - 0.4 + splash::FLIP * 0.3);
        ui_test::snapshot(&mut harness, "splash_switching_turning");
        ui_test::settle(&mut harness, splash::FLIP * 0.7 + 1.0);
        ui_test::snapshot(&mut harness, "splash_switching_to");
    }

    /// An avatar arriving late is waited for, and shown for a moment
    /// before the ending — it used to pop in and straight out again.
    #[test]
    fn a_late_avatar_is_shown_a_while_before_the_end() {
        let mut stage = Stage::new();
        let pictures: Vec<_> = (0..4).map(|n| poster(n * 50)).collect();
        let mut it =
            Splash::after_sign_in(Posters::from_pictures(&stage.ctx, &pictures), &stage.ctx);
        let (avatar, send) = Avatar::later();
        it.greet("Welcome, Alex".to_owned(), avatar);
        // Two seconds with everything else ready: still waiting for it.
        for _ in 0..120 {
            stage.frame(vec![], |ui| it.show(ui.ctx(), STEP_COUNT));
        }
        assert_eq!(it.phase, Phase::Loading, "waits for the avatar");
        send.send(avatar_picture()).unwrap();
        let mut shown_for = 0_u32;
        while it.phase == Phase::Loading {
            stage.frame(vec![], |ui| it.show(ui.ctx(), STEP_COUNT));
            shown_for += 1;
            assert!(shown_for < 300, "never ended");
        }
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "frames"
        )]
        let least = (splash::AVATAR_HOLD * 60.0) as u32;
        assert!(
            shown_for + 2 >= least,
            "ended {shown_for} frames after it came"
        );
    }

    /// An avatar that never comes — the fetch failed — holds nothing up.
    #[test]
    fn a_failed_avatar_holds_nothing_up() {
        let mut stage = Stage::new();
        let mut it = Splash::after_sign_in(Posters::default(), &stage.ctx);
        let (avatar, send) = Avatar::later();
        drop(send);
        it.greet("Welcome, Alex".to_owned(), avatar);
        let mut frames = 0;
        while it.phase == Phase::Loading {
            stage.frame(vec![], |ui| it.show(ui.ctx(), STEP_COUNT));
            frames += 1;
        }
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "frames"
        )]
        let limit = (splash::FILL_MAX * 60.0) as u32;
        assert!(frames < limit / 2, "waited {frames} frames for nothing");
    }

    #[test]
    fn with_motion_off_there_is_no_splash() {
        let mut stage = Stage::new();
        motion::update_settings(&stage.ctx, |s| s.forced = Some(Policy::Off));
        let mut it = Splash::fresh();
        stage.frame(vec![], |ui| it.show(ui.ctx(), 0));
        stage.frame(vec![], |ui| it.show(ui.ctx(), 0));
        assert!(it.done());
        assert_eq!(stage.glass, Vec::<Rect>::new());
    }
}
