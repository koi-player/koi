//! The home screen (features/0014), one page that scrolls down:
//!
//! - **The hero** ([`hero`]): the newest films by release date, a slide
//!   each — the backdrop across the window, the title logo, a line of
//!   facts, two lines of synopsis, Play and More info. Slides change every
//!   few seconds, and stay while the pointer is on them; arrows, dots and
//!   the arrow keys choose one.
//! - **Continue watching**: what the user is part way through, then the
//!   next episode of each series they follow — wide stills with the watched
//!   bar. A card plays.
//! - **A shelf per library** of films, series or music: what was added to
//!   it lately, with "See all" to the library's page.
//!
//! Every row scrolls sideways ([`shelf`]). A card opens the item's page.
//! Pictures load through the `ImageStore`; [`wanted`] lists them for the
//! app to fetch.

mod hero;
#[cfg(debug_assertions)]
pub(crate) mod preview;
mod shelf;
pub(crate) mod zoom;

use api::ImageType;
use eframe::egui;

use crate::images::{ImageKey, ImageStore};
use crate::media::{Art, HomeData};
use crate::shell::nav::Kind;
use crate::ui::tokens::home as tokens;
use crate::widgets::icon::lucide;

/// What the home screen asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    /// Open the item's page.
    Open { id: String, title: String },
    /// Play the item (or resume it).
    Play { id: String, title: String },
    /// Play the item in this window's player, whatever the group: the
    /// group already plays it (`zoom::grow_into_player`).
    PlayHere { id: String, title: String },
    /// Go to the library's page ("See all").
    Library(String),
    /// Fetch these pictures (a card zooming into its detail card shows
    /// them).
    Fetch(Vec<(ImageKey, Option<String>)>),
}

/// The Continue watching row's id (its card zooms from its wide still).
pub(crate) const CONTINUE_ROW: &str = "continue";

/// The heading over Continue watching.
pub(crate) const CONTINUE: &str = "Continue watching";

/// Draws the home screen in `ui`. With `zoom`, a poster (and the hero's
/// More info) zooms into its detail card; without, it opens its page.
pub(crate) fn show(
    ui: &mut egui::Ui,
    home: &HomeData,
    images: &ImageStore,
    zoom: bool,
) -> Option<Action> {
    if home.is_empty() {
        crate::shell::placeholder(
            ui,
            lucide::HOUSE,
            "Home",
            "Nothing here yet: your libraries are empty, or still loading.",
        );
        return None;
    }
    let mut action = None;
    let window = ui.ctx().content_rect();
    // Home goes up under the bar, which floats over it: the hero starts at
    // the window's top, and the rows scroll on under the bar rather than
    // being cut off at its foot (which showed as a block behind it).
    let page = ui.max_rect();
    let under_bar = page.top() - window.top();
    let whole = egui::Rect::from_min_max(egui::pos2(page.left(), window.top()), page.max);
    let mut ui = ui.new_child(egui::UiBuilder::new().id_salt("home-page").max_rect(whole));
    ui.set_clip_rect(egui::Rect::from_min_max(window.min, page.max));
    let window = window.height();
    crate::ui::layout::scroll_bar(&mut ui);
    let to_top = ui
        .ctx()
        .data_mut(|d| d.remove_temp::<bool>(to_top_id()).unwrap_or(false));
    let mut scroll = egui::ScrollArea::vertical();
    if to_top {
        scroll = scroll.vertical_scroll_offset(0.0);
    }
    scroll
        .id_salt("home")
        .auto_shrink([false, false])
        // The bar runs from under the bar of tabs to the foot.
        .scroll_bar_rect(page)
        .show(&mut ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if home.featured.is_empty() {
                ui.add_space(under_bar);
            } else {
                let height = (window * tokens::HERO_PART).clamp(tokens::HERO_MIN, tokens::HERO_MAX);
                let (asked, hero_rect) = hero::show(ui, &home.featured, images, height);
                crate::welcome::spot(ui.ctx(), crate::welcome::Spot::Hero, hero_rect);
                // More info: into the detail card, out of the hero. Play:
                // the hero grows to fill the window, then plays.
                let slide = |id: &str| home.featured.iter().find(|card| card.item_id == id);
                let asked = match asked {
                    Some(Action::Open { id, .. }) if zoom => slide(&id)
                        .map(|card| Action::Fetch(zoom::open(ui.ctx(), card, "hero", hero_rect))),
                    Some(Action::Play { id, .. }) => slide(&id)
                        .map(|card| Action::Fetch(zoom::play(ui.ctx(), card, "hero", hero_rect))),
                    other => other,
                };
                action = asked.or(action.take());
                ui.add_space(tokens::ROW_GAP);
            }
            if !home.continue_watching.is_empty() {
                let row = shelf::Row {
                    id: CONTINUE_ROW,
                    heading: CONTINUE,
                    cards: &home.continue_watching,
                    look: shelf::Look::Wide,
                    library: None,
                    zoom,
                };
                let top = ui.cursor().top();
                action = shelf::show(ui, &row, images).or(action.take());
                let shelf_rect =
                    egui::Rect::from_x_y_ranges(ui.max_rect().x_range(), top..=ui.cursor().top());
                crate::welcome::spot(ui.ctx(), crate::welcome::Spot::Continue, shelf_rect);
                ui.add_space(tokens::ROW_GAP);
            }
            for shelf in &home.shelves {
                let heading = format!("Latest in {}", shelf.library.name);
                let row = shelf::Row {
                    id: &shelf.library.id,
                    heading: &heading,
                    cards: &shelf.items,
                    look: if shelf.library.kind == Kind::Music {
                        shelf::Look::Covers
                    } else {
                        shelf::Look::Posters
                    },
                    library: Some(&shelf.library.id),
                    zoom,
                };
                action = shelf::show(ui, &row, images).or(action.take());
                ui.add_space(tokens::ROW_GAP);
            }
            ui.add_space(tokens::BOTTOM);
        });
    action
}

