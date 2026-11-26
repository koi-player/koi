//! The quick switcher (features/0013): the search button at the top of the
//! window grows into a search field near the top of the middle of it, and
//! under the field — a separate piece of glass, never glass on glass — the
//! results in **rows: Series, Films, Music**, each a row of posters — square covers for music, which is
//! albums only. Only
//! those: the quick switcher is for jumping to the main things; episodes,
//! collections, songs and filters belong to the full search page, and the
//! libraries are already in the tab bar.
//!
//! The field is debounced ([`TextField::debounce`]): the server is asked
//! once typing pauses, once per row so each row fills. While an answer is
//! on its way a light sweeps along the top edge of the results, and the
//! results already there stay until the new ones arrive. It **remembers the
//! last search**: opened again, it shows the same words and results.
//!
//! The keyboard: from the field, Down or
//! Tab goes into the results; there, Left and Right move along a row, Down
//! and Up go to the row below and above (Up from the top row, back to the
//! field), and Tab and Shift+Tab go through them in order. Typing always
//! goes to the field. Enter opens the result chosen (from the field, the
//! first). Escape or a click outside closes it. Ctrl+F opens it from
//! anywhere, and so does `/` when nothing else is being typed into.
//!
//! Opening and closing, one capsule of glass travels between the button
//! and the field's place, its magnifier gliding with it; the field itself
//! fades in on it at the end (and out first, closing), so nothing on it is
//! squeezed on the way.
//!
//! The shell does no I/O: it asks for a search ([`Request`]), numbered so a
//! late answer to an older query is dropped, and is handed the answer
//! ([`Switcher::answer`]). The pictures come from the app's image store,
//! under [`poster_key`].
//!
//! [`TextField::debounce`]: crate::ui::components::TextField::debounce

use eframe::egui::{
    self, Align2, Area, Color32, Id, Key, Modifiers, Order, Pos2, Rect, Sense, UiBuilder, Vec2,
    emath::lerp,
};

use super::results::{
    Act, Card, Chosen, Grid, Headings, Hit, Kind, Line, Look, Request, Scope, draw_lines, lengths,
    nth,
};
use crate::images::ImageStore;
use crate::ui::components::{Button, ButtonKind, IconButton, Progress, SearchField, text_field};
use crate::ui::grid_keys::{Step, moved};
use crate::ui::label;
use crate::ui::material::{self, Glass, Liquid};
use crate::ui::motion::{self, Preset};
use crate::ui::popup;
use crate::ui::state::Interaction;
use crate::ui::tokens::{Size, color, menu, switcher as tokens, text};
use crate::widgets::icon::{self, lucide};

/// The search button's name, and the field's hint.
pub(crate) const LABEL: &str = "Search";
pub(crate) const HINT: &str = "Search series, films and albums";
/// The loading light's name.
pub(crate) const SEARCHING: &str = "Searching";

/// The server's rows: what each asks for (Jellyfin's item types), one
/// query each so every row fills.
pub(crate) const QUERIES: [&str; 3] = ["Series", "Movie", "MusicAlbum"];

/// The rows for `query`: the series, the films and the albums the server
/// found — each row at most [`tokens::COLUMNS`] long, empty rows left out.
fn results(query: &str, hits: &[Hit]) -> Vec<Line> {
    if query.trim().is_empty() {
        return Vec::new();
    }
    let of = |kind: Kind| -> Vec<Card> {
        hits.iter()
            .filter(|hit| hit.kind == kind)
            .map(Card::of)
            .take(tokens::COLUMNS)
            .collect()
    };
    [
        ("Series", Look::Posters, of(Kind::Series)),
        ("Films", Look::Posters, of(Kind::Film)),
        ("Music", Look::Covers, of(Kind::Album)),
    ]
    .into_iter()
    .filter(|(_, _, cards)| !cards.is_empty())
    .map(|(name, look, cards)| Line {
        heading: Some(name),
        more: None,
        look,
        cards,
    })
    .collect()
}

#[cfg(test)]
fn count(lines: &[Line]) -> usize {
    lines.iter().map(|line| line.cards.len()).sum()
}

