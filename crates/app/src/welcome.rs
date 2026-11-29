//! The welcome tour (features/0023): shown once, the first time someone is
//! signed in, before the setup (`crate::first_setup`). It lights up one
//! real part of the window at a time — the library bar, Home's rows,
//! search, watch together, the account menu — with a card beside it saying
//! what it does, then opens a film's page and does the same there. It can
//! be skipped at any point (Escape, or Skip), and Settings → About shows it
//! again.
//!
//! The parts it points at say where they are each frame ([`spot`]). A step
//! whose part isn't on the screen (no Continue watching yet) is passed by;
//! while a film's page is still loading, the step before stays up.
//!
//! The tour only says what it was asked ([`Outcome`]); the app opens and
//! leaves the film's page and remembers that the tour was seen
//! (`Config::welcome_seen`).

mod spotlight;
#[cfg(test)]
mod tests;

use eframe::egui::{self, Area, Id, Key, Order, Rect, Sense};

use crate::media::MediaCard;
use crate::ui::material;
use crate::ui::popup;
use crate::ui::tokens::welcome as tokens;
use crate::widgets::icon::lucide;

/// The names of the tour's controls.
pub(crate) const NEXT: &str = "Next";
pub(crate) const DONE: &str = "Set up the player";
pub(crate) const BACK: &str = "Back";
pub(crate) const SKIP: &str = "Skip";
pub(crate) const DOTS: &str = "Welcome tour";

/// A part of the window the tour can point at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Spot {
    Libraries,
    Hero,
    Continue,
    Search,
    Together,
    Account,
    FilmAbout,
    FilmPlay,
    Back,
    /// The detail card's Enlarge corner.
    Enlarge,
    /// The player's controls: play and the volume, the timeline, the
    /// tracks and the rest, and the Skip intro button.
    PlayerControls,
    PlayerBar,
    PlayerTracks,
    PlayerSkip,
}

/// Says where `spot` is on this frame. Cheap; called by the parts the tour
/// points at as they are drawn, whether or not the tour is showing.
pub(crate) fn spot(ctx: &egui::Context, spot: Spot, rect: Rect) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(spot_id(spot), (rect, pass)));
}

/// Where `spot` was drawn on this frame or the one before, if it was.
fn spot_rect(ctx: &egui::Context, spot: Spot) -> Option<Rect> {
    let pass = ctx.cumulative_pass_nr();
    ctx.data(|d| d.get_temp::<(Rect, u64)>(spot_id(spot)))
        .filter(|(rect, at)| pass.saturating_sub(*at) <= 1 && rect.is_positive())
        .map(|(rect, _)| rect)
}

fn spot_id(spot: Spot) -> Id {
    Id::unique(("koi.welcome.spot", spot))
}

/// Where a step happens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// On Home.
    Home,
    /// On the film's detail card — how an item opens by default.
    Card,
    /// On the film's detail page — how it opens with Settings saying so.
    Page,
    /// In the demo player, full screen (`crate::demo`).
    Player,
}

impl Stage {
    fn film(self) -> bool {
        matches!(self, Self::Card | Self::Page)
    }
}

struct Step {
    stage: Stage,
    spot: Option<Spot>,
    glyph: char,
    title: &'static str,
    words: &'static str,
}

