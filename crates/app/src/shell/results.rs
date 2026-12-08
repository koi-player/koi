//! Search results, shared by the quick switcher and the search page:
//! what the server found ([`Hit`]), what can be done to one
//! ([`Act`], its right-click menu), what a search asks for ([`Request`],
//! [`Scope`], [`Filter`]), and how a line of results is drawn ([`Line`]):
//! posters, square covers, or rows with a picture.

use eframe::egui::{self, Align2, Rect, Sense, UiBuilder, Vec2};

use api::{BaseItemDto, ImageType};

use crate::images::{ImageKey, ImageStore};
use crate::ui::components::{Button, ContextMenu, MediaRow, MenuItem, PosterCard};
use crate::ui::label;
use crate::ui::popup;
use crate::ui::tokens::{color, switcher as tokens, text};
use crate::widgets::icon::lucide;

/// Where a result's picture is in the image store — what the app fetches
/// and what a result draws. (An episode's `Primary` is its still.)
pub(crate) fn poster_key(id: &str) -> ImageKey {
    ImageKey::new(id, ImageType::Primary, tokens::POSTER_PX)
}

/// What kind of thing a result is: where it goes, its icon, its word.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Kind {
    Series,
    Film,
    Album,
    Episode,
    Collection,
    Song,
    Other,
    /// One of the user's libraries: the quick switcher finds them by name,
    /// without asking the server.
    Library,
}

impl Kind {
    fn from_type(item_type: Option<&str>) -> Self {
        match item_type {
            Some("Series") => Self::Series,
            Some("Movie") => Self::Film,
            Some("MusicAlbum") => Self::Album,
            Some("Episode") => Self::Episode,
            Some("BoxSet") => Self::Collection,
            Some("Audio") => Self::Song,
            _ => Self::Other,
        }
    }

    pub(crate) fn icon(self) -> char {
        match self {
            Self::Series | Self::Episode => lucide::TV,
            Self::Film => lucide::FILM,
            Self::Album => lucide::DISC_ALBUM,
            Self::Collection => lucide::LIBRARY,
            Self::Song => lucide::MUSIC,
            Self::Other => lucide::FOLDER,
            Self::Library => lucide::LAYOUT_GRID,
        }
    }

    pub(crate) fn word(self) -> &'static str {
        match self {
            Self::Series => "Series",
            Self::Film => "Film",
            Self::Album => "Album",
            Self::Episode => "Episode",
            Self::Collection => "Collection",
            Self::Song => "Song",
            Self::Other => "Item",
            Self::Library => "Library",
        }
    }

    /// Whether it can be played straight away (Play in its menu).
    fn playable(self) -> bool {
        matches!(self, Self::Film | Self::Episode)
    }

    /// Whether "watched" means anything for it.
    pub(crate) fn watchable(self) -> bool {
        matches!(
            self,
            Self::Series | Self::Film | Self::Episode | Self::Collection
        )
    }
}

/// One item the server found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Hit {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) subtitle: String,
    pub(crate) kind: Kind,
    /// Its picture's tag, if it has one.
    pub(crate) image_tag: Option<String>,
    /// Its picture's `BlurHash`, shown blurred until the picture arrives.
    pub(crate) blur: Option<String>,
    /// The user's own marks on it.
    pub(crate) favourite: bool,
    pub(crate) watched: bool,
}

