//! The Libraries button at the top bar's end, and what it opens: a popover
//! of the places with no tab on the bar, as tiles with each library's own
//! picture. First the libraries on the top bar that the window had no room
//! for, then the others ("More libraries", as the sidebar heads them). A
//! tile goes there; the gear at the end of the first line ("Edit top bar")
//! opens Settings → Browsing, where the top bar's libraries are chosen.

use api::ImageType;
use eframe::egui::{self, Vec2};

use super::nav::{self, Library};
use crate::home::poster_key as home_poster_key;
use crate::images::{ImageKey, ImageStore};
use crate::ui::components::tab_bar::More;
use crate::ui::components::{IconButton, Popover, PosterCard, Tooltip, popover};
use crate::ui::tokens::{Size, color, home, libraries_popover as tokens, text};
use crate::widgets::icon::lucide;

/// What the popover's heading over the libraries with no room says.
pub(crate) const NO_ROOM: &str = "No room on the top bar";
/// The button that opens Settings → Browsing.
pub(crate) const EDIT: &str = "Edit top bar";
/// What the popover says when nothing is behind the button.
const ALL_ON_BAR: &str = "Every library is on the top bar.";

/// What was chosen in the popover.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Chosen {
    /// A place of the menu (0 is Home, `n` library `n - 1`).
    Place(usize),
    /// Edit top bar: the settings that choose its libraries.
    Edit,
}

/// A library's picture, as the popover asks for it.
fn picture_key(library: &Library) -> ImageKey {
    ImageKey::new(&library.id, ImageType::Primary, home::WIDE_PX)
}

/// What Koi draws a library's cover from: the posters of its newest
/// things that have arrived (texture and size), and a blurred likeness of
/// the first, for behind them. Asks for the posters it lacks.
fn cover(
    ctx: &egui::Context,
    library: &Library,
    images: &ImageStore,
) -> (Vec<(egui::TextureId, Vec2)>, Option<egui::TextureId>) {
    ImageStore::want(
        ctx,
        library
            .posters
            .iter()
            .map(|poster| (home_poster_key(&poster.id), Some(poster.tag.clone()))),
    );
    let posters = library
        .posters
        .iter()
        .filter_map(|poster| images.texture(&home_poster_key(&poster.id)))
        .map(|texture| (texture.id(), texture.size_vec2()))
        .collect();
    let backdrop = library
        .posters
        .first()
        .and_then(|poster| poster.blur.as_deref())
        .and_then(|hash| images.placeholder(ctx, hash))
        .map(|texture| texture.id());
    (posters, backdrop)
}

/// Shows the popover from the bar's Libraries button while it is open;
/// `libraries` are the menu's (place `n` is `libraries[n - 1]`), `pinned`
/// how many of them are on the top bar, `current` the place showing.
pub(crate) fn show(
    ui: &egui::Ui,
    more: &More,
    libraries: &[Library],
    pinned: usize,
    current: usize,
    images: &ImageStore,
) -> Option<Chosen> {
    let button = more.button.as_ref()?;
    let ctx = ui.ctx().clone();
    // Home is never behind the button: it has the first tab, and the bar
    // drops it last.
    let off_bar: Vec<usize> = more.off_bar.iter().copied().filter(|&p| p > 0).collect();
    let (no_room, rest): (Vec<usize>, Vec<usize>) =
        off_bar.iter().partition(|&&place| place <= pinned);

    // Worked out, not measured: a popover placed and dimmed for a guessed
    // size, then grown the next frame, flashes as it opens.
    let height = height(&no_room, &rest);
    #[allow(clippy::cast_precision_loss, reason = "a handful of columns")]
    let width = tokens::COLUMNS as f32 * tokens::TILE
        + (tokens::COLUMNS - 1) as f32 * tokens::GAP
        + 2.0 * crate::ui::tokens::popover::PAD;
    // Lined up with the button, not the bar: beside the whole bar it took
    // the bar's edge or the window's and seemed to come from nowhere. The
    // bar's height still, so it opens below the bar, not over its foot.
    let from = egui::Rect::from_x_y_ranges(button.rect.x_range(), more.bar.y_range());
    let mut chosen = None;
    let _ = Popover::new(Vec2::new(width, height))
        .around(from)
        .show(ui, button, |ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(tokens::GAP);
            // The first line carries the way to edit the bar, at its end:
            // a quiet symbol, not a row of its own under the tiles.
            let mut edit = true;
            if !no_room.is_empty() {
                if line(ui, NO_ROOM, text::section(), std::mem::take(&mut edit)) {
                    chosen = Some(Chosen::Edit);
                }
                chosen = chosen.or(tiles(ui, &no_room, libraries, current, images));
            }
            if !rest.is_empty() {
                let words = if no_room.is_empty() && pinned == 0 {
                    nav::LIBRARIES
                } else {
                    nav::MORE_LIBRARIES
                };
                if line(ui, words, text::section(), std::mem::take(&mut edit)) {
                    chosen = Some(Chosen::Edit);
                }
                chosen = chosen.or(tiles(ui, &rest, libraries, current, images));
            }
            if off_bar.is_empty() && line(ui, ALL_ON_BAR, text::caption(), edit) {
                chosen = Some(Chosen::Edit);
            }
        });
    if chosen.is_some() {
        popover::set_open(&ctx, button.id, false);
    }
    chosen
}

