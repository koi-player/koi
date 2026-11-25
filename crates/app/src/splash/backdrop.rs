//! What is behind the splash's glass: a wall of poster cards, as a streaming
//! app's library is — rows of them drifting slowly past, alternate rows the
//! other way, and darker towards the window's edges so that the drop in the
//! middle has the eye. (The owner's call, 2026-11-25: the coloured lights
//! that were here before had nothing to do with what the app is.)
//!
//! A card shows a poster from the user's library when the cache has one for
//! it (`super::posters`), fading in as it arrives; otherwise it is a plain
//! card with a pale line where a title would be.
//!
//! The wall is drawn twice, in two tones. In **grey** it is what the window
//! shows. In **colour** it is what the glass shows: the splash draws the
//! colour first and has the glass remember it, then draws the grey over it.
//! Clear glass over a busy picture cannot be seen; glass that is the only
//! colour in a grey window cannot be missed.

use eframe::egui::{self, Color32, Id, Mesh, Painter, Rect, Vec2, epaint::RectShape, pos2};

use super::posters::Wall;
use crate::ui::motion::{self, Preset};
use crate::ui::tokens::splash;

/// Which of its two tones the wall is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tone {
    /// As the window shows it.
    Grey,
    /// As the glass shows it.
    Colour,
}

/// The dark and the wall of cards, `elapsed` seconds into its drift, in
/// `tone`. `posters` is what the cache has ready.
pub(super) fn wall(ui: &egui::Ui, id: Id, screen: Rect, elapsed: f32, posters: &Wall, tone: Tone) {
    let painter = ui.painter();
    painter.rect_filled(screen, 0.0, splash::BACKGROUND);

    // A row is as tall as the window allows `POSTER_ROWS` of; a card is two
    // wide for three tall, as a film poster is.
    let pitch_down = screen.height() / splash::POSTER_ROWS;
    let card = Vec2::new(
        (pitch_down - splash::POSTER_GAP) * 2.0 / 3.0,
        pitch_down - splash::POSTER_GAP,
    );
    let pitch = card.x + splash::POSTER_GAP;
    if pitch <= 1.0 || card.y <= 1.0 {
        return;
    }
    #[allow(
        clippy::cast_possible_truncation,
        reason = "rows, columns and cards gone by: small whole numbers"
    )]
    let whole = |amount: f32| amount.floor() as i32;
    let rows = whole(splash::POSTER_ROWS) + 2;
    let columns = whole(screen.width() / pitch) + 2;
    // The top row starts part-way off the window, so the wall reads as
    // going on above and below.
    let top = screen.top() - pitch_down * 0.4;
    for row in 0..rows {
        let way = if row % 2 == 0 { 1.0 } else { -1.0 };
        #[allow(clippy::cast_precision_loss, reason = "a handful of rows")]
        let nth = row as f32;
        // How far this row has drifted, and how many whole cards have gone
        // by: a card keeps what it shows as it crosses the window.
        let drifted = elapsed * splash::POSTER_DRIFT * way + nth * pitch * 0.37;
        let gone = whole(drifted / pitch);
        #[allow(clippy::cast_precision_loss, reason = "cards gone by: small")]
        let shift = drifted - gone as f32 * pitch;
        for column in -1..columns {
            #[allow(clippy::cast_precision_loss, reason = "a handful of columns")]
            let left = screen.left() + column as f32 * pitch + shift;
            let at = Rect::from_min_size(pos2(left, top + nth * pitch_down), card);
            if at.intersects(screen) {
                // Which card of the wall this is, however far it has drifted.
                one_card(ui, id, at, (row, column - gone), posters, tone);
            }
        }
    }
}

/// A card of the wall: its row, and its place along the row however far
/// the row has drifted.
type Card = (i32, i32);

/// A number for `card`, the same every time, that looks random: a hash
/// (`SplitMix64`'s finaliser) of its row and place.
fn scatter(card: Card, salt: u64) -> u64 {
    let (row, place) = card;
    let mut mixed = (u64::from(row.cast_unsigned()) << 32 | u64::from(place.cast_unsigned()))
        ^ salt.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    mixed ^ (mixed >> 31)
}

/// Which of `total` posters `card` shows. Each row walks through its own
/// shuffle of all the posters, so along a row no poster comes back until
/// every other one has been shown — with more posters than fit across the
/// window, none repeats in a row at all — and no two rows are alike. (It
/// used to be one fixed stride through the posters for every row, and the
/// same ones lined up row after row: the owner, 2026-11-25.) The same card
/// always gets the same poster, so nothing changes as the wall drifts.
pub(super) fn poster_for(card: Card, total: usize) -> usize {
    if total <= 1 {
        return 0;
    }
    let (row, place) = card;
    // The row's shuffle: Fisher–Yates, its dice from the row's hash.
    let mut order: Vec<usize> = (0..total).collect();
    for (throw, last) in (1..total).rev().enumerate() {
        let die = scatter((row, i32::try_from(throw).unwrap_or(0)), 3);
        let swap = usize::try_from(die % (last as u64 + 1)).unwrap_or(0);
        order.swap(last, swap);
    }
    let at = usize::try_from(place.rem_euclid(i32::try_from(total).unwrap_or(1))).unwrap_or(0);
    order.get(at).copied().unwrap_or(0)
}

