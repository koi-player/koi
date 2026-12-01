//! Playback reporting (docs/04 §4.5 step 4): what this device is playing,
//! where, and whether paused — `POST /Sessions/Playing` once at the start,
//! `…/Progress` as it goes, `…/Stopped` at the end. It keeps resume points
//! and Continue watching right, shows the film on the server's dashboard,
//! and lets the Koi server plugin tell who in a watch-together group is
//! still watching (ADR-0011).

use reqwest::Method;
use serde_json::{Value, json};

use crate::client::{Client, check};
use crate::error::Result;

/// 100-ns ticks per millisecond (Jellyfin's unit for positions).
const TICKS_PER_MS: i64 = 10_000;

/// What is playing, as reported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayState {
    pub item_id: String,
    /// The file played (an item's only one: its own id).
    pub media_source_id: String,
    pub position_ms: i64,
    /// How long the file is; 0 if not known yet. Not sent: the client
    /// decides from it when something is watched.
    pub duration_ms: i64,
    pub paused: bool,
    pub muted: bool,
    /// 0–100.
    pub volume: i32,
    /// The server's numbers of the audio and subtitle streams playing; none
    /// for subtitles off (or not known).
    pub audio_index: Option<i32>,
    pub subtitle_index: Option<i32>,
    /// One value for one playback, from start to stop, so the server can
    /// tell the reports of one viewing from another's.
    pub play_session_id: String,
    /// The server is transcoding it for Koi (rather than Koi playing the
    /// file as it is).
    pub transcoding: bool,
}

/// Why a progress report is sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgressEvent {
    TimeUpdate,
    Pause,
    Unpause,
}

impl ProgressEvent {
    fn name(self) -> &'static str {
        match self {
            Self::TimeUpdate => "TimeUpdate",
            Self::Pause => "Pause",
            Self::Unpause => "Unpause",
        }
    }
}

impl PlayState {
    fn body(&self) -> Value {
        let mut body = json!({
            "ItemId": self.item_id,
            "MediaSourceId": self.media_source_id,
            "PlaySessionId": self.play_session_id,
            "PositionTicks": self.position_ms.max(0) * TICKS_PER_MS,
            "IsPaused": self.paused,
            "IsMuted": self.muted,
            "VolumeLevel": self.volume,
            "PlayMethod": if self.transcoding { "Transcode" } else { "DirectPlay" },
            "CanSeek": true,
            "RepeatMode": "RepeatNone",
            "PlaybackOrder": "Default",
            "NowPlayingQueue": [
                { "Id": self.item_id, "PlaylistItemId": "koi-0" }
            ],
        });
        if let Some(index) = self.audio_index {
            body["AudioStreamIndex"] = json!(index);
        }
        // `-1` is how the server says "no subtitles".
        body["SubtitleStreamIndex"] = json!(self.subtitle_index.unwrap_or(-1));
        body
    }
}

impl Client {
    /// `POST /Sessions/Playing` — playback of `state.item_id` started.
    ///
    /// # Errors
    /// [`crate::Error::Network`] if unreachable, [`crate::Error::Http`] if
    /// refused.
    pub async fn report_playing(&self, state: &PlayState) -> Result<()> {
        self.post_playstate("/Sessions/Playing", state.body()).await
    }

    /// `POST /Sessions/Playing/Progress` — where it is now, and why it is
    /// said.
    ///
    /// # Errors
    /// As [`Client::report_playing`].
    pub async fn report_progress(&self, state: &PlayState, event: ProgressEvent) -> Result<()> {
        let mut body = state.body();
        body["EventName"] = json!(event.name());
        self.post_playstate("/Sessions/Playing/Progress", body)
            .await
    }

    /// `POST /Sessions/Playing/Stopped` — it stopped here, which is the
    /// resume point.
    ///
    /// # Errors
    /// As [`Client::report_playing`].
    pub async fn report_stopped(&self, state: &PlayState) -> Result<()> {
        let body = json!({
            "ItemId": state.item_id,
            "MediaSourceId": state.media_source_id,
            "PlaySessionId": state.play_session_id,
            "PositionTicks": state.position_ms.max(0) * TICKS_PER_MS,
        });
        self.post_playstate("/Sessions/Playing/Stopped", body).await
    }

    async fn post_playstate(&self, path: &str, body: Value) -> Result<()> {
        check(self.request(Method::POST, path).json(&body).send().await?).await?;
        Ok(())
    }
}
