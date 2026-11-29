//! The welcome tour (features/0023): shown once, the first time someone is
//! signed in. It lights up one real part of the window at a time — the
//! library bar, Home's rows, search, watch together, the account menu —
//! with a card beside it saying what it does; then opens a film's page and
//! does the same there; then goes full screen over a preview of the player,
//! points out its controls, and asks how the player should behave; and
//! last, back in the window, asks about the glass and Discord. Every step
//! can be skipped (Escape, or Skip), and Settings → About shows it again.
//!
//! The parts it points at say where they are each frame ([`spot`]); a step
//! whose part isn't on the screen (no Continue watching yet) is passed by.
//! The setup's rows are the Settings page's own (`shell::settings`), so a
//! choice made here is the setting there.
//!
//! The tour only says what it was asked ([`Outcome`]); the app keeps the
//! settings, opens and leaves the film's page, and remembers that the tour
//! was seen (`Config::welcome_seen`).

mod player;
mod spotlight;
#[cfg(test)]
mod tests;

use eframe::egui::{self, Area, Id, Key, Order, Rect, Sense};

use crate::config::{Prefs, SubtitleMode};
use crate::images::ImageStore;
use crate::media::MediaCard;
use crate::shell::settings;
use crate::ui::material;
use crate::ui::popup;
use crate::ui::tokens::welcome as tokens;
use crate::widgets::icon::lucide;

/// The names of the tour's controls.
pub(crate) const NEXT: &str = "Next";
pub(crate) const DONE: &str = "Start watching";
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
    /// On Home, in the window.
    Home,
    /// On a film's page.
    Film,
    /// Full screen, over the player's preview.
    Player,
}

/// What a step's card holds besides its words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Extra {
    None,
    /// How the player behaves: skipping, the next episode, subtitles.
    PlayerSetup,
    /// The glass and Discord.
    Finish,
}

struct Step {
    stage: Stage,
    spot: Option<Spot>,
    glyph: char,
    title: &'static str,
    words: &'static str,
    extra: Extra,
}

const fn step(
    stage: Stage,
    spot: Option<Spot>,
    glyph: char,
    title: &'static str,
    words: &'static str,
) -> Step {
    Step {
        stage,
        spot,
        glyph,
        title,
        words,
        extra: Extra::None,
    }
}

const STEPS: [Step; 15] = [
    step(
        Stage::Home,
        None,
        lucide::SPARKLES,
        "Welcome to Koi",
        "A quick look round, then a few choices to make it yours. Skip whenever you like.",
    ),
    step(
        Stage::Home,
        Some(Spot::Libraries),
        lucide::LIBRARY,
        "Your libraries",
        "Every library on your server, one click away. In a narrow window they fold into a sidebar.",
    ),
    step(
        Stage::Home,
        Some(Spot::Hero),
        lucide::STAR,
        "What's new",
        "Featured films and shows. Play starts one; More info tells you all about it.",
    ),
    step(
        Stage::Home,
        Some(Spot::Continue),
        lucide::HISTORY,
        "Continue watching",
        "Pick up where you left off, and what's next in the shows you follow.",
    ),
    step(
        Stage::Home,
        Some(Spot::Search),
        lucide::SEARCH,
        "Search everything",
        "Ctrl+F searches as you type. Right-click the button for the full search page, with filters.",
    ),
    step(
        Stage::Home,
        Some(Spot::Together),
        lucide::USERS,
        "Watch together",
        "Start a group, and everyone in it plays, pauses and skips at the same moment.",
    ),
    step(
        Stage::Home,
        Some(Spot::Account),
        lucide::CIRCLE_USER,
        "You, and Settings",
        "Switch accounts, open another window, and find Settings here.",
    ),
    step(
        Stage::Film,
        Some(Spot::FilmAbout),
        lucide::FILM,
        "Everything about a film",
        "Its story, its length and rating, and how far you got, over its own backdrop.",
    ),
    step(
        Stage::Film,
        Some(Spot::FilmPlay),
        lucide::PLAY,
        "Play or resume",
        "Play starts it where you left off. Trailer opens the trailer in your browser.",
    ),
    step(
        Stage::Film,
        Some(Spot::Back),
        lucide::CHEVRON_LEFT,
        "Back where you were",
        "Back and forward work like a browser's.",
    ),
    step(
        Stage::Player,
        Some(Spot::PlayerBar),
        lucide::GALLERY_HORIZONTAL,
        "The player",
        "Drag along the bar and pictures show where you'll land. Space plays and pauses.",
    ),
    step(
        Stage::Player,
        Some(Spot::PlayerTracks),
        lucide::CAPTIONS,
        "Audio and subtitles",
        "Change the language or turn subtitles on without stopping.",
    ),
    step(
        Stage::Player,
        Some(Spot::PlayerSkip),
        lucide::CHEVRONS_RIGHT,
        "Skip intros",
        "When your server knows where an intro or the credits are, a button skips them. S does too.",
    ),
    Step {
        extra: Extra::PlayerSetup,
        ..step(
            Stage::Player,
            None,
            lucide::SLIDERS_HORIZONTAL,
            "Make the player yours",
            "You can change these any time in Settings.",
        )
    },
    Step {
        extra: Extra::Finish,
        ..step(
            Stage::Home,
            None,
            lucide::PALETTE,
            "Make Koi yours",
            "Last ones. These are in Settings too.",
        )
    },
];

