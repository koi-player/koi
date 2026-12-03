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

/// The credits segment `position` is in, right up to its end — unlike
/// [`at`], which lets go of a segment a moment early so a skip doesn't
/// land back in it. The credits view and "Next episode" must hold through
/// the last seconds, or a jump to the very end found neither.
pub(crate) fn credits_running(segments: &[Segment], position: f64) -> Option<Segment> {
    segments
        .iter()
        .copied()
        .find(|s| s.kind == SegmentKind::Outro && s.start <= position && position <= s.end)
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
    // The last moments of credits that run to the end: `at` has let go,
    // but the next episode is still what is wanted.
    if next
        && duration > 0.0
        && credits_running(segments, position).is_some_and(|s| s.end >= duration - RUNS_TO_END)
    {
        return Some(Offer::Next);
    }
    let credits_marked = segments.iter().any(|s| s.kind == SegmentKind::Outro);
    (next && !credits_marked && duration > LAST_SECONDS && position >= duration - LAST_SECONDS)
        .then_some(Offer::Next)
}

/// The segment beginning within `within` seconds after `position` that
/// will be offered as a skip when it begins (not credits that become "Next
/// episode"), with that offer.
pub(crate) fn coming(
    segments: &[Segment],
    position: f64,
    duration: f64,
    next: bool,
    within: f64,
) -> Option<(Segment, Offer)> {
    let segment = segments
        .iter()
        .copied()
        .find(|s| position < s.start && s.start <= position + within)?;
    let offer = offer(segments, segment.start, duration, next)?;
    matches!(offer, Offer::Skip { .. }).then_some((segment, offer))
}

/// The longest a last chapter can be and still be the credits, in seconds.
const CREDITS_CHAPTER_MOST: f64 = 600.0;

/// What a credits chapter is called, in part (lower case): "End Credits",
/// "End titles", "Closing credits", "Credits", "Outro", "Ending".
const CREDITS_WORDS: [&str; 6] = [
    "credit",
    "end title",
    "closing",
    "outro",
    "ending",
    "epilogue credits",
];

/// A guess from a last chapter with no name to go on: it is at most this
/// share of the file, at least this long (seconds), and the file has at
/// least this many chapters.
const CREDITS_GUESS_SHARE: f64 = 0.08;
const CREDITS_GUESS_LEAST: f64 = 45.0;
const CREDITS_GUESS_CHAPTERS: usize = 3;

/// Where the credits start, from the chapters, when the server marked none
/// ("End titles" wasn't seen): the last chapter, if it
/// lasts at most ten minutes of a `duration` (seconds) long file and is
/// named like credits — or, named only "Chapter 12" or a time, short enough
/// for a guess (sometimes it's just the chapter name, so bet it).
/// `(start, name)` per chapter, in order.
pub(crate) fn credits_from_chapters<'a>(
    chapters: impl IntoIterator<Item = (f64, &'a str)>,
    duration: f64,
) -> Option<f64> {
    let chapters: Vec<(f64, &str)> = chapters.into_iter().collect();
    let &(start, name) = chapters.last()?;
    let length = duration - start;
    if duration <= 0.0 || length <= 0.0 || length > CREDITS_CHAPTER_MOST {
        return None;
    }
    let name = name.trim().to_lowercase();
    let named = CREDITS_WORDS.iter().any(|word| name.contains(word)) || name == "ed";
    let guess = unnamed(&name)
        && chapters.len() >= CREDITS_GUESS_CHAPTERS
        && length >= CREDITS_GUESS_LEAST
        && length <= duration * CREDITS_GUESS_SHARE;
    (named || guess).then_some(start)
}

/// A chapter name that says nothing: empty, a number, a time, or "Chapter
/// 12" / "Scene 12" (and the same in a few languages).
fn unnamed(name: &str) -> bool {
    const WORDS: [&str; 7] = [
        "chapter",
        "scene",
        "hoofdstuk",
        "chapitre",
        "kapitel",
        "capitulo",
        "capítulo",
    ];
    let rest = WORDS
        .iter()
        .find_map(|word| name.strip_prefix(word))
        .unwrap_or(name);
    rest.chars()
        .all(|c| c.is_ascii_digit() || c.is_whitespace() || matches!(c, ':' | '.' | '#' | '-'))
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
        // A jump to the last seconds: `at` has let go of the credits, but
        // the next episode (and the credits view) still hold.
        assert_eq!(at(1318.0, true), Some(Offer::Next), "the very end");
        assert!(credits_running(&segments, 1319.9).is_some());
        assert_eq!(
            at(1260.0, false).map(Offer::words),
            Some("Skip credits"),
            "the last episode: nothing next"
        );

        // What is coming, for Automatic's heads-up before a skip: the
        // intro, but not credits that become "Next episode".
        let soon = |position, next| coming(&segments, position, 1320.0, next, 5.0);
        assert_eq!(soon(54.0, true), None, "too early");
        assert_eq!(soon(56.0, true).map(|(s, _)| s.start), Some(60.0));
        assert_eq!(soon(61.0, true), None, "already begun");
        assert_eq!(soon(1246.0, true), None, "credits to the end: Next episode");
        assert_eq!(soon(1246.0, false).map(|(s, _)| s.start), Some(1250.0));
    }

    /// The last chapter is the credits when it is named so and short, or
    /// named only by number and short enough to guess; a long one, or one
    /// with a real name, is not.
    #[test]
    fn the_last_chapter_is_the_credits_when_named_so_or_short_enough_to_guess() {
        let film = 7200.0;
        let chapters =
            |last: (f64, &'static str)| vec![(0.0, "Opening"), (3000.0, "The Middle"), last];
        assert_eq!(
            credits_from_chapters(chapters((6900.0, "End titles")), film),
            Some(6900.0)
        );
        assert_eq!(
            credits_from_chapters(chapters((6800.0, "End Credits")), film),
            Some(6800.0)
        );
        assert_eq!(
            credits_from_chapters(chapters((6000.0, "End Credits")), film),
            None,
            "20 minutes"
        );
        assert_eq!(
            credits_from_chapters(chapters((6900.0, "Chapter 12")), film),
            Some(6900.0),
            "no name to go on, and short: a guess"
        );
        assert_eq!(
            credits_from_chapters(chapters((6900.0, "The Farewell")), film),
            None,
            "named otherwise"
        );
        assert_eq!(
            credits_from_chapters(chapters((6500.0, "Chapter 12")), film),
            None,
            "too long a share for a guess"
        );
        assert_eq!(credits_from_chapters(Vec::new(), film), None);
    }
}
