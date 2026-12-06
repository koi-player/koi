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
use crate::releases::Version;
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
    /// The Koi versions it works with, as a [`Range`]'s words (`>=0.0.3`),
    /// if it says.
    pub koi: Option<String>,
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
    koi: Option<String>,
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
            koi: dto.koi.filter(|range| !range.trim().is_empty()),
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

/// Where the plugin's compatibility list is published (`compatibility.json` at
/// the root of this repository, served by koi-website): for each plugin
/// version, the Koi versions it works with. It can narrow a range after a
/// release (a Koi that turned out to break an old plugin), which a plugin
/// already installed on a server can't.
pub const COMPAT_URL: &str = "https://koi-player.app/compatibility.json";

/// The compatibility list: `{"plugins": {"0.0.1": {"koi": ">=0.0.3"}}}`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Compat {
    plugins: std::collections::BTreeMap<String, CompatEntry>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
struct CompatEntry {
    koi: String,
}

impl Compat {
    /// The Koi range the list gives plugin `version` (`0.0.1` or Jellyfin's
    /// `0.0.1.0`), if it lists it.
    pub fn koi_range(&self, version: &str) -> Option<&str> {
        let wanted = plugin_version(version)?;
        self.plugins
            .iter()
            .find(|(listed, _)| plugin_version(listed) == Some(wanted))
            .map(|(_, entry)| entry.koi.as_str())
            .filter(|range| !range.trim().is_empty())
    }
}

/// Reads the compatibility list at `url`. `Ok(None)` when there is none
/// (`404`).
///
/// # Errors
/// When it can't be fetched, or doesn't read as the list.
pub async fn compat(url: &str) -> std::result::Result<Option<Compat>, crate::releases::Error> {
    crate::releases::get_json(url).await
}

/// A plugin version as `(major, minor, patch)`: Jellyfin gives four parts
/// (`0.0.1.0`), and the fourth is left out.
pub fn plugin_version(text: &str) -> Option<(u32, u32, u32)> {
    let mut parts = text.trim().split('.').map(|part| part.parse::<u32>().ok());
    let version = (
        parts.next()??,
        parts.next()??,
        parts.next().unwrap_or(Some(0))?,
    );
    match parts.next() {
        None | Some(Some(0)) if parts.next().is_none() => Some(version),
        _ => None,
    }
}

/// A range of versions, as Cargo writes them: comparisons joined by commas,
/// all of which must hold (`>=0.0.3, <0.0.5`). A beta counts as the
/// version it leads to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Range(Vec<(Op, (u32, u32, u32))>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Op {
    Eq,
    Lt,
    Le,
    Gt,
    Ge,
}

impl Range {
    /// Reads `text`, or `None` when it isn't a range.
    pub fn parse(text: &str) -> Option<Self> {
        let mut ranges = Vec::new();
        for part in text.split(',') {
            let part = part.trim();
            let (op, rest) = [
                (">=", Op::Ge),
                ("<=", Op::Le),
                (">", Op::Gt),
                ("<", Op::Lt),
                ("=", Op::Eq),
            ]
            .into_iter()
            .find_map(|(word, op)| part.strip_prefix(word).map(|rest| (op, rest)))
            .unwrap_or((Op::Eq, part));
            let version = Version::parse(rest.trim())?;
            ranges.push((op, (version.major, version.minor, version.patch)));
        }
        (!ranges.is_empty()).then_some(Self(ranges))
    }

    /// Whether `version` is in the range.
    pub fn allows(&self, version: &Version) -> bool {
        let at = (version.major, version.minor, version.patch);
        self.0.iter().all(|&(op, bound)| match op {
            Op::Eq => at == bound,
            Op::Lt => at < bound,
            Op::Le => at <= bound,
            Op::Gt => at > bound,
            Op::Ge => at >= bound,
        })
    }

    /// The range in words, for Settings: "0.0.3 and newer", "0.0.3 to
    /// 0.0.4". `None` when it is not one of those shapes.
    pub fn words(&self) -> Option<String> {
        let show = |(a, b, c): (u32, u32, u32)| format!("{a}.{b}.{c}");
        match self.0.as_slice() {
            [(Op::Ge, from)] => Some(format!("{} and newer", show(*from))),
            [(Op::Eq, only)] => Some(show(*only)),
            [(Op::Ge, from), (Op::Lt, below)] | [(Op::Lt, below), (Op::Ge, from)] => Some(format!(
                "{} up to (not including) {}",
                show(*from),
                show(*below)
            )),
            [(Op::Ge, from), (Op::Le, to)] | [(Op::Le, to), (Op::Ge, from)] => {
                Some(format!("{} to {}", show(*from), show(*to)))
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(text: &str) -> Version {
        Version::parse(text).unwrap_or_else(|| panic!("{text}"))
    }

    #[test]
    fn ranges_hold_every_comparison_and_betas_count_as_their_version() {
        let range = Range::parse(">=0.0.3, <0.0.5").expect("a range");
        assert!(!range.allows(&v("0.0.2")));
        assert!(range.allows(&v("0.0.3")));
        assert!(range.allows(&v("0.0.3-712364f")));
        assert!(range.allows(&v("0.0.4")));
        assert!(!range.allows(&v("0.0.5")));
        assert_eq!(
            range.words().as_deref(),
            Some("0.0.3 up to (not including) 0.0.5")
        );
        assert_eq!(
            Range::parse(">=0.0.3").and_then(|r| r.words()).as_deref(),
            Some("0.0.3 and newer")
        );
        assert!(Range::parse("").is_none());
        assert!(Range::parse("soon").is_none());
    }

    #[test]
    fn plugin_versions_drop_jellyfins_fourth_part() {
        assert_eq!(plugin_version("0.0.1.0"), Some((0, 0, 1)));
        assert_eq!(plugin_version("0.0.1"), Some((0, 0, 1)));
        assert_eq!(plugin_version("0.0.1.7"), None);
        assert_eq!(plugin_version("x"), None);
        let compat: Compat =
            serde_json::from_str(r#"{"plugins": {"0.0.1": {"koi": ">=0.0.3"}}, "more": 1}"#)
                .expect("the list");
        assert_eq!(compat.koi_range("0.0.1.0"), Some(">=0.0.3"));
        assert_eq!(compat.koi_range("0.0.2.0"), None);
    }
}
