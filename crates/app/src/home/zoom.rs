//! A card zooming into its detail card: the card's picture
//! grows from where the card is into a card in the middle of the window,
//! the page dimming behind it, the backdrop crossfading in over the poster;
//! its words show once it is mostly open — the title logo, a line of facts,
//! the synopsis, Play and Enlarge, and a close button.
//!
//! A click outside it, the close button or Escape send it back the same
//! way, to wherever the card is now (the row may have scrolled); one with
//! no card left to land on (a search result's, or one grown out of the
//! middle) shrinks back to the middle and fades. Play grows
//! it on, to fill the window, then hands over to the player; Enlarge grows
//! it on the same way into the item's detail page. The card it came from
//! is hidden meanwhile, so there is only ever one of it.
//!
//! Its state lives in egui's memory; [`open`] starts it, [`show`] draws it
//! over everything, a frame at a time.

mod cinema;
mod parts;

pub(crate) use parts::episode_entry;

use std::collections::HashMap;

use eframe::egui::{self, Color32, Rect, Sense, UiBuilder, Vec2, pos2};

use super::{Action, art_key, poster_key};
use crate::detail;
use crate::images::{ImageKey, ImageStore};
use crate::media::MediaCard;
use crate::tracks::Streams;
use crate::ui::components::IconButton;
use crate::ui::motion::{self, Preset};
use crate::ui::tokens::{Size, color, home as tokens};
use crate::widgets::icon::lucide;
use crate::widgets::shapes;

/// The close button's name.
pub(crate) const CLOSE: &str = "Close";
pub(crate) const ENLARGE: &str = "Enlarge";

/// What the zoom grows on into, once open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Onward {
    /// Nothing: it stays a card.
    Stay,
    /// The player, full window.
    Play,
    /// The item's detail page.
    Page,
}

/// The zoom in progress.
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent facts about one zoom"
)]
#[derive(Clone, Debug)]
struct Zoom {
    card: MediaCard,
    /// The row it came from (`"hero"` for the hero), and where the card is
    /// there now — kept up to date while it is open.
    row: String,
    origin: Rect,
    /// The hero's own backdrop is the picture to grow from; a row's card
    /// grows from its poster.
    from_backdrop: bool,
    open: bool,
    onward: Onward,
    /// Handed over to the player, full window: the first time Home is
    /// drawn again (the player has closed), it shrinks back to its card.
    returning: bool,
    /// Which opening this is: every opening starts at the top (its scroll
    /// is kept under this number, so a new one has none).
    session: u64,
    /// Grown into the window and held there, since this (`ctx` time), for
    /// the player to open: in a group, Play starts the film for everyone
    /// and the player opens when the server says so (otherwise
    /// it sprang back to its card and then the player cut in).
    waiting: Option<f64>,
    /// Hands over to this window's player (the group already plays it),
    /// not to Play.
    here: bool,
}

/// The row of a zoom grown out of the middle of the window — a film
/// started without a card to grow from. It goes back there too.
const CENTRE_ROW: &str = "centre";
/// The row of a zoom opened from a search result. The result is gone by
/// the time the card closes, so it goes back to the middle, like
/// [`CENTRE_ROW`].
pub(super) const SEARCH_ROW: &str = "search";

/// Whether a zoom from `row` closes into the middle of the window and
/// fades as it shrinks: there is no card left under it to land on.
fn lands_in_middle(row: &str) -> bool {
    row == CENTRE_ROW || row == SEARCH_ROW
}

/// Where a zoom with nothing to land on shrinks back to: the middle.
fn middle(window: Rect) -> Rect {
    Rect::from_center_size(window.center(), target(window).size() * 0.35)
}
/// How long a held zoom waits for the player before going back.
const WAIT_AT_MOST: f64 = 8.0;

fn key() -> egui::Id {
    egui::Id::unique("home-zoom")
}

fn get(ctx: &egui::Context) -> Option<Zoom> {
    ctx.data(|d| d.get_temp::<Zoom>(key()))
}

fn put(ctx: &egui::Context, zoom: Option<Zoom>) {
    ctx.data_mut(|d| {
        if let Some(zoom) = zoom {
            d.insert_temp(key(), zoom);
        } else {
            d.remove::<Zoom>(key());
        }
    });
}

