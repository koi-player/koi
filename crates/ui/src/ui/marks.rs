//! The rating sites' marks (IMDb's, Rotten Tomatoes' tomato and popcorn in
//! their good and bad forms, Metacritic's, Letterboxd's and the rest),
//! bundled with the app (`assets/ratings/`, see its
//! `SOURCES.md`) and shown beside the scores.
//!
//! The bundled pictures are 5–6× larger than they are drawn. Squeezed by
//! the GPU (linear sampling, no mipmaps) that reads as jagged, so each mark
//! is resampled once (Lanczos) to exactly the pixels it covers and drawn
//! one texel to one pixel. Made the first time a size is drawn and kept per
//! size; a fraction of a millisecond on the UI thread, once — not a wait.

use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions, Vec2};
use image::imageops::{self, FilterType};

/// One of the marks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mark {
    Imdb,
    /// Rotten Tomatoes, 60% and up.
    Fresh,
    /// Rotten Tomatoes, under 60%.
    Rotten,
    /// Rotten Tomatoes' audience, 60% and up: the full popcorn bucket.
    Popcorn,
    /// Rotten Tomatoes' audience, under 60%: the tipped bucket.
    Spilled,
    Metacritic,
    Letterboxd,
    Trakt,
    Tmdb,
    MyAnimeList,
}

impl Mark {
    fn bytes(self) -> &'static [u8] {
        match self {
            Self::Imdb => include_bytes!("../../assets/ratings/imdb.png"),
            Self::Fresh => include_bytes!("../../assets/ratings/fresh.png"),
            Self::Rotten => include_bytes!("../../assets/ratings/rotten.png"),
            Self::Popcorn => include_bytes!("../../assets/ratings/popcorn.png"),
            Self::Spilled => include_bytes!("../../assets/ratings/spilled.png"),
            Self::Metacritic => include_bytes!("../../assets/ratings/metacritic.png"),
            Self::Letterboxd => include_bytes!("../../assets/ratings/letterboxd.png"),
            Self::Trakt => include_bytes!("../../assets/ratings/trakt.png"),
            Self::Tmdb => include_bytes!("../../assets/ratings/tmdb.png"),
            Self::MyAnimeList => include_bytes!("../../assets/ratings/myanimelist.png"),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Imdb => "mark:imdb",
            Self::Fresh => "mark:fresh",
            Self::Rotten => "mark:rotten",
            Self::Popcorn => "mark:popcorn",
            Self::Spilled => "mark:spilled",
            Self::Metacritic => "mark:metacritic",
            Self::Letterboxd => "mark:letterboxd",
            Self::Trakt => "mark:trakt",
            Self::Tmdb => "mark:tmdb",
            Self::MyAnimeList => "mark:myanimelist",
        }
    }
}

/// The mark made `tall` points high on this screen, and its size in points
/// (whole pixels, so it lands one texel to a pixel when placed on a pixel
/// edge); `None` if it can't be read.
pub fn texture(ctx: &egui::Context, mark: Mark, tall: f32) -> Option<(TextureHandle, Vec2)> {
    let ppp = ctx.pixels_per_point();
    // Whole pixels; an f32 of a few dozen fits a u32 exactly.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let pixels = (tall * ppp).round().max(1.0) as u32;
    let id = egui::Id::unique(("rating-mark", mark, pixels));
    let texture = if let Some(known) = ctx.data(|d| d.get_temp::<Option<TextureHandle>>(id)) {
        known
    } else {
        let made = decode(mark.bytes(), pixels)
            .map(|image| ctx.load_texture(mark.name(), image, TextureOptions::LINEAR));
        if made.is_none() {
            tracing::warn!(?mark, "a rating mark couldn't be read");
        }
        ctx.data_mut(|d| d.insert_temp(id, made.clone()));
        made
    }?;
    let size = texture.size_vec2() / ppp;
    Some((texture, size))
}

/// The picture, resampled to `pixels` high in its own proportions.
fn decode(bytes: &[u8], pixels: u32) -> Option<ColorImage> {
    let rgba = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (width, height) = rgba.dimensions();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let wide = ((f64::from(width) * f64::from(pixels) / f64::from(height)).round() as u32).max(1);
    let small = imageops::resize(&rgba, wide, pixels, FilterType::Lanczos3);
    let size = [usize::try_from(wide).ok()?, usize::try_from(pixels).ok()?];
    Some(ColorImage::from_rgba_unmultiplied(size, small.as_raw()))
}