impl Hit {
    /// From the server's item; `None` for one without an id or a name.
    pub(crate) fn from_item(item: &BaseItemDto) -> Option<Self> {
        let id = item.id.clone().filter(|id| !id.is_empty())?;
        let title = item.name.clone().filter(|name| !name.trim().is_empty())?;
        let kind = Kind::from_type(item.item_type.as_deref());
        let subtitle = if kind == Kind::Episode {
            // The series and the place in it.
            let mut parts = Vec::new();
            parts.extend(item.series_name.clone());
            parts.extend(crate::media::episode_code(
                item.parent_index_number,
                item.index_number,
            ));
            parts.join(" · ")
        } else {
            let mut parts = vec![kind.word().to_owned()];
            parts.extend(item.production_year.map(|year| year.to_string()));
            parts.join(" · ")
        };
        Some(Self {
            id,
            title,
            subtitle,
            kind,
            image_tag: item
                .image_tags
                .as_ref()
                .and_then(|tags| tags.primary.clone()),
            blur: item.primary_blur_hash().map(str::to_owned),
            favourite: item.user_data.as_ref().is_some_and(|data| data.is_favorite),
            watched: item.user_data.as_ref().is_some_and(|data| data.played),
        })
    }

    /// Puts a mark on it at once — the server is told alongside (the app's
    /// doing).
    pub(crate) fn mark(&mut self, act: Act) {
        match act {
            Act::Watched(on) => self.watched = on,
            Act::Favourite(on) => self.favourite = on,
            Act::Open | Act::Play => {}
        }
    }
}

/// What can be done to a result: open it (a click, Enter), or one of its
/// right-click menu's actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Act {
    Open,
    Play,
    /// Mark it as watched (`true`) or not.
    Watched(bool),
    /// Make it a favourite (`true`) or not.
    Favourite(bool),
}

/// The right-click menu for a result of `kind`, as it stands: Play for
/// what can be played; Details; then watched (where that means something)
/// and favourite, each the way round that changes it. A separator is
/// `None`.
pub(crate) fn menu_for(
    kind: Kind,
    watched: bool,
    favourite: bool,
) -> Vec<(MenuItem<'static>, Option<Act>)> {
    // A library is only gone to: it has no marks of its own.
    if kind == Kind::Library {
        return vec![(
            MenuItem::new("Open").icon(lucide::LAYOUT_GRID),
            Some(Act::Open),
        )];
    }
    let mut items = Vec::new();
    if kind.playable() {
        items.push((MenuItem::new("Play").icon(lucide::PLAY), Some(Act::Play)));
    }
    items.push((MenuItem::new("Details").icon(lucide::INFO), Some(Act::Open)));
    items.push((MenuItem::Separator, None));
    if kind.watchable() {
        items.push((
            crate::watched::menu_item(watched),
            Some(Act::Watched(!watched)),
        ));
    }
    let row = if favourite {
        MenuItem::new("Remove from favourites").icon(lucide::HEART_OFF)
    } else {
        MenuItem::new("Add to favourites").icon(lucide::HEART)
    };
    items.push((row, Some(Act::Favourite(!favourite))));
    items
}

/// The item the user picked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Chosen {
    pub(crate) id: String,
    pub(crate) title: String,
}

/// What the search page shows: everything, in sections, or one kind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum Filter {
    #[default]
    All,
    Series,
    Films,
    Albums,
    Episodes,
    Collections,
    Songs,
}

impl Filter {
    /// In the order the filter control lists them.
    pub(crate) const ALL: [Self; 7] = [
        Self::All,
        Self::Series,
        Self::Films,
        Self::Albums,
        Self::Episodes,
        Self::Collections,
        Self::Songs,
    ];
    /// The kinds, one section each under "All", in this order.
    pub(crate) const KINDS: [Self; 6] = [
        Self::Series,
        Self::Films,
        Self::Albums,
        Self::Episodes,
        Self::Collections,
        Self::Songs,
    ];