/// Zooms `card`, from row `row` at `origin`, into its detail card. Returns
/// the pictures it shows, for the app to fetch.
pub(super) fn open(
    ctx: &egui::Context,
    card: &MediaCard,
    row: &str,
    origin: Rect,
) -> Vec<(ImageKey, Option<String>)> {
    let session = ctx.data_mut(|d| {
        let count = d.get_temp_mut_or_default::<u64>(key().with("sessions"));
        *count += 1;
        *count
    });
    motion::set(ctx, key().with("open"), 0.0);
    motion::set(ctx, key().with("onward"), 0.0);
    put(
        ctx,
        Some(Zoom {
            card: card.clone(),
            row: row.to_owned(),
            origin,
            from_backdrop: row == "hero",
            open: true,
            onward: Onward::Stay,
            returning: false,
            session,
            waiting: None,
            here: false,
        }),
    );
    ctx.request_repaint();
    pictures(card)
}

/// The pictures `card`'s detail card shows, with their tags.
pub(super) fn pictures(card: &MediaCard) -> Vec<(ImageKey, Option<String>)> {
    let mut wanted = Vec::new();
    if let Some(tag) = &card.backdrop_tag {
        wanted.push((backdrop_key(&card.item_id), Some(tag.clone())));
    }
    if card.logo_tag.is_some() {
        wanted.push((super::logo_key(&card.item_id), card.logo_tag.clone()));
    }
    wanted
}

/// Whether the card `id` in row `row` is the one zoomed — it is hidden
/// meanwhile.
pub(super) fn is_source(ctx: &egui::Context, row: &str, id: &str) -> bool {
    get(ctx).is_some_and(|zoom| zoom.row == row && zoom.card.item_id == id)
}

/// Where the zoomed card is now, `rect` — closing goes back there.
pub(super) fn moved_to(ctx: &egui::Context, rect: Rect) {
    if let Some(mut zoom) = get(ctx)
        && zoom.origin != rect
    {
        zoom.origin = rect;
        put(ctx, Some(zoom));
    }
}

/// Closes the detail card, if one is open (the welcome tour, done with it).
pub(crate) fn close(ctx: &egui::Context) {
    if let Some(mut zoom) = get(ctx) {
        zoom.open = false;
        put(ctx, Some(zoom));
        ctx.request_repaint();
    }
}

/// What the back history needs to know of the detail card (`Shell::card_seen`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Seen {
    /// None open, or the one there is on its way back to its card.
    Closed,
    /// One open, at rest.
    Open(crate::shell::nav::Card),
    /// One growing into the player or a page, or held for the player, or
    /// shrinking back from it: neither open nor closed for the history.
    Changing,
}

/// The detail card as the back history sees it.
pub(crate) fn seen(ctx: &egui::Context) -> Seen {
    match get(ctx) {
        None => Seen::Closed,
        Some(zoom) if zoom.onward != Onward::Stay || zoom.returning => Seen::Changing,
        Some(zoom) if !zoom.open => Seen::Closed,
        Some(zoom) => Seen::Open(crate::shell::nav::Card {
            id: zoom.card.item_id,
            title: zoom.card.title,
        }),
    }
}

/// Whether a zoom is showing — the page under it leaves the keys alone.
pub(crate) fn showing(ctx: &egui::Context) -> bool {
    get(ctx).is_some()
}

pub(crate) fn backdrop_key(id: &str) -> ImageKey {
    ImageKey::new(id, api::ImageType::Backdrop, tokens::ZOOM_BACKDROP_PX)
}

/// Where the detail card sits in `window`.
fn target(window: Rect) -> Rect {
    let ((part, least, most), tall) = tokens::ZOOM_SIZE;
    let width = (window.width() * part).clamp(least, most);
    let (part, least, most) = tall;
    let height = (window.height() * part).clamp(least, most);
    let centre = pos2(
        window.center().x,
        window.top() + window.height() * tokens::ZOOM_CENTRE,
    );
    Rect::from_center_size(centre, Vec2::new(width, height))
}

fn lerp_rect(from: Rect, to: Rect, t: f32) -> Rect {
    Rect::from_min_max(from.min.lerp(to.min, t), from.max.lerp(to.max, t))
}

