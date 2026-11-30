//! The search page's filters beyond the kind (features/0013): a decade,
//! genres, watched or not, favourites only, and the order. One centred row
//! under the kinds — selects for the one-of choices, a chip that opens a
//! popover of genre chips, a chip for favourites, and Clear once anything
//! is set. What it holds becomes the server's own filters
//! ([`api::ItemFilter`]).

use eframe::egui::{self, Rect, UiBuilder, Vec2};

use crate::ui::components::{Button, ButtonKind, Chip, Popover, Select};
use crate::ui::label;
use crate::ui::popup;
use crate::ui::tokens::{Size, color, popover, search_page as tokens, text};
use crate::widgets::icon::lucide;

/// The controls' names.
pub(crate) const YEAR: &str = "Year";
pub(crate) const GENRE: &str = "Genre";
pub(crate) const WATCHED: &str = "Watched";
pub(crate) const FAVOURITES: &str = "Favourites";
pub(crate) const SORT: &str = "Sort";
pub(crate) const CLEAR: &str = "Clear";
pub(crate) const CLEAR_GENRES: &str = "Any genre";

/// Watched or not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Seen {
    #[default]
    Any,
    Unwatched,
    Watched,
    InProgress,
}

impl Seen {
    const ALL: [Self; 4] = [Self::Any, Self::Unwatched, Self::Watched, Self::InProgress];
    const WORDS: [&str; 4] = ["Watched or not", "Unwatched", "Watched", "In progress"];
}

/// The order of the results.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Order {
    /// The server's own: best match first.
    #[default]
    BestMatch,
    Name,
    Newest,
    Added,
    Rating,
}

impl Order {
    const ALL: [Self; 5] = [
        Self::BestMatch,
        Self::Name,
        Self::Newest,
        Self::Added,
        Self::Rating,
    ];
    const WORDS: [&str; 5] = [
        "Best match",
        "Name",
        "Newest",
        "Recently added",
        "Top rated",
    ];

    fn sort(self) -> Option<api::Sort> {
        let (by, descending) = match self {
            Self::BestMatch => return None,
            Self::Name => (api::SortBy::Name, false),
            Self::Newest => (api::SortBy::Released, true),
            Self::Added => (api::SortBy::Added, true),
            Self::Rating => (api::SortBy::Rating, true),
        };
        Some(api::Sort { by, descending })
    }
}

/// What the filters hold.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Refine {
    /// The decade's first year: 1990 is 1990–1999.
    pub(crate) decade: Option<u32>,
    pub(crate) genres: Vec<String>,
    pub(crate) watched: Seen,
    pub(crate) favourites: bool,
    pub(crate) order: Order,
    // The rest are Jellyfin's web client's filters, which a library's page
    // offers (features/0026); the search page leaves them alone.
    pub(crate) ratings: Vec<String>,
    pub(crate) tags: Vec<String>,
    pub(crate) features: Vec<api::ItemFeature>,
    pub(crate) video: Vec<api::VideoFilter>,
    pub(crate) series_status: Option<api::SeriesStatus>,
    pub(crate) liked: bool,
    pub(crate) disliked: bool,
}

impl Refine {
    /// Whether anything is set.
    pub(crate) fn is_set(&self) -> bool {
        *self != Self::default()
    }

    /// Whether it narrows what is found (the order alone does not).
    pub(crate) fn narrows(&self) -> bool {
        Self {
            order: Order::default(),
            ..self.clone()
        }
        .is_set()
    }

    /// The server's filters for it.
    pub(crate) fn to_filter(&self) -> api::ItemFilter {
        api::ItemFilter {
            years: self
                .decade
                .map_or_else(Vec::new, |start| (start..start + 10).collect()),
            genres: self.genres.clone(),
            played: match self.watched {
                Seen::Unwatched => Some(false),
                Seen::Watched => Some(true),
                Seen::Any | Seen::InProgress => None,
            },
            resumable: self.watched == Seen::InProgress,
            favourite: self.favourites,
            sort: self.order.sort(),
            official_ratings: self.ratings.clone(),
            tags: self.tags.clone(),
            features: self.features.clone(),
            video: self.video.clone(),
            series_status: self.series_status,
            liked: self.liked,
            disliked: self.disliked,
        }
    }
}

/// What the server has to filter by, for one kind.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Options {
    pub(crate) genres: Vec<String>,
    /// Decades, newest first, by their first year.
    pub(crate) decades: Vec<u32>,
    /// Parental ratings and tags, for a library's page.
    pub(crate) ratings: Vec<String>,
    pub(crate) tags: Vec<String>,
}

