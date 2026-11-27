//! A · Cinema: the card opens on the picture, with the title, the facts and
//! Play (and the tracks) at its foot. Scroll, and the rest rises over the
//! picture on a page that darkens as it comes: the synopsis, the scenes,
//! the cast, the details.

use eframe::egui::{self, Align, Layout, UiBuilder, Vec2};

use super::parts;
use super::{Shown, pad};
use crate::ui::tokens::{Size, home as tokens, space};
use crate::widgets::shapes;

/// What is kept between frames: how tall the block at the foot was, and
/// how far the words were scrolled.
#[derive(Clone, Copy, Default)]
struct Kept {
    foot: f32,
    scrolled: f32,
}

pub(super) fn show(ui: &mut egui::Ui, shown: &Shown<'_>) -> bool {
    let rect = shown.rect;
    let pad = pad(rect);
    let ctx = ui.ctx().clone();
    let id = egui::Id::unique(("card-cinema", &shown.card.item_id, shown.session));
    let kept = ctx.data(|d| d.get_temp::<Kept>(id)).unwrap_or(Kept {
        foot: rect.height() * 0.4,
        scrolled: 0.0,
    });

    // The page rising behind the words: none at rest, nearly black once
    // they have scrolled a third of the card up.
    let dark = (kept.scrolled / (rect.height() * tokens::SCRIM_RISE)).clamp(0.0, 1.0)
        * tokens::SCRIM_MOST
        * shown.reveal;
    if dark > 0.0 {
        let (r, g, b) = tokens::ZOOM_FADE;
        // Over the card as it is now, corners and all: the clip that
        // uncovers the words is square-cornered, and this would show past
        // the card's round ones.
        shapes::fill_continuous_rect(
            ui.painter(),
            shown.clip,
            tokens::ZOOM_RADIUS,
            egui::Color32::from_rgba_unmultiplied(
                r,
                g,
                b,
                crate::ui::material::to_u8(255.0 * dark),
            ),
        );
    }

    // The words scroll in the card below Close and Enlarge (so does the
    // scroll bar); the picture shows through above them.
    let band = pad * 0.5 + Size::Medium.height() + space::M;
    let words = egui::Rect::from_min_max(
        egui::pos2(rect.left() + pad, rect.top() + band),
        // To the card's right edge: a scroll area's bar is drawn at its own
        // edge. The words are kept narrower inside it.
        egui::pos2(rect.right() - 2.0, rect.bottom()),
    );
    let mut area = ui.new_child(
        UiBuilder::new()
            .id_salt(("card-cinema", &shown.card.item_id, shown.session))
            .max_rect(words)
            .layout(Layout::top_down(Align::Min)),
    );
    // Drawn out to the card's edges: the scroll bar sits at its right edge,
    // an episode's highlight reaches past the words.
    area.set_clip_rect(
        egui::Rect::from_min_max(egui::pos2(rect.left(), words.top()), rect.max)
            .intersect(ui.clip_rect()),
    );
    area.set_opacity(shown.reveal);
    crate::ui::layout::scroll_bar(&mut area);

    let mut played = false;
    let mut foot = kept.foot;
    let mut scrolled = kept.scrolled;
    let mut below = 0.0_f32;
    let mut first = rect.bottom();
    egui::ScrollArea::vertical()
        .id_salt("words")
        // The bar against the card's right edge, clear of the words and of
        // the rows' own sideways bars.
        .scroll_bar_rect(egui::Rect::from_min_max(
            egui::pos2(rect.right() - pad * 0.5, words.top()),
            egui::pos2(rect.right() - 2.0, rect.bottom() - tokens::ZOOM_RADIUS),
        ))
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
        .show(&mut area, |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(space::S, 0.0);
            // The words keep the card's padding on the right too; the area
            // itself runs to the edge, which is where its bar is drawn.
            ui.set_max_width(rect.width() - 2.0 * pad);
            // The picture shows above the foot block, which sits just above
            // the card's bottom edge — the start of the synopsis under it,
            // fading out, says there is more — until it is scrolled.
            let peek = if parts::has_synopsis(shown) {
                tokens::CARD_PEEK
            } else {
                pad
            };
            let above = (words.height() - peek - kept.foot).max(0.0);
            ui.add_space(above);
            let start = ui.cursor().top();
            first = start;
            // Where the block would be unscrolled, less where it is.
            scrolled = words.top() + above - start;
            parts::title(ui, shown);
            ui.add_space(tokens::CARD_BLOCK);
            parts::facts(ui, shown);
            ui.add_space(tokens::CARD_BLOCK + space::XS);
            played |= parts::play_row(ui, shown);
            foot = ui.cursor().top() - start;

            played |= under_the_fold(ui, shown);
            // How much is left under the card's foot: none once the last
            // words are in view.
            below = ui.cursor().top() - rect.bottom();
            ui.add_space(pad);
        });

    fades(ui, shown, band, below, first);

    let now = Kept { foot, scrolled };
    if (now.foot - kept.foot).abs() > 0.5 || (now.scrolled - kept.scrolled).abs() > 0.5 {
        ctx.data_mut(|d| d.insert_temp(id, now));
        // The foot's height and the page's darkness follow on the next
        // frame (docs/13 L-0026).
        ctx.request_repaint();
    }
    played
}

