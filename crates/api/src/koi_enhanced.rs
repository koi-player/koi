//! Koi Enhanced, the companion server plugin (its own repository,
//! `koi-enhanced-plugin`).
//! A client asks once per server, after signing in: `GET /KoiEnhanced/Info`.
//! A `404` means the plugin is not installed ([`Client::koi_enhanced`]
//! answers `None`); otherwise the answer says which features are on.
//!
//! Forward-compatible by the spec's rules: fields and feature ids this
//! client does not know are ignored, and so is a state it does not know;
//! an id that is not listed counts as [`FeatureState::Off`].

use reqwest::{Method, StatusCode};
use serde::Deserialize;

use crate::client::read_json;
use crate::{Client, Result};

/// Whether a feature works on a server, as the plugin reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeatureState {
    /// Switched on and working.
    On,
    /// Switched off by the server's admin (also: not listed).
    Off,
    /// On, but the admin still has to set it up (a key).
    NeedsSetup,
    /// This server's Jellyfin version breaks it.
    Unavailable,
}

impl FeatureState {
    fn parse(word: &str) -> Option<Self> {
        match word {
            "On" => Some(Self::On),
            "Off" => Some(Self::Off),
            "NeedsSetup" => Some(Self::NeedsSetup),
            "Unavailable" => Some(Self::Unavailable),
            _ => None,
        }
    }
}

/// What a server with the plugin answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Info {
    /// The plugin's version.
    pub version: String,
    /// The features it listed, with a state each (those with a state this
    /// client does not know are left out).
    pub features: Vec<(String, FeatureState)>,
}

impl Info {
    /// The state of feature `id`; `Off` when the plugin did not list it.
    pub fn state(&self, id: &str) -> FeatureState {
        self.features
            .iter()
            .find(|(feature, _)| feature == id)
            .map_or(FeatureState::Off, |(_, state)| *state)
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct InfoDto {
    version: String,
    features: Vec<FeatureDto>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct FeatureDto {
    id: String,
    state: String,
}

impl From<InfoDto> for Info {
    fn from(dto: InfoDto) -> Self {
        Self {
            version: dto.version,
            features: dto
                .features
                .into_iter()
                .filter_map(|f| Some((f.id, FeatureState::parse(&f.state)?)))
                .collect(),
        }
    }
}

/// One site's rating of a title, from the `ratings` feature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rating {
    /// The site, in `MDBList`'s words (`imdb`, `tomatoes`, `popcorn`, …).
    pub source: String,
    /// On a 0–100 scale, whatever the site's own (IMDb's 8.1 is 81).
    pub score: u8,
    pub votes: Option<u32>,
    /// The title's page on the site.
    pub url: Option<String>,
}

/// How many items one `GET /KoiEnhanced/Ratings` may ask for.
pub const RATINGS_AT_ONCE: usize = 100;

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct RatingsDto {
    items: Vec<ItemRatingsDto>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct ItemRatingsDto {
    id: String,
    ratings: Vec<RatingDto>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct RatingDto {
    source: String,
    score: f64,
    votes: Option<u32>,
    url: Option<String>,
}

impl RatingDto {
    fn into_rating(self) -> Option<Rating> {
        // Outside 0–100 isn't a score this client can show.
        let score = (self.score > 0.0 && self.score <= 100.0).then(|| self.score.round())?;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let score = score as u8;
        Some(Rating {
            source: self.source,
            score,
            votes: self.votes,
            url: self.url.filter(|url| url.starts_with("https://")),
        })
    }
}

impl Client {
    /// `GET /KoiEnhanced/Ratings`: the ratings of films and series `ids`
    /// (at most [`RATINGS_AT_ONCE`]), each as `(id, ratings)`. Items
    /// without ratings, or that aren't films or series, are left out.
    ///
    /// # Errors
    /// The usual network, HTTP and decode errors.
    pub async fn koi_enhanced_ratings(&self, ids: &[String]) -> Result<Vec<(String, Vec<Rating>)>> {
        let joined = ids.join(",");
        let response = self
            .request_with_query(Method::GET, "/KoiEnhanced/Ratings", &[("ids", &joined)])
            .send()
            .await?;
        let dto: RatingsDto = read_json(response).await?;
        Ok(dto
            .items
            .into_iter()
            .map(|item| {
                let ratings = item
                    .ratings
                    .into_iter()
                    .filter_map(RatingDto::into_rating)
                    .collect();
                (item.id, ratings)
            })
            .collect())
    }

    /// `GET /KoiEnhanced/Info`: `Ok(None)` when the plugin is not installed
    /// (`404`), else its version and features.
    ///
    /// # Errors
    /// The usual network, HTTP and decode errors, for anything but `404`.
    pub async fn koi_enhanced(&self) -> Result<Option<Info>> {
        let response = self
            .request(Method::GET, "/KoiEnhanced/Info")
            .send()
            .await?;
        if response.status() == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        let dto: InfoDto = read_json(response).await?;
        Ok(Some(dto.into()))
    }
}
