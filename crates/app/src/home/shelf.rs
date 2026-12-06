//! A row of the home screen: a heading (with "See all" for a library), and
//! cards in a line that scrolls sideways — with the wheel, a drag of the
//! scroll bar's place, or the arrow at either end, which shows while the
//! pointer is on the row and there is more that way.

use eframe::egui::{self, Align2, Rect, Sense, UiBuilder, Vec2, pos2};

use super::{Action, art_key, poster_key};
use crate::images::ImageStore;
use crate::media::MediaCard;
use crate::ui::components::{Button, ContextMenu, IconButton, MenuItem, PosterCard};
use crate::ui::label;
use crate::ui::material::{Glass, Liquid};
use crate::ui::motion::{self, Preset};
use crate::ui::state::Interaction;
use crate::ui::tokens::{Size, color, home as tokens, text};
use crate::widgets::icon::lucide;

/// How a row's cards look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Look {
    /// Posters (2:3): films, series.
    Posters,
    /// Square covers: albums.
    Covers,
    /// Wide stills (16:9) with the watched bar: Continue watching. A card
    /// plays rather than opening its page.
    Wide,
}

/// One row.
pub(super) struct Row<'a> {
    /// Tells this row's scrolling apart from the others'.
    pub(super) id: &'a str,
    pub(super) heading: &'a str,
    pub(super) cards: &'a [MediaCard],
    pub(super) look: Look,
    /// The library "See all" goes to, if the row has one.
    pub(super) library: Option<&'a str>,
    /// A poster zooms into its detail card (rather than opening its page).
    pub(super) zoom: bool,
}

/// The "See all" link's words.
pub(crate) const SEE_ALL: &str = "See all";

/// Draws `row` in `ui`. Returns what was asked for.
pub(super) fn show(ui: &mut egui::Ui, row: &Row<'_>, images: &ImageStore) -> Option<Action> {
    let mut action = heading(ui, row);
    let width = crate::poster_size::scaled(
        ui.ctx(),
        match row.look {
            Look::Wide => tokens::WIDE_WIDTH,
            Look::Posters | Look::Covers => tokens::POSTER_WIDTH,
        },
    );
    let height = match row.look {
        Look::Wide => PosterCard::wide_height(width),
        Look::Posters => PosterCard::height(width),
        Look::Covers => PosterCard::square_height(width),
    };

    // An arrow's scroll, on its way: the scroll offset follows it.
    let ctx = ui.ctx().clone();
    let id = egui::Id::unique(("home-row", row.id));
    let glide = id.with("glide");
    let mut area = egui::ScrollArea::horizontal()
        .id_salt(id)
        // A bar under the row whenever there is more of it sideways.
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
        .auto_shrink([false, true]);
    if let Some(target) = ui.data(|d| d.get_temp::<f32>(glide)) {
        let at = motion::animate(&ctx, id.with("offset"), target, Preset::Smooth);
        area = area.horizontal_scroll_offset(at);
        if (at - target).abs() < 0.5 {
            ui.data_mut(|d| d.remove::<f32>(glide));
        }
    }
    let shown = area.show(ui, |ui| {
        // With room under the cards for the bar.
        ui.set_height(height + crate::ui::tokens::home::ROW_BAR_ROOM);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = tokens::CARD_GAP;
            let mut chosen = None;
            for card in row.cards {
                if let Some(picked) = card_ui(ui, row, card, width, images) {
                    chosen = Some((card, picked));
                }
            }
            chosen
        })
        .inner
    });
    if let Some((card, picked)) = shown.inner {
        action = Some(action_for(&ctx, row, card, picked));
    }

    // The arrows, over the ends, while the pointer is on the row.
    let strip = shown.inner_rect;
    let offset = shown.state.clamped_offset().x;
    let most = (shown.content_size.x - strip.width()).max(0.0);
    if ui.rect_contains_pointer(strip) {
        let art_middle = strip.top() + (height - text_height()) * 0.5;
        let side = Size::Medium.height();
        let mut glide_to = None;
        if offset > 0.5
            && arrow(
                ui,
                pos2(strip.left() + side * 0.5, art_middle),
                lucide::CHEVRON_LEFT,
                "Back",
            )
        {
            glide_to = Some((offset - strip.width() * tokens::PAGE).max(0.0));
        }
        if offset < most - 0.5
            && arrow(
                ui,
                pos2(strip.right() - side * 0.5, art_middle),
                lucide::CHEVRON_RIGHT,
                "More",
            )
        {
            glide_to = Some((offset + strip.width() * tokens::PAGE).min(most));
        }
        if let Some(target) = glide_to {
            motion::set(&ctx, id.with("offset"), offset);
            ui.data_mut(|d| d.insert_temp(glide, target));
            ctx.request_repaint();
        }
    }
    action
}

