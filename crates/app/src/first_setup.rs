//! The first-run setup: after the welcome tour, on the
//! sign-in screen's grey wall, a card in the middle walks through the
//! choices that change what you see — skipping intros, the next episode,
//! subtitles, the glass, Discord — with an example where one helps (a line
//! of subtitle at the size chosen, a Discord status). The logo at its top
//! builds a part per step; Done flies it to the middle, lights it, and its
//! O opens onto Home. It can be skipped, and Settings → About runs it
//! again.
//!
//! The card's rows are the Settings page's own (`shell::settings`), so a
//! choice made here is the setting there.

#[cfg(test)]
mod tests;

use eframe::egui::{
    self, Align, Align2, Color32, Id, Key, Layout, Order, Rect, Sense, UiBuilder, Vec2, pos2,
};

use crate::config::{LANGUAGES, Prefs, SubtitleMode, SubtitleSize};
use crate::shell::settings;
use crate::ui::components::{Button, Segmented, Select};
use crate::ui::label;
use crate::ui::material::{Glass, Liquid};
use crate::ui::motion::{self, Preset};
use crate::ui::popup;
use crate::ui::state::Interaction;
use crate::ui::tokens::{Size, color, space, text, welcome as tokens};
use crate::widgets::icon::{self, lucide};

/// The names of the setup's controls.
pub(crate) const NEXT: &str = "Next";
pub(crate) const DONE: &str = "Done";
pub(crate) const BACK: &str = "Back";
pub(crate) const SKIP: &str = "Skip setup";

/// The steps: a glyph, a title, a line.
const STEPS: [(char, &str, &str); 4] = [
    (
        lucide::CHEVRONS_RIGHT,
        "Intros and credits",
        "Choose what the player does when your server marks an intro or the credits.",
    ),
    (
        lucide::CAPTIONS,
        "Subtitles",
        "Pick what Koi turns on by default, and how big it looks.",
    ),
    (
        lucide::BLEND,
        "Glass",
        "Choose how see-through Koi's glass is. This card changes as you drag.",
    ),
    (
        lucide::GAMEPAD_2,
        "Discord",
        "Show friends what you're watching.",
    ),
];

/// What the app is to do for the setup this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// A setting was chosen: keep it, as if from Settings.
    Prefs(Prefs),
    /// The setup is over — finished or skipped: remember it was done.
    Done,
}

/// The setup's state.
#[derive(Debug, Default)]
pub(crate) struct FirstSetup {
    open: bool,
    step: usize,
    /// Counts the steps entered, so each one comes in afresh.
    entered: u32,
    /// Counts the times it was opened: its animations start afresh each
    /// time, the card popping in and the logo built from nothing.
    run: u32,
    /// Done was pressed at this time: the finale's first part is playing.
    finishing: Option<f64>,
    /// The setup closed onto Home at this time: the finale's end is
    /// playing over it ([`Self::opening`]).
    opening: Option<f64>,
}

