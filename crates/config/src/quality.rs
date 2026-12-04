//! The picture-quality setting (features/0009): a resolution, then how
//! good it should look at that resolution. What is offered for a file and
//! what Auto picks are the app's (`quality.rs`).

use serde::{Deserialize, Serialize};

/// A resolution that can be asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Resolution {
    P480,
    P720,
    P1080,
    P2160,
}

impl Resolution {
    /// Highest first, the order the menu shows them.
    pub const ALL: [Self; 4] = [Self::P2160, Self::P1080, Self::P720, Self::P480];

    pub fn name(self) -> &'static str {
        match self {
            Self::P480 => "480p",
            Self::P720 => "720p",
            Self::P1080 => "1080p",
            Self::P2160 => "4K",
        }
    }

    /// The tallest the picture may be, and the widest, for the server.
    pub fn limits(self) -> (i32, i32) {
        match self {
            Self::P480 => (480, 854),
            Self::P720 => (720, 1280),
            Self::P1080 => (1080, 1920),
            Self::P2160 => (2160, 3840),
        }
    }

    /// The rate of the middle tier, bits per second, as H.264.
    pub fn base(self) -> i64 {
        match self {
            Self::P480 => 1_500_000,
            Self::P720 => 4_000_000,
            Self::P1080 => 8_000_000,
            Self::P2160 => 20_000_000,
        }
    }

    /// The resolution a source of `width` × `height` is, as the player's
    /// badges say it (`tracks::resolution`).
    pub fn of_source(width: i32, height: i32) -> Self {
        if width >= 3200 || height >= 2000 {
            Self::P2160
        } else if width >= 1800 || height >= 1000 {
            Self::P1080
        } else if width >= 1200 || height >= 700 {
            Self::P720
        } else {
            Self::P480
        }
    }
}

/// How good, at a resolution. 480p has only [`Tier::Medium`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Tier {
    Low,
    Medium,
    High,
}

impl Tier {
    pub const ALL: [Self; 3] = [Self::Low, Self::Medium, Self::High];

    pub fn name(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
        }
    }

    /// Each step is about 1.6 times the one before: close to the least
    /// difference people can see.
    pub fn factor(self) -> f64 {
        match self {
            Self::Low => 0.6,
            Self::Medium => 1.0,
            Self::High => 1.6,
        }
    }
}

/// What the user chose. Kept in the config as one word: `"original"`,
/// `"auto"`, or `"1080p-medium"` (a table in the file would have to come
/// after its plain values).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub enum Quality {
    /// The file as it is. Nothing is transcoded: the default, so nothing
    /// is re-encoded unless it was asked for.
    #[default]
    Original,
    /// What the measured speed of the connection allows (the file as it is
    /// when that is enough).
    Auto,
    /// This resolution at this tier.
    Fixed(Resolution, Tier),
}

impl From<Quality> for String {
    fn from(quality: Quality) -> Self {
        match quality {
            Quality::Original => "original".to_owned(),
            Quality::Auto => "auto".to_owned(),
            Quality::Fixed(resolution, tier) => format!(
                "{}-{}",
                resolution.name().to_lowercase(),
                tier.name().to_lowercase()
            ),
        }
    }
}

impl TryFrom<String> for Quality {
    type Error = String;

    fn try_from(word: String) -> Result<Self, String> {
        match word.as_str() {
            "original" => return Ok(Self::Original),
            "auto" => return Ok(Self::Auto),
            _ => {}
        }
        let (resolution, tier) = word
            .split_once('-')
            .ok_or_else(|| format!("not a quality: {word}"))?;
        let resolution = Resolution::ALL
            .into_iter()
            .find(|r| r.name().eq_ignore_ascii_case(resolution))
            .ok_or_else(|| format!("not a resolution: {resolution}"))?;
        let tier = Tier::ALL
            .into_iter()
            .find(|t| t.name().eq_ignore_ascii_case(tier))
            .ok_or_else(|| format!("not a tier: {tier}"))?;
        Ok(Self::Fixed(resolution, tier))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quality_is_kept_as_one_word_and_read_back() {
        for quality in [
            Quality::Original,
            Quality::Auto,
            Quality::Fixed(Resolution::P2160, Tier::High),
            Quality::Fixed(Resolution::P480, Tier::Medium),
        ] {
            let word = String::from(quality);
            assert_eq!(Quality::try_from(word), Ok(quality));
        }
        assert!(Quality::try_from("loud".to_owned()).is_err());
    }
}
