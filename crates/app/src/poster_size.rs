//! How big the cover art is (Settings → Appearance, features/0026): small,
//! medium, large or extra large. It scales every poster and still the app
//! shows — Home's rows, the collection pages, the search results.
//!
//! The app puts the choice in the egui context each frame
//! ([`set`]); the screens that lay out cards ask for their width with
//! [`scaled`], so none of them needs the settings handed down.

use eframe::egui;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum PosterSize {
    Small,
    #[default]
    Medium,
    Large,
    #[serde(rename = "extra-large")]
    ExtraLarge,
}

impl PosterSize {
    pub(crate) const ALL: [Self; 4] = [Self::Small, Self::Medium, Self::Large, Self::ExtraLarge];

    /// What a card's width is multiplied by (medium is the size the app
    /// was designed at).
    pub(crate) fn scale(self) -> f32 {
        match self {
            Self::Small => 0.8,
            Self::Medium => 1.0,
            Self::Large => 1.25,
            Self::ExtraLarge => 1.55,
        }
    }
}

fn key() -> egui::Id {
    egui::Id::unique("poster-size")
}

/// Makes `size` the one the screens lay their cards out at.
pub(crate) fn set(ctx: &egui::Context, size: PosterSize) {
    ctx.data_mut(|d| d.insert_temp(key(), size));
}

/// The size in force.
pub(crate) fn get(ctx: &egui::Context) -> PosterSize {
    ctx.data(|d| d.get_temp::<PosterSize>(key()))
        .unwrap_or_default()
}

/// `width`, a card's width at medium size, at the size in force.
pub(crate) fn scaled(ctx: &egui::Context, width: f32) -> f32 {
    (width * get(ctx).scale()).round()
}
