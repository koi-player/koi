//! Tells the server what this window plays: started, where it is every ten
//! seconds and at once on a pause, a play or a jump, and stopped — the stop
//! being where it resumes from next time. The server shows it on its
//! dashboard and in Continue watching, and the Koi server plugin tells a
//! watch-together group from it who is still watching.
//!
//! [`Tracker`] decides, from what the player shows each frame, what to
//! report: pure and quick, on the UI thread. [`Sender`] sends the reports,
//! in order, from one task on the runtime, so the UI thread never waits on
//! the network.

use api::playstate::{PlayState, ProgressEvent};
use tokio::sync::mpsc;

/// Whether this build tells the server anything about what it plays. A dev
/// build signs in to real accounts (it runs on a copy of the installed
/// Koi's settings), so a report from it would move someone's resume points,
/// Continue watching and watched marks while a half-built change is tried.
pub(crate) const REPORTS: bool = crate::config::OFFICIAL;

/// A progress report at least this often while playing.
const EVERY_MS: i64 = 10_000;
/// Further than this from where it should be: a jump, reported at once.
const JUMP_MS: i64 = 3_000;

/// From how far in a stopped video counts as watched, in percent: what
/// Jellyfin's own clients use.
const WATCHED_FROM_PERCENT: i64 = 90;

/// Whether `state`, stopped, was watched to (nearly) the end.
pub(crate) fn watched_to_the_end(state: &PlayState) -> bool {
    state.duration_ms > 0 && state.position_ms * 100 >= state.duration_ms * WATCHED_FROM_PERCENT
}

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

/// `state` with the id of its playback (one value from start to stop): the
/// one the server gave a transcode, else the one in use for this film as it
/// is played, else a new one — also when the film goes from a transcode to
/// the original or back, which is a new stream to the server.
fn in_session(mut state: PlayState, before: Option<&PlayState>) -> PlayState {
    if state.play_session_id.is_empty() {
        state.play_session_id = match before {
            Some(before)
                if before.transcoding == state.transcoding && before.item_id == state.item_id =>
            {
                before.play_session_id.clone()
            }
            _ => uuid::Uuid::new_v4().simple().to_string(),
        };
    }
    state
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
                let state = in_session(state, None);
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
                let state = in_session(state, None);
                out.push(Report::Started(state.clone()));
                self.current = Some(Current {
                    state,
                    seen_at: now,
                    reported_at: now,
                });
            }
            (Some(current), Some(state)) => {
                let state = in_session(state, Some(&current.state));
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
                } else if state.play_session_id != current.state.play_session_id
                    || state.audio_index != current.state.audio_index
                    || state.subtitle_index != current.state.subtitle_index
                    || (state.position_ms - expected).abs() > JUMP_MS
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

/// What the sending task is told.
#[allow(
    clippy::large_enum_variant,
    reason = "a handful in flight at a time: boxing would only add a step"
)]
enum Message {
    Report(api::Client, Report),
    /// Everything before this has been sent: say so.
    Flush(std::sync::mpsc::Sender<()>),
}

/// Sends reports, in order, from one task.
#[derive(Debug, Clone)]
pub(crate) struct Sender(mpsc::UnboundedSender<Message>);

impl std::fmt::Debug for Message {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Message")
    }
}

impl Sender {
    pub(crate) fn start(runtime: &tokio::runtime::Handle) -> Self {
        let (tx, mut rx) = mpsc::unbounded_channel::<Message>();
        drop(runtime.spawn(async move {
            while let Some(message) = rx.recv().await {
                let (client, report) = match message {
                    Message::Report(client, report) => (client, report),
                    Message::Flush(done) => {
                        let _ = done.send(());
                        continue;
                    }
                };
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
        if !REPORTS {
            return;
        }
        // Closed only as the app ends.
        let _ = self.0.send(Message::Report(client, report));
    }

    /// Waits, for at most `limit`, until everything sent so far has gone
    /// to the server. For the end of the program only, where the last
    /// report (the stop) would otherwise die with the runtime: the server
    /// went on showing the film as playing long after the window closed.
    pub(crate) fn flush(&self, limit: std::time::Duration) {
        let (done, wait) = std::sync::mpsc::channel();
        if self.0.send(Message::Flush(done)).is_ok() {
            let _ = wait.recv_timeout(limit);
        }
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
            duration_ms: 0,
            paused,
            muted: false,
            volume: 100,
            audio_index: None,
            subtitle_index: None,
            play_session_id: String::new(),
            transcoding: false,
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