/// The switcher's state.
#[derive(Debug, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "separate facts about one control, not a mode in disguise"
)]
pub(crate) struct Switcher {
    open: bool,
    /// Set when it opens: the field takes the keyboard.
    focus: bool,
    pub(crate) query: String,
    highlight: usize,
    /// The number of the last search asked for, and whether its answer is
    /// still on its way.
    attempt: u32,
    asking: bool,
    /// Typing that hasn't settled yet (the field's debounce).
    typing: bool,
    /// The last answer, and whether one has come for these words at all.
    hits: Vec<Hit>,
    answered: bool,
    /// A result's right-click menu was open last frame: the keys are its.
    menu_open: bool,
    /// The keyboard is in the results (on `highlight`), not in the field.
    in_results: bool,
    /// Closed and back to the plain button for good — until it opens
    /// again. Without it the button and the flying glass took turns while
    /// the wobble swung through zero (a flash).
    landed: bool,
}

/// What showing the switcher gives back.
#[derive(Debug, Default)]
pub(crate) struct Shown {
    /// A result, and what to do with it.
    pub(crate) chosen: Option<(Chosen, Act)>,
    pub(crate) request: Option<Request>,
    /// "See all results" (or Shift+Enter): the search page, for these words.
    pub(crate) see_all: Option<String>,
    /// The search button was pressed.
    pub(crate) pressed: Option<Press>,
}

/// How the search button was pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Press {
    /// A click: what the user's setting says it opens.
    Usual,
    /// A right-click: the other one.
    Other,
}

/// The name of the link to the search page.
pub(crate) const SEE_ALL: &str = "See all results";