/// What the app is to do for the tour this frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// A setting was chosen: keep it, as if from Settings.
    Prefs(Prefs),
    /// Open the film's page, for its steps.
    OpenFilm,
    /// Go back from the film's page.
    LeaveFilm,
    /// The tour is over — finished or skipped: remember it was seen.
    Done,
}

/// What the tour is shown with.
pub(crate) struct Showing<'a> {
    pub(crate) prefs: Prefs,
    /// The film whose page it opens, and whose backdrop the player's
    /// preview shows; `None` passes those steps by.
    pub(crate) film: Option<&'a MediaCard>,
    pub(crate) images: &'a ImageStore,
}

/// The tour's state.
#[derive(Debug, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "separate facts about the tour, not one state spread over bools"
)]
pub(crate) struct Welcome {
    open: bool,
    step: usize,
    /// Frames shown on this step while its part is missing: one that isn't
    /// there after a while is passed by.
    frames: u32,
    /// The way the last move went, for passing a step by.
    forward: bool,
    /// The film's page is open for the tour.
    on_film: bool,
    /// How full screen the window was before the tour made it so.
    was_fullscreen: Option<bool>,
    /// There is a film for the film's steps (as of this frame).
    has_film: bool,
}

/// How many frames a part may be missing before its step is passed by;
/// longer on the film's page, which may still be loading.
const MISSING_FRAMES: u32 = 20;
const MISSING_FILM_FRAMES: u32 = 240;

