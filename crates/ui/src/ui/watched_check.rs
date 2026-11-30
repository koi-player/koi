//! The watched check: a blue disc with a white check in a corner of a
//! picture, on everything that can be watched — a poster, a wide still, an
//! episode's still, a hero slide. One piece, drawn the same everywhere, so
//! a card says "seen" the same way on every screen.
//!
//! Not glass: it is a mark on a picture, solid and small, so it reads the
//! same flat (`Mode::Flat`) as with glass. A hairline darker than the
//! picture keeps its edge on pale art.

use eframe::egui::{Align2, Color32, Painter, Pos2, Rect, Stroke, pos2};

use crate::ui::label;
use crate::ui::material;
use crate::ui::tokens::{color, poster};
use crate::widgets::icon::{self, lucide};

/// The check's name where it is shown in words (a card's description, a
/// toggle's state).
pub const WATCHED: &str = "Watched";

/// Draws the check centred on `centre`, `opacity` (0 to 1) visible.
pub fn paint(painter: &Painter, centre: Pos2, opacity: f32) {
    let radius = poster::WATCHED * 0.5;
    painter.circle_filled(centre, radius, color::ACCENT.gamma_multiply(opacity));
    painter.circle_stroke(
        centre,
        radius,
        Stroke::new(
            1.0,
            Color32::from_black_alpha(material::to_u8(poster::WATCHED_RIM * opacity)),
        ),
    );
    label::draw(
        painter,
        centre,
        Align2::CENTER_CENTER,
        &lucide::CHECK.to_string(),
        icon::font(poster::WATCHED_ICON),
        color::TEXT.gamma_multiply(opacity),
    );
}

/// Draws the check in the top right corner of `art`, a picture's rect.
pub fn paint_in_corner(painter: &Painter, art: Rect, opacity: f32) {
    let inset = poster::WATCHED_INSET + poster::WATCHED * 0.5;
    paint(
        painter,
        pos2(art.right() - inset, art.top() + inset),
        opacity,
    );
}
