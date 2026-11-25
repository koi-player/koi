//! What is behind the splash's glass: a wall of poster cards, as a streaming
//! app's library is — rows of them drifting slowly past, alternate rows the
//! other way, and darker towards the window's edges so that the drop in the
//! middle has the eye. (The owner's call, 2026-11-25: the coloured lights
//! that were here before had nothing to do with what the app is.)
//!
//! No artwork is loaded this early, so the cards are plain colours with a
//! pale line where a title would be. Clear glass can only be seen by what
//! it bends, and the cards' edges are what this glass bends.

use eframe::egui::{Color32, Mesh, Painter, Rect, Vec2, pos2};

use crate::ui::tokens::splash;

/// The dark, the wall of cards `elapsed` seconds into its drift, and the
/// shade over it.
pub(super) fn backdrop(painter: &Painter, screen: Rect, elapsed: f32) {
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
        // by: a card keeps its colour as it crosses the window.
        let drifted = elapsed * splash::POSTER_DRIFT * way + nth * pitch * 0.37;
        let gone = whole(drifted / pitch);
        #[allow(clippy::cast_precision_loss, reason = "cards gone by: small")]
        let shift = drifted - gone as f32 * pitch;
        for column in -1..columns {
            #[allow(clippy::cast_precision_loss, reason = "a handful of columns")]
            let left = screen.left() + column as f32 * pitch + shift;
            let at = Rect::from_min_size(pos2(left, top + nth * pitch_down), card);
            if !at.intersects(screen) {
                continue;
            }
            let which = (row * 5 + (column - gone) * 3).rem_euclid(colours());
            let colour = usize::try_from(which)
                .ok()
                .and_then(|index| splash::POSTERS.get(index))
                .copied()
                .unwrap_or(splash::BACKGROUND);
            painter.rect_filled(at, splash::POSTER_RADIUS, colour);
            // Where a title would be.
            let title = Rect::from_min_size(
                pos2(at.left() + card.x * 0.12, at.bottom() - card.y * 0.14),
                Vec2::new(card.x * 0.5, (card.y * 0.022).max(2.0)),
            );
            painter.rect_filled(
                title,
                title.height() * 0.5,
                Color32::WHITE.gamma_multiply(splash::POSTER_TITLE),
            );
        }
    }
    shade(painter, screen);
}

/// How many colours the cards come in.
fn colours() -> i32 {
    i32::try_from(splash::POSTERS.len()).unwrap_or(1).max(1)
}

/// A shade over the wall: some over the middle, so the name can be read
/// and the glass is what is bright, and deep at the window's edges.
fn shade(painter: &Painter, screen: Rect) {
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