/// How far the field has faded in, for how far the switcher has grown: the
/// last quarter of the way (and the first quarter back, closing).
fn field_shown(grown: f32) -> f32 {
    let t = ((grown - 0.75) / 0.25).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Switcher {
    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    /// Opens it, ready to type into — with the last search, and its
    /// results, still in it.
    pub(crate) fn open(&mut self) {
        self.open = true;
        self.focus = true;
        self.highlight = 0;
        self.landed = false;
    }

    pub(crate) fn close(&mut self) {
        self.open = false;
    }

    /// Whether it is waiting — for typing to pause, or for the server.
    pub(crate) fn searching(&self) -> bool {
        (self.typing || self.asking) && !self.query.trim().is_empty()
    }

    /// The server's answer to search `attempt`. An answer to an older
    /// search — typing went on — is dropped.
    pub(crate) fn answer(&mut self, attempt: u32, hits: Vec<Hit>) {
        if attempt == self.attempt {
            self.hits = hits;
            self.answered = true;
            self.asking = false;
            self.highlight = 0;
        }
    }

    /// Shows a mark on the result `id` straight away — the server is told
    /// alongside (the app's doing).
    fn marked(&mut self, id: &str, act: Act) {
        for hit in self.hits.iter_mut().filter(|hit| hit.id == id) {
            hit.mark(act);
        }
    }

    /// Opens it on Ctrl+F, or on `/` when no field has the keyboard.
    fn keys_to_open(&mut self, ui: &egui::Ui) {
        if self.open {
            return;
        }
        let typing = ui.ctx().memory(|m| m.focused().is_some());
        let asked = ui.input_mut(|i| {
            i.consume_key(Modifiers::COMMAND, Key::F)
                || (!typing && i.consume_key(Modifiers::NONE, Key::Slash))
        });
        if asked {
            self.open();
        }
    }

    /// Typing settled on the field's words: ask the server for them — or,
    /// with nothing left in the field, forget the results.
    fn settled(&mut self) -> Option<Request> {
        let term = self.query.trim().to_owned();
        self.highlight = 0;
        if term.is_empty() {
            self.hits.clear();
            self.answered = false;
            self.asking = false;
            return None;
        }
        self.attempt = self.attempt.wrapping_add(1);
        self.asking = true;
        Some(Request {
            attempt: self.attempt,
            term,
            scope: Scope::Quick,
            refine: super::refine::Refine::default(),
        })
    }

    /// Draws the button, its right edge at `right` (the middle of its right
    /// side) — or, while open, the field it grows into and the results
    /// under it.
    pub(crate) fn show(&mut self, ui: &mut egui::Ui, right: Pos2, images: &ImageStore) -> Shown {
        self.keys_to_open(ui);
        let ctx = ui.ctx().clone();
        let id = ui.scope_id().with("shell-switcher");
        let side = crate::ui::tokens::tab_bar::CONTROLS.height();
        let button = Rect::from_min_size(right - Vec2::new(side, side * 0.5), Vec2::splat(side));
        // One quick spring each way, with a short bounce at each end: the
        // field swells past its size and settles; back, the button swells
        // as it lands and settles.
        let grown = motion::animate(
            &ctx,
            id.with("grown"),
            if self.open { 1.0 } else { 0.0 },
            Preset::Morph,
        );
        // Liquid glass in flight: it stretches with its speed, and when it
        // lands swings the other way and settles — the slider knob's wobble.
        let flight = motion::current(&ctx, id.with("grown")).map_or(0.0, |(_, speed)| speed);
        let distance = (button.center() - field_place(&ctx, button).center()).length();
        let wobble = motion::animate(
            &ctx,
            id.with("wobble"),
            (flight.abs() * distance / tokens::STRETCH_SPEED).min(1.0),
            Preset::Wobble,
        )
        .clamp(-1.0, 1.0);
        // At rest: the flight and the wobble both — the wobble passes zero
        // mid-swing, so its speed counts as well as where it is.
        let swinging = motion::current(&ctx, id.with("wobble")).map_or(0.0, |(_, speed)| speed);
        let still = flight.abs() < 0.05 && wobble.abs() < 0.02 && swinging.abs() < 0.05;
        if !self.open && grown.abs() < 0.01 && still {
            self.landed = true;
        }
        if self.landed {
            // The shell decides what a press opens (the user's setting); a
            // right-click opens the other.
            let mut child = ui.new_child(UiBuilder::new().id_salt(id).max_rect(button));
            let response = child.add(
                IconButton::new(lucide::SEARCH, LABEL)
                    .size(crate::ui::tokens::tab_bar::CONTROLS)
                    .glass(Glass::Bar),
            );
            let pressed = if response.secondary_clicked() {
                Some(Press::Other)
            } else if response.clicked() {
                Some(Press::Usual)
            } else {
                None
            };
            return Shown {
                pressed,
                ..Shown::default()
            };
        }
        self.overlay(&ctx, id, button, (grown, wobble), images)
    }

    fn overlay(
        &mut self,
        ctx: &egui::Context,
        id: Id,
        button: Rect,
        (grown, wobble): (f32, f32),
        images: &ImageStore,
    ) -> Shown {
        let mut shown = Shown::default();
        let rows = results(&self.query, &self.hits);

        // Keys first, before the field sees them.
        let (chosen, see_all) = self.keys(ctx, &rows);
        shown.chosen = chosen;
        let mut see_all = see_all;

        let screen = ctx.content_rect();
        let field_full = field_place(ctx, button);
        let panel = results_rect(field_full, &rows, screen.bottom() - tokens::BOTTOM);
        let showing = self.open && grown > 0.9 && !self.query.trim().is_empty();
        let presence = popup::presence(ctx, id.with("results"), showing);
        let field_alpha = field_shown(grown);

        let area = Area::new(id.with("area"))
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .interactable(self.open)
            .show(ctx, |ui| {
                // The page behind, dimmed: a press on it closes the
                // switcher (keeping the search).
                let scrim = ui.interact(screen, id.with("scrim"), Sense::click());
                ui.painter().rect_filled(
                    screen,
                    0.0,
                    Color32::from_black_alpha(material::to_u8(
                        255.0 * tokens::SCRIM * grown.clamp(0.0, 1.0),
                    )),
                );
                // Only a click on the page itself: the field's padding and
                // the results' empty glass are not controls, so a click there
                // reaches the scrim too.
                let on_switcher =
                    |at: Pos2| field_full.contains(at) || (presence.visible && panel.contains(at));
                if scrim.clicked() && !scrim.interact_pointer_pos().is_some_and(on_switcher) {
                    self.close();
                }

                // The bar where the spring has it — overshoot and all, so its
                // bounce is seen on the field itself.
                let bar = morphed(button, field_full, grown);
                if field_alpha < 0.99 {
                    let stretch = wobble * tokens::STRETCH * motion::elasticity(ctx);
                    travel(
                        ui,
                        id,
                        button,
                        field_full,
                        grown,
                        stretch,
                        1.0 - field_alpha,
                    );
                }
                // The field is there from the first frame open — it has the
                // keyboard, so nothing typed straight away is lost — and is
                // seen once the capsule has arrived.
                if self.open || field_alpha > 0.01 {
                    let mut on_field =
                        ui.new_child(UiBuilder::new().id_salt(id.with("field")).max_rect(bar));
                    on_field.set_opacity(field_alpha);
                    if let Some(request) = self.field(&mut on_field, bar.width()) {
                        shown.request = Some(request);
                    }
                }

                if presence.visible {
                    let (chosen, asked) = self.panel(ui, id, panel, presence, &rows, images);
                    if chosen.is_some() {
                        shown.chosen = chosen;
                    }
                    see_all |= asked;
                }
            });
        if see_all && !self.query.trim().is_empty() {
            shown.see_all = Some(self.query.trim().to_owned());
            self.close();
        }
        if self.open {
            // The keyboard and the pointer stay in the switcher while it is
            // open.
            ctx.memory_mut(|memory| memory.set_modal_layer(area.response.layer_id));
        }
        match shown.chosen.as_ref() {
            Some((_, Act::Open | Act::Play)) => self.close(),
            // A mark leaves it open, and shows on the result at once.
            Some((chosen, act)) => self.marked(&chosen.id, *act),
            None => {}
        }
        shown
    }

    /// The keys while it is open: Escape closes (keeping the search); Up
    /// and Down move through the results; Enter opens the one chosen;
    /// Shift+Enter asks for the search page (the second value).
    fn keys(&mut self, ctx: &egui::Context, rows: &[Line]) -> (Option<(Chosen, Act)>, bool) {
        if !self.open || self.menu_open {
            return (None, false);
        }
        let in_results = self.in_results;
        // Shift+Enter before Enter: a key asked for without Shift matches
        // it with Shift too.
        let see_all = ctx.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::Enter));
        let (escape, enter, moves) = ctx.input_mut(|i| {
            let mut moves = Vec::new();
            let mut take = |modifiers, key, step| {
                if i.consume_key(modifiers, key) {
                    moves.push(step);
                }
            };
            take(Modifiers::NONE, Key::ArrowDown, Step::Down);
            take(Modifiers::NONE, Key::ArrowUp, Step::Up);
            // Shift+Tab before Tab: a key asked for without Shift matches
            // it with Shift too.
            take(Modifiers::SHIFT, Key::Tab, Step::Back);
            take(Modifiers::NONE, Key::Tab, Step::Next);
            // Left and Right are the text's while the keyboard is in the
            // field.
            if in_results {
                take(Modifiers::NONE, Key::ArrowLeft, Step::Left);
                take(Modifiers::NONE, Key::ArrowRight, Step::Right);
            }
            (
                i.consume_key(Modifiers::NONE, Key::Escape),
                i.key_pressed(Key::Enter),
                moves,
            )
        });
        if escape {
            self.close();
        }
        let lengths = lengths(rows);
        for step in moves {
            let at = self.in_results.then_some(self.highlight);
            let to = moved(&lengths, at, step);
            self.in_results = to.is_some();
            self.highlight = to.unwrap_or(0);
        }
        let chosen = if enter {
            nth(rows, self.highlight).map(|card| (card.chosen.clone(), Act::Open))
        } else {
            None
        };
        (chosen, see_all)
    }

    /// The search field, keeping the keyboard while the switcher is open.
    /// Returns a search to run, once typing has paused.
    fn field(&mut self, ui: &mut egui::Ui, width: f32) -> Option<Request> {
        let response = ui.add(
            SearchField::new(&mut self.query, HINT)
                .size(Size::Large)
                .width(width)
                .glass(Glass::Bar)
                .debounce(tokens::PAUSE),
        );
        self.typing = text_field::typing(ui, &response);
        if response.changed() {
            self.highlight = 0;
            self.in_results = false;
        }
        // The field keeps the keyboard: Tab and the arrows move through the
        // results (`keys`), not the focus.
        ui.memory_mut(|memory| {
            memory.set_focus_lock_filter(
                response.id,
                egui::EventFilter {
                    tab: true,
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    escape: true,
                },
            );
        });
        if self.open && (self.focus || !response.has_focus()) {
            response.request_focus();
            self.focus = false;
        }
        if text_field::settled(ui, &response) {
            return self.settled();
        }
        None
    }

    /// The results' piece of glass at `panel`, `presence` of the way in,
    /// with the searching light along its top edge, and the results on it.
    /// Returns the result pressed, and whether "See all results" was.
    fn panel(
        &mut self,
        ui: &mut egui::Ui,
        id: Id,
        panel: Rect,
        presence: motion::Presence,
        rows: &[Line],
        images: &ImageStore,
    ) -> (Option<(Chosen, Act)>, bool) {
        let arriving = presence.progress.clamp(0.0, 1.1);
        let body = panel.scale_from_center(0.96 + 0.04 * arriving);
        let _ = Liquid::new(Glass::Bar)
            .radius(tokens::RADIUS)
            .appear(presence.progress)
            .opacity(presence.opacity)
            .shadow(menu::SHADOW)
            .paint(ui, id.with("results-glass"), body, &Interaction::rest());
        let fade = popup::fade_of(presence);
        if self.searching() {
            // A light along the top edge, where the corners have
            // straightened out.
            let edge = Rect::from_min_size(
                body.left_top() + Vec2::new(tokens::RADIUS, tokens::LIGHT_INSET),
                Vec2::new(body.width() - 2.0 * tokens::RADIUS, tokens::LIGHT),
            );
            let mut light = ui.new_child(UiBuilder::new().max_rect(edge));
            light.set_opacity(fade);
            let _ = light.add(
                Progress::sweep(SEARCHING)
                    .without_track()
                    .width(edge.width()),
            );
        }
        let mut inside = ui.new_child(
            UiBuilder::new()
                .id_salt(id.with("results"))
                .max_rect(body.shrink(tokens::PAD))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        inside.set_clip_rect(body);
        inside.set_opacity(fade);
        self.rows(&mut inside, rows, images)
    }

    /// The rows of results, or a line saying why there are none, and under
    /// them "See all results". The rows scroll when taller than the room
    /// under the field; the link stays put. Returns the result pressed, and
    /// whether the link was.
    fn rows(
        &mut self,
        ui: &mut egui::Ui,
        rows: &[Line],
        images: &ImageStore,
    ) -> (Option<(Chosen, Act)>, bool) {
        let width = ui.available_width();
        if rows.is_empty() {
            let words = if self.searching() || !self.answered {
                "Searching…".to_owned()
            } else {
                format!("Nothing found for “{}”.", self.query.trim())
            };
            label::show(ui, words, text::body(), color::TEXT_SECONDARY);
            return (None, see_all_link(ui));
        }
        let card_width = card_width(width);
        let highlight = self.highlight;
        let drawn = egui::ScrollArea::vertical()
            .id_salt("switcher-results")
            .auto_shrink([false, true])
            .max_height((ui.available_height() - link_height()).max(0.0))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                draw_lines(
                    ui,
                    rows,
                    Grid {
                        card_width,
                        gap: tokens::POSTER_GAP,
                        section_gap: tokens::ROW_GAP,
                        headings: Headings::Small,
                    },
                    Some(highlight),
                    images,
                    "switcher-card",
                )
            })
            .inner;
        if let Some(index) = drawn.pointed {
            self.highlight = index;
        }
        self.menu_open = drawn.menu_open;
        (drawn.chosen, see_all_link(ui))
    }
}