impl Welcome {
    /// Shows the tour from its first step.
    pub(crate) fn open(&mut self) {
        *self = Self {
            open: true,
            forward: true,
            ..Self::default()
        };
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    /// Draws the tour over the whole window while it is open (and while it
    /// fades away).
    pub(crate) fn show(&mut self, ctx: &egui::Context, showing: &Showing<'_>) -> Vec<Outcome> {
        let id = Id::unique("koi.welcome");
        let presence = popup::presence(ctx, id.with("presence"), self.open);
        let mut out = Vec::new();
        if !presence.visible {
            return out;
        }
        self.has_film = showing.film.is_some();
        if self.open {
            self.pass_missing(ctx, showing, &mut out);
        }
        let step = current(self.step);
        let screen = ctx.content_rect();
        let fade = popup::fade_of(presence);
        let mut asked = spotlight::Asked::default();
        let mut changed = showing.prefs;
        let index = self.step;
        let _ = Area::new(id.with("area"))
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .interactable(self.open)
            .show(ctx, |ui| {
                // It takes every press that misses its card, so nothing
                // behind can be used.
                let _ = ui.interact(screen, id.with("cover"), Sense::click());
                ui.set_opacity(fade);
                if step.stage == Stage::Player {
                    player::preview(ui, screen, showing);
                }
                let target = step.spot.and_then(|spot| spot_rect(ui.ctx(), spot));
                spotlight::dim(
                    ui,
                    id,
                    screen,
                    target,
                    material::to_u8(255.0 * tokens::SCRIM),
                );
                let card = spotlight::Card {
                    index,
                    count: STEPS.len(),
                    part: part_of(index),
                    parts: PARTS,
                    glyph: step.glyph,
                    title: step.title,
                    words: step.words,
                    wide: step.extra != Extra::None,
                };
                asked = spotlight::card(ui, id, screen, target, &card, |ui| match step.extra {
                    Extra::None => {}
                    Extra::PlayerSetup => player_setup(ui, &mut changed),
                    Extra::Finish => finish(ui, &mut changed),
                });
            });
        if changed != showing.prefs {
            out.push(Outcome::Prefs(changed));
        }
        if !self.open {
            return out;
        }
        let escape = ctx.input(|i| i.key_pressed(Key::Escape));
        if asked.skip || escape || (asked.next && self.step + 1 == STEPS.len()) {
            self.close(&mut out, ctx);
        } else if asked.next {
            self.go(self.step + 1, true, &mut out, ctx);
        } else if asked.back && self.step > 0 {
            self.go(self.step - 1, false, &mut out, ctx);
        }
        out
    }

    /// Passes the current step by when it can't be shown: a film's step
    /// with no film, or a part that has been missing a while.
    fn pass_missing(&mut self, ctx: &egui::Context, showing: &Showing<'_>, out: &mut Vec<Outcome>) {
        for _ in 0..STEPS.len() {
            let step = current(self.step);
            let no_film = step.stage == Stage::Film && showing.film.is_none();
            let missing = step.spot.is_some_and(|spot| spot_rect(ctx, spot).is_none());
            if !no_film && !missing {
                self.frames = 0;
                return;
            }
            if !no_film {
                self.frames += 1;
                let wait = if step.stage == Stage::Film {
                    MISSING_FILM_FRAMES
                } else {
                    MISSING_FRAMES
                };
                if self.frames <= wait {
                    return;
                }
            }
            let next = if self.forward {
                self.step + 1
            } else {
                self.step.saturating_sub(1)
            };
            if next == self.step || next >= STEPS.len() {
                return;
            }
            let forward = self.forward;
            self.go(next, forward, out, ctx);
        }
    }

    fn go(&mut self, step: usize, forward: bool, out: &mut Vec<Outcome>, ctx: &egui::Context) {
        let mut step = step.min(STEPS.len() - 1);
        // No film: past its steps, the way the tour is going.
        while !self.has_film && current(step).stage == Stage::Film {
            step = if forward {
                step + 1
            } else {
                step.saturating_sub(1)
            };
        }
        self.step = step.min(STEPS.len() - 1);
        self.frames = 0;
        self.forward = forward;
        let stage = current(self.step).stage;
        let wants_film = stage == Stage::Film;
        if wants_film && !self.on_film {
            out.push(Outcome::OpenFilm);
            self.on_film = true;
        } else if !wants_film && self.on_film {
            out.push(Outcome::LeaveFilm);
            self.on_film = false;
        }
        self.fullscreen(ctx, stage == Stage::Player);
    }

    /// Full screen for the player's steps, and back to how the window was
    /// after them.
    fn fullscreen(&mut self, ctx: &egui::Context, on: bool) {
        match (on, self.was_fullscreen) {
            (true, None) => {
                self.was_fullscreen = Some(ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)));
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
            }
            (false, Some(was)) => {
                self.was_fullscreen = None;
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(was));
            }
            _ => {}
        }
    }

    fn close(&mut self, out: &mut Vec<Outcome>, ctx: &egui::Context) {
        self.open = false;
        if self.on_film {
            out.push(Outcome::LeaveFilm);
            self.on_film = false;
        }
        self.fullscreen(ctx, false);
        out.push(Outcome::Done);
    }
}

/// How many parts the step dots count: Home, the film, the player, and
/// the last choices.
const PARTS: usize = 4;

/// Which part step `index` is in.
fn part_of(index: usize) -> usize {
    let step = current(index);
    match (step.stage, step.extra) {
        (_, Extra::Finish) => 3,
        (Stage::Home, _) => 0,
        (Stage::Film, _) => 1,
        (Stage::Player, _) => 2,
    }
}

fn current(step: usize) -> &'static Step {
    &STEPS[step.min(STEPS.len() - 1)]
}

/// How the player behaves: the Settings page's own rows.
fn player_setup(ui: &mut egui::Ui, prefs: &mut Prefs) {
    let _ = settings::skip_row(ui, &mut prefs.skip);
    let _ = settings::toggle(
        ui,
        settings::AUTOPLAY,
        "At the end of an episode, after a countdown",
        lucide::SKIP_FORWARD,
        &mut prefs.autoplay_next,
    );
    let mut chosen = match prefs.subtitles {
        SubtitleMode::Server => 0,
        SubtitleMode::Language => 1,
        SubtitleMode::Off => 2,
    };
    let options = [
        (lucide::SERVER, "As the server picks", "Subtitles"),
        (lucide::LANGUAGES, "In my language", "Pick it in Settings"),
        (lucide::CAPTIONS_OFF, "Off", "Turn on in the player"),
    ];
    if ui
        .push_id(settings::SUBTITLES, |ui| {
            settings::cards(ui, &options, &mut chosen)
        })
        .inner
    {
        prefs.subtitles = match chosen {
            1 => SubtitleMode::Language,
            2 => SubtitleMode::Off,
            _ => SubtitleMode::Server,
        };
    }
}

/// The glass and Discord.
fn finish(ui: &mut egui::Ui, prefs: &mut Prefs) {
    if let Some(glass) = settings::glass_row(ui) {
        prefs.glass = glass;
    }
    let _ = settings::discord_row(ui, &mut prefs.discord.on);
}
