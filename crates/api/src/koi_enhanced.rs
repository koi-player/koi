//! Koi Enhanced, the companion server plugin (its own repository,
//! `koi-enhanced-plugin`; its `docs/SPEC.md` is the one description of it).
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

impl Client {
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