impl FirstSetup {
    /// Starts the setup, from its first step.
    pub(crate) fn open(&mut self) {
        self.open = true;
        self.step = 0;
        self.entered = 0;
        self.finishing = None;
        self.opening = None;
        self.run = self.run.wrapping_add(1);
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    /// Draws the setup over the whole of `ui`: the player, and the card.
    pub(crate) fn show(&mut self, ui: &mut egui::Ui, prefs: Prefs) -> Vec<Outcome> {
        // The wall is dark in both modes, so the card, its glass and the
        // shared widgets on it are drawn as dark mode: light glass would
        // carry white words.
        color::drawn_as(color::Appearance::Dark, || self.draw(ui, prefs))
    }

    fn draw(&mut self, ui: &mut egui::Ui, prefs: Prefs) -> Vec<Outcome> {
        let mut out = Vec::new();
        if !self.open {
            return out;
        }
        let ctx = ui.ctx().clone();
        let screen = ui.max_rect();

        // The sign-in screen's grey wall, still, and a dim pool where the
        // card is.
        crate::splash::plain_wall(ui, Id::unique("koi.first-setup.wall"), screen, 0.0);
        crate::setup::view::dim_behind(ui.painter(), card_place(&ctx, screen, self.step));
        let close = false;

        if self.step == 1 {
            subtitle_example(ui, screen, prefs.subtitle_size);
        }
        if self.step == 3 {
            discord_example(ui, screen, prefs.discord.on);
        }

        let mut changed = prefs;
        let asked = self.card(&ctx, screen, &mut changed);
        if changed != prefs {
            out.push(Outcome::Prefs(changed));
        }
        let now = ctx.input(|i| i.time);
        if let Some(since) = self.finishing {
            let from = ctx
                .data(|d| d.get_temp::<Rect>(logo_id()))
                .unwrap_or_else(|| centre_logo(screen));
            if now - since >= tokens::FINALE_HOLD {
                // The opening takes over this same frame (the app draws it
                // after the screen); drawn too, the finale doubled its dark.
                self.close();
                self.opening = Some(now);
                out.push(Outcome::Done);
            } else {
                finale(&ctx, screen, from, now - since);
            }
            return out;
        }
        let escape = ctx.input(|i| i.key_pressed(Key::Escape));
        if close || asked.skip || escape {
            self.close();
            out.push(Outcome::Done);
        } else if asked.next && self.step + 1 == STEPS.len() {
            self.finishing = Some(now);
        } else if asked.next {
            self.go(self.step + 1);
        } else if asked.back {
            self.go(self.step.saturating_sub(1));
        }
        out
    }

    fn go(&mut self, step: usize) {
        self.step = step.min(STEPS.len() - 1);
        self.entered = self.entered.wrapping_add(1);
    }

    fn close(&mut self) {
        self.open = false;
    }

    /// The card in the middle: the step's title and words, its rows, and
    /// the way on. What its buttons asked.
    fn card(&self, ctx: &egui::Context, screen: Rect, prefs: &mut Prefs) -> Asked {
        let id = Id::unique("koi.first-setup");
        // What animates, afresh for each time it is opened.
        let moving = id.with(("run", self.run));
        let width = tokens::WIDE.min(screen.width() - 2.0 * tokens::MARGIN);
        let measured = id.with(("height", self.step));
        // After Done the card fades away; its logo has flown (`finale`).
        let now = ctx.input(|i| i.time);
        let fading = self.finishing.map_or(0.0, |since| {
            #[allow(clippy::cast_possible_truncation, reason = "a fraction")]
            let part = ((now - since) / tokens::FINALE_CARD_OUT).clamp(0.0, 1.0) as f32;
            part
        });
        if fading >= 1.0 {
            return Asked::default();
        }
        let height = ctx
            .data(|d| d.get_temp::<f32>(measured))
            .unwrap_or(tokens::CALLOUT);
        let rise = motion::animate(ctx, moving.with("height-glide"), height, Preset::Smooth);
        let rect = Rect::from_center_size(screen.center(), Vec2::new(width, rise));
        let mut asked = Asked::default();
        let _ = popup::area(id.with("area"))
            .order(Order::Foreground)
            .fixed_pos(rect.min)
            .show(ctx, |ui| {
                // It pops in as the setup starts: a panel's glass, words on
                // it over the wall.
                let arrival = popup::presence(ctx, moving.with("arrival"), true);
                let _ = Liquid::new(Glass::Regular)
                    .radius(tokens::RADIUS)
                    .appear(arrival.progress)
                    .opacity(arrival.opacity * (1.0 - fading))
                    .shadow(crate::ui::tokens::menu::SHADOW)
                    // A dialog over the app: its words must win over the
                    // page's, as every dialog's do.
                    .min_frost(crate::ui::tokens::dialog::MIN_FROST)
                    .paint(ui, id.with("card"), rect, &Interaction::rest());
                ui.set_opacity(popup::fade_of(arrival) * (1.0 - fading));
                let inner = rect.shrink(tokens::PAD);
                let mut content = ui.new_child(
                    UiBuilder::new()
                        .id_salt(("first-setup-card", self.step))
                        .max_rect(Rect::from_min_size(
                            inner.min,
                            Vec2::new(inner.width(), f32::INFINITY),
                        ))
                        .layout(Layout::top_down(Align::Min)),
                );
                // Each step's words and rows fade in as it comes.
                let entering = motion::animate_from(
                    ctx,
                    moving.with(("enter", self.entered)),
                    0.0,
                    1.0,
                    Preset::Smooth,
                )
                .clamp(0.0, 1.0);
                content.set_opacity(entering);
                content.spacing_mut().item_spacing.y = space::S;
                // The logo, a part built for each step; at Done it flies
                // to the middle and lights (`finale`).
                #[allow(clippy::cast_precision_loss, reason = "a few steps")]
                let built = self.step as f32 * 0.25;
                let progress = motion::animate(ctx, moving.with("built"), built, Preset::Smooth);
                let (logo, _) = content.allocate_exact_size(
                    Vec2::new(content.available_width(), tokens::LOGO),
                    Sense::hover(),
                );
                ctx.data_mut(|d| d.insert_temp(logo_id(), logo));
                // On the card, not with the step's words: those fade in
                // from nothing at each step, and the logo went with them.
                if self.finishing.is_none() {
                    let mut drawn = ui.new_child(UiBuilder::new().max_rect(rect));
                    crate::brand::koi_building(&mut drawn, logo, progress, true);
                }
                {
                    let (glyph, title, line) = STEPS[self.step];
                    heading(&mut content, glyph, title);
                    words(&mut content, line);
                    content.scope(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        match self.step {
                            0 => playback_rows(ui, prefs),
                            1 => subtitle_rows(ui, prefs),
                            2 => {
                                if let Some(glass) = settings::glass_row(ui) {
                                    prefs.glass = glass;
                                }
                            }
                            _ => discord_rows(ui, prefs),
                        }
                    });
                    content.add_space(space::XS);
                    asked = footer(&mut content, self.step);
                }
                let used = content.min_rect().height() + 2.0 * tokens::PAD;
                if (used - height).abs() > 0.5 {
                    ctx.data_mut(|d| d.insert_temp(measured, used));
                    ctx.request_repaint();
                }
                // The card takes its own clicks; the player has the rest.
                let _ = ui.interact(rect, id.with("card-cover"), Sense::hover());
            });
        asked
    }
}

