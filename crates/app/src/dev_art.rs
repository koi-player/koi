//! Placeholder poster art: a generated diagonal-gradient "poster" between two
//! saturated hues plus a soft vignette, for any item whose real artwork
//! hasn't loaded (yet, or at all) — used so the card grid and the expand
//! transition have real varied-color content to animate against (continuous
//! corners, the glass material) instead of flat gray rects.
//!
//! `hue` is in degrees (0..360); the second hue is offset +40°.
//!
//! Numeric casts throughout are small-magnitude, bounded-range math (pixel
//! dims in the hundreds, colors in 0..255) — allowed in bulk at the function
//! level rather than annotated line-by-line.
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_lossless,
    clippy::many_single_char_names
)]

use eframe::egui::{Color32, ColorImage, Vec2};

fn hsv_to_rgb(hue: f32, s: f32, v: f32) -> (u8, u8, u8) {
    let chroma = v * s;
    let hp = (hue / 60.0).rem_euclid(6.0);
    let x = chroma * (1.0 - (hp.rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    let m = v - chroma;
    (
        ((r + m) * 255.0).round() as u8,
        ((g + m) * 255.0).round() as u8,
        ((b + m) * 255.0).round() as u8,
    )
}

/// A deterministic hue (0..360) from any string key — so the same item always
/// gets the same placeholder color across frames/sessions.
#[must_use]
pub(crate) fn hue_from_key(key: &str) -> f32 {
    let mut hash: u32 = 2_166_136_261;
    for byte in key.bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(16_777_619);
    }
    (hash % 360) as f32
}

/// Generate a `w`×`h` placeholder poster image for `hue`.
#[must_use]
pub(crate) fn gradient_poster(w: usize, h: usize, hue: f32) -> ColorImage {
    let (r1, g1, b1) = hsv_to_rgb(hue, 0.65, 0.85);
    let (r2, g2, b2) = hsv_to_rgb(hue + 40.0, 0.75, 0.55);
    let mut pixels = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let t = ((x + y) as f32 / (w + h) as f32).clamp(0.0, 1.0);
            let r = r1 as f32 + (r2 as f32 - r1 as f32) * t;
            let g = g1 as f32 + (g2 as f32 - g1 as f32) * t;
            let b = b1 as f32 + (b2 as f32 - b1 as f32) * t;
            let (cx, cy) = (x as f32 / w as f32 - 0.5, y as f32 / h as f32 - 0.5);
            let vignette = 1.0 - (cx * cx + cy * cy).sqrt().min(0.9) * 0.3;
            pixels.push(Color32::from_rgb(
                (r * vignette) as u8,
                (g * vignette) as u8,
                (b * vignette) as u8,
            ));
        }
    }
    ColorImage {
        size: [w, h],
        source_size: Vec2::new(w as f32, h as f32),
        pixels,
    }
}
