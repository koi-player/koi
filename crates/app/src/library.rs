//! A library's page: its name and how many things it has,
//! the filters (Jellyfin web's: [`filters`]), and every poster in a grid as
//! wide as the window that scrolls without end — the next page is asked
//! for as the end comes near, new posters fade in, and only the rows in
//! view are drawn.
//!
//! The page keeps still while it works: the grid's height is the whole
//! library's from the first answer (what isn't loaded yet is a blank card),
//! a changed filter keeps the old posters up, dimmed, until the new first
//! page replaces them, and the toolbar never changes size.
//!
//! The app owns one [`State`] per library, keeps what was loaded while it
//! runs, and carries out what [`show`] asks for ([`Ask`]).

mod filters;

use eframe::egui::{self, Align2, Rect, UiBuilder, Vec2};

use crate::home::Action;
use crate::images::ImageStore;
use crate::media::MediaCard;
use crate::shell::nav::{Kind, Library};
use crate::shell::refine::{Options, Order, Refine};
use crate::ui::components::{PosterCard, Progress};
use crate::ui::label;
use crate::ui::motion::{self, Preset};
use crate::ui::tokens::{Size, color, search_page as tokens, space, text};

/// How many items one request fetches.
pub(crate) const PAGE: u32 = 60;

/// How many rows from the end of what is loaded the next page is asked for.
const AHEAD: usize = 3;

/// What a library's page remembers.
#[derive(Debug, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent states of one page"
)]
pub(crate) struct State {
    pub(crate) refine: Refine,
    pub(crate) options: Option<Options>,
    pub(crate) cards: Vec<MediaCard>,
    /// How many items match in all.
    pub(crate) total: u32,
    /// A request is out.
    pub(crate) loading: bool,
    /// The first page has been asked for.
    started: bool,
    /// The last request failed (the page offers nothing more to scroll to).
    pub(crate) failed: bool,
    /// Which request counts: an answer to an older one (before the filters
    /// changed) is dropped.
    pub(crate) attempt: u32,
    /// The filters changed: what is shown is replaced when the new first
    /// page arrives.
    replacing: bool,
    /// Scroll back to the top on the next frame.
    to_top: bool,
}

impl State {
    /// Starts again with the filters as they are. What was loaded stays up
    /// until the new first page replaces it.
    pub(crate) fn reset(&mut self) {
        self.failed = false;
        self.loading = true;
        self.replacing = true;
        self.to_top = true;
        self.attempt = self.attempt.wrapping_add(1);
    }

    /// Adds a page that answered request `attempt`, `start` items in.
    /// Whether it counted.
    pub(crate) fn add(
        &mut self,
        attempt: u32,
        start: usize,
        cards: Vec<MediaCard>,
        total: u32,
    ) -> bool {
        if attempt != self.attempt {
            return false;
        }
        if self.replacing {
            if start != 0 {
                return false;
            }
            self.cards.clear();
            self.replacing = false;
        } else if start != self.cards.len() {
            return false;
        }
        self.cards.extend(cards);
        self.total = total;
        self.loading = false;
        true
    }

    /// Where the next request starts: 0 when the filters just changed.
    pub(crate) fn next_start(&self) -> usize {
        if self.replacing { 0 } else { self.cards.len() }
    }

    /// Whether there is more to load.
    fn more(&self) -> bool {
        !self.failed && !self.loading && (self.cards.len() as u64) < u64::from(self.total)
    }
}

/// What the page asks the app for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ask {
    /// The first page, for the filters as they are (the page opened, or a
    /// filter changed).
    Reset,
    /// The next page.
    More,
}

/// What drawing the page gives back.
#[derive(Default)]
pub(crate) struct Shown {
    pub(crate) action: Option<Action>,
    pub(crate) ask: Option<Ask>,
}