const STEPS: [Step; 18] = [
    Step {
        stage: Stage::Home,
        spot: None,
        glyph: lucide::SPARKLES,
        title: "Welcome to Koi",
        words: "Let's take a quick look around. You can skip this anytime.",
    },
    Step {
        stage: Stage::Home,
        spot: Some(Spot::Libraries),
        glyph: lucide::LIBRARY,
        title: "Your libraries",
        words: "All your libraries are up here. Click one to jump in.",
    },
    Step {
        stage: Stage::Home,
        spot: Some(Spot::Hero),
        glyph: lucide::STAR,
        title: "Featured",
        words: "A few picks from your server. Hit Play, or More info for the details.",
    },
    Step {
        stage: Stage::Home,
        spot: Some(Spot::Continue),
        glyph: lucide::HISTORY,
        title: "Continue watching",
        words: "Anything you've started, plus the next episode of shows you're watching.",
    },
    Step {
        stage: Stage::Home,
        spot: Some(Spot::Together),
        glyph: lucide::USERS,
        title: "Watch together",
        words: "Start a group to watch in sync with friends. Play, pause and seek together.",
    },
    Step {
        stage: Stage::Home,
        spot: Some(Spot::Search),
        glyph: lucide::SEARCH,
        title: "Search",
        words: "Find anything on your server. Ctrl+F works too.",
    },
    Step {
        stage: Stage::Home,
        spot: Some(Spot::Account),
        glyph: lucide::CIRCLE_USER,
        title: "Your account",
        words: "Switch users, sign out, or open Settings from here.",
    },
    Step {
        stage: Stage::Card,
        spot: Some(Spot::FilmAbout),
        glyph: lucide::PANEL_TOP,
        title: "Details",
        words: "Click anything to see its details here: the story, the cast, and more if you scroll.",
    },
    Step {
        stage: Stage::Card,
        spot: Some(Spot::FilmPlay),
        glyph: lucide::PLAY,
        title: "Play",
        words: "Picks up where you left off. Pick the audio and subtitles right here.",
    },
    Step {
        stage: Stage::Card,
        spot: Some(Spot::Enlarge),
        glyph: lucide::MAXIMIZE_2,
        title: "Full page",
        words: "Opens it as a full page. You can make that the default in Settings.",
    },
    Step {
        stage: Stage::Page,
        spot: Some(Spot::FilmAbout),
        glyph: lucide::FILM,
        title: "Details",
        words: "The story, runtime, rating, and how far you got.",
    },
    Step {
        stage: Stage::Page,
        spot: Some(Spot::FilmPlay),
        glyph: lucide::PLAY,
        title: "Play",
        words: "Picks up where you left off. Trailer opens in your browser.",
    },
    Step {
        stage: Stage::Page,
        spot: Some(Spot::Back),
        glyph: lucide::CHEVRON_LEFT,
        title: "Going back",
        words: "Takes you back to where you were, like in a browser.",
    },
    Step {
        stage: Stage::Player,
        spot: Some(Spot::PlayerControls),
        glyph: lucide::PLAY,
        title: "The player",
        words: "Play, pause, skip back or ahead, and the volume. Space plays and pauses.",
    },
    Step {
        stage: Stage::Player,
        spot: Some(Spot::PlayerBar),
        glyph: lucide::GALLERY_HORIZONTAL,
        title: "The timeline",
        words: "Drag to jump anywhere. Pictures show where you'll land.",
    },
    Step {
        stage: Stage::Player,
        spot: Some(Spot::PlayerTracks),
        glyph: lucide::CAPTIONS,
        title: "Audio, subtitles and more",
        words: "Change the language or subtitles, the quality or the speed while it plays.",
    },
    Step {
        stage: Stage::Player,
        spot: Some(Spot::PlayerSkip),
        glyph: lucide::CHEVRONS_RIGHT,
        title: "Skip intros",
        words: "When your server knows where an intro or the credits are, a button skips them.",
    },
    Step {
        stage: Stage::Home,
        spot: None,
        glyph: lucide::SLIDERS_HORIZONTAL,
        title: "That's the tour",
        words: "Next, a quick setup to make the player yours. It plays a short film, muted.",
    },
];

/// What the app is to do for the tour this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// Open the film's page, for its steps.
    OpenFilm,
    /// Go back from the film's page.
    LeaveFilm,
    /// Open the demo player, for the player's steps (`crate::demo`).
    OpenDemo,
    /// Close the demo player.
    CloseDemo,
    /// Back to the demo film's opening titles, where Skip intro shows.
    DemoToIntro,
    /// The tour is over — finished or skipped: remember it was seen.
    Done,
}

/// The tour's state.
#[derive(Debug, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "separate facts about the tour, not one state spread over bools"
)]
pub(crate) struct Welcome {
    open: bool,
    /// The step the tour is on…
    step: usize,
    /// …and the one drawn: the one before, while this one's part is still
    /// coming (a film's page loading).
    shown: usize,
    /// Frames this step's part has been missing.
    waited: u32,
    /// The way the last move went, for passing a step by.
    forward: bool,
    /// The film is open for the tour.
    on_film: bool,
    /// The demo player is open for the tour.
    in_demo: bool,
    /// Items open in the detail card (the default), not the page.
    card: bool,
    /// Counts the steps shown, so each one's words fade in afresh.
    entered: u32,
    /// Just opened: Home is still to be scrolled to its top.
    started: bool,
}

/// How many frames a film page's or the demo player's part may be missing
/// (still loading) before its step is passed by.
const FILM_WAIT: u32 = 240;