/// What pressing `picked` on `card` of `row` asks for.
fn action_for(ctx: &egui::Context, row: &Row<'_>, card: &MediaCard, picked: Picked) -> Action {
    let (id, title) = (card.item_id.clone(), card.title.clone());
    match (row.look, picked) {
        // A wide card plays; its info button shows its details.
        // Resume: the card grows to fill the window, then plays.
        (Look::Wide, Picked::Card(art)) => Action::Fetch(super::zoom::play(ctx, card, row.id, art)),
        // Into its detail card, from where it is — or straight to its
        // page, as the setting says.
        (_, Picked::Card(art) | Picked::Info(art)) if row.zoom => {
            Action::Fetch(super::zoom::open(ctx, card, row.id, art))
        }
        _ => Action::Open { id, title },
    }
}

/// One poster of a grid (a collection page): the same card as in a row —
/// its right-click menu, its check, its detail card — `width` wide, for
/// the grid `grid_id`. Square for `cover` (music). What was pressed.
pub(crate) fn grid_card(
    ui: &mut egui::Ui,
    grid_id: &str,
    card: &MediaCard,
    width: f32,
    cover: bool,
    zoom: bool,
    images: &ImageStore,
) -> Option<Action> {
    let row = Row {
        id: grid_id,
        heading: "",
        cards: &[],
        look: if cover { Look::Covers } else { Look::Posters },
        library: None,
        zoom,
    };
    let picked = card_ui(ui, &row, card, width, images)?;
    Some(action_for(ui.ctx(), &row, card, picked))
}

/// How tall a card's two lines are, under its picture.
fn text_height() -> f32 {
    crate::ui::tokens::poster::GAP
        + text::line_height(text::callout_medium().size)
        + text::line_height(text::caption().size)
}

/// The row's heading, and "See all" at its end for a library. Returns
/// "See all" pressed.
fn heading(ui: &mut egui::Ui, row: &Row<'_>) -> Option<Action> {
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), tokens::HEADING),
        Sense::hover(),
    );
    label::draw(
        ui.painter(),
        rect.left_center(),
        Align2::LEFT_CENTER,
        row.heading,
        text::heading(),
        color::primary(),
    );
    let library = row.library?;
    let mut end = ui.new_child(
        UiBuilder::new()
            .id_salt(("see-all", row.id))
            .max_rect(rect)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    end.add(Button::plain(SEE_ALL).icon(lucide::CHEVRON_RIGHT))
        .clicked()
        .then(|| Action::Library(library.to_owned()))
}

/// What was pressed on a card, with its picture's rect.
#[derive(Clone, Copy, Debug)]
enum Picked {
    /// The card itself.
    Card(Rect),
    /// A wide card's info button.
    Info(Rect),
}

/// The info button's name on a wide card.
pub(crate) const INFO: &str = "Details";