/// One card of the wall: the poster there is for it, or a plain card.
fn one_card(ui: &egui::Ui, id: Id, at: Rect, card: Card, posters: &Wall, tone: Tone) {
    let painter = ui.painter();
    // Plain cards are grey in both tones: the glass stays neutral until a
    // poster brings colour.
    let grey = usize::try_from(scatter(card, 2) % splash::POSTERS.len() as u64).unwrap_or(0);
    let plain = splash::POSTERS
        .get(grey)
        .copied()
        .unwrap_or(splash::BACKGROUND);
    painter.rect_filled(at, splash::POSTER_RADIUS, plain);

    // Each card keeps the same one of the cache's posters, so a poster
    // arriving later fills its own cards and moves no other.
    let place = poster_for(card, posters.total);
    let Some(poster) = posters.ready.get(place).filter(|_| posters.total > 0) else {
        // Where a title would be.
        let title = Rect::from_min_size(
            pos2(
                at.left() + at.width() * 0.12,
                at.bottom() - at.height() * 0.14,
            ),
            Vec2::new(at.width() * 0.5, (at.height() * 0.022).max(2.0)),
        );
        painter.rect_filled(
            title,
            title.height() * 0.5,
            Color32::WHITE.gamma_multiply(splash::POSTER_TITLE),
        );
        return;
    };
    let shown = motion::animate_from(ui.ctx(), id.with(("poster", place)), 0.0, 1.0, Preset::Fade);
    // It pops into its frame: from a little smaller, overshooting a touch.
    let pop = motion::animate_from(
        ui.ctx(),
        id.with(("poster-pop", place)),
        0.0,
        1.0,
        Preset::Bouncy,
    );
    let at = Rect::from_center_size(
        at.center(),
        at.size() * (splash::POSTER_POP_FROM + (1.0 - splash::POSTER_POP_FROM) * pop),
    );
    // The grey wall is also held back a little, so the name over it can be
    // read and the glass is the brightest thing in the window.
    let (texture, light) = match tone {
        Tone::Grey => (poster.grey, Color32::from_gray(splash::POSTER_GREY_LIGHT)),
        Tone::Colour => (poster.colour, Color32::WHITE),
    };
    painter.add(
        RectShape::filled(
            at,
            splash::POSTER_RADIUS,
            light.gamma_multiply(shown.clamp(0.0, 1.0)),
        )
        .with_texture(texture, cover(poster.size, at.size())),
    );
}

/// The part of a picture `size` big that fills a card `card` big without
/// being squeezed: all of it one way, the middle of it the other.
#[must_use]
fn cover(size: Vec2, card: Vec2) -> Rect {
    if size.x <= 0.0 || size.y <= 0.0 || card.x <= 0.0 || card.y <= 0.0 {
        return Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    }
    let (picture, wanted) = (size.x / size.y, card.x / card.y);
    let (across, down) = if picture > wanted {
        (wanted / picture, 1.0)
    } else {
        (1.0, picture / wanted)
    };
    Rect::from_center_size(pos2(0.5, 0.5), Vec2::new(across, down))
}

/// A shade over the grey wall: a little over the middle, so the name can
/// be read, and deep at the window's edges.
pub(super) fn shade(painter: &Painter, screen: Rect) {
    const SPOKES: u32 = 48;
    let (middle, edge) = splash::POSTER_SHADE;
    let dark = |amount: f32| Color32::BLACK.gamma_multiply(amount);
    let centre = screen.center();
    let radius = screen.size().length() * 0.5;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(centre, dark(middle));
    for spoke in 0..SPOKES {
        #[allow(clippy::cast_precision_loss, reason = "a few dozen spokes")]
        let angle = std::f32::consts::TAU * spoke as f32 / SPOKES as f32;
        mesh.colored_vertex(centre + Vec2::angled(angle) * radius, dark(edge));
    }
    for spoke in 0..SPOKES {
        mesh.add_triangle(0, 1 + spoke, 1 + (spoke + 1) % SPOKES);
    }
    painter.add(mesh);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Along a row no poster comes back until every other one has been
    /// shown; rows are not alike; and the same card gets the same poster
    /// every time.
    #[test]
    fn posters_are_shuffled_per_row_and_never_repeat_too_soon() {
        for total in [2_usize, 5, 12, 18, 24] {
            let mut rows = Vec::new();
            for row in -1..6 {
                let along: Vec<usize> = (-20..40)
                    .map(|place| poster_for((row, place), total))
                    .collect();
                for window in along.windows(total) {
                    let mut seen = window.to_vec();
                    seen.sort_unstable();
                    seen.dedup();
                    assert_eq!(seen.len(), total, "{total}: row {row} repeats too soon");
                }
                rows.push(along);
            }
            if total >= 5 {
                assert!(
                    rows.windows(2).any(|pair| pair[0] != pair[1]),
                    "{total}: every row the same"
                );
            }
            assert_eq!(poster_for((3, 7), total), poster_for((3, 7), total));
        }
    }

    #[test]
    fn a_poster_fills_its_card_without_being_squeezed() {
        let card = Vec2::new(200.0, 300.0);
        // The card's own shape: all of it.
        let all = cover(Vec2::new(240.0, 360.0), card);
        assert!((all.width() - 1.0).abs() < 1e-4 && (all.height() - 1.0).abs() < 1e-4);
        // A wide picture: its full height, the middle of its width.
        let wide = cover(Vec2::new(600.0, 300.0), card);
        assert!((wide.height() - 1.0).abs() < 1e-4);
        assert!((wide.width() - 1.0 / 3.0).abs() < 1e-4);
        assert!((wide.center().x - 0.5).abs() < 1e-4);
        // A tall one: its full width, the middle of its height.
        let tall = cover(Vec2::new(100.0, 300.0), card);
        assert!((tall.width() - 1.0).abs() < 1e-4);
        assert!((tall.height() - 0.5).abs() < 1e-4);
        // Nothing to go on: all of it, and no division by nothing.
        let none = cover(Vec2::ZERO, card);
        assert!((none.width() - 1.0).abs() < 1e-4);
    }
}
