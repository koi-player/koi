//! `BlurHash` decoding: the few dozen characters Jellyfin sends for each image
//! (`ImageBlurHashes`) turned into a blurred likeness of it, shown while the
//! real image loads. The format is the published one (blurha.sh): a grid of
//! cosine components, the average colour first, in base 83. Written here
//! rather than taken as a crate: it is a hundred lines (docs/03 §3.8).
//!
//! A hash describes the picture in coordinates from 0 to 1, so it can be
//! decoded at any size and stretched: [`SIZE`] square is enough for
//! something that is all blur.

use std::f32::consts::PI;

use eframe::egui::{Color32, ColorImage};

/// How many pixels each side a hash is decoded to.
pub(crate) const SIZE: usize = 32;

const ALPHABET: &[u8; 83] =
    b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz#$%*+,-.:;=?@[]^_{|}~";

/// Decodes `hash` to [`SIZE`] × [`SIZE`] pixels, or `None` if it isn't one.
pub(crate) fn decode(hash: &str) -> Option<ColorImage> {
    let bytes = hash.as_bytes();
    let size_flag = base83(bytes.get(0..1)?)?;
    let (columns, rows) = (size_flag % 9 + 1, size_flag / 9 + 1);
    let count = usize::try_from(columns * rows).ok()?;
    if bytes.len() != 4 + 2 * count {
        return None;
    }
    #[allow(clippy::cast_precision_loss, reason = "a value below 83")]
    let maximum = (base83(bytes.get(1..2)?)? + 1) as f32 / 166.0;

    let mut colours = Vec::with_capacity(count);
    colours.push(average(base83(bytes.get(2..6)?)?));
    for index in 1..count {
        let at = 4 + index * 2;
        colours.push(component(base83(bytes.get(at..at + 2)?)?, maximum));
    }

    let (columns, rows) = (usize::try_from(columns).ok()?, usize::try_from(rows).ok()?);
    // Each cosine once per row of pixels and per column of pixels.
    let cosines = |parts: usize| -> Vec<f32> {
        (0..SIZE)
            .flat_map(|pixel| {
                (0..parts).map(move |part| {
                    #[allow(clippy::cast_precision_loss, reason = "small counts")]
                    let angle = PI * pixel as f32 * part as f32 / SIZE as f32;
                    angle.cos()
                })
            })
            .collect()
    };
    let across = cosines(columns);
    let down = cosines(rows);

    let mut pixels = Vec::with_capacity(SIZE * SIZE);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let mut sum = [0.0_f32; 3];
            for row in 0..rows {
                for column in 0..columns {
                    let basis = across[x * columns + column] * down[y * rows + row];
                    let colour = colours[row * columns + column];
                    for (total, part) in sum.iter_mut().zip(colour) {
                        *total += part * basis;
                    }
                }
            }
            pixels.push(Color32::from_rgb(
                to_srgb(sum[0]),
                to_srgb(sum[1]),
                to_srgb(sum[2]),
            ));
        }
    }
    Some(ColorImage::new([SIZE, SIZE], pixels))
}

/// A base-83 number.
fn base83(digits: &[u8]) -> Option<u32> {
    digits.iter().try_fold(0_u32, |value, digit| {
        let at = ALPHABET.iter().position(|a| a == digit)?;
        Some(value * 83 + u32::try_from(at).ok()?)
    })
}

/// The average colour: 8 bits a channel, sRGB.
fn average(value: u32) -> [f32; 3] {
    [value >> 16, (value >> 8) & 255, value & 255].map(|channel| {
        #[allow(clippy::cast_possible_truncation, reason = "masked to a byte")]
        to_linear(channel as u8)
    })
}

/// One cosine component: each channel quantised to 19 steps.
fn component(value: u32, maximum: f32) -> [f32; 3] {
    [value / (19 * 19), (value / 19) % 19, value % 19].map(|quantised| {
        #[allow(clippy::cast_precision_loss, reason = "a value below 19")]
        let unit = (quantised as f32 - 9.0) / 9.0;
        unit.signum() * unit * unit * maximum
    })
}

fn to_linear(channel: u8) -> f32 {
    let value = f32::from(channel) / 255.0;
    if value <= 0.040_45 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn to_srgb(value: f32) -> u8 {
    let value = value.clamp(0.0, 1.0);
    let srgb = if value <= 0.003_130_8 {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    };
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to 0..=255 first"
    )]
    let byte = (srgb * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
    byte
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The format's own example hash: 4×3 components, a warm picture with a
    /// darker lower half.
    const EXAMPLE: &str = "LEHV6nWB2yk8pyo0adR*.7kCMdnj";

    #[test]
    fn a_hash_decodes_to_its_picture() {
        let image = decode(EXAMPLE).unwrap_or_else(|| panic!("the example decodes"));
        assert_eq!(image.size, [SIZE, SIZE]);
        let brightness = |pixel: Color32| u32::from(pixel.r()) + u32::from(pixel.g());
        let top = brightness(image.pixels[SIZE / 2]);
        let bottom = brightness(image.pixels[(SIZE - 1) * SIZE + SIZE / 2]);
        assert!(top != bottom, "not a flat colour");
        // The average colour comes back where every cosine but the first
        // is near zero: the image is not black.
        assert!(image.pixels.iter().any(|p| brightness(*p) > 100));
    }

    #[test]
    fn a_broken_hash_is_none() {
        assert!(decode("").is_none());
        assert!(decode("LEHV6nWB2yk8").is_none(), "too short for its size");
        assert!(decode("LEHV6nWB2yk8pyo0adR*.7kCMdn\u{e9}").is_none());
    }
}