pub(crate) use shelf::grid_card;

/// A card's poster.
pub(crate) fn poster_key(id: &str) -> ImageKey {
    ImageKey::new(id, ImageType::Primary, tokens::POSTER_PX)
}

/// A picture of `id` other than its poster, `px` wide.
fn art_key(id: &str, art: &Art, px: u32) -> ImageKey {
    ImageKey::new(id, art.kind, px)
}

/// A featured item's title logo.
fn logo_key(id: &str) -> ImageKey {
    ImageKey::new(id, ImageType::Logo, tokens::LOGO_PX)
}

/// Every picture the home screen shows, with its tag: for the app to fetch
/// when the data arrives.
pub(crate) fn wanted(home: &HomeData) -> Vec<(ImageKey, Option<String>)> {
    let mut wanted = Vec::new();
    for card in &home.featured {
        if let Some(art) = &card.wide {
            wanted.push((
                art_key(&card.item_id, art, tokens::BACKDROP_PX),
                Some(art.tag.clone()),
            ));
        }
        if card.logo_tag.is_some() {
            wanted.push((logo_key(&card.item_id), card.logo_tag.clone()));
        }
    }
    for card in &home.continue_watching {
        if let Some(art) = &card.wide {
            wanted.push((
                art_key(&card.item_id, art, tokens::WIDE_PX),
                Some(art.tag.clone()),
            ));
        }
    }
    for card in home.shelves.iter().flat_map(|shelf| &shelf.items) {
        if card.image_tag.is_some() {
            wanted.push((poster_key(&card.art_id), card.image_tag.clone()));
        }
    }
    wanted.retain(|(key, _)| !key.id.is_empty());
    wanted
}

/// The detail card a card zoomed into, over everything — on Home, or over
/// the search page a result was opened from. Drawn by the app on every
/// page, after the page.
pub(crate) fn zoom_overlay(
    ctx: &egui::Context,
    images: &ImageStore,
    details: &std::collections::HashMap<String, crate::detail::State>,
    series: &std::collections::HashMap<String, Option<crate::series::Series>>,
) -> Option<Action> {
    zoom::show(ctx, images, details, series)
}

/// Scrolls Home back to its top the next time it is drawn (the welcome
/// tour, which points at its first rows).
pub(crate) fn scroll_to_top(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(to_top_id(), true));
}

fn to_top_id() -> egui::Id {
    egui::Id::unique("home-scroll-to-top")
}

/// Zooms `card` open into its detail card from `origin` (a search result).
/// Returns the pictures it shows, for the app to fetch.
pub(crate) fn open_card(
    ctx: &egui::Context,
    card: &crate::media::MediaCard,
    origin: egui::Rect,
) -> Vec<(ImageKey, Option<String>)> {
    let mut wanted = zoom::open(ctx, card, zoom::SEARCH_ROW, origin);
    wanted.push((poster_key(&card.art_id), card.image_tag.clone()));
    wanted
}