/// One card of `row`. Returns what was pressed on it. The card zoomed into
/// its detail card is left out (its place kept), and told where it is. A
/// wide card (Continue watching) plays when pressed: under the pointer it
/// shows a play button over its picture to say so, and an info button at
/// its top right for its details.
fn card_ui(
    ui: &mut egui::Ui,
    row: &Row<'_>,
    card: &MediaCard,
    width: f32,
    images: &ImageStore,
) -> Option<Picked> {
    // Each card in a scope of its own, named by its item: a hovered card
    // adds a child for its info button, and a child moves the row's count
    // of automatic ids on, so every card after it took its neighbour's id —
    // and that neighbour's state, such as a picture still fading in.
    ui.push_id((row.id, &card.item_id), |ui| {
        card_in_scope(ui, row, card, width, images)
    })
    .inner
}

fn card_in_scope(
    ui: &mut egui::Ui,
    row: &Row<'_>,
    card: &MediaCard,
    width: f32,
    images: &ImageStore,
) -> Option<Picked> {
    let look = row.look;
    let zoomed = super::zoom::is_source(ui.ctx(), row.id, &card.item_id);
    let wide = match (look, &card.wide) {
        (Look::Wide, Some(art)) => Some((art_key(&card.item_id, art, tokens::WIDE_PX), art)),
        _ => None,
    };
    let (key, blur) = match wide {
        // A wide picture the server could not give: the poster instead,
        // cut to the card as it is drawn, as Jellyfin's own client does.
        Some((key, art)) if !images.failed(&key) => (key, art.blur.as_deref()),
        Some(_) => {
            let key = poster_key(&card.art_id);
            if card.image_tag.is_some() {
                ImageStore::want(ui.ctx(), [(key.clone(), card.image_tag.clone())]);
            }
            (key, card.blur.as_deref())
        }
        None => (poster_key(&card.art_id), card.blur.as_deref()),
    };
    let picture = images
        .texture(&key)
        .map(|texture| (texture.id(), texture.size_vec2()));
    let placeholder = blur
        .and_then(|hash| images.placeholder(ui.ctx(), hash))
        .map(|texture| texture.id());
    let watched = crate::watched::is(ui.ctx(), &card.item_id, card.played);
    let mut poster = PosterCard::new(&card.title, lucide::FILM)
        .subtitle(&card.subtitle)
        .picture(picture)
        .placeholder(placeholder)
        .width(width)
        .progress(card.progress)
        .watched(watched);
    let aspect = match look {
        Look::Wide => {
            poster = poster.wide();
            crate::ui::tokens::poster::WIDE_ASPECT
        }
        Look::Covers => {
            poster = poster.square();
            1.0
        }
        Look::Posters => crate::ui::tokens::poster::ASPECT,
    };
    let response = ui.add_visible(!zoomed, poster);
    let art = Rect::from_min_size(response.rect.min, Vec2::new(width, width * aspect));
    if zoomed {
        super::zoom::moved_to(ui.ctx(), art);
        return None;
    }
    let mut picked = response.clicked().then_some(Picked::Card(art));
    preview_on_rest(ui.ctx(), row, &response, card);
    // Right-click: its details, and watched or not (not for music).
    if look != Look::Covers {
        let items = [
            MenuItem::new("Details").icon(lucide::INFO),
            MenuItem::Separator,
            crate::watched::menu_item(watched),
        ];
        match ContextMenu::new(&items).show(ui, &response) {
            Some(0) => picked = Some(Picked::Info(art)),
            Some(2) => {
                crate::watched::toggle(ui.ctx(), &card.item_id, watched);
            }
            _ => {}
        }
    }
    if look == Look::Wide {
        let over = motion::animate(
            ui.ctx(),
            response.id.with("over"),
            if ui.rect_contains_pointer(art) {
                1.0
            } else {
                0.0
            },
            Preset::Hover,
        );
        if over > 0.01 {
            play_badge(ui, response.id.with("play"), art.center(), over);
            let side = Size::Small.height();
            let corner = Rect::from_min_size(
                pos2(
                    art.right() - side - tokens::BADGE_INSET,
                    art.top() + tokens::BADGE_INSET,
                ),
                Vec2::splat(side),
            );
            let mut info = ui.new_child(
                UiBuilder::new()
                    .id_salt(("home-card-info", row.id, &card.item_id))
                    .max_rect(corner),
            );
            info.set_opacity(over);
            if info
                .add(IconButton::clear(lucide::INFO, INFO).size(Size::Small))
                .clicked()
            {
                picked = Some(Picked::Info(art));
            }
        }
    }
    picked
}