    pub(crate) fn word(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Series => "Series",
            Self::Films => "Films",
            Self::Albums => "Albums",
            Self::Episodes => "Episodes",
            Self::Collections => "Collections",
            Self::Songs => "Songs",
        }
    }

    /// Its icon, beside its word in the filters.
    pub(crate) fn icon(self) -> char {
        match self {
            Self::All => lucide::LAYOUT_GRID,
            Self::Series => lucide::TV,
            Self::Films => lucide::FILM,
            Self::Albums => lucide::DISC_ALBUM,
            Self::Episodes => lucide::LIST_VIDEO,
            Self::Collections => lucide::LIBRARY,
            Self::Songs => lucide::MUSIC,
        }
    }

    /// The server's item type for one kind ("All" has none of its own).
    pub(crate) fn types(self) -> Option<&'static str> {
        match self {
            Self::All => None,
            Self::Series => Some("Series"),
            Self::Films => Some("Movie"),
            Self::Albums => Some("MusicAlbum"),
            Self::Episodes => Some("Episode"),
            Self::Collections => Some("BoxSet"),
            Self::Songs => Some("Audio"),
        }
    }

    /// The server's item types for it, every kind's for "All".
    pub(crate) fn every_type(self) -> String {
        self.types().map_or_else(
            || {
                Self::KINDS
                    .iter()
                    .filter_map(|kind| kind.types())
                    .collect::<Vec<_>>()
                    .join(",")
            },
            str::to_owned,
        )
    }

    /// Whether a result belongs to this kind.
    pub(crate) fn holds(self, kind: Kind) -> bool {
        match self {
            Self::All => true,
            Self::Series => kind == Kind::Series,
            Self::Films => kind == Kind::Film,
            Self::Albums => kind == Kind::Album,
            Self::Episodes => kind == Kind::Episode,
            Self::Collections => kind == Kind::Collection,
            Self::Songs => kind == Kind::Song,
        }
    }

    /// How its results look.
    pub(crate) fn look(self) -> Look {
        match self {
            Self::Albums => Look::Covers,
            Self::Episodes | Self::Songs => Look::Rows,
            Self::All | Self::Series | Self::Films | Self::Collections => Look::Posters,
        }
    }
}

/// Where a search's answer goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Scope {
    /// The quick switcher: series, films and albums, a row of each.
    Quick,
    /// The search page, showing `Filter`.
    Page(Filter),
}

/// A search for the app to run: `term`, numbered `attempt`, for `scope`,
/// narrowed by `refine` (the search page's filters; none for the switcher).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Request {
    pub(crate) attempt: u32,
    pub(crate) term: String,
    pub(crate) scope: Scope,
    pub(crate) refine: super::refine::Refine,
}

/// How a line of results looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Look {
    Posters,
    /// Square covers: music.
    Covers,
    /// One row with a picture: episodes, songs.
    Rows,
}

/// One result, as it is drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Card {
    /// Whose picture: the item's id, if it has one.
    pub(crate) picture: Option<String>,
    /// The picture's `BlurHash`, for its placeholder.
    pub(crate) blur: Option<String>,
    pub(crate) icon: char,
    pub(crate) title: String,
    pub(crate) subtitle: String,
    pub(crate) chosen: Chosen,
    pub(crate) kind: Kind,
    pub(crate) watched: bool,
    pub(crate) favourite: bool,
}

impl Card {
    pub(crate) fn of(hit: &Hit) -> Self {
        Self {
            picture: hit.image_tag.as_ref().map(|_| hit.id.clone()),
            blur: hit.blur.clone(),
            icon: hit.kind.icon(),
            title: hit.title.clone(),
            subtitle: hit.subtitle.clone(),
            chosen: Chosen {
                id: hit.id.clone(),
                title: hit.title.clone(),
            },
            kind: hit.kind,
            watched: hit.watched,
            favourite: hit.favourite,
        }
    }
}

/// One line of results, as the keyboard moves through them: a row of
/// posters or covers, or one row with a picture — with a heading over it
/// when it starts a section, and a "Show all" there when the section has
/// more than it shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Line {
    pub(crate) heading: Option<&'static str>,
    pub(crate) more: Option<Filter>,
    pub(crate) look: Look,
    pub(crate) cards: Vec<Card>,
}

/// The name of a section's "Show all".
pub(crate) const SHOW_ALL: &str = "Show all";

