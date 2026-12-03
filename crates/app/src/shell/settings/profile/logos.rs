//! The logos of the services Koi Enhanced links (features/0036), drawn
//! with shapes: no picture files ship for them. Each draws into a square,
//! as big as a row's icon tile. Their colours are the services' own.

use eframe::egui::{Color32, Painter, Rect, Shape, Stroke, Vec2, pos2};

/// Trakt's red.
const TRAKT_RED: Color32 = Color32::from_rgb(237, 28, 36);
/// Letterboxd's dark ground and its three dots: orange, green, blue.
const LETTERBOXD_GROUND: Color32 = Color32::from_rgb(32, 40, 48);
const LETTERBOXD_DOTS: [Color32; 3] = [
    Color32::from_rgb(255, 128, 0),
    Color32::from_rgb(0, 224, 84),
    Color32::from_rgb(64, 188, 244),
];

/// Trakt: a red disc with a white ring inside it, and a white tick through
/// the ring.
pub(super) fn trakt(painter: &Painter, square: Rect, opacity: f32) {
    let centre = square.center();
    let radius = square.width() * 0.5;
    let white = Color32::WHITE.gamma_multiply(opacity);
    painter.circle_filled(centre, radius, TRAKT_RED.gamma_multiply(opacity));
    painter.circle_stroke(centre, radius * 0.72, Stroke::new(radius * 0.12, white));
    // The tick, from left of middle down, then up to the upper right.
    let at = |x: f32, y: f32| centre + Vec2::new(x, y) * radius;
    painter.add(Shape::line(
        vec![at(-0.34, -0.02), at(-0.08, 0.26), at(0.4, -0.3)],
        Stroke::new(radius * 0.16, white),
    ));
}

/// Letterboxd: three dots side by side, just overlapping, on its dark
/// rounded square.
pub(super) fn letterboxd(painter: &Painter, square: Rect, opacity: f32) {
    painter.rect_filled(
        square,
        square.width() * 0.24,
        LETTERBOXD_GROUND.gamma_multiply(opacity),
    );
    let dot = square.width() * 0.15;
    let step = dot * 1.75;
    for (index, ink) in (-1_i8..=1).zip(LETTERBOXD_DOTS) {
        let x = square.center().x + f32::from(index) * step;
        painter.circle_filled(pos2(x, square.center().y), dot, ink.gamma_multiply(opacity));
    }
}
