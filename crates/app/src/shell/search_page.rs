//! The search page (features/0013): everything the server has for some
//! words, with filters — the quick switcher is for jumping to the main
//! things, this is for looking through all of it.
//!
//! A search field (debounced, as the switcher's), filters under it (All,
//! Series, Films, Albums, Episodes, Collections, Songs), and the results:
//! under "All" a section per kind — one row of posters (covers for albums),
//! or a few rows with a picture (episodes, songs) — each with "Show all",
//! which picks that kind's filter; under a kind's own filter, a grid of up
//! to [`tokens::LIMIT`] of them. While a search is on its way a light runs
//! along the field's bottom and the results already there stay.
//!
//! The keyboard as in the switcher: Down (or Tab) from the field into the
//! results, the arrows through them by row and column, Enter opens one,
//! Escape back to the field — and from the field, back a page. Right-click
//! a result for its menu. Reached from the switcher ("See all results",
//! Shift+Enter) or Ctrl+Shift+F.

use eframe::egui::{self, Align2, Key, Modifiers, Rect, UiBuilder, Vec2};

use std::collections::{HashMap, HashSet};

use super::refine::{self, Options, Refine};
use super::results::{
    Act, Card, Chosen, Filter, Grid, Headings, Hit, Line, Request, Scope, draw_lines, lengths, nth,
};
use crate::images::ImageStore;
use crate::ui::components::{Progress, SearchField, Segmented, text_field};
use crate::ui::grid_keys::{Step, moved};
use crate::ui::label;
use crate::ui::layout;
use crate::ui::material::Glass;
use crate::ui::tokens::{Size, color, search_page as tokens, space, switcher, text};
use crate::widgets::icon::{self, lucide};

/// The field's hint, and the filters' name.
pub(crate) const HINT: &str = "Search everything";
pub(crate) const FILTERS: &str = "Show";

/// The search page's state. Kept while the app runs, so going back to it
/// finds it as it was left.
#[derive(Debug, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "separate facts about one page, not a mode in disguise"
)]
pub(crate) struct SearchPage {
    pub(crate) query: String,
    filter: Filter,
    /// The number of the last search asked for, and whether its answer is
    /// still on its way; typing that hasn't settled.
    attempt: u32,
    asking: bool,
    typing: bool,
    /// A search to ask for on the next frame (the page was just opened, or
    /// a filter chosen).
    due: bool,
    hits: Vec<Hit>,
    answered: bool,
    /// Where the keyboard is: in the results (on `highlight`), or the field.
    highlight: usize,
    in_results: bool,
    /// The field takes the keyboard on the next frame.
    focus: bool,
    /// A result's right-click menu was open last frame: the keys are its.
    menu_open: bool,
    /// The filters beyond the kind; what the server has to filter each
    /// kind by, and the kinds that has been asked for.
    refine: Refine,
    options: HashMap<Filter, Options>,
    options_asked: HashSet<Filter>,
    /// One of those filters' lists was open last frame: the keys are its.
    refine_open: bool,
}

/// What showing the page gives back.
#[derive(Debug, Default)]
pub(crate) struct Shown {
    /// A result, and what to do with it.
    pub(crate) chosen: Option<(Chosen, Act)>,
    pub(crate) request: Option<Request>,
    /// Escape from the field: back a page.
    pub(crate) back: bool,
    /// Ask the server what this kind can be filtered by.
    pub(crate) options: Option<Filter>,
}

impl SearchPage {
    /// Opens it for `query` — the switcher's words, or the page's own if
    /// `None` — showing everything, the field ready to type into.
    pub(crate) fn start(&mut self, query: Option<&str>) {
        if let Some(query) = query {
            query.clone_into(&mut self.query);
        }
        self.filter = Filter::All;
        self.focus = true;
        self.in_results = false;
        self.highlight = 0;
        self.due = true;
    }