/// The finale's first part, `t` seconds after Done, while the setup is
/// still open: the film darkens, the card's logo flies from the card to
/// the middle, growing, and its beam reaches the screen — turning it on —
/// then "You're all set" comes under it.
fn finale(ctx: &egui::Context, screen: Rect, from: Rect, t: f64) {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "seconds into a short animation"
    )]
    let t = t as f32;
    let part = |from: f32, to: f32| ease(((t - from) / (to - from)).clamp(0.0, 1.0));
    let dark = part(0.0, 0.8) * tokens::FINALE_DARK;
    let flown = part(0.0, 0.9);
    let lit = 0.75 + 0.25 * part(0.7, 1.7);
    let words = part(1.4, 1.9);
    let logo = lerp_rect(from, centre_logo(screen), flown);
    let mut ui = over_all(ctx, Id::unique("koi.first-setup.finale"), screen);
    ui.painter().rect_filled(
        screen,
        0.0,
        Color32::from_black_alpha(crate::ui::material::to_u8(255.0 * dark)),
    );
    let mut drawn = ui.new_child(UiBuilder::new().max_rect(screen));
    crate::brand::koi_building(&mut drawn, logo, lit, true);
    all_set(&mut ui, screen, logo, words);
    ctx.request_repaint();
}

/// A `Ui` over everything on `screen`, the card too (the click on Done
/// raises the card's area; under it, the flying logo showed dimmed through
/// the fading glass). Not an `Area`: a new area draws nothing its first
/// frame (it measures itself) and then fades in — the finale's logo went
/// from white to grey and back, and the opening skipped a frame onto the
/// bare wall.
fn over_all(ctx: &egui::Context, id: Id, screen: Rect) -> egui::Ui {
    egui::Ui::new(
        ctx.clone(),
        id,
        UiBuilder::new()
            .layer_id(egui::LayerId::new(Order::Tooltip, id))
            .max_rect(screen)
            .sense(Sense::hover()),
    )
}

/// Where the finale's logo rests: large, a little above the middle.
fn centre_logo(screen: Rect) -> Rect {
    let height = tokens::FINALE_LOGO.min(screen.height() * 0.3);
    Rect::from_center_size(
        screen.center() - Vec2::new(0.0, height * 0.25),
        Vec2::new(height * 3.0, height),
    )
}

/// "You're all set" and "Enjoy the show." under `logo`, `shown` of the way
/// in.
fn all_set(ui: &mut egui::Ui, screen: Rect, logo: Rect, shown: f32) {
    let mut below = ui.new_child(UiBuilder::new().max_rect(screen));
    below.multiply_opacity(shown);
    let at = pos2(screen.center().x, logo.bottom() + space::L);
    label::draw(
        below.painter(),
        at,
        Align2::CENTER_TOP,
        "You're all set",
        text::title(),
        color::on_picture::PRIMARY,
    );
    label::draw(
        below.painter(),
        at + Vec2::new(0.0, text::line_height(text::title().size) + space::XS),
        Align2::CENTER_TOP,
        "Enjoy the show.",
        text::body(),
        color::on_picture::SECONDARY,
    );
}