/// How tall "See all results" is, with the gap above it.
fn link_height() -> f32 {
    tokens::LINK_GAP + Size::Small.height()
}

/// "See all results", under the results. Returns whether it was pressed.
fn see_all_link(ui: &mut egui::Ui) -> bool {
    ui.add_space(tokens::LINK_GAP);
    ui.add(
        Button::new(SEE_ALL)
            .icon(lucide::ARROW_RIGHT)
            .kind(ButtonKind::Plain)
            .size(Size::Small),
    )
    .clicked()
}

/// The capsule between the button and the field, `grown` of the way from
/// one to the other, `opacity` seen: Bar glass, with the magnifier moving
/// from the button's middle to the field's leading end.
fn travel(
    ui: &mut egui::Ui,
    id: Id,
    button: Rect,
    field: Rect,
    grown: f32,
    stretch: f32,
    opacity: f32,
) {
    // Longer and thinner as it flies (`stretch` above zero), shorter and
    // taller as it swings back on landing.
    let rect = morphed(button, field, grown)
        .scale_from_center2(Vec2::new(1.0 + stretch, 1.0 - 0.5 * stretch));
    let _ = Liquid::new(Glass::Bar)
        .radius(rect.height() * 0.5)
        .opacity(opacity)
        .paint(ui, id.with("travel"), rect, &Interaction::rest());
    let t = grown.clamp(0.0, 1.0);
    let at_field = egui::pos2(
        field.left() + Size::Large.pad_x() + Size::Large.icon() * 0.5,
        field.center().y,
    );
    label::draw(
        ui.painter(),
        button.center().lerp(at_field, t),
        Align2::CENTER_CENTER,
        &lucide::SEARCH.to_string(),
        icon::font(lerp(
            crate::ui::tokens::tab_bar::CONTROLS.icon() + 2.0..=Size::Large.icon(),
            t,
        )),
        color::TEXT.gamma_multiply(opacity),
    );
}