/// One line of words, exactly as tall as [`height`] counts it; with
/// `edit`, the Edit top bar button at its end. Whether that was pressed.
fn line(ui: &mut egui::Ui, words: &str, font: egui::FontId, edit: bool) -> bool {
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), line_height(font.size, edit)),
        egui::Sense::hover(),
    );
    ui.painter().text(
        rect.left_center(),
        egui::Align2::LEFT_CENTER,
        words,
        font,
        color::secondary(),
    );
    if !edit {
        return false;
    }
    let side = Size::Small.height();
    let at = egui::Rect::from_min_size(
        egui::pos2(rect.right() - side, rect.center().y - side * 0.5),
        Vec2::splat(side),
    );
    let response = ui.put(
        at,
        IconButton::plain(lucide::SETTINGS_2, EDIT).size(Size::Small),
    );
    Tooltip::new(EDIT).show(ui, &response);
    response.clicked()
}

/// How tall a [`line`] in `size` text is: room for the Edit button too
/// when it carries it.
fn line_height(size: f32, edit: bool) -> f32 {
    let words = text::line_height(size);
    if edit {
        words.max(Size::Small.height())
    } else {
        words
    }
}

/// How tall the popover is, padding included, for these two groups of
/// places: a heading and its rows of tiles each, or a line saying there is
/// nothing behind the button, the first line with the Edit button at its
/// end. One gap between each.
fn height(no_room: &[usize], rest: &[usize]) -> f32 {
    let tile = PosterCard::wide_height(tokens::TILE);
    let mut items: Vec<f32> = Vec::new();
    for group in [no_room, rest] {
        if !group.is_empty() {
            items.push(line_height(text::section().size, items.is_empty()));
            items.extend(std::iter::repeat_n(
                tile,
                group.len().div_ceil(tokens::COLUMNS),
            ));
        }
    }
    if items.is_empty() {
        items.push(line_height(text::caption().size, true));
    }
    #[allow(clippy::cast_precision_loss, reason = "a handful of rows")]
    let gaps = (items.len() - 1) as f32 * tokens::GAP;
    items.iter().sum::<f32>() + gaps + 2.0 * crate::ui::tokens::popover::PAD
}

/// The places as tiles, [`tokens::COLUMNS`] to a row. The one chosen.
fn tiles(
    ui: &mut egui::Ui,
    places: &[usize],
    libraries: &[Library],
    current: usize,
    images: &ImageStore,
) -> Option<Chosen> {
    let mut chosen = None;
    for row in places.chunks(tokens::COLUMNS) {
        ui.horizontal(|ui| {
            for &place in row {
                let Some(library) = libraries.get(place - 1) else {
                    continue;
                };
                let key = picture_key(library);
                if let Some(tag) = &library.image_tag {
                    ImageStore::want(ui.ctx(), [(key.clone(), Some(tag.clone()))]);
                }
                let picture = library
                    .image_tag
                    .as_ref()
                    .and_then(|_| images.texture(&key))
                    .map(|texture| (texture.id(), texture.size_vec2()));
                // No picture of its own: Koi's cover, from its newest
                // posters (the same pictures Home's shelves show).
                let (posters, backdrop) = if library.image_tag.is_none() {
                    cover(ui.ctx(), library, images)
                } else {
                    (Vec::new(), None)
                };
                let card = PosterCard::new(&library.name, library.kind.icon())
                    .wide()
                    .picture(picture)
                    .collage(&posters)
                    .placeholder(backdrop)
                    .width(tokens::TILE)
                    .selected(place == current);
                if ui.push_id(&library.id, |ui| ui.add(card)).inner.clicked() {
                    chosen = Some(Chosen::Place(place));
                }
            }
        });
    }
    chosen
}
