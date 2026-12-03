//! Remote control, both ways (features/0030).
//!
//! **Koi as the one being controlled** (a cast target): other sessions, the
//! server's dashboard or a phone, send the session `Play`, `Playstate` and
//! `GeneralCommand` over the server's WebSocket. [`RemoteCommand`] is what
//! they say, read from the socket (`socket::parse`).
//!
//! **Koi controlling another**: `GET /Sessions` lists who can be driven;
//! `POST /Sessions/{id}/Playing`, `…/Playing/{command}` and `…/Command` drive
//! it ([`Client::sessions`], [`Client::session_play`],
//! [`Client::session_playstate`], [`Client::session_command`]).

use std::collections::HashMap;

use reqwest::Method;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::client::{Client, check, read_json};
use crate::error::Result;

/// 100-ns ticks per millisecond (Jellyfin's unit for positions).
const TICKS_PER_MS: i64 = 10_000;

/// What to do with the items of a `Play`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayCommand {
    /// Play them now, in place of what plays.
    PlayNow,
    /// Next, after what plays.
    PlayNext,
    /// At the end of the queue.
    PlayLast,
}

impl PlayCommand {
    fn parse(name: &str) -> Self {
        match name {
            "PlayNext" => Self::PlayNext,
            "PlayLast" => Self::PlayLast,
            _ => Self::PlayNow,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::PlayNow => "PlayNow",
            Self::PlayNext => "PlayNext",
            Self::PlayLast => "PlayLast",
        }
    }
}

/// A `Playstate` command: the transport.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaystateCommand {
    Stop,
    Pause,
    Unpause,
    NextTrack,
    PreviousTrack,
    Seek,
    Rewind,
    FastForward,
    PlayPause,
}

impl PlaystateCommand {
    fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "Stop" => Self::Stop,
            "Pause" => Self::Pause,
            "Unpause" => Self::Unpause,
            "NextTrack" => Self::NextTrack,
            "PreviousTrack" => Self::PreviousTrack,
            "Seek" => Self::Seek,
            "Rewind" => Self::Rewind,
            "FastForward" => Self::FastForward,
            "PlayPause" => Self::PlayPause,
            _ => return None,
        })
    }

    /// The name the server's route takes.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Stop => "Stop",
            Self::Pause => "Pause",
            Self::Unpause => "Unpause",
            Self::NextTrack => "NextTrack",
            Self::PreviousTrack => "PreviousTrack",
            Self::Seek => "Seek",
            Self::Rewind => "Rewind",
            Self::FastForward => "FastForward",
            Self::PlayPause => "PlayPause",
        }
    }
}

/// What another session asks of this one.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum RemoteCommand {
    /// `Play`: items to play, from `start_ms`, with these streams.
    Play {
        item_ids: Vec<String>,
        command: PlayCommand,
        start_ms: Option<i64>,
        /// The server's index of the audio and subtitle stream.
        audio: Option<i32>,
        subtitle: Option<i32>,
    },
    /// `Playstate`: pause, seek, stop, next…
    Playstate {
        command: PlaystateCommand,
        seek_ms: Option<i64>,
    },
    /// `GeneralCommand`: `SetVolume`, `Mute`, `ToggleFullscreen`,
    /// `SetAudioStreamIndex`… with its arguments (all text).
    General {
        name: String,
        arguments: HashMap<String, String>,
    },
}

impl RemoteCommand {
    pub(crate) fn parse_play(data: &Value) -> Option<Self> {
        let item_ids: Vec<String> = data["ItemIds"]
            .as_array()?
            .iter()
            .filter_map(|id| id.as_str().map(str::to_owned))
            .collect();
        if item_ids.is_empty() {
            return None;
        }
        Some(Self::Play {
            item_ids,
            command: PlayCommand::parse(data["PlayCommand"].as_str().unwrap_or("PlayNow")),
            start_ms: data["StartPositionTicks"]
                .as_i64()
                .map(|t| t / TICKS_PER_MS),
            audio: index(&data["AudioStreamIndex"]),
            subtitle: index(&data["SubtitleStreamIndex"]),
        })
    }

    pub(crate) fn parse_playstate(data: &Value) -> Option<Self> {
        Some(Self::Playstate {
            command: PlaystateCommand::parse(data["Command"].as_str()?)?,
            seek_ms: data["SeekPositionTicks"].as_i64().map(|t| t / TICKS_PER_MS),
        })
    }

    pub(crate) fn parse_general(data: &Value) -> Option<Self> {
        let mut arguments = HashMap::new();
        if let Some(map) = data["Arguments"].as_object() {
            for (key, value) in map {
                let text = value
                    .as_str()
                    .map_or_else(|| value.to_string(), str::to_owned);
                arguments.insert(key.clone(), text);
            }
        }
        Some(Self::General {
            name: data["Name"].as_str()?.to_owned(),
            arguments,
        })
    }
}

/// A stream index, if there is one (`-1` and null are none).
fn index(value: &Value) -> Option<i32> {
    value
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .filter(|n| *n >= 0)
}

/// One of the server's sessions: a device someone is signed in on.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
#[non_exhaustive]
pub struct SessionDto {
    pub id: String,
    pub device_id: String,
    pub device_name: String,
    pub client: String,
    /// Whose session it is.
    pub user_id: Option<String>,
    pub user_name: Option<String>,
    pub supports_remote_control: bool,
    /// When it was last used, in Jellyfin's UTC form.
    pub last_activity_date: Option<String>,
    pub now_playing_item: Option<SessionItem>,
    pub play_state: Option<SessionPlayState>,
}