/// How long the pointer rests on a card, in seconds, before its detail
/// card's pictures load: running the pointer along a row loads nothing.
const REST_SECS: f64 = 0.25;

/// Once the pointer has rested on `card` (drawn as `response`), its detail
/// card's pictures load, so the card opens onto them rather than onto its
/// poster with the backdrop fading up. Not for a row whose cards open a
/// page instead.
fn preview_on_rest(
    ctx: &egui::Context,
    row: &Row<'_>,
    response: &egui::Response,
    card: &MediaCard,
) {
    if row.zoom && response.hovered() && rested_on(ctx, response.id) {
        ImageStore::want_preview(ctx, super::zoom::pictures(card));
    }
}

/// Whether the pointer, on the card `id` this frame, has rested there for
/// [`REST_SECS`]. One card is under the pointer at a time, so one record
/// does for all.
fn rested_on(ctx: &egui::Context, id: egui::Id) -> bool {
    let now = ctx.input(|i| i.time);
    let record = egui::Id::unique("home-card-rest");
    let since = ctx.data_mut(|d| {
        let entry = d.get_temp_mut_or_insert_with(record, || (id, now));
        if entry.0 != id {
            *entry = (id, now);
        }
        entry.1
    });
    let left = REST_SECS - (now - since);
    if left > 0.0 {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
    }
    left <= 0.0
}

/// The round play mark over a wide card's picture, `seen` of the way in.
pub(super) fn play_badge(ui: &mut egui::Ui, id: egui::Id, centre: egui::Pos2, seen: f32) {
    // One size throughout: it appears by its lensing coming up as it fades
    // in, not by growing. Grown, its rim slid over the picture and the
    // triangle, placed by the radius, hopped between pixels: it wobbled.
    let radius = tokens::PLAY_BADGE * 0.5;
    // Clear glass: a symbol over a picture.
    let place = Rect::from_center_size(centre, Vec2::splat(radius * 2.0));
    let _ = Liquid::new(Glass::Clear)
        .radius(radius)
        .appear(seen)
        .opacity(seen)
        .paint(ui, id, place, &Interaction::rest());
    label::draw(
        ui.painter(),
        // The triangle sits a touch right of the middle, as it looks centred.
        centre + Vec2::new(radius * 0.08, 0.0),
        Align2::CENTER_CENTER,
        &lucide::PLAY.to_string(),
        crate::widgets::icon::font(tokens::PLAY_BADGE * 0.42),
        crate::ui::tokens::color::on_picture::PRIMARY.gamma_multiply(seen),
    );
}

/// A round arrow centred on `centre`, over whatever is there. Returns
/// whether it was pressed.
pub(super) fn arrow(ui: &mut egui::Ui, centre: egui::Pos2, glyph: char, label: &str) -> bool {
    let side = Size::Medium.height();
    let place = Rect::from_center_size(centre, Vec2::splat(side));
    // A child of its own: `Ui::put` would take room in the page's layout,
    // and the rows under it would jump each time it shows.
    let mut over = ui.new_child(
        UiBuilder::new()
            .id_salt(("home-arrow", label, centre.x.to_bits(), centre.y.to_bits()))
            .max_rect(place),
    );
    over.add(IconButton::glass(glyph, label)).clicked()
}