/// Draws `library`'s page in `ui`.
pub(crate) fn show(
    ui: &mut egui::Ui,
    library: &Library,
    state: &mut State,
    images: &ImageStore,
    zoom: bool,
) -> Shown {
    let mut shown = Shown::default();
    if !state.started {
        state.started = true;
        // A library starts in name order (the server's "best match" means
        // nothing without words).
        state.refine.order = Order::Name;
        shown.ask = Some(Ask::Reset);
        state.loading = true;
        state.replacing = true;
    }
    // As wide as the window, with a margin.
    let page = ui.max_rect();
    let column = Rect::from_min_max(
        egui::pos2(page.left() + space::L, page.top()),
        egui::pos2(page.right() - space::L, page.bottom()),
    );

    let heading = Rect::from_min_size(column.min, Vec2::new(column.width(), Size::Large.height()));
    title(ui, library, state.total, heading);

    let bar = Rect::from_min_size(
        egui::pos2(column.left(), heading.bottom() + tokens::GAP),
        Vec2::new(column.width(), filters::height()),
    );
    let series = library.kind == Kind::Shows;
    if filters::show(ui, bar, &mut state.refine, state.options.as_ref(), series) {
        state.reset();
        shown.ask = Some(Ask::Reset);
    }

    let grid_rect = Rect::from_min_max(
        egui::pos2(column.left(), bar.bottom() + tokens::RESULTS_GAP),
        column.max,
    );
    let mut grid_ui = ui.new_child(
        UiBuilder::new()
            .id_salt(("library-grid", &library.id))
            .max_rect(grid_rect),
    );
    if state.cards.is_empty() {
        empty(&mut grid_ui, state);
        return shown;
    }
    // Dimmed while the new results are on their way.
    if state.replacing {
        grid_ui.set_opacity(0.45);
    }
    grid(&mut grid_ui, library, state, images, zoom, &mut shown);
    shown
}

/// The posters, in rows of as many as fit, drawn only where they show.
fn grid(
    ui: &mut egui::Ui,
    library: &Library,
    state: &mut State,
    images: &ImageStore,
    zoom: bool,
    shown: &mut Shown,
) {
    let rect = ui.max_rect();
    let cover = library.kind == Kind::Music;
    let columns = crate::ui::layout::columns_for(
        rect.width(),
        crate::poster_size::scaled(ui.ctx(), tokens::CARD_MIN),
        tokens::CARD_GAP,
    );
    #[allow(clippy::cast_precision_loss, reason = "a handful of columns")]
    let card_width =
        ((rect.width() - (columns as f32 - 1.0) * tokens::CARD_GAP) / columns as f32).floor();
    let row_height = if cover {
        PosterCard::square_height(card_width)
    } else {
        PosterCard::height(card_width)
    };
    // The whole library's rows from the start: the scroll bar doesn't
    // change as pages arrive.
    let known = state.cards.len().max(state.total as usize);
    let rows = known.div_ceil(columns);
    ui.spacing_mut().item_spacing = Vec2::new(tokens::CARD_GAP, tokens::CARD_GAP);
    let id = library.id.as_str();
    let mut area = egui::ScrollArea::vertical()
        .id_salt(("library-scroll", id))
        .auto_shrink([false, false]);
    if std::mem::take(&mut state.to_top) {
        area = area.vertical_scroll_offset(0.0);
    }
    let cards = &state.cards;
    let scrolled = area.show_rows(ui, row_height, rows, |ui, range| {
        let mut pressed = None;
        for row in range.clone() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = tokens::CARD_GAP;
                for column in 0..columns {
                    let index = row * columns + column;
                    if index >= known {
                        break;
                    }
                    match cards.get(index) {
                        Some(card) => {
                            if let Some(action) =
                                poster(ui, id, card, card_width, cover, zoom, images)
                            {
                                pressed = Some(action);
                            }
                        }
                        None => blank(ui, card_width, row_height),
                    }
                }
            });
        }
        (range, pressed)
    });
    let (range, pressed) = scrolled.inner;
    shown.action = pressed;
    // Near the end of what is loaded: the next page.
    if (range.end + AHEAD) * columns >= state.cards.len() && state.more() {
        state.loading = true;
        shown.ask = shown.ask.or(Some(Ask::More));
    }
}

/// One poster, fading in the first time it is drawn.
fn poster(
    ui: &mut egui::Ui,
    grid_id: &str,
    card: &MediaCard,
    width: f32,
    cover: bool,
    zoom: bool,
    images: &ImageStore,
) -> Option<Action> {
    crate::images::ImageStore::want(
        ui.ctx(),
        card.image_tag
            .iter()
            .map(|tag| (crate::home::poster_key(&card.art_id), Some(tag.clone()))),
    );
    let seen = motion::animate_from(
        ui.ctx(),
        egui::Id::unique(("library-card-in", grid_id, &card.item_id)),
        0.0,
        1.0,
        Preset::Smooth,
    )
    .clamp(0.0, 1.0);
    ui.scope(|ui| {
        ui.set_opacity(seen);
        crate::home::grid_card(ui, grid_id, card, width, cover, zoom, images)
    })
    .inner
}

