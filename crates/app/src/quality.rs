//! Picture quality (features/0009): a resolution, then how good it should
//! look at that resolution (Low, Medium, High), never a bare bit rate.
//! **Original** plays the file as it is; **Auto** picks from the measured
//! speed of the connection to the server; a fixed choice asks the server to
//! transcode to that resolution at that tier's rate.
//!
//! Pure: what is offered for a file, what a choice means in bits per
//! second, what Auto picks. The player and the server calls are elsewhere.

use serde::{Deserialize, Serialize};

/// A resolution that can be asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub(crate) enum Resolution {
    P480,
    P720,
    P1080,
    P2160,
}

impl Resolution {
    /// Highest first, the order the menu shows them.
    pub(crate) const ALL: [Self; 4] = [Self::P2160, Self::P1080, Self::P720, Self::P480];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::P480 => "480p",
            Self::P720 => "720p",
            Self::P1080 => "1080p",
            Self::P2160 => "4K",
        }
    }

    /// The tallest the picture may be, and the widest, for the server.
    pub(crate) fn limits(self) -> (i32, i32) {
        match self {
            Self::P480 => (480, 854),
            Self::P720 => (720, 1280),
            Self::P1080 => (1080, 1920),
            Self::P2160 => (2160, 3840),
        }
    }

    /// The rate of the middle tier, bits per second, as H.264.
    fn base(self) -> i64 {
        match self {
            Self::P480 => 1_500_000,
            Self::P720 => 4_000_000,
            Self::P1080 => 8_000_000,
            Self::P2160 => 20_000_000,
        }
    }

    /// The resolution a source of `width` × `height` is, as the player's
    /// badges say it (`tracks::resolution`).
    pub(crate) fn of_source(width: i32, height: i32) -> Self {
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
pub(crate) enum Tier {
    Low,
    Medium,
    High,
}

impl Tier {
    pub(crate) const ALL: [Self; 3] = [Self::Low, Self::Medium, Self::High];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
        }
    }

    /// Each step is about 1.6 times the one before: close to the least
    /// difference people can see.
    fn factor(self) -> f64 {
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
pub(crate) enum Quality {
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

/// What the server is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Target {
    pub(crate) resolution: Resolution,
    pub(crate) tier: Tier,
}

impl Target {
    /// Bits per second to ask for.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "a rate of a few tens of millions"
    )]
    pub(crate) fn bitrate(self) -> i64 {
        if self.resolution == Resolution::P480 {
            return self.resolution.base();
        }
        (self.resolution.base() as f64 * self.tier.factor()).round() as i64
    }

    /// "1080p Medium"; "480p".
    pub(crate) fn name(self) -> String {
        if self.resolution == Resolution::P480 {
            self.resolution.name().to_owned()
        } else {
            format!("{} {}", self.resolution.name(), self.tier.name())
        }
    }
}

/// What a file is, for what can be offered of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Source {
    pub(crate) resolution: Resolution,
    /// The file's bit rate, if the server said.
    pub(crate) bitrate: Option<i64>,
}

/// Why a choice is not offered for a file, so the menu can show it dimmed
/// with a reason rather than leave a gap in its row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Missing {
    /// Above the file's own resolution: the server never upscales.
    Above,
    /// 480p comes in one size, [`Tier::Medium`].
    OneSize,
    /// At or above the file's bit rate: it would look no better than the
    /// original, which Original plays as it is.
    NoSmaller,
}

/// Why `target` is not offered for `source`; `None` when it is.
pub(crate) fn missing(source: Source, target: Target) -> Option<Missing> {
    if target.resolution > source.resolution {
        Some(Missing::Above)
    } else if target.resolution == Resolution::P480 && target.tier != Tier::Medium {
        Some(Missing::OneSize)
    } else if source.bitrate.is_some_and(|bits| target.bitrate() >= bits) {
        Some(Missing::NoSmaller)
    } else {
        None
    }
}

/// Every choice that makes sense for `source`: resolutions up to its own
/// (never upscaled), and for each the tiers below its bit rate (a tier as
/// big as the original would look no better; Original covers that).
pub(crate) fn offered(source: Source) -> Vec<Target> {
    Resolution::ALL
        .into_iter()
        .flat_map(|resolution| Tier::ALL.map(|tier| Target { resolution, tier }))
        .filter(|target| missing(source, *target).is_none())
        .collect()
}

/// The share of the measured speed that is used: the line is rarely as
/// fast for the whole film as it was for a few seconds.
const SAFE_SHARE: f64 = 0.7;

/// What Auto picks for `source` on a line measured at `measured` bits per
/// second: `None` for the original when the line carries it, else the
/// best offered choice that fits, else the smallest there is.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
pub(crate) fn auto(source: Source, measured: i64) -> Option<Target> {
    let room = (measured as f64 * SAFE_SHARE) as i64;
    // The original, if it fits: no need to transcode at all.
    if source.bitrate.is_some_and(|bits| bits <= room) {
        return None;
    }
    let options = offered(source);
    let best = options
        .iter()
        .copied()
        .filter(|target| target.bitrate() <= room)
        .max_by_key(|target| target.bitrate());
    best.or_else(|| options.into_iter().min_by_key(|target| target.bitrate()))
}