/// Draws the zoom, if one is showing, over everything. Returns what it
/// asked for: Play or the detail page once it has grown into them.
/// Sends `zoom` back towards its card when it comes back from the player,
/// or when the player it was held for never opened.
fn start_return(ctx: &egui::Context, zoom: &mut Zoom) {
    // Held for the player that hasn't opened: given up after a while.
    if let Some(since) = zoom.waiting
        && ctx.input(|i| i.time) - since > WAIT_AT_MOST
    {
        zoom.waiting = None;
        zoom.returning = true;
    }
    // Back from the player: from the whole window, all the way back to
    // its card, so closing the player lands the user where they started
    // instead of cutting to the page. The springs are put where the card
    // was left, then sent home.
    if zoom.returning {
        motion::set(ctx, key().with("open"), 1.0);
        motion::set(ctx, key().with("onward"), 1.0);
        zoom.returning = false;
        zoom.open = false;
        zoom.onward = Onward::Stay;
        ctx.request_repaint();
    }
}

pub(super) fn show(
    ctx: &egui::Context,
    images: &ImageStore,
    details: &HashMap<String, detail::State>,
    series: &HashMap<String, Option<crate::series::Series>>,
) -> Option<Action> {
    let mut zoom = get(ctx)?;
    start_return(ctx, &mut zoom);
    let was = (zoom.open, zoom.onward);
    let window = ctx.content_rect();
    if !zoom.open && lands_in_middle(&zoom.row) {
        zoom.origin = middle(window);
    }

    // Open: the card in the middle; then on, into the window.
    let open = motion::animate(
        ctx,
        key().with("open"),
        if zoom.open { 1.0 } else { 0.0 },
        Preset::Expand,
    );
    let onward = motion::animate(
        ctx,
        key().with("onward"),
        if zoom.onward == Onward::Stay {
            0.0
        } else {
            1.0
        },
        Preset::Expand,
    )
    .clamp(0.0, 1.0);
    let t = open.clamp(0.0, 1.0);
    let card_rect = lerp_rect(lerp_rect(zoom.origin, target(window), t), window, onward);
    // From the corners of what it grew out of: a poster's, or none (the
    // hero's backdrop runs to the window's edges).
    let from = if zoom.from_backdrop {
        0.0
    } else {
        crate::ui::tokens::poster::RADIUS
    };
    let radius = (from + (tokens::ZOOM_RADIUS - from) * t) * (1.0 - onward);

    crate::ui::popup::area(key().with("area"))
        .order(egui::Order::Foreground)
        .fixed_pos(window.min)
        .show(ctx, |ui| {
            let (whole, catcher) = ui.allocate_exact_size(window.size(), Sense::click());
            let painter = ui.painter();
            painter.rect_filled(
                whole,
                0.0,
                Color32::from_black_alpha(crate::ui::material::to_u8(255.0 * tokens::ZOOM_DIM * t)),
            );
            // A click outside the card sends it back.
            if zoom.onward == Onward::Stay
                && catcher.clicked()
                && catcher
                    .interact_pointer_pos()
                    .is_some_and(|at| !card_rect.contains(at))
            {
                zoom.open = false;
            }
            art(ui, &zoom, card_rect, radius, t, images);

            let reveal = ((t - tokens::ZOOM_REVEAL_FROM) / (1.0 - tokens::ZOOM_REVEAL_FROM))
                .clamp(0.0, 1.0)
                * (1.0 - onward);
            if reveal > 0.0 {
                let found = match details.get(about_id(&zoom.card)) {
                    Some(detail::State::Ready(found)) => Some(found.as_ref()),
                    _ => None,
                };
                let the_series = series.get(about_id(&zoom.card)).and_then(Option::as_ref);
                let (streams, tracks_of) = tracks(found, the_series, details, &zoom.card.item_id);
                let shown = Shown {
                    // The item the card is about (a series, for an episode) once
                    // it is here: its title, facts and words.
                    card: found
                        .filter(|_| about_id(&zoom.card) != zoom.card.item_id)
                        .map_or(&zoom.card, |found| &found.card),
                    focus: (about_id(&zoom.card) != zoom.card.item_id)
                        .then_some(zoom.card.item_id.as_str()),
                    streams,
                    tracks_of,
                    about: found.map(|found| &found.about),
                    series: the_series,
                    // Laid out at the open card's size, whatever size the
                    // card is now, and carried with the card by its
                    // middle: its words and buttons move as one piece with
                    // it and are cut off at its edges. They never reflow
                    // or shift about among themselves as the card grows.
                    rect: Rect::from_center_size(card_rect.center(), target(window).size()),
                    clip: card_rect,
                    session: zoom.session,
                    reveal,
                    images,
                };
                match content(ui, &shown) {
                    Some(Pressed::Close) => zoom.open = false,
                    Some(Pressed::Play) => zoom.onward = Onward::Play,
                    Some(Pressed::Enlarge) => zoom.onward = Onward::Page,
                    None => {}
                }
            }
        });
    if zoom.onward == Onward::Stay && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        zoom.open = false;
    }
    settle(ctx, zoom, open, onward, was)
}