impl Options {
    /// From the server's answer: its genres in its order, its years as
    /// decades.
    pub(crate) fn from_server(found: api::FilterOptions) -> Self {
        let mut decades: Vec<u32> = found
            .years
            .iter()
            .filter(|year| **year > 0)
            .map(|year| year - year % 10)
            .collect();
        decades.sort_unstable_by(|a, b| b.cmp(a));
        decades.dedup();
        Self {
            genres: found.genres,
            decades,
            ratings: found.official_ratings,
            tags: found.tags,
        }
    }
}

/// Decades from this one back to [`tokens::OLDEST_DECADE`] — offered while
/// the server's own aren't known.
fn every_decade() -> Vec<u32> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    #[allow(clippy::cast_possible_truncation, reason = "years fit in a u32")]
    let year = 1970 + (now / 31_556_952) as u32;
    let mut decade = year - year % 10;
    let mut all = Vec::new();
    while decade >= tokens::OLDEST_DECADE {
        all.push(decade);
        decade -= 10;
    }
    all
}

/// What drawing the row gives back.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Shown {
    /// Something changed: search again.
    pub(crate) changed: bool,
    /// One of its lists or the genres is open: the keys are theirs.
    pub(crate) open: bool,
}

/// Draws the row centred in `ui`'s width, for `refine` with `options` (if
/// known).
pub(crate) fn show(ui: &mut egui::Ui, refine: &mut Refine, options: Option<&Options>) -> Shown {
    // Centred by last frame's width (the row measures itself as it goes).
    let area = ui.max_rect();
    let width_id = egui::Id::unique("search-page-refine-width");
    let width: f32 = ui
        .data(|d| d.get_temp(width_id))
        .unwrap_or(area.width())
        .min(area.width());
    let row = Rect::from_min_size(
        egui::pos2(area.center().x - width * 0.5, area.top()),
        Vec2::new(width.max(1.0), Size::Small.height()),
    );
    let mut child = ui.new_child(
        UiBuilder::new()
            .id_salt("refine-row")
            .max_rect(Rect::from_min_size(
                row.min,
                Vec2::new(area.width(), row.height()),
            ))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    child.spacing_mut().item_spacing.x = tokens::REFINE_GAP;
    let shown = controls(&mut child, refine, options);
    let used = child.min_rect().width();
    if (used - width).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(width_id, used));
        ui.ctx().request_repaint();
    }
    ui.allocate_rect(row, egui::Sense::hover());
    shown
}

fn controls(ui: &mut egui::Ui, refine: &mut Refine, options: Option<&Options>) -> Shown {
    let mut changed = false;
    let mut open = false;

    // The decade.
    let decades = options.map_or_else(every_decade, |options| {
        if options.decades.is_empty() {
            every_decade()
        } else {
            options.decades.clone()
        }
    });
    let mut words = vec!["Any year".to_owned()];
    words.extend(decades.iter().map(|decade| format!("{decade}s")));
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let mut chosen = refine
        .decade
        .and_then(|decade| decades.iter().position(|d| *d == decade))
        .map_or(0, |at| at + 1);
    if select(ui, &mut chosen, &words, YEAR, &mut open) {
        refine.decade = chosen
            .checked_sub(1)
            .and_then(|at| decades.get(at))
            .copied();
        changed = true;
    }

    // Genres, when the server has any.
    let genres = options.map_or(&[][..], |options| options.genres.as_slice());
    if !genres.is_empty() || !refine.genres.is_empty() {
        let (genre_changed, genre_open) = genre_chip(ui, refine, genres);
        changed |= genre_changed;
        open |= genre_open;
    }

    // Watched.
    let mut chosen = Seen::ALL
        .iter()
        .position(|seen| *seen == refine.watched)
        .unwrap_or(0);
    if select(ui, &mut chosen, &Seen::WORDS, WATCHED, &mut open) {
        refine.watched = Seen::ALL.get(chosen).copied().unwrap_or_default();
        changed = true;
    }

    if ui
        .add(Chip::new(FAVOURITES, refine.favourites).icon(lucide::HEART))
        .clicked()
    {
        refine.favourites = !refine.favourites;
        changed = true;
    }

    // The order.
    let mut chosen = Order::ALL
        .iter()
        .position(|o| *o == refine.order)
        .unwrap_or(0);
    if select(ui, &mut chosen, &Order::WORDS, SORT, &mut open) {
        refine.order = Order::ALL.get(chosen).copied().unwrap_or_default();
        changed = true;
    }

    if refine.is_set()
        && ui
            .add(
                Button::new(CLEAR)
                    .icon(lucide::X)
                    .kind(ButtonKind::Plain)
                    .size(Size::Small),
            )
            .clicked()
    {
        *refine = Refine::default();
        changed = true;
    }
    Shown { changed, open }
}