/// What a choice means for `source`, given the measured speed (bits per
/// second, if it was measured): `None` plays the original.
pub(crate) fn target_for(
    quality: Quality,
    source: Source,
    measured: Option<i64>,
) -> Option<Target> {
    match quality {
        Quality::Original => None,
        Quality::Auto => measured.and_then(|speed| auto(source, speed)),
        Quality::Fixed(resolution, tier) => {
            let wanted = Target { resolution, tier };
            // A choice made for another film that this one cannot give (a
            // 4K choice for a 720p file): the closest it can.
            if offered(source).contains(&wanted) {
                Some(wanted)
            } else {
                offered(source)
                    .into_iter()
                    .filter(|target| target.resolution <= resolution)
                    .max_by_key(|target| (target.resolution, target.tier as u8))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MBPS: i64 = 1_000_000;

    fn source(resolution: Resolution, mbps: i64) -> Source {
        Source {
            resolution,
            bitrate: Some(mbps * MBPS),
        }
    }

    #[test]
    fn nothing_is_offered_above_the_source_or_as_big_as_it() {
        // A 1080p file of 10 Mbps: no 4K, and High (12.8) is bigger than it.
        let offered = offered(source(Resolution::P1080, 10));
        assert!(offered.iter().all(|t| t.resolution <= Resolution::P1080));
        assert!(!offered.contains(&Target {
            resolution: Resolution::P1080,
            tier: Tier::High
        }));
        assert!(offered.contains(&Target {
            resolution: Resolution::P1080,
            tier: Tier::Medium
        }));
        // 480p is one option.
        assert_eq!(
            offered
                .iter()
                .filter(|t| t.resolution == Resolution::P480)
                .count(),
            1
        );
        // A 4K web release at 18 Mbps loses 4K Medium (20) and High (32).
        let web = super::offered(source(Resolution::P2160, 18));
        assert!(web.contains(&Target {
            resolution: Resolution::P2160,
            tier: Tier::Low
        }));
        assert!(!web.contains(&Target {
            resolution: Resolution::P2160,
            tier: Tier::Medium
        }));
    }

    #[test]
    fn what_is_not_offered_says_why() {
        // A 1080p file of 10 Mbps.
        let film = source(Resolution::P1080, 10);
        let at = |resolution, tier| missing(film, Target { resolution, tier });
        assert_eq!(at(Resolution::P2160, Tier::Low), Some(Missing::Above));
        assert_eq!(at(Resolution::P1080, Tier::High), Some(Missing::NoSmaller));
        assert_eq!(at(Resolution::P480, Tier::High), Some(Missing::OneSize));
        assert_eq!(at(Resolution::P1080, Tier::Medium), None);
        // The reasons and the offers never disagree.
        for resolution in Resolution::ALL {
            for tier in Tier::ALL {
                let target = Target { resolution, tier };
                assert_eq!(
                    offered(film).contains(&target),
                    missing(film, target).is_none()
                );
            }
        }
    }

    #[test]
    fn the_tiers_are_a_step_of_about_one_and_a_half_apart() {
        let at = |tier| {
            Target {
                resolution: Resolution::P1080,
                tier,
            }
            .bitrate()
        };
        assert_eq!(at(Tier::Low), 4_800_000);
        assert_eq!(at(Tier::Medium), 8_000_000);
        assert_eq!(at(Tier::High), 12_800_000);
    }

    #[test]
    fn auto_keeps_the_original_when_the_line_carries_it_and_steps_down_when_not() {
        let film = source(Resolution::P2160, 40);
        // A fast line: the file as it is.
        assert_eq!(auto(film, 200 * MBPS), None);
        // 30 Mbps measured: 21 usable. 4K Medium (20) is the best that fits.
        assert_eq!(
            auto(film, 30 * MBPS),
            Some(Target {
                resolution: Resolution::P2160,
                tier: Tier::Medium
            })
        );
        // 5 Mbps measured: 3.5 usable. 720p Low (2.4) is the best that fits.
        assert_eq!(
            auto(film, 5 * MBPS),
            Some(Target {
                resolution: Resolution::P720,
                tier: Tier::Low
            })
        );
        // A line slower than anything: the smallest there is.
        assert_eq!(
            auto(film, MBPS),
            Some(Target {
                resolution: Resolution::P480,
                tier: Tier::Medium
            })
        );
    }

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

    #[test]
    fn a_choice_the_file_cannot_give_becomes_the_closest_it_can() {
        let small = source(Resolution::P720, 6);
        let asked = Quality::Fixed(Resolution::P2160, Tier::High);
        let got = target_for(asked, small, None);
        assert_eq!(got.map(|t| t.resolution), Some(Resolution::P720));
        // Original and an unmeasured Auto play the file as it is.
        assert_eq!(target_for(Quality::Original, small, None), None);
        assert_eq!(target_for(Quality::Auto, small, None), None);
    }
}
