//! A cover drawn from a few posters, for something that has no picture of
//! its own but holds things that do (a library): the posters fanned out
//! like a hand of cards, the newest in front and the rest turned a little
//! and set back, each casting a soft shadow on the ones behind, over a
//! blurred likeness of the front one that darkens towards the bottom; the
//! kind's icon in the corner. No words: the card's title is under it.

use eframe::egui::{self, Align2, Color32, Rect, TextureId, Vec2, pos2, vec2};

use crate::ui::label;
use crate::ui::material::to_u8;
use crate::ui::tokens::{color, library_cover as tokens, poster};
use crate::widgets::icon;
use crate::widgets::shapes;

/// Paints the cover over `art`: `posters` (texture and size in pixels,
/// newest first) on `backdrop` (a blurred likeness of the first; without
/// one, the first itself, dimmed), with `glyph` in the corner, at
/// `opacity`.
pub(super) fn paint(
    painter: &egui::Painter,
    art: Rect,
    backdrop: Option<TextureId>,
    posters: &[(TextureId, Vec2)],
    glyph: char,
    opacity: f32,
) {
    paint_backdrop(painter, art, backdrop, posters.first(), opacity);

    // Painted back to front: the newest, in the middle, last.
    let painter = painter.with_clip_rect(art.intersect(painter.clip_rect()));
    let front = art.height() * tokens::POSTER_HEIGHT;
    let step = front / poster::ASPECT * tokens::SPREAD;
    for (n, &(texture, size)) in posters.iter().enumerate().rev() {
        let slot = Slot::new(n, posters.len());
        let height = front * slot.scale;
        let centre = art.center() + vec2(slot.offset * step, slot.depth * tokens::SINK);
        let rect = Rect::from_center_size(centre, vec2(height / poster::ASPECT, height));
        paint_shadow(&painter, rect, slot.angle, opacity);
        let light = 1.0 - slot.depth * tokens::DEPTH_DIM;
        shapes::paint_continuous_texture_cover_turned(
            &painter,
            rect,
            tokens::POSTER_RADIUS,
            texture,
            size.x / size.y.max(1.0),
            Color32::from_gray(to_u8(255.0 * light)).gamma_multiply(opacity),
            slot.angle,
        );
    }

    label::draw(
        &painter,
        pos2(
            art.left() + tokens::ICON_INSET,
            art.bottom() - tokens::ICON_INSET,
        ),
        Align2::LEFT_BOTTOM,
        &glyph.to_string(),
        icon::font(tokens::ICON),
        color::on_picture::PRIMARY.gamma_multiply(opacity),
    );
}

/// The blurred backdrop, darkening towards the bottom so the icon reads
/// and the posters seem to stand on something.
fn paint_backdrop(
    painter: &egui::Painter,
    art: Rect,
    backdrop: Option<TextureId>,
    front: Option<&(TextureId, Vec2)>,
    opacity: f32,
) {
    let blurred =
        backdrop.map(|blur| (blur, art.width() / art.height().max(1.0), tokens::BACKDROP));
    let sharp =
        front.map(|&(poster, size)| (poster, size.x / size.y.max(1.0), tokens::BACKDROP_SHARP));
    match blurred.or(sharp) {
        Some((texture, aspect, light)) => shapes::paint_continuous_texture_cover_tinted(
            painter,
            art,
            poster::RADIUS,
            texture,
            aspect,
            Color32::from_gray(to_u8(light)).gamma_multiply(opacity),
        ),
        None => shapes::fill_continuous_rect(painter, art, poster::RADIUS, color::track()),
    }
    shapes::fill_continuous_rect_vertical_fade(
        painter,
        art,
        poster::RADIUS,
        Color32::TRANSPARENT,
        Color32::from_black_alpha(to_u8(tokens::FLOOR)).gamma_multiply(opacity),
        art.top() + art.height() * 0.3,
        art.bottom(),
    );
}

/// A soft shadow under a poster: a few widening, fainter layers, a little
/// below it.
fn paint_shadow(painter: &egui::Painter, rect: Rect, angle: f32, opacity: f32) {
    #[allow(clippy::cast_precision_loss, reason = "a handful of layers")]
    for layer in 0..tokens::SHADOW_LAYERS {
        let spread = tokens::SHADOW_SPREAD * (layer as f32 + 1.0) / tokens::SHADOW_LAYERS as f32;
        let alpha = tokens::SHADOW / tokens::SHADOW_LAYERS as f32;
        let under = rect
            .expand(spread)
            .translate(vec2(0.0, tokens::SHADOW_DROP));
        shapes::fill_continuous_rect_turned(
            painter,
            under,
            tokens::POSTER_RADIUS + spread,
            Color32::from_black_alpha(to_u8(alpha)).gamma_multiply(opacity),
            angle,
        );
    }
}

/// Where a poster lies in the fan.
struct Slot {
    /// Places from the middle, in posters: negative to the left.
    offset: f32,
    /// How far back it is set, in places.
    depth: f32,
    scale: f32,
    angle: f32,
}

impl Slot {
    /// The `n`th newest of `count` posters: the newest nearest the middle,
    /// the rest outwards, right then left.
    #[allow(clippy::cast_precision_loss, reason = "a handful of posters")]
    fn new(n: usize, count: usize) -> Self {
        let middle = (count as f32 - 1.0) * 0.5;
        let mut places: Vec<f32> = (0..count).map(|place| place as f32 - middle).collect();
        places.sort_by(|a, b| a.abs().total_cmp(&b.abs()).then(b.total_cmp(a)));
        let offset = places.get(n).copied().unwrap_or(0.0);
        let depth = offset.abs();
        Self {
            offset,
            depth,
            scale: 1.0 - depth * tokens::DEPTH_SCALE,
            angle: offset * tokens::TILT,
        }
    }
}