/// A small select named `name`; notes in `open` whether its list is open.
/// Returns whether the choice changed.
fn select(
    ui: &mut egui::Ui,
    chosen: &mut usize,
    words: &[&str],
    name: &str,
    open: &mut bool,
) -> bool {
    let response = ui.add(Select::new(chosen, words, name).size(Size::Small));
    *open |= popup::is_open(ui.ctx(), response.id);
    response.changed()
}

/// "Genre" (or the genres chosen), opening a popover of a chip per genre.
/// Returns whether the genres changed, and whether the popover is open.
fn genre_chip(ui: &mut egui::Ui, refine: &mut Refine, genres: &[String]) -> (bool, bool) {
    let words = match refine.genres.as_slice() {
        [] => GENRE.to_owned(),
        [one] => one.clone(),
        [first, rest @ ..] => format!("{first} +{}", rest.len()),
    };
    let anchor = ui.add(Chip::new(&words, !refine.genres.is_empty()).menu());
    // The popover's size: the chips flowed into its width.
    let inner = tokens::GENRES_WIDTH - 2.0 * popover::PAD;
    let places = flow(ui, genres, inner);
    let chips_height = places.last().map_or(0.0, Rect::bottom);
    let footer = Size::Small.height() + tokens::GENRES_GAP;
    let body = chips_height.min(tokens::GENRES_MAX);
    let size = Vec2::new(tokens::GENRES_WIDTH, body + footer + 2.0 * popover::PAD);

    let mut changed = false;
    let open = Popover::new(size).show(ui, &anchor, |ui| {
        let start = ui.cursor().min;
        egui::ScrollArea::vertical()
            .id_salt("genre-chips")
            .max_height(body)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                let origin = ui.cursor().min;
                for (genre, place) in genres.iter().zip(&places) {
                    let on = refine.genres.contains(genre);
                    let rect = place.translate(origin.to_vec2());
                    if ui.put(rect, Chip::new(genre, on).plain()).clicked() {
                        if on {
                            refine.genres.retain(|g| g != genre);
                        } else {
                            refine.genres.push(genre.clone());
                        }
                        changed = true;
                    }
                }
                ui.allocate_rect(
                    Rect::from_min_size(origin, Vec2::new(inner, chips_height)),
                    egui::Sense::hover(),
                );
            });
        let at = egui::pos2(start.x, start.y + body + tokens::GENRES_GAP);
        let mut foot = ui.new_child(
            UiBuilder::new().max_rect(Rect::from_min_size(at, Vec2::new(inner, footer))),
        );
        if genres.is_empty() {
            label::show(
                &mut foot,
                "No genres",
                text::caption(),
                color::TEXT_SECONDARY,
            );
        } else if foot
            .add_enabled(
                !refine.genres.is_empty(),
                Button::new(CLEAR_GENRES)
                    .kind(ButtonKind::Plain)
                    .size(Size::Small),
            )
            .clicked()
        {
            refine.genres.clear();
            changed = true;
        }
    });
    (changed, open)
}

/// Where each genre's chip goes, flowed into lines `width` wide, from the
/// top-left corner.
pub(crate) fn flow(ui: &egui::Ui, genres: &[String], width: f32) -> Vec<Rect> {
    let height = Size::Small.height();
    let font = text::control(Size::Small.text());
    let gap = tokens::GENRES_GAP;
    let (mut x, mut y) = (0.0_f32, 0.0_f32);
    genres
        .iter()
        .map(|genre| {
            let chip = (label::measure(ui, genre, font.clone()).x + 2.0 * Size::Small.pad_x())
                .max(height)
                .min(width);
            if x > 0.0 && x + chip > width {
                x = 0.0;
                y += height + gap;
            }
            let place = Rect::from_min_size(egui::pos2(x, y), Vec2::new(chip, height));
            x += chip + gap;
            place
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_filters_become_the_servers_own() {
        let refine = Refine {
            decade: Some(1990),
            genres: vec!["Drama".to_owned()],
            watched: Seen::InProgress,
            favourites: true,
            order: Order::Newest,
            ..Refine::default()
        };
        let filter = refine.to_filter();
        assert_eq!(filter.years, (1990..=1999).collect::<Vec<_>>());
        assert_eq!(filter.genres, ["Drama"]);
        assert_eq!(filter.played, None);
        assert!(filter.resumable && filter.favourite);
        assert_eq!(
            filter.sort,
            Some(api::Sort {
                by: api::SortBy::Released,
                descending: true
            })
        );
        assert!(Refine::default().to_filter().is_empty());

        let ordered = Refine {
            order: Order::Name,
            ..Refine::default()
        };
        assert!(ordered.is_set() && !ordered.narrows());
    }
}