/// Where the field goes for a window — what the button flies to.
fn field_place(ctx: &egui::Context, button: Rect) -> Rect {
    let screen = ctx.content_rect();
    let width = tokens::WIDTH
        .min(screen.width() - 2.0 * tokens::SIDE)
        .max(button.width());
    Rect::from_min_size(
        egui::pos2(
            screen.center().x - width * 0.5,
            screen.top() + screen.height() * tokens::TOP,
        ),
        Vec2::new(width, Size::Large.height()),
    )
}

/// The bar `grown` of the way from the button to the field's place. The
/// spring may carry it a little past the field (it bounces): it swells a
/// touch beyond the field's size there, from the field's middle — mostly
/// wider, as a text field keeps its own height — rather than sliding on
/// past it.
fn morphed(button: Rect, field: Rect, grown: f32) -> Rect {
    if grown < 0.0 {
        // Past the button, on the way back: the button swells round its
        // middle as it lands.
        return button.scale_from_center(1.0 + (-grown).min(0.15) * 1.2);
    }
    let t = grown.clamp(0.0, 1.0);
    let rect = Rect::from_min_max(button.min.lerp(field.min, t), button.max.lerp(field.max, t));
    let over = (grown - 1.0).clamp(0.0, 0.15);
    rect.scale_from_center2(Vec2::new(1.0 + over * 0.6, 1.0 + over * 0.3))
}

