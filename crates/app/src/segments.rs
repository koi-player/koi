//! The parts of a video that can be skipped — intro, recap, credits,
//! preview, commercials (features/0017). They come from Jellyfin's own
//! media segments (`GET /MediaSegments/{id}`), whichever provider found them:
//! Intro Skipper writes its detections there, and its own routes are for
//! administrators only, so a player reads them here.
//!
//! This module only decides: which segment the playhead is in, what its
//! button says, and whether to skip it on its own. The player draws the
//! button and the app does the seeking.

use api::{MediaSegmentDto, SegmentKind};
use serde::{Deserialize, Serialize};

const TICKS_PER_SECOND: f64 = 10_000_000.0;
/// A segment this close to its end is over: its button goes, and a skip
/// that would land a moment later is not worth making.
const NEARLY_OVER: f64 = 1.0;
/// A segment shorter than this is not offered (a provider's stray mark).
const SHORTEST: f64 = 3.0;
/// Credits ending this close to the end of the video run to the end: "Next
/// episode" rather than "Skip credits" (after them there is nothing).
const RUNS_TO_END: f64 = 15.0;
/// With no credits marked, "Next episode" shows this long before the end.
const LAST_SECONDS: f64 = 30.0;

/// What the player does when a segment begins (a setting).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum SkipMode {
    /// Shows a button to skip it.
    #[default]
    Ask,
    /// Skips it on its own — once: going back into it plays it.
    Auto,
    /// Neither.
    Off,
}

/// A part of a video, in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Segment {
    pub(crate) kind: SegmentKind,
    pub(crate) start: f64,
    pub(crate) end: f64,
}

/// What the button over the video offers now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Offer {
    /// Skip to `to` (the segment's end).
    Skip { kind: SegmentKind, to: f64 },
    /// Play the next episode.
    Next,
}

impl Offer {
    /// The button's words.
    pub(crate) fn words(self) -> &'static str {
        match self {
            Self::Next => "Next episode",
            Self::Skip { kind, .. } => match kind {
                SegmentKind::Intro => "Skip intro",
                SegmentKind::Recap => "Skip recap",
                SegmentKind::Outro => "Skip credits",
                SegmentKind::Preview => "Skip preview",
                SegmentKind::Commercial => "Skip ad",
                SegmentKind::Unknown => "Skip",
            },
        }
    }
}

/// The segments worth skipping, in order, in seconds.
pub(crate) fn from_dtos(dtos: &[MediaSegmentDto]) -> Vec<Segment> {
    #[allow(
        clippy::cast_precision_loss,
        reason = "ticks of a video fit f64 exactly"
    )]
    let seconds = |ticks: i64| ticks as f64 / TICKS_PER_SECOND;
    let mut segments: Vec<Segment> = dtos
        .iter()
        .filter(|s| s.kind != SegmentKind::Unknown)
        .map(|s| Segment {
            kind: s.kind,
            start: seconds(s.start_ticks),
            end: seconds(s.end_ticks),
        })
        .filter(|s| s.end - s.start >= SHORTEST)
        .collect();
    segments.sort_by(|a, b| a.start.total_cmp(&b.start));
    segments
}

/// The segment playing at `position`, until just before its end.
pub(crate) fn at(segments: &[Segment], position: f64) -> Option<Segment> {
    segments
        .iter()
        .copied()
        .find(|s| s.start <= position && position < s.end - NEARLY_OVER)
}

/// What to offer at `position` of a video `duration` long: skipping the
/// segment playing — or, with an episode after this one (`next`), "Next
/// episode" in credits that run to the end, or near the end when no credits
/// are marked.
pub(crate) fn offer(
    segments: &[Segment],
    position: f64,
    duration: f64,
    next: bool,
) -> Option<Offer> {
    if let Some(segment) = at(segments, position) {
        let to_end = duration > 0.0 && segment.end >= duration - RUNS_TO_END;
        if segment.kind == SegmentKind::Outro && to_end && next {
            return Some(Offer::Next);
        }
        return Some(Offer::Skip {
            kind: segment.kind,
            to: segment.end,
        });
    }
    let credits_marked = segments.iter().any(|s| s.kind == SegmentKind::Outro);
    (next && !credits_marked && duration > LAST_SECONDS && position >= duration - LAST_SECONDS)
        .then_some(Offer::Next)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dto(kind: SegmentKind, start: f64, end: f64) -> MediaSegmentDto {
        #[allow(clippy::cast_possible_truncation, reason = "test seconds")]
        let ticks = |s: f64| (s * TICKS_PER_SECOND) as i64;
        MediaSegmentDto::new(kind, ticks(start), ticks(end))
    }

    /// An episode as Intro Skipper marks one: an intro, and credits to the
    /// end — plus a stray two-second mark, which is not offered.
    #[test]
    fn it_offers_the_right_thing_at_each_moment() {
        let segments = from_dtos(&[
            dto(SegmentKind::Outro, 1250.0, 1320.0),
            dto(SegmentKind::Intro, 60.0, 150.0),
            dto(SegmentKind::Recap, 500.0, 502.0),
        ]);
        assert_eq!(segments.len(), 2, "the stray mark is dropped");
        let at = |position, next| offer(&segments, position, 1320.0, next);

        assert_eq!(at(30.0, true), None, "before the intro");
        assert_eq!(
            at(61.0, true),
            Some(Offer::Skip {
                kind: SegmentKind::Intro,
                to: 150.0
            })
        );
        assert_eq!(at(149.5, true), None, "the intro is all but over");
        assert_eq!(at(1260.0, true), Some(Offer::Next), "credits to the end");
        assert_eq!(
            at(1260.0, false).map(Offer::words),
            Some("Skip credits"),
            "the last episode: nothing next"
        );
    }

    #[test]
    fn with_no_credits_marked_next_comes_near_the_end() {
        let none: Vec<Segment> = Vec::new();
        assert_eq!(offer(&none, 1000.0, 1320.0, true), None);
        assert_eq!(offer(&none, 1300.0, 1320.0, true), Some(Offer::Next));
        assert_eq!(offer(&none, 1300.0, 1320.0, false), None);
    }
}