fn ease(x: f32) -> f32 {
    x * x * (3.0 - 2.0 * x)
}

fn lerp_rect(from: Rect, to: Rect, t: f32) -> Rect {
    Rect::from_min_max(from.min.lerp(to.min, t), from.max.lerp(to.max, t))
}

/// The window darkened but for a round hole of `radius` round `centre`: one
/// mesh, a band per step round the circle reaching past the window's
/// corners (clipped there).
fn dark_outside(
    painter: &egui::Painter,
    screen: Rect,
    centre: egui::Pos2,
    radius: f32,
    dark: Color32,
) {
    const STEPS: u32 = 96;
    let far = radius + screen.size().length() * 2.0;
    let mut mesh = egui::Mesh::default();
    for step in 0..STEPS {
        #[allow(clippy::cast_precision_loss, reason = "a hundred steps")]
        let (a, b) = (
            std::f32::consts::TAU * step as f32 / STEPS as f32,
            std::f32::consts::TAU * (step + 1) as f32 / STEPS as f32,
        );
        let base = u32::try_from(mesh.vertices.len()).unwrap_or(0);
        for (angle, reach) in [(a, radius), (b, radius), (b, far), (a, far)] {
            mesh.colored_vertex(centre + Vec2::angled(angle) * reach, dark);
        }
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base, base + 2, base + 3);
    }
    painter.add(mesh);
}

impl FirstSetup {
    /// The finale's end, after the setup has closed and Home is drawn
    /// underneath: the dark opens in a widening circle from the logo's O,
    /// a soft rim of light along its edge, onto Home; the logo and the
    /// words fade. Call every frame; it draws only then.
    pub(crate) fn opening(&mut self, ctx: &egui::Context) {
        let Some(start) = self.opening else {
            return;
        };
        let since = ctx.input(|i| i.time) - start;
        if since >= tokens::FINALE_OPEN {
            self.opening = None;
            return;
        }
        #[allow(clippy::cast_possible_truncation, reason = "a fraction")]
        let k = ease((since / tokens::FINALE_OPEN) as f32);
        let screen = ctx.content_rect();
        let logo = centre_logo(screen);
        let ui = &mut over_all(ctx, Id::unique("koi.first-setup.opening"), screen);
        let lens = crate::brand::lens_in(ui, logo);
        let from = lens.width() * 0.5;
        let to = screen.size().length();
        let radius = from + (to - from) * k;
        dark_outside(
            ui.painter(),
            screen,
            lens.center(),
            radius,
            Color32::from_black_alpha(crate::ui::material::to_u8(
                255.0 * tokens::FINALE_DARK * (1.0 - k),
            )),
        );
        // A soft rim of light along the opening's edge. (Not a drop
        // of glass grown over the window: at that size the glass
        // glitched.)
        ui.painter().circle_stroke(
            lens.center(),
            radius,
            egui::Stroke::new(
                tokens::FINALE_RIM,
                Color32::from_white_alpha(crate::ui::material::to_u8(
                    255.0 * tokens::FINALE_RIM_LIGHT * (1.0 - k),
                )),
            ),
        );
        // The logo — its O too — and the words fade where they are.
        let rest = 1.0 - ease((k * 3.0).min(1.0));
        let mut parts = ui.new_child(UiBuilder::new().max_rect(screen));
        parts.multiply_opacity(rest);
        crate::brand::koi_building(&mut parts, logo, 1.0, true);
        all_set(ui, screen, logo, rest);
        ctx.request_repaint();
    }
}

/// Where the card is, last frame's height of this step's card, in the
/// middle of `screen`: for the dim pool behind it.
fn card_place(ctx: &egui::Context, screen: Rect, step: usize) -> Rect {
    let id = Id::unique("koi.first-setup");
    let width = tokens::WIDE.min(screen.width() - 2.0 * tokens::MARGIN);
    let height = ctx
        .data(|d| d.get_temp::<f32>(id.with(("height", step))))
        .unwrap_or(tokens::CALLOUT);
    Rect::from_center_size(screen.center(), Vec2::new(width, height))
}