/// Under the fold: the synopsis, then a series' episodes or a film's
/// scenes, the cast and the details. Whether something was played.
fn under_the_fold(ui: &mut egui::Ui, shown: &Shown<'_>) -> bool {
    let mut played = false;
    if parts::has_synopsis(shown) {
        ui.add_space(tokens::CARD_SECTION + space::S);
        parts::synopsis(ui, shown);
    }
    // A series lists its episodes; a film its scenes.
    played |= parts::episodes(ui, shown);
    if shown.about.is_some_and(|a| !a.scenes.is_empty()) {
        parts::heading(ui, "Scenes", true);
        played |= parts::scenes_row(ui, shown);
    }
    if shown.about.is_some_and(|a| !a.cast.is_empty()) {
        parts::heading(ui, "Cast", true);
        parts::cast_row(ui, shown);
    }
    if parts::has_details(shown) {
        parts::heading(ui, "Details", true);
        parts::details(ui, shown);
    }
    played
}

/// The two fades over the words: into the card's foot while there is more
/// under it (`below`), and under Close and Enlarge (the `band` at the top)
/// once words have scrolled up there (`first`, where they start).
fn fades(ui: &egui::Ui, shown: &Shown<'_>, band: f32, below: f32, first: f32) {
    let rect = shown.rect;
    // The words fade out into the card's foot rather than stopping at it —
    // while there is more under it; at the end the fade is gone, so the
    // last lines read clearly. Painted over the strip alone: the fade is a
    // gradient across the shape's own corners, exact only when it spans the
    // whole shape.
    let more = (below / tokens::CARD_FADE).clamp(0.0, 1.0);
    let (r, g, b) = tokens::ZOOM_FADE;
    let strip = egui::Rect::from_min_max(
        egui::pos2(rect.left(), rect.bottom() - tokens::CARD_FADE),
        rect.max,
    );
    shapes::fill_continuous_rect_vertical_fade(
        ui.painter(),
        strip,
        tokens::ZOOM_RADIUS,
        egui::Color32::from_rgba_unmultiplied(r, g, b, 0),
        egui::Color32::from_rgba_unmultiplied(
            r,
            g,
            b,
            crate::ui::material::to_u8(255.0 * shown.reveal * more),
        ),
        rect.bottom() - tokens::CARD_FADE,
        rect.bottom(),
    );

    // And under Close and Enlarge at the top: the words that have scrolled
    // up there fade out rather than run under the buttons.
    let gone = ((rect.top() + band - first) / tokens::CARD_FADE).clamp(0.0, 1.0);
    if gone > 0.0 {
        let strip = egui::Rect::from_min_max(rect.min, egui::pos2(rect.right(), rect.top() + band));
        shapes::fill_continuous_rect_vertical_fade(
            ui.painter(),
            strip,
            tokens::ZOOM_RADIUS,
            egui::Color32::from_rgba_unmultiplied(
                r,
                g,
                b,
                crate::ui::material::to_u8(255.0 * shown.reveal * gone),
            ),
            egui::Color32::from_rgba_unmultiplied(r, g, b, 0),
            rect.top(),
            rect.top() + band,
        );
    }
}
