//! Tells the server what this window plays (docs/04 §4.5 step 4, docs/05
//! §5.4): started, where it is every ten seconds and at once on a pause, a
//! play or a jump, and stopped — the stop being where it resumes from next
//! time. The server shows it on its dashboard and in Continue watching, and
//! the Koi server plugin tells a watch-together group from it who is still
//! watching (ADR-0011; owner, 2026-11-29).
//!
//! [`Tracker`] decides, from what the player shows each frame, what to
//! report: pure and quick, on the UI thread. [`Sender`] sends the reports,
//! in order, from one task on the runtime (ADR-0006: the UI thread never
//! waits on the network).

use api::playstate::{PlayState, ProgressEvent};
use tokio::sync::mpsc;

/// A progress report at least this often while playing.
const EVERY_MS: i64 = 10_000;
/// Further than this from where it should be: a jump, reported at once.
const JUMP_MS: i64 = 3_000;

/// What to tell the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Report {
    Started(PlayState),
    Progress(PlayState, ProgressEvent),
    Stopped(PlayState),
}

#[derive(Debug, Clone)]
struct Current {
    /// As last seen.
    state: PlayState,
    seen_at: i64,
    reported_at: i64,
}

/// What has been reported, and what to report next.
#[derive(Debug, Default)]
pub(crate) struct Tracker {
    current: Option<Current>,
}

impl Tracker {
    /// The player as seen at `now` (ms): what it plays, if anything. The
    /// reports it calls for.
    pub(crate) fn step(&mut self, now: i64, seen: Option<PlayState>) -> Vec<Report> {
        let mut out = Vec::new();
        match (self.current.take(), seen) {
            (None, None) => {}
            (None, Some(state)) => {
                out.push(Report::Started(state.clone()));
                self.current = Some(Current {
                    state,
                    seen_at: now,
                    reported_at: now,
                });
            }
            (Some(current), None) => out.push(Report::Stopped(current.state)),
            (Some(current), Some(state)) if current.state.item_id != state.item_id => {
                out.push(Report::Stopped(current.state));
                out.push(Report::Started(state.clone()));
                self.current = Some(Current {
                    state,
                    seen_at: now,
                    reported_at: now,
                });
            }
            (Some(current), Some(state)) => {
                let expected = if current.state.paused {
                    current.state.position_ms
                } else {
                    current.state.position_ms + (now - current.seen_at).max(0)
                };
                let event = if state.paused != current.state.paused {
                    Some(if state.paused {
                        ProgressEvent::Pause
                    } else {
                        ProgressEvent::Unpause
                    })
                } else if (state.position_ms - expected).abs() > JUMP_MS
                    || (!state.paused && now - current.reported_at >= EVERY_MS)
                {
                    Some(ProgressEvent::TimeUpdate)
                } else {
                    None
                };
                let reported_at = match event {
                    Some(event) => {
                        out.push(Report::Progress(state.clone(), event));
                        now
                    }
                    None => current.reported_at,
                };
                self.current = Some(Current {
                    state,
                    seen_at: now,
                    reported_at,
                });
            }
        }
        out
    }
}

/// Sends reports, in order, from one task.
#[derive(Debug, Clone)]
pub(crate) struct Sender(mpsc::UnboundedSender<(api::Client, Report)>);

impl Sender {
    pub(crate) fn start(runtime: &tokio::runtime::Handle) -> Self {
        let (tx, mut rx) = mpsc::unbounded_channel::<(api::Client, Report)>();
        drop(runtime.spawn(async move {
            while let Some((client, report)) = rx.recv().await {
                let sent = match &report {
                    Report::Started(state) => client.report_playing(state).await,
                    Report::Progress(state, event) => client.report_progress(state, *event).await,
                    Report::Stopped(state) => client.report_stopped(state).await,
                };
                if let Err(error) = sent {
                    tracing::warn!(%error, "playback: couldn't report to the server");
                }
            }
        }));
        Self(tx)
    }

    pub(crate) fn send(&self, client: api::Client, report: Report) {
        // Closed only as the app ends.
        let _ = self.0.send((client, report));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[allow(
        clippy::unnecessary_wraps,
        reason = "what the tracker takes: a film, or none"
    )]
    fn at(item: &str, position_ms: i64, paused: bool) -> Option<PlayState> {
        Some(PlayState {
            item_id: item.to_owned(),
            media_source_id: item.to_owned(),
            position_ms,
            paused,
            muted: false,
            volume: 100,
        })
    }

    fn kinds(out: &[Report]) -> Vec<&'static str> {
        out.iter()
            .map(|report| match report {
                Report::Started(_) => "start",
                Report::Progress(_, ProgressEvent::Pause) => "pause",
                Report::Progress(_, ProgressEvent::Unpause) => "unpause",
                Report::Progress(_, ProgressEvent::TimeUpdate) => "time",
                Report::Stopped(_) => "stop",
            })
            .collect()
    }

    /// Started once, every ten seconds while it plays, at once on a pause,
    /// a play or a jump, and stopped where it was left — another film is a
    /// stop and a start.
    #[test]
    fn reports_start_progress_and_stop_when_they_happen() {
        let mut tracker = Tracker::default();
        assert_eq!(tracker.step(0, None), Vec::<Report>::new());
        assert_eq!(kinds(&tracker.step(0, at("a", 0, false))), ["start"]);
        assert_eq!(
            tracker.step(5_000, at("a", 5_000, false)),
            Vec::<Report>::new()
        );
        assert_eq!(
            kinds(&tracker.step(10_000, at("a", 10_000, false))),
            ["time"]
        );
        assert_eq!(
            kinds(&tracker.step(12_000, at("a", 12_000, true))),
            ["pause"]
        );
        // Paused: nothing more, however long.
        assert_eq!(
            tracker.step(60_000, at("a", 12_000, true)),
            Vec::<Report>::new()
        );
        assert_eq!(
            kinds(&tracker.step(61_000, at("a", 12_000, false))),
            ["unpause"]
        );
        // A jump, reported at once.
        assert_eq!(
            kinds(&tracker.step(62_000, at("a", 300_000, false))),
            ["time"]
        );
        assert_eq!(
            kinds(&tracker.step(63_000, at("b", 0, false))),
            ["stop", "start"]
        );
        let out = tracker.step(64_000, None);
        assert_eq!(kinds(&out), ["stop"]);
        let Some(Report::Stopped(state)) = out.first() else {
            panic!("{out:?}");
        };
        assert_eq!((state.item_id.as_str(), state.position_ms), ("b", 0));
    }
}