/// Where the card's logo is: where the finale's logo flies from.
fn logo_id() -> Id {
    Id::unique("koi.first-setup.logo")
}

/// What the card's buttons asked on this frame.
#[derive(Debug, Default, Clone, Copy)]
struct Asked {
    next: bool,
    back: bool,
    skip: bool,
}

fn words(ui: &mut egui::Ui, line: &str) {
    ui.add(
        egui::Label::new(
            egui::RichText::new(line)
                .font(text::body())
                .color(color::on_picture::SECONDARY),
        )
        .wrap(),
    );
}

fn heading(ui: &mut egui::Ui, glyph: char, title: &str) {
    let font = text::heading();
    let line = text::line_height(font.size);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), line), Sense::hover());
    label::draw(
        ui.painter(),
        rect.left_center(),
        Align2::LEFT_CENTER,
        &glyph.to_string(),
        icon::font(font.size),
        color::ACCENT,
    );
    label::draw(
        ui.painter(),
        rect.left_center() + Vec2::new(font.size + space::S, 0.0),
        Align2::LEFT_CENTER,
        title,
        font,
        color::on_picture::PRIMARY,
    );
}

/// The steps' progress at the left; Skip setup, Back and Next at the
/// right.
fn footer(ui: &mut egui::Ui, step: usize) -> Asked {
    let mut asked = Asked::default();
    let (row, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), Size::Small.height()),
        Sense::hover(),
    );
    label::draw(
        ui.painter(),
        row.left_center(),
        Align2::LEFT_CENTER,
        &format!("{} of {}", step + 1, STEPS.len()),
        text::caption(),
        color::on_picture::SECONDARY,
    );
    let last = step + 1 == STEPS.len();
    let mut buttons = ui.new_child(
        UiBuilder::new()
            .max_rect(row)
            .layout(Layout::right_to_left(Align::Center)),
    );
    buttons.spacing_mut().item_spacing.x = space::XS;
    asked.next = buttons
        .add(Button::prominent(if last { DONE } else { NEXT }).size(Size::Small))
        .clicked();
    if step > 0 {
        asked.back = buttons.add(Button::plain(BACK)).clicked();
    }
    if !last {
        asked.skip = buttons.add(Button::plain(SKIP)).clicked();
    }
    asked
}

fn playback_rows(ui: &mut egui::Ui, prefs: &mut Prefs) {
    skip_cards(ui, &mut prefs.skip);
    let _ = settings::toggle(
        ui,
        settings::AUTOPLAY,
        "Start the next one after a short countdown",
        lucide::SKIP_FORWARD,
        &mut prefs.autoplay_next,
    );
}

/// Intros and credits as three cards: the setup walks through one choice
/// at a time, with room to show each. Settings has the same choice as a
/// row like its others (`settings::skip_row`).
fn skip_cards(ui: &mut egui::Ui, skip: &mut crate::segments::SkipMode) {
    use crate::segments::SkipMode;
    const MODES: [SkipMode; 3] = [SkipMode::Ask, SkipMode::Auto, SkipMode::Off];
    let mut chosen = MODES.iter().position(|m| m == skip).unwrap_or(0);
    let options = [
        (
            lucide::MOUSE_POINTER_CLICK,
            "Ask",
            "Show a Skip button to press",
        ),
        (lucide::CHEVRONS_RIGHT, "Skip", "Skip without asking"),
        (lucide::PLAY, "Off", "Play everything"),
    ];
    if ui
        .push_id(settings::SKIP, |ui| {
            settings::cards(ui, &options, &mut chosen)
        })
        .inner
    {
        *skip = MODES.get(chosen).copied().unwrap_or_default();
    }
}

fn subtitle_rows(ui: &mut egui::Ui, prefs: &mut Prefs) {
    let mut chosen = match prefs.subtitles {
        SubtitleMode::Server => 0,
        SubtitleMode::Language => 1,
        SubtitleMode::Off => 2,
    };
    let options = [
        (lucide::SERVER, "Server", "Use what your server picks"),
        (
            lucide::LANGUAGES,
            "My language",
            "Show them when they exist",
        ),
        (lucide::CAPTIONS_OFF, "Off", "Turn them on anytime"),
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
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = space::S;
        ui.add_space(crate::ui::tokens::list::PAD_X);
        let names: Vec<&str> = LANGUAGES.iter().map(|(name, _)| *name).collect();
        ui.add_enabled_ui(prefs.subtitles == SubtitleMode::Language, |ui| {
            let _ = ui.add(
                Select::new(&mut prefs.subtitle_language, &names, settings::LANGUAGE)
                    .icon(lucide::GLOBE)
                    .plain(),
            );
        });
        let mut size = SubtitleSize::ALL
            .iter()
            .position(|s| *s == prefs.subtitle_size)
            .unwrap_or(1);
        if ui
            .add(Segmented::new(&mut size, &["S", "M", "L", "XL"], settings::SIZE).plain())
            .changed()
        {
            prefs.subtitle_size = SubtitleSize::ALL.get(size).copied().unwrap_or_default();
        }
    });
}