impl Line {
    /// How tall it is with cards `card_width` wide: its heading and its
    /// results.
    pub(crate) fn height(&self, card_width: f32, headings: Headings) -> f32 {
        let heading = if self.heading.is_some() {
            headings.height()
        } else {
            0.0
        };
        heading + self.body(card_width)
    }

    /// How tall its results are, without the heading.
    fn body(&self, card_width: f32) -> f32 {
        match self.look {
            Look::Posters => PosterCard::height(card_width),
            Look::Covers => PosterCard::square_height(card_width),
            Look::Rows => MediaRow::height(),
        }
    }
}

/// How big the sections' headings are: small in the quick switcher, a
/// little larger on the search page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Headings {
    Small,
    Large,
}

impl Headings {
    /// Its room: the token's, or more when the text size is larger.
    pub(crate) fn height(self) -> f32 {
        let room = match self {
            Self::Small => tokens::HEADING,
            Self::Large => crate::ui::tokens::search_page::HEADING,
        };
        room.max(text::line_height(self.font().size) + crate::ui::tokens::space::S)
    }

    /// A group's label in the quick switcher (Section); a section of the
    /// search page, like a shelf (Heading).
    fn font(self) -> egui::FontId {
        match self {
            Self::Small => text::section(),
            Self::Large => text::heading(),
        }
    }
}

/// What drawing lines of results gives back.
#[derive(Debug, Default)]
pub(crate) struct Drawn {
    /// A result, and what to do with it.
    pub(crate) chosen: Option<(Chosen, Act)>,
    /// The result the pointer moved onto.
    pub(crate) pointed: Option<usize>,
    /// A result's right-click menu is open.
    pub(crate) menu_open: bool,
    /// A section's "Show all" was pressed.
    pub(crate) more: Option<Filter>,
}

/// How the lines are laid out: cards `card_width` wide and `gap` apart,
/// sections `section_gap` apart, under headings this big.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Grid {
    pub(crate) card_width: f32,
    pub(crate) gap: f32,
    pub(crate) section_gap: f32,
    pub(crate) headings: Headings,
}