impl Welcome {
    /// Shows the tour from its first step.
    pub(crate) fn open(&mut self) {
        *self = Self {
            open: true,
            forward: true,
            started: true,
            ..Self::default()
        };
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    /// Whether the tour has just opened — once: Home goes back to its top.
    pub(crate) fn take_started(&mut self) -> bool {
        std::mem::take(&mut self.started)
    }

    /// Whether the tour is on one of Home's steps: the app keeps the user
    /// on Home, at its top, meanwhile.
    pub(crate) fn wants_home(&self) -> bool {
        self.open && current(self.step).stage == Stage::Home
    }

    /// Draws the tour over the whole window while it is open (and while it
    /// fades away). `film` is the film it opens — in its detail card when
    /// `card` (the default), else its page; `None` passes those steps by.
    pub(crate) fn show(
        &mut self,
        ctx: &egui::Context,
        film: Option<&MediaCard>,
        card: bool,
    ) -> Vec<Outcome> {
        self.card = card;
        let id = Id::unique("koi.welcome");
        let presence = popup::presence(ctx, id.with("presence"), self.open);
        let mut out = Vec::new();
        if !presence.visible {
            return out;
        }
        if self.open {
            self.settle(ctx, film.is_some(), &mut out);
        }
        let step = current(self.shown);
        let screen = ctx.content_rect();
        let fade = popup::fade_of(presence);
        let mut asked = spotlight::Asked::default();
        let shown = self.shown;
        let entered = self.entered;
        let area = id.with("area");
        // Over everything else in the foreground, the detail card too —
        // which, opened after the tour, would otherwise come out on top.
        ctx.move_to_top(egui::LayerId::new(Order::Foreground, area));
        let _ = Area::new(area)
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .interactable(self.open)
            .show(ctx, |ui| {
                // It takes every press that misses its card, so nothing
                // behind can be used.
                let _ = ui.interact(screen, id.with("cover"), Sense::click());
                ui.set_opacity(fade);
                let target = step.spot.and_then(|spot| spot_rect(ui.ctx(), spot));
                spotlight::dim(
                    ui,
                    id,
                    screen,
                    target,
                    material::to_u8(255.0 * tokens::SCRIM),
                );
                let card = spotlight::Card {
                    index: shown,
                    count: STEPS.len(),
                    part: match step.stage {
                        Stage::Home if shown + 1 == STEPS.len() => 2,
                        Stage::Home => 0,
                        Stage::Card | Stage::Page => 1,
                        Stage::Player => 2,
                    },
                    parts: 3,
                    glyph: step.glyph,
                    title: step.title,
                    words: step.words,
                    wide: false,
                    entered,
                };
                asked = spotlight::card(ui, id, screen, target, &card, |_| {});
            });
        if !self.open {
            return out;
        }
        let escape = ctx.input(|i| i.key_pressed(Key::Escape));
        if asked.skip || escape || (asked.next && self.step + 1 == STEPS.len()) {
            self.close(&mut out);
        } else if asked.next {
            self.go(self.step + 1, true, film.is_some(), ctx, &mut out);
        } else if asked.back && self.step > 0 {
            self.go(self.step - 1, false, film.is_some(), ctx, &mut out);
        }
        out
    }

    /// Shows the current step once its part is on the screen; passes it by
    /// when it won't be (a film page that never loaded).
    fn settle(&mut self, ctx: &egui::Context, has_film: bool, out: &mut Vec<Outcome>) {
        let step = current(self.step);
        if step.spot.is_none_or(|spot| spot_rect(ctx, spot).is_some()) {
            if self.shown != self.step {
                self.entered = self.entered.wrapping_add(1);
            }
            self.shown = self.step;
            self.waited = 0;
            return;
        }
        self.waited += 1;
        if self.waited > FILM_WAIT {
            let next = if self.forward {
                self.step + 1
            } else {
                self.step.saturating_sub(1)
            };
            if next >= STEPS.len() {
                self.close(out);
            } else {
                let forward = self.forward;
                self.go(next, forward, has_film, ctx, out);
            }
        }
    }

    /// Moves to `step`, passing by — in the way it is going — Home's steps
    /// whose part isn't on the screen and, with no film, the film's steps;
    /// opens or leaves the film's page as the new step needs.
    fn go(
        &mut self,
        step: usize,
        forward: bool,
        has_film: bool,
        ctx: &egui::Context,
        out: &mut Vec<Outcome>,
    ) {
        let mut step = step;
        while step < STEPS.len() {
            let candidate = current(step);
            let skip = match candidate.stage {
                Stage::Card => !has_film || !self.card,
                Stage::Page => !has_film || self.card,
                Stage::Player => false,
                Stage::Home => candidate
                    .spot
                    .is_some_and(|spot| spot_rect(ctx, spot).is_none()),
            };
            if !skip {
                break;
            }
            if forward {
                step += 1;
            } else if step == 0 {
                break;
            } else {
                step -= 1;
            }
        }
        if step >= STEPS.len() {
            self.close(out);
            return;
        }
        self.step = step;
        self.waited = 0;
        self.forward = forward;
        let stage = current(step).stage;
        let wants_film = stage.film();
        if wants_film && !self.on_film {
            out.push(Outcome::OpenFilm);
            self.on_film = true;
        } else if !wants_film && self.on_film {
            out.push(Outcome::LeaveFilm);
            self.on_film = false;
        }
        let wants_demo = stage == Stage::Player;
        if wants_demo && !self.in_demo {
            out.push(Outcome::OpenDemo);
            self.in_demo = true;
        } else if !wants_demo && self.in_demo {
            out.push(Outcome::CloseDemo);
            self.in_demo = false;
        }
        if current(step).spot == Some(Spot::PlayerSkip) {
            out.push(Outcome::DemoToIntro);
        }
    }

    fn close(&mut self, out: &mut Vec<Outcome>) {
        self.open = false;
        if self.on_film {
            out.push(Outcome::LeaveFilm);
            self.on_film = false;
        }
        if self.in_demo {
            out.push(Outcome::CloseDemo);
            self.in_demo = false;
        }
        out.push(Outcome::Done);
    }
}

fn current(step: usize) -> &'static Step {
    &STEPS[step.min(STEPS.len() - 1)]
}