/// How wide each card is in results `inner` wide.
fn card_width(inner: f32) -> f32 {
    #[allow(clippy::cast_precision_loss, reason = "a handful of columns")]
    let columns = tokens::COLUMNS as f32;
    ((inner - (columns - 1.0) * tokens::POSTER_GAP) / columns).max(1.0)
}

/// How tall the results are, `inner` wide: the rows — each a heading and
/// its cards, a gap between them — or one line for a message, and "See all
/// results" under them.
fn content_height(rows: &[Line], inner: f32) -> f32 {
    if rows.is_empty() {
        return text::line_height(text::body().size) + link_height();
    }
    let card_width = card_width(inner);
    let cards: f32 = rows
        .iter()
        .map(|row| row.height(card_width, Headings::Small))
        .sum();
    #[allow(clippy::cast_precision_loss, reason = "four rows at most")]
    let gaps = (rows.len() - 1) as f32 * tokens::ROW_GAP;
    cards + gaps + link_height()
}

/// Where the results go under the field `field`: as tall as their rows,
/// but never past `bottom` — they scroll beyond that.
fn results_rect(field: Rect, rows: &[Line], bottom: f32) -> Rect {
    let content = content_height(rows, field.width() - 2.0 * tokens::PAD);
    let top = field.bottom() + tokens::GAP;
    let room = (bottom - top).max(2.0 * tokens::PAD + 1.0);
    Rect::from_min_size(
        egui::pos2(field.left(), top),
        Vec2::new(field.width(), (content + 2.0 * tokens::PAD).min(room)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(id: &str, kind: Kind) -> Hit {
        Hit {
            id: id.to_owned(),
            title: id.to_owned(),
            subtitle: String::new(),
            kind,
            image_tag: Some("t".to_owned()),
            blur: None,
            favourite: false,
            watched: false,
        }
    }

    fn shape(rows: &[Line]) -> Vec<(&str, Look, Vec<&str>)> {
        rows.iter()
            .map(|row| {
                (
                    row.heading.unwrap_or_default(),
                    row.look,
                    row.cards.iter().map(|card| card.title.as_str()).collect(),
                )
            })
            .collect()
    }

    #[test]
    fn a_row_each_for_series_films_and_music() {
        let hits = [
            hit("Lost (film)", Kind::Film),
            hit("Lost (album)", Kind::Album),
            hit("Lost", Kind::Series),
            hit("Lost (other)", Kind::Other),
        ];
        let rows = results("lost", &hits);
        assert_eq!(
            shape(&rows),
            [
                ("Series", Look::Posters, vec!["Lost"]),
                ("Films", Look::Posters, vec!["Lost (film)"]),
                ("Music", Look::Covers, vec!["Lost (album)"]),
            ]
        );
        // Up and Down go along the rows in order.
        assert_eq!(
            nth(&rows, 2).map(|card| card.title.as_str()),
            Some("Lost (album)")
        );
        assert_eq!(count(&rows), 3);
        assert_eq!(results("  ", &hits), []);
        // Empty rows are left out; a row holds one line of cards.
        let films: Vec<Hit> = (0..30).map(|n| hit(&n.to_string(), Kind::Film)).collect();
        let rows = results("x", &films);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].cards.len(), tokens::COLUMNS);
    }

    #[test]
    fn the_results_are_a_separate_piece_under_the_field_and_scroll_when_tall() {
        let field = Rect::from_min_size(egui::pos2(100.0, 80.0), Vec2::new(640.0, 44.0));
        let films = [hit("a", Kind::Film)];
        let more = [
            hit("a", Kind::Film),
            hit("b", Kind::Series),
            hit("c", Kind::Album),
        ];
        let one = results_rect(field, &results("x", &films), 2000.0);
        let three = results_rect(field, &results("x", &more), 2000.0);
        assert!((one.top() - (field.bottom() + tokens::GAP)).abs() < 1e-3);
        assert!(three.height() > one.height());
        let held = results_rect(field, &results("x", &more), 300.0);
        assert!(
            (held.bottom() - 300.0).abs() < 1e-3,
            "held above a short window's bottom"
        );
    }

    #[test]
    fn the_bar_bounces_by_swelling_round_the_fields_middle() {
        let button = Rect::from_min_size(egui::pos2(900.0, 20.0), Vec2::splat(36.0));
        let field = Rect::from_min_size(egui::pos2(200.0, 80.0), Vec2::new(880.0, 44.0));
        assert_eq!(morphed(button, field, 0.0), button);
        assert_eq!(morphed(button, field, 1.0), field);
        let over = morphed(button, field, 1.1);
        assert!(
            over.width() > field.width(),
            "wider past the end of the spring"
        );
        assert!(
            (over.center() - field.center()).length() < 1e-3,
            "round its middle"
        );
        let landing = morphed(button, field, -0.08);
        assert!(
            landing.width() > button.width(),
            "the button swells as it lands"
        );
        assert!((landing.center() - button.center()).length() < 1e-3);
    }

    #[test]
    fn the_field_appears_only_once_the_capsule_has_arrived() {
        assert!(field_shown(0.0).abs() < 1e-6);
        assert!(field_shown(0.7).abs() < 1e-6, "still travelling");
        assert!((field_shown(1.0) - 1.0).abs() < 1e-6);
        assert!(field_shown(0.9) > 0.0 && field_shown(0.9) < 1.0);
    }

    #[test]
    fn a_late_answer_is_dropped_and_old_results_stay_until_the_new_ones_come() {
        let mut switcher = Switcher::default();
        switcher.open();
        switcher.query = "du".to_owned();
        assert_eq!(
            switcher.settled(),
            Some(Request {
                attempt: 1,
                term: "du".to_owned(),
                scope: Scope::Quick,
                refine: crate::shell::refine::Refine::default(),
            })
        );
        assert!(switcher.searching());
        switcher.answer(1, vec![hit("Dune", Kind::Film)]);
        assert!(!switcher.searching());

        switcher.query = "dune".to_owned();
        assert_eq!(switcher.settled().map(|request| request.attempt), Some(2));
        assert_eq!(
            switcher.hits.len(),
            1,
            "the old results stay while it searches"
        );
        switcher.answer(1, vec![hit("old", Kind::Film)]);
        assert_eq!(switcher.hits[0].title, "Dune", "too late: dropped");
        switcher.answer(2, vec![hit("Dune: Part Two", Kind::Film)]);

        // Closed and opened again: the same search, the same results.
        switcher.close();
        switcher.open();
        assert_eq!(switcher.query, "dune");
        assert_eq!(switcher.hits[0].title, "Dune: Part Two");

        // Emptied: the results go.
        switcher.query.clear();
        assert_eq!(switcher.settled(), None);
        assert_eq!(switcher.hits, Vec::<Hit>::new());
    }
}