/// Draws `lines` one under another, laid out by `grid`; result `highlight`
/// (counting along the lines) is the one chosen from the keyboard. `salt`
/// keeps two lists' cards apart.
pub(crate) fn draw_lines(
    ui: &mut egui::Ui,
    lines: &[Line],
    grid: Grid,
    highlight: Option<usize>,
    images: &ImageStore,
    salt: &str,
) -> Drawn {
    let Grid {
        card_width, gap, ..
    } = grid;
    let mut drawn = Drawn::default();
    let width = ui.available_width();
    let mut index = 0;
    for (number, line) in lines.iter().enumerate() {
        if number > 0 {
            ui.add_space(if line.heading.is_some() {
                grid.section_gap
            } else {
                gap
            });
        }
        if let Some(words) = line.heading
            && heading(ui, words, line.more.is_some(), grid.headings)
        {
            drawn.more = line.more;
        }
        let body = line.body(card_width);
        let (strip, _) = ui.allocate_exact_size(Vec2::new(width, body), Sense::hover());
        for (column, card) in line.cards.iter().enumerate() {
            let cell = if line.look == Look::Rows {
                strip
            } else {
                #[allow(clippy::cast_precision_loss, reason = "a handful of cards")]
                let left = column as f32 * (card_width + gap);
                Rect::from_min_size(
                    strip.min + Vec2::new(left, 0.0),
                    Vec2::new(card_width, body),
                )
            };
            let picture = card
                .picture
                .as_deref()
                .and_then(|id| images.texture(&poster_key(id)))
                .map(|texture| (texture.id(), texture.size_vec2()));
            // Kept after the picture arrives, which fades in over it.
            let placeholder = card
                .blur
                .as_deref()
                .and_then(|hash| images.placeholder(ui.ctx(), hash))
                .map(|texture| texture.id());
            let mut place = ui.new_child(UiBuilder::new().id_salt((salt, index)).max_rect(cell));
            let selected = highlight == Some(index);
            // What was marked since the search ran counts (`watched`).
            let watched = crate::watched::is(ui.ctx(), &card.chosen.id, card.watched);
            let response = match line.look {
                Look::Rows => place.add(
                    MediaRow::new(&card.title, card.icon)
                        .subtitle(&card.subtitle)
                        .picture(picture)
                        .selected(selected),
                ),
                Look::Posters | Look::Covers => {
                    let mut poster = PosterCard::new(&card.title, card.icon)
                        .subtitle(&card.subtitle)
                        .picture(picture)
                        .placeholder(placeholder)
                        .width(card_width)
                        .watched(watched && card.kind.watchable())
                        .selected(selected);
                    if line.look == Look::Covers {
                        poster = poster.square();
                    }
                    place.add(poster)
                }
            };
            if response.hovered() && ui.input(|i| i.pointer.delta() != Vec2::ZERO) {
                drawn.pointed = Some(index);
            }
            if response.clicked() {
                drawn.chosen = Some((card.chosen.clone(), Act::Open));
                // Where it is: a detail card grows from here.
                set_origin(ui.ctx(), response.rect);
            }
            drawn.menu_open |= popup::is_open(ui.ctx(), response.id.with("context-menu"));
            let menu = menu_for(card.kind, watched, card.favourite);
            let items: Vec<MenuItem<'static>> = menu.iter().map(|(item, _)| *item).collect();
            if let Some(act) = ContextMenu::new(&items)
                .show(&place, &response)
                .and_then(|row| menu.get(row))
                .and_then(|(_, act)| *act)
            {
                drawn.chosen = Some((card.chosen.clone(), act));
            }
            index += 1;
        }
    }
    drawn
}

/// A section's heading, with "Show all" at its end when `more`. Returns
/// whether that was pressed.
fn heading(ui: &mut egui::Ui, words: &str, more: bool, size: Headings) -> bool {
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), size.height()),
        Sense::hover(),
    );
    let (font, colour) = match size {
        Headings::Small => (size.font(), color::secondary()),
        Headings::Large => (size.font(), color::primary()),
    };
    label::draw(
        ui.painter(),
        rect.left_center(),
        Align2::LEFT_CENTER,
        words,
        font,
        colour,
    );
    if !more {
        return false;
    }
    let mut end = ui.new_child(
        UiBuilder::new()
            .id_salt(("show-all", words))
            .max_rect(rect)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    end.add(Button::plain(SHOW_ALL).icon(lucide::CHEVRON_RIGHT))
        .clicked()
}

/// The lengths of `lines`, for moving the keyboard through them
/// ([`crate::ui::grid_keys::moved`]).
pub(crate) fn lengths(lines: &[Line]) -> Vec<usize> {
    lines.iter().map(|line| line.cards.len()).collect()
}

/// Result `index`, counting along the lines in order.
pub(crate) fn nth(lines: &[Line], index: usize) -> Option<&Card> {
    lines.iter().flat_map(|line| &line.cards).nth(index)
}

fn origin_id() -> egui::Id {
    egui::Id::unique("search-result-origin")
}

/// Remembers where the result just opened is on screen.
fn set_origin(ctx: &egui::Context, rect: egui::Rect) {
    ctx.data_mut(|d| d.insert_temp(origin_id(), rect));
}

/// Where the result last opened was on screen, once — `None` when it was
/// opened from the keyboard.
pub(crate) fn take_origin(ctx: &egui::Context) -> Option<egui::Rect> {
    ctx.data_mut(|d| {
        let rect = d.get_temp::<egui::Rect>(origin_id());
        d.remove::<egui::Rect>(origin_id());
        rect
    })
}