    /// The server's answer to search `attempt` for `filter`. An answer to an
    /// older search is dropped.
    pub(crate) fn answer(&mut self, filter: Filter, attempt: u32, hits: Vec<Hit>) {
        if attempt == self.attempt && filter == self.filter {
            self.hits = hits;
            self.answered = true;
            self.asking = false;
        }
    }

    /// What the server has to filter `filter`'s kind by.
    pub(crate) fn set_options(&mut self, filter: Filter, options: Options) {
        self.options.insert(filter, options);
    }

    /// Whether one of its lists or menus is open, which Escape closes
    /// rather than going back.
    pub(crate) fn holds_keys(&self) -> bool {
        self.refine_open || self.menu_open
    }

    /// Whether any filter beyond the kind is set.
    #[cfg(test)]
    pub(crate) fn refined(&self) -> bool {
        self.refine.is_set()
    }

    /// The server has been asked what `filter`'s kind can be filtered by
    /// ([`Shown::options`]): not again.
    pub(crate) fn options_asked(&mut self, filter: Filter) {
        self.options_asked.insert(filter);
    }

    /// Puts a mark on result `id` at once (the server is told alongside).
    fn marked(&mut self, id: &str, act: Act) {
        for hit in self.hits.iter_mut().filter(|hit| hit.id == id) {
            hit.mark(act);
        }
    }

    /// Whether there is anything to search for: words, or a filter that
    /// narrows (the filters alone can browse — all the 1990s films).
    fn wanted(&self) -> bool {
        !self.query.trim().is_empty() || self.refine.narrows()
    }

    fn searching(&self) -> bool {
        (self.typing || self.asking) && self.wanted()
    }