/// After a frame of the zoom at springs `open` and `onward` (going where
/// `was` said at its start): hands over once grown into the window, goes
/// once closed all the way back, and is kept otherwise.
fn settle(
    ctx: &egui::Context,
    mut zoom: Zoom,
    open: f32,
    onward: f32,
    was: (bool, Onward),
) -> Option<Action> {
    // Held, full window, for the player to open.
    if zoom.waiting.is_some() {
        if onward < 0.999 {
            ctx.request_repaint();
        }
        put(ctx, Some(zoom));
        return None;
    }
    // Grown into the window: hand over.
    if zoom.onward != Onward::Stay && onward >= 0.999 {
        // Enlarge opens what the card is about (a series, for an episode);
        // Play plays the episode the card asked for, or the card's own item.
        let (id, title) = (about_id(&zoom.card).to_owned(), zoom.card.title.clone());
        if zoom.onward == Onward::Play && zoom.here {
            zoom.returning = true;
            let id = zoom.card.item_id.clone();
            put(ctx, Some(zoom));
            return Some(Action::PlayHere { id, title });
        }
        if zoom.onward == Onward::Play {
            let own = (zoom.card.item_id.clone(), title);
            let (id, title) = crate::about::take_instead(ctx, &id).unwrap_or(own);
            // Kept, full window, for the way back once the player closes
            // (see the top of `show`).
            zoom.returning = true;
            put(ctx, Some(zoom));
            return Some(Action::Play { id, title });
        }
        put(ctx, None);
        return Some(Action::Open { id, title });
    }
    // Closed all the way back: gone.
    if !zoom.open && open <= 0.002 {
        put(ctx, None);
        return None;
    }
    // A card at rest asks for no frames; the springs ask
    // for their own while they move. But a change of where it is going —
    // Close, Play, Enlarge, Escape, a click outside — is only seen by them
    // on the next frame: ask for that one, or nothing moves until the mouse
    // does.
    if (zoom.open, zoom.onward) != was {
        ctx.request_repaint();
    }
    put(ctx, Some(zoom));
    None
}

/// Play was handed to the group: the zoom stays, full
/// window, until the player opens ([`player_opened`]) — or gives up after
/// [`WAIT_AT_MOST`] and goes back to its card.
pub(crate) fn wait_for_player(ctx: &egui::Context) {
    if let Some(mut zoom) = get(ctx)
        && zoom.returning
    {
        zoom.returning = false;
        zoom.waiting = Some(ctx.input(|i| i.time));
        put(ctx, Some(zoom));
        ctx.request_repaint();
    }
}

/// Whether a zoom is held, full window, for the player.
pub(crate) fn waiting_for_player(ctx: &egui::Context) -> bool {
    get(ctx).is_some_and(|zoom| zoom.waiting.is_some())
}

/// The player has opened: a held zoom goes back to its card once it
/// closes, as after any Play.
pub(crate) fn player_opened(ctx: &egui::Context) {
    if let Some(mut zoom) = get(ctx)
        && zoom.waiting.is_some()
    {
        zoom.waiting = None;
        zoom.returning = true;
        put(ctx, Some(zoom));
    }
}

/// A film starting without a card to grow from (the group's, a search
/// result's Play, Rejoin): it grows out of the middle of the window into
/// the player, and goes back there when the player closes.
/// Hands over as [`Action::PlayHere`].
pub(crate) fn grow_into_player(ctx: &egui::Context, card: &MediaCard) {
    let _ = open(ctx, card, CENTRE_ROW, middle(ctx.content_rect()));
    if let Some(mut zoom) = get(ctx) {
        zoom.onward = Onward::Play;
        zoom.here = true;
        put(ctx, Some(zoom));
    }
}

/// Grows `card` from row `row` at `origin` straight on into the whole
/// window, then plays it — Resume on Continue watching, Play on the hero.
/// Returns the pictures it shows, for the app to fetch.
pub(super) fn play(
    ctx: &egui::Context,
    card: &MediaCard,
    row: &str,
    origin: Rect,
) -> Vec<(ImageKey, Option<String>)> {
    let wanted = open(ctx, card, row, origin);
    if let Some(mut zoom) = get(ctx) {
        zoom.onward = Onward::Play;
        put(ctx, Some(zoom));
    }
    wanted
}