/// A place for a poster that hasn't arrived.
fn blank(ui: &mut egui::Ui, width: f32, height: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    ui.painter().rect_filled(
        Rect::from_min_size(
            rect.min,
            Vec2::new(
                width,
                width * crate::ui::tokens::poster::ASPECT.min(height / width),
            ),
        ),
        crate::ui::tokens::poster::RADIUS,
        color::track().gamma_multiply(0.45),
    );
}

/// The library's name, and how many things it has, in `rect`.
fn title(ui: &egui::Ui, library: &Library, total: u32, rect: Rect) {
    label::draw(
        ui.painter(),
        rect.left_center(),
        Align2::LEFT_CENTER,
        &library.name,
        text::title(),
        color::primary(),
    );
    if total > 0 {
        label::draw(
            ui.painter(),
            rect.right_center(),
            Align2::RIGHT_CENTER,
            &format!("{total} items"),
            text::body(),
            color::secondary(),
        );
    }
}

/// Nothing to show yet: loading, failed, or nothing matches.
fn empty(ui: &mut egui::Ui, state: &State) {
    let rect = ui.max_rect();
    let middle = egui::pos2(rect.center().x, rect.top() + rect.height() * 0.3);
    if state.loading {
        let mut spinner = ui.new_child(UiBuilder::new().id_salt("library-loading").max_rect(
            Rect::from_center_size(middle, Vec2::splat(Size::Large.height())),
        ));
        let _ = spinner.add(Progress::spinner("Loading"));
        return;
    }
    let words = if state.failed {
        "Couldn't load this library"
    } else if state.refine.narrows() {
        "Nothing matches these filters"
    } else {
        "Nothing here yet"
    };
    label::draw(
        ui.painter(),
        middle,
        Align2::CENTER_CENTER,
        words,
        text::body(),
        color::secondary(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cards(n: usize) -> Vec<MediaCard> {
        (0..n)
            .map(|i| MediaCard::bare(&format!("id{i}"), "Title"))
            .collect()
    }

    /// The page as it looks: the name and the count, the toolbar and the
    /// posters in a grid.
    #[test]
    fn a_library_page_shows_its_filters_and_a_grid_of_posters() {
        let library = Library {
            id: "films".to_owned(),
            name: "Films".to_owned(),
            kind: Kind::Movies,
            image_tag: None,
            posters: Vec::new(),
        };
        let mut state = State::default();
        state.reset();
        let cards = (0..40)
            .map(|n| {
                let mut card = MediaCard::bare(&format!("film-{n}"), &format!("Film {n}"));
                card.subtitle = "2021".to_owned();
                card.played = n % 3 == 0;
                card
            })
            .collect();
        let attempt = state.attempt;
        state.add(attempt, 0, cards, 400);
        state.refine.genres = vec!["Drama".to_owned()];
        state.refine.favourites = true;
        let images = ImageStore::new();
        let mut harness = crate::ui_test::harness([1100.0, 700.0], state, move |ui, state| {
            let _ = show(ui, &library, state, &images, true);
        });
        crate::ui_test::settle(&mut harness, 0.5);
        crate::ui_test::snapshot(&mut harness, "library_page");
    }

    /// Pages append in order; an answer to a request from before the
    /// filters changed, or out of place, is dropped; and what was shown
    /// stays until the new first page replaces it.
    #[test]
    fn pages_append_and_stale_answers_are_dropped() {
        let mut state = State::default();
        state.reset();
        let first = state.attempt;
        assert!(state.add(first, 0, cards(60), 150));
        assert!(state.more());
        // Out of place.
        assert!(!state.add(first, 10, cards(60), 150));
        assert!(state.add(first, 60, cards(60), 150));
        assert_eq!(state.cards.len(), 120);
        // The filters changed: the old answer is dropped, the old posters
        // stay, and the new first page replaces them.
        state.reset();
        assert!(!state.add(first, 120, cards(60), 150));
        assert_eq!(state.cards.len(), 120);
        assert_eq!(state.next_start(), 0);
        let second = state.attempt;
        assert!(state.add(second, 0, cards(30), 30));
        assert_eq!(state.cards.len(), 30);
    }
}