    /// A search for the field's words, the kind showing and the filters —
    /// or, with nothing to search for, the results forgotten.
    fn ask(&mut self) -> Option<Request> {
        let term = self.query.trim().to_owned();
        self.highlight = 0;
        self.in_results = false;
        if !self.wanted() {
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
            scope: Scope::Page(self.filter),
            refine: self.refine.clone(),
        })
    }

    /// Draws the page in `ui`: back in the top-left corner; the field
    /// centred at the top, as wide as the quick switcher's; the filters
    /// centred under it; the results in a centred column under those.
    pub(crate) fn show(&mut self, ui: &mut egui::Ui, images: &ImageStore) -> Shown {
        let mut shown = Shown::default();
        let page = ui.max_rect();
        let side = Size::Large.height();
        let column = centred(
            page,
            tokens::COLUMN.min(page.width()),
            page.top(),
            page.bottom(),
        );
        let columns = layout::columns_for(column.width(), tokens::CARD_MIN, tokens::CARD_GAP);
        let lines = lines(self.filter, &self.hits, self.wanted(), columns);
        let (chosen, back) = self.keys(ui, &lines);
        shown.chosen = chosen;
        shown.back = back;

        // The field, centred (the way back is the shell's, in the bar).
        let field_width = switcher::WIDTH.min(page.width()).max(side);
        let field = centred(page, field_width, page.top(), page.top() + side);
        let mut top = ui.new_child(
            UiBuilder::new()
                .id_salt("search-page-field")
                .max_rect(field),
        );
        if let Some(request) = self.field(&mut top, field_width) {
            shown.request = Some(request);
        }

        let filters_top = field.bottom() + tokens::GAP;
        let filters = centred(page, page.width(), filters_top, filters_top + side);
        let mut row = ui.new_child(
            UiBuilder::new()
                .id_salt("search-page-filters")
                .max_rect(filters)
                .layout(egui::Layout::top_down(egui::Align::Center)),
        );
        if let Some(request) = self.filters(&mut row) {
            shown.request = Some(request);
        }

        // The filters beyond the kind, a row under it.
        let refine_top = filters.top() + row.min_rect().height() + tokens::REFINE_GAP;
        let refine_rect = centred(
            page,
            page.width() - 2.0 * space::M,
            refine_top,
            refine_top + Size::Small.height(),
        );
        let mut refine_ui = ui.new_child(
            UiBuilder::new()
                .id_salt("search-page-refine")
                .max_rect(refine_rect),
        );
        let refined = refine::show(
            &mut refine_ui,
            &mut self.refine,
            self.options.get(&self.filter),
        );
        self.refine_open = refined.open;
        if refined.changed {
            self.due = true;
        }
        if !self.options_asked.contains(&self.filter) {
            shown.options = Some(self.filter);
        }

        if self.due {
            self.due = false;
            shown.request = self.ask().or(shown.request);
        }

        let results = centred(
            page,
            column.width(),
            refine_rect.bottom() + tokens::RESULTS_GAP,
            page.bottom(),
        );
        let mut ui = ui.new_child(
            UiBuilder::new()
                .id_salt("search-page")
                .max_rect(results)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        ui.spacing_mut().item_spacing.y = 0.0;
        if let Some(chosen) = self.results(&mut ui, &lines, columns, images) {
            shown.chosen = Some(chosen);
        }
        // A mark shows on the result at once.
        if let Some((chosen, act @ (Act::Watched(_) | Act::Favourite(_)))) = shown.chosen.as_ref() {
            self.marked(&chosen.id, *act);
        }
        shown
    }

    /// The field, keeping the keyboard (its Tab and arrows move through the
    /// results), with a light along its bottom while it searches. Returns a
    /// search to run, once typing has paused.
    fn field(&mut self, ui: &mut egui::Ui, width: f32) -> Option<Request> {
        let response = ui.add(
            SearchField::new(&mut self.query, HINT)
                .size(Size::Large)
                .width(width)
                .glass(Glass::Bar)
                .debounce(switcher::PAUSE),
        );
        self.typing = text_field::typing(ui, &response);
        if response.changed() {
            self.in_results = false;
            self.highlight = 0;
        }
        // The field keeps the keyboard — the results are moved through with
        // it, not focused — unless a result's menu has it.
        if self.focus || (!response.has_focus() && !self.menu_open && !self.refine_open) {
            response.request_focus();
            self.focus = false;
        }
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
        if self.searching() {
            // The capsule's own place (the response is the text inside it).
            let rect = ui.max_rect();
            let edge = Rect::from_min_size(
                egui::pos2(
                    rect.left() + rect.height() * 0.5,
                    rect.bottom() - tokens::LIGHT,
                ),
                Vec2::new(rect.width() - rect.height(), tokens::LIGHT),
            );
            let mut light = ui.new_child(UiBuilder::new().max_rect(edge));
            let _ = light.add(
                Progress::sweep(super::switcher::SEARCHING)
                    .without_track()
                    .width(edge.width()),
            );
        }
        if text_field::settled(ui, &response) {
            return self.ask();
        }
        None
    }

    /// The filters. Choosing one searches again for that kind (what is
    /// already there of it stays meanwhile).
    fn filters(&mut self, ui: &mut egui::Ui) -> Option<Request> {
        let words: Vec<&str> = Filter::ALL.iter().map(|filter| filter.word()).collect();
        let mut chosen = Filter::ALL
            .iter()
            .position(|filter| *filter == self.filter)
            .unwrap_or(0);
        let icons: Vec<char> = Filter::ALL.iter().map(|filter| filter.icon()).collect();
        let response = ui.add(Segmented::new(&mut chosen, &words, FILTERS).icons(&icons));
        if response.changed()
            && let Some(filter) = Filter::ALL.get(chosen)
        {
            return self.choose(*filter);
        }
        None
    }

    /// Shows `filter`, and searches again for it.
    fn choose(&mut self, filter: Filter) -> Option<Request> {
        self.filter = filter;
        self.ask()
    }

    /// The results, or a line saying why there are none. Returns the one
    /// pressed, or what its menu asked for.
    fn results(
        &mut self,
        ui: &mut egui::Ui,
        lines: &[Line],
        columns: usize,
        images: &ImageStore,
    ) -> Option<(Chosen, Act)> {
        if lines.is_empty() {
            self.empty(ui);
            return None;
        }
        let width = ui.available_width();
        #[allow(clippy::cast_precision_loss, reason = "a handful of columns")]
        let card_width =
            ((width - (columns as f32 - 1.0) * tokens::CARD_GAP) / columns as f32).max(1.0);
        let highlight = self.in_results.then_some(self.highlight);
        let drawn = egui::ScrollArea::vertical()
            .id_salt("search-page-results")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let drawn = draw_lines(
                    ui,
                    lines,
                    Grid {
                        card_width,
                        gap: tokens::CARD_GAP,
                        section_gap: tokens::SECTION_GAP,
                        headings: Headings::Large,
                    },
                    highlight,
                    images,
                    "search-page-card",
                );
                ui.add_space(space::XXL);
                drawn
            })
            .inner;
        if let Some(index) = drawn.pointed {
            self.highlight = index;
        }
        self.menu_open = drawn.menu_open;
        if let Some(filter) = drawn.more {
            // That kind's filter; searched for on the next frame.
            self.filter = filter;
            self.due = true;
        }
        drawn.chosen
    }

    /// No results: an icon and a line, centred a little way down — what to
    /// do, that it's searching, or that nothing was found.
    fn empty(&self, ui: &mut egui::Ui) {
        let query = self.query.trim();
        let (glyph, words) = if !self.wanted() {
            (lucide::SEARCH, "Search your libraries".to_owned())
        } else if self.searching() || !self.answered {
            (lucide::SEARCH, "Searching…".to_owned())
        } else if query.is_empty() {
            (lucide::SEARCH_X, "Nothing matches these filters".to_owned())
        } else if self.refine.narrows() {
            (
                lucide::SEARCH_X,
                format!("Nothing found for “{query}” with these filters"),
            )
        } else {
            (lucide::SEARCH_X, format!("Nothing found for “{query}”"))
        };
        let area = ui.max_rect();
        let mid = egui::pos2(
            area.center().x,
            area.top() + area.height() * tokens::EMPTY_AT,
        );
        label::draw(
            ui.painter(),
            mid,
            Align2::CENTER_BOTTOM,
            &glyph.to_string(),
            icon::font(tokens::EMPTY_ICON),
            color::TEXT_TERTIARY,
        );
        label::draw(
            ui.painter(),
            mid + Vec2::new(0.0, tokens::EMPTY_GAP),
            Align2::CENTER_TOP,
            &words,
            text::body(),
            color::TEXT_SECONDARY,
        );
    }

    /// The keys: Down or Tab from the field into the results; the arrows
    /// through them by row and column; Enter opens; Escape back to the
    /// field, or from the field back a page. Returns what Enter opened, and
    /// whether to go back.
    fn keys(&mut self, ui: &egui::Ui, lines: &[Line]) -> (Option<(Chosen, Act)>, bool) {
        if self.menu_open || self.refine_open {
            return (None, false);
        }
        let in_results = self.in_results;
        let (escape, enter, moves) = ui.input_mut(|i| {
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
        let lengths = lengths(lines);
        for step in moves {
            let at = self.in_results.then_some(self.highlight);
            let to = moved(&lengths, at, step);
            self.in_results = to.is_some();
            self.highlight = to.unwrap_or(0);
        }
        if escape && self.in_results {
            self.in_results = false;
            self.focus = true;
            return (None, false);
        }
        let chosen = if enter {
            nth(lines, self.highlight).map(|card| (card.chosen.clone(), Act::Open))
        } else {
            None
        };
        (chosen, escape)
    }
}

/// A rect `width` wide, centred across `page`, from `top` to `bottom`.
fn centred(page: Rect, width: f32, top: f32, bottom: f32) -> Rect {
    Rect::from_min_max(
        egui::pos2(page.center().x - width * 0.5, top),
        egui::pos2(page.center().x + width * 0.5, bottom.max(top)),
    )
}

/// The lines of results for `filter`, `columns` cards to a row: under "All"
/// a section per kind (one row of cards, or a few rows with a picture),
/// "Show all" on each that has more; under one kind, all of them.
fn lines(filter: Filter, hits: &[Hit], wanted: bool, columns: usize) -> Vec<Line> {
    if !wanted {
        return Vec::new();
    }
    let columns = columns.max(1);
    let of = |kind: Filter| -> Vec<Card> {
        hits.iter()
            .filter(|hit| kind.holds(hit.kind))
            .map(Card::of)
            .collect()
    };
    let mut lines = Vec::new();
    let mut section = |kind: Filter, heading: Option<&'static str>, cards: Vec<Card>, all: bool| {
        let look = kind.look();
        let room = match look {
            super::results::Look::Rows if all => tokens::ROWS_UNDER_ALL,
            super::results::Look::Rows => usize::MAX,
            _ if all => columns,
            _ => usize::MAX,
        };
        let more = (all && cards.len() > room).then_some(kind);
        let shown: Vec<Card> = cards.into_iter().take(room).collect();
        let per_line = if look == super::results::Look::Rows {
            1
        } else {
            columns
        };
        for (number, chunk) in shown.chunks(per_line).enumerate() {
            lines.push(Line {
                heading: if number == 0 { heading } else { None },
                more: if number == 0 { more } else { None },
                look,
                cards: chunk.to_vec(),
            });
        }
    };
    if filter == Filter::All {
        for kind in Filter::KINDS {
            let cards = of(kind);
            if !cards.is_empty() {
                section(kind, Some(kind.word()), cards, true);
            }
        }
    } else {
        section(filter, None, of(filter), false);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::results::{Kind, Look};

    fn hit(id: &str, kind: Kind) -> Hit {
        Hit {
            id: id.to_owned(),
            title: id.to_owned(),
            subtitle: String::new(),
            kind,
            image_tag: None,
            blur: None,
            favourite: false,
            watched: false,
        }
    }

    #[test]
    fn all_is_a_section_per_kind_and_a_kind_is_all_of_it() {
        let mut hits: Vec<Hit> = (0..9).map(|n| hit(&format!("f{n}"), Kind::Film)).collect();
        hits.extend((0..6).map(|n| hit(&format!("e{n}"), Kind::Episode)));
        hits.push(hit("a", Kind::Album));

        let all = lines(Filter::All, &hits, true, 5);
        let shape: Vec<(Option<&str>, Option<Filter>, Look, usize)> = all
            .iter()
            .map(|line| (line.heading, line.more, line.look, line.cards.len()))
            .collect();
        assert_eq!(
            shape,
            [
                (Some("Films"), Some(Filter::Films), Look::Posters, 5),
                (Some("Albums"), None, Look::Covers, 1),
                (Some("Episodes"), Some(Filter::Episodes), Look::Rows, 1),
                (None, None, Look::Rows, 1),
                (None, None, Look::Rows, 1),
                (None, None, Look::Rows, 1),
            ]
        );

        let films = lines(Filter::Films, &hits, true, 5);
        let rows: Vec<usize> = films.iter().map(|line| line.cards.len()).collect();
        assert_eq!(rows, [5, 4], "all nine, five to a row");
        assert!(films.iter().all(|line| line.heading.is_none()));
        assert_eq!(lines(Filter::All, &hits, false, 5), []);
    }

    #[test]
    fn a_filter_asks_again_for_its_own_kind_and_drops_older_answers() {
        let mut page = SearchPage::default();
        page.start(Some("dune"));
        let first = page.ask();
        assert_eq!(
            first.as_ref().map(|request| request.scope),
            Some(Scope::Page(Filter::All))
        );
        let films = page.choose(Filter::Films);
        assert_eq!(
            films.as_ref().map(|request| request.scope),
            Some(Scope::Page(Filter::Films))
        );
        page.answer(Filter::All, 1, vec![hit("old", Kind::Film)]);
        assert!(page.hits.is_empty(), "the answer for All came too late");
        page.answer(Filter::Films, 2, vec![hit("Dune", Kind::Film)]);
        assert_eq!(page.hits.len(), 1);
    }
}