/// The card's picture over `rect`: the very picture it grew from (so it
/// meets its card again exactly when it closes), with the backdrop fading
/// in over it as it opens; the fade at its foot under the words.
fn art(ui: &egui::Ui, zoom: &Zoom, rect: Rect, radius: f32, t: f32, images: &ImageStore) {
    // Grown out of the hero, it fades over its first stretch: the hero
    // under it shows the same picture with its own fade and scrim, and the
    // card melts back into it closing, rather than swapping at the end.
    // Closing into the middle, with no card there, it fades the same way.
    let seen = if zoom.from_backdrop || (!zoom.open && lands_in_middle(&zoom.row)) {
        (t / tokens::ZOOM_HERO_FADE).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let mut painter = ui.painter().clone();
    painter.multiply_opacity(seen);
    let painter = &painter;
    let card = &zoom.card;
    // The picture the card showed where it came from: the hero's
    // backdrop, a Continue watching card's still, or a poster.
    let wide_at = if zoom.from_backdrop {
        Some(tokens::BACKDROP_PX)
    } else if zoom.row == super::CONTINUE_ROW {
        Some(tokens::WIDE_PX)
    } else {
        None
    };
    let base = match (wide_at, &card.wide) {
        (Some(px), Some(art)) => images.texture(&art_key(&card.item_id, art, px)),
        _ => images.texture(&poster_key(&card.art_id)),
    };
    match base {
        Some(texture) => shapes::paint_continuous_texture_cover_tinted(
            painter,
            rect,
            radius,
            texture.id(),
            texture.aspect_ratio(),
            Color32::WHITE,
        ),
        None => match card
            .blur
            .as_deref()
            .and_then(|hash| images.placeholder(ui.ctx(), hash))
        {
            Some(blur) => shapes::paint_continuous_texture_cover_tinted(
                painter,
                rect,
                radius,
                blur.id(),
                rect.width() / rect.height().max(1.0),
                Color32::WHITE,
            ),
            None => shapes::fill_continuous_rect(painter, rect, radius, color::on_picture::TRACK),
        },
    }
    let backdrop = if zoom.from_backdrop {
        None
    } else {
        images.texture(&backdrop_key(&card.item_id))
    };
    // One that arrives after the card opened fades in over what is there,
    // rather than replacing it in one frame. Already here, it is seen at
    // once (the first look at this opening starts on its target).
    let arrived = motion::animate(
        ui.ctx(),
        key().with(("backdrop", zoom.session)),
        if backdrop.is_some() { 1.0 } else { 0.0 },
        Preset::Fade,
    );
    if let Some(backdrop) = backdrop {
        shapes::paint_continuous_texture_cover_tinted(
            painter,
            rect,
            radius,
            backdrop.id(),
            backdrop.aspect_ratio(),
            Color32::WHITE.gamma_multiply(t * arrived),
        );
    }
    let (r, g, b) = tokens::ZOOM_FADE;
    shapes::fill_continuous_rect_vertical_fade(
        painter,
        rect,
        radius,
        Color32::from_rgba_unmultiplied(r, g, b, 0),
        Color32::from_rgba_unmultiplied(r, g, b, crate::ui::material::to_u8(250.0 * t)),
        rect.top() + rect.height() * tokens::ZOOM_FADE_FROM,
        rect.bottom(),
    );
}

/// What was pressed on the card.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Pressed {
    Close,
    Play,
    Enlarge,
}

/// The tracks the card offers, and the item they are of: the card's own
/// item's — or, for a series, those of the episode its Play starts (next
/// up), once that episode has loaded (`App::load_item_showing` fetches it).
fn tracks<'a>(
    found: Option<&'a detail::Detail>,
    series: Option<&'a crate::series::Series>,
    details: &'a HashMap<String, detail::State>,
    card_id: &'a str,
) -> (Option<&'a Streams>, &'a str) {
    if let Some(streams) = found.and_then(|found| found.streams.as_ref()) {
        return (Some(streams), card_id);
    }
    let Some(next) = series.and_then(crate::series::Series::next_episode) else {
        return (None, card_id);
    };
    let streams = match details.get(&next.id) {
        Some(detail::State::Ready(episode)) => episode.streams.as_ref(),
        _ => None,
    };
    (streams, next.id.as_str())
}