/// What a session is playing.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
#[non_exhaustive]
pub struct SessionItem {
    pub id: String,
    pub name: String,
    pub series_name: Option<String>,
    pub run_time_ticks: Option<i64>,
}

/// Where a session is in it.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
#[non_exhaustive]
pub struct SessionPlayState {
    pub position_ticks: Option<i64>,
    pub is_paused: bool,
    pub is_muted: bool,
    pub volume_level: Option<i32>,
    pub can_seek: bool,
}

impl SessionPlayState {
    /// Where it is, in milliseconds.
    #[must_use]
    pub fn position_ms(&self) -> i64 {
        self.position_ticks.unwrap_or(0) / TICKS_PER_MS
    }
}

impl SessionItem {
    /// How long it is, in milliseconds; 0 if not said.
    #[must_use]
    pub fn length_ms(&self) -> i64 {
        self.run_time_ticks.unwrap_or(0) / TICKS_PER_MS
    }
}

impl Client {
    /// `GET /Sessions?ControllableByUserId=` — the sessions `user_id` may
    /// drive.
    ///
    /// # Errors
    /// The usual network and HTTP errors.
    pub async fn sessions(&self, user_id: &str) -> Result<Vec<SessionDto>> {
        let response = self
            .request_with_query(
                Method::GET,
                "/Sessions",
                &[("controllableByUserId", user_id)],
            )
            .send()
            .await?;
        read_json(response).await
    }

    /// `POST /Sessions/{id}/Playing` — play `item_ids` on that session, from
    /// `start_ms`.
    ///
    /// # Errors
    /// As [`Client::sessions`].
    pub async fn session_play(
        &self,
        session_id: &str,
        item_ids: &[String],
        start_ms: Option<i64>,
    ) -> Result<()> {
        let ids = item_ids.join(",");
        let start = start_ms.map(|ms| (ms.max(0) * TICKS_PER_MS).to_string());
        let mut query = vec![
            ("playCommand", PlayCommand::PlayNow.name()),
            ("itemIds", ids.as_str()),
        ];
        if let Some(start) = &start {
            query.push(("startPositionTicks", start.as_str()));
        }
        let path = format!("/Sessions/{session_id}/Playing");
        check(
            self.request_with_query(Method::POST, &path, &query)
                .send()
                .await?,
        )
        .await?;
        Ok(())
    }

    /// `POST /Sessions/{id}/Playing/{command}` — pause, seek, stop… on that
    /// session.
    ///
    /// # Errors
    /// As [`Client::sessions`].
    pub async fn session_playstate(
        &self,
        session_id: &str,
        command: PlaystateCommand,
        seek_ms: Option<i64>,
    ) -> Result<()> {
        let seek = seek_ms.map(|ms| (ms.max(0) * TICKS_PER_MS).to_string());
        let mut query: Vec<(&str, &str)> = Vec::new();
        if let Some(ticks) = seek.as_deref() {
            query.push(("seekPositionTicks", ticks));
        }
        let path = format!("/Sessions/{session_id}/Playing/{}", command.name());
        check(
            self.request_with_query(Method::POST, &path, &query)
                .send()
                .await?,
        )
        .await?;
        Ok(())
    }

    /// `POST /Sessions/{id}/Command` — a general command (`SetVolume`,
    /// `Mute`, …) with its arguments.
    ///
    /// # Errors
    /// As [`Client::sessions`].
    pub async fn session_command(
        &self,
        session_id: &str,
        name: &str,
        arguments: &[(&str, &str)],
    ) -> Result<()> {
        let arguments: serde_json::Map<String, Value> = arguments
            .iter()
            .map(|(key, value)| ((*key).to_owned(), json!(value)))
            .collect();
        let path = format!("/Sessions/{session_id}/Command");
        check(
            self.request(Method::POST, &path)
                .json(&json!({ "Name": name, "Arguments": arguments }))
                .send()
                .await?,
        )
        .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_reads_what_another_session_sends() {
        let play = json!({
            "ItemIds": ["a", "b"],
            "PlayCommand": "PlayNow",
            "StartPositionTicks": 600_000_000_i64,
            "AudioStreamIndex": 2,
            "SubtitleStreamIndex": -1
        });
        assert_eq!(
            RemoteCommand::parse_play(&play),
            Some(RemoteCommand::Play {
                item_ids: vec!["a".to_owned(), "b".to_owned()],
                command: PlayCommand::PlayNow,
                start_ms: Some(60_000),
                audio: Some(2),
                subtitle: None,
            })
        );
        assert_eq!(
            RemoteCommand::parse_playstate(
                &json!({"Command": "Seek", "SeekPositionTicks": 10_000_000})
            ),
            Some(RemoteCommand::Playstate {
                command: PlaystateCommand::Seek,
                seek_ms: Some(1_000)
            })
        );
        let volume = RemoteCommand::parse_general(
            &json!({"Name": "SetVolume", "Arguments": {"Volume": "35"}}),
        );
        assert!(matches!(
            volume,
            Some(RemoteCommand::General { ref name, ref arguments })
                if name == "SetVolume" && arguments["Volume"] == "35"
        ));
        assert_eq!(RemoteCommand::parse_play(&json!({"ItemIds": []})), None);
    }
}