fn discord_rows(ui: &mut egui::Ui, prefs: &mut Prefs) {
    let _ = settings::discord_row(ui, &mut prefs.discord.on);
    let on = prefs.discord.on;
    ui.add_enabled_ui(on, |ui| {
        let _ = settings::toggle(
            ui,
            settings::PAUSED,
            "Keep your status while you pause a video",
            lucide::PAUSE,
            &mut prefs.discord.paused,
        );
    });
}

/// A line of subtitle as big as `size` makes it, low in the middle of the
/// screen — where the film's own would be.
fn subtitle_example(ui: &egui::Ui, screen: Rect, size: SubtitleSize) {
    #[allow(clippy::cast_possible_truncation, reason = "a font size")]
    let points = tokens::SUBTITLE * size.scale() as f32;
    let at = pos2(screen.center().x, screen.bottom() - screen.height() * 0.2);
    let words = "This is how subtitles will look.";
    let font = egui::FontId::proportional(points);
    // A soft dark edge round the letters, as mpv draws them.
    for offset in [
        Vec2::new(1.5, 1.5),
        Vec2::new(-1.5, 1.5),
        Vec2::new(1.5, -1.5),
        Vec2::new(-1.5, -1.5),
    ] {
        label::draw(
            ui.painter(),
            at + offset,
            Align2::CENTER_CENTER,
            words,
            font.clone(),
            Color32::from_black_alpha(200),
        );
    }
    label::draw(
        ui.painter(),
        at,
        Align2::CENTER_CENTER,
        words,
        font,
        Color32::WHITE,
    );
}

/// What friends would see on Discord: a small card at the top left, as a
/// profile shows an activity; a quiet line when it is off.
fn discord_example(ui: &egui::Ui, screen: Rect, on: bool) {
    let rect = Rect::from_min_size(
        screen.left_top() + Vec2::new(tokens::MARGIN, tokens::MARGIN * 2.0),
        Vec2::new(tokens::DISCORD_W, tokens::DISCORD_H),
    );
    let painter = ui.painter();
    painter.rect_filled(rect, tokens::RADIUS * 0.5, Color32::from_black_alpha(190));
    let inner = rect.shrink(space::M);
    label::draw(
        painter,
        inner.left_top(),
        Align2::LEFT_TOP,
        "Your Discord status",
        text::caption(),
        color::on_picture::SECONDARY,
    );
    let line = text::line_height(text::caption().size) + space::S;
    if !on {
        label::draw(
            painter,
            inner.left_top() + Vec2::new(0.0, line),
            Align2::LEFT_TOP,
            "Nothing is shown",
            text::body(),
            color::on_picture::SECONDARY,
        );
        return;
    }
    let art = Rect::from_min_size(inner.left_top() + Vec2::new(0.0, line), Vec2::splat(44.0));
    painter.rect_filled(art, 8.0, Color32::from_rgb(232, 116, 59));
    label::draw(
        painter,
        art.center(),
        Align2::CENTER_CENTER,
        &lucide::PLAY.to_string(),
        icon::font(20.0),
        Color32::WHITE,
    );
    let words = art.right_top() + Vec2::new(space::M, 0.0);
    label::draw(
        painter,
        words,
        Align2::LEFT_TOP,
        "Watching Koi",
        text::caption(),
        color::on_picture::SECONDARY,
    );
    label::draw(
        painter,
        words + Vec2::new(0.0, 16.0),
        Align2::LEFT_TOP,
        "The film you're watching",
        text::body(),
        color::on_picture::PRIMARY,
    );
    label::draw(
        painter,
        words + Vec2::new(0.0, 34.0),
        Align2::LEFT_TOP,
        "9:12 left",
        text::caption(),
        color::on_picture::SECONDARY,
    );
}