/// The episode a series card's Play starts, whose tracks the card offers —
/// for the app to fetch while the card is open.
pub(crate) fn next_episode_of(
    ctx: &egui::Context,
    series: &HashMap<String, Option<crate::series::Series>>,
) -> Option<String> {
    let zoom = get(ctx)?;
    series
        .get(about_id(&zoom.card))?
        .as_ref()?
        .next_episode()
        .map(|e| e.id.clone())
}

/// What the card shows, as it is this frame.
struct Shown<'a> {
    card: &'a MediaCard,
    /// Its tracks and quality, once its item has loaded — for a series, the
    /// episode its Play starts, once that has loaded.
    streams: Option<&'a Streams>,
    /// The item those tracks are of (the choice is kept under it): the
    /// card's own, or that episode's.
    tracks_of: &'a str,
    /// Its cast, scenes and resume point, likewise.
    about: Option<&'a crate::about::About>,
    /// Which opening this is ([`Zoom::session`]): ids that keep a scroll
    /// include it.
    session: u64,
    /// A series' seasons and episodes, once loaded.
    series: Option<&'a crate::series::Series>,
    /// The episode or season the card was opened from, when it shows its
    /// series: its season is the one open.
    focus: Option<&'a str>,
    /// What the card's words and buttons are laid out in: a rectangle
    /// the size of the open card, centred on the card as it is now.
    rect: Rect,
    /// Where the card is on this frame: all of it that shows.
    clip: Rect,
    /// How far its words have faded in.
    reveal: f32,
    images: &'a ImageStore,
}

/// The card's words and buttons, `reveal` seen (`cinema`), with
/// Close at the top left and Enlarge at the top right over it.
fn content(ui: &mut egui::Ui, shown: &Shown<'_>) -> Option<Pressed> {
    let rect = shown.rect;
    let pad = pad(rect);
    // Everything on the card is seen only where the card is.
    let mut within = ui.new_child(UiBuilder::new().id_salt("home-zoom-content").max_rect(rect));
    within.set_clip_rect(shown.clip.intersect(ui.clip_rect()));
    let ui = &mut within;
    // The card first: Close and Enlarge float over whatever it draws.
    let mut pressed = cinema::show(ui, shown).then_some(Pressed::Play);
    if shown.reveal > 0.95 {
        crate::welcome::spot(ui.ctx(), crate::welcome::Spot::FilmAbout, rect);
    }

    // Close at the top left, Enlarge at the top right: icons on the
    // bar's frosted glass, so they read over any picture.
    let side = Size::Medium.height();
    let inset = Vec2::splat(pad * 0.5);
    let corners = [
        (
            Rect::from_min_size(rect.min + inset, Vec2::splat(side)),
            lucide::X,
            CLOSE,
            Pressed::Close,
        ),
        (
            Rect::from_min_size(
                pos2(rect.right() - inset.x - side, rect.top() + inset.y),
                Vec2::splat(side),
            ),
            lucide::MAXIMIZE_2,
            ENLARGE,
            Pressed::Enlarge,
        ),
    ];
    for (place, glyph, name, what) in corners {
        if what == Pressed::Enlarge {
            crate::welcome::spot(ui.ctx(), crate::welcome::Spot::Enlarge, place);
        }
        let mut corner = ui.new_child(
            UiBuilder::new()
                .id_salt(("home-zoom-corner", name))
                .max_rect(place),
        );
        corner.set_opacity(shown.reveal);
        if corner.add(IconButton::clear(glyph, name)).clicked() {
            pressed = Some(what);
        }
    }
    pressed
}

/// The room inside the card's edge.
fn pad(rect: Rect) -> f32 {
    tokens::ZOOM_PAD.min(rect.width() * 0.06)
}

/// Where the zoomed card's item is, for the app to load its tracks.
pub(crate) fn item(ctx: &egui::Context) -> Option<String> {
    get(ctx).map(|zoom| about_id(&zoom.card).to_owned())
}

/// The item a card is about: an episode's or a season's series (its card
/// shows the series, with that season open), otherwise the
/// item itself.
fn about_id(card: &MediaCard) -> &str {
    card.series_id.as_deref().unwrap_or(&card.item_id)
}

/// Whether a detail card is open and staying open (not on its way to the
/// player or the page, nor closing) — a scenario's `card_open`.
#[cfg(debug_assertions)]
pub(crate) fn is_open(ctx: &egui::Context) -> bool {
    get(ctx).is_some_and(|zoom| zoom.open && zoom.onward == Onward::Stay)
}
