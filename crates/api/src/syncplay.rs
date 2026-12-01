//! SyncPlay, Jellyfin's watch-together (features/0010): the requests
//! (`/SyncPlay/…`), the clock (`/GetUtcTime`) and the messages that come
//! back over the server's WebSocket (`socket.rs`), typed.
//!
//! Read from the v12 server source (features/0010 "The protocol"). Things
//! worth knowing:
//! - Every request answers 204 at once; the outcome arrives on the socket
//!   (a command for the whole group, or an error such as `NotInGroup`).
//! - Positions are in ticks (100 ns) on the wire and milliseconds here.
//! - Times are the server's (UTC); see [`crate::time`].

use reqwest::Method;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::time::{UnixMs, format_utc, parse_utc};
use crate::{Client, Result};

/// Ticks (100 ns) per millisecond.
const TICKS_PER_MS: i64 = 10_000;

/// Milliseconds from the server's ticks.
pub fn ticks_to_ms(ticks: i64) -> i64 {
    ticks / TICKS_PER_MS
}

/// The server's ticks from milliseconds.
pub fn ms_to_ticks(ms: i64) -> i64 {
    ms * TICKS_PER_MS
}

/// A group's state, as the server keeps it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum GroupState {
    Idle,
    /// Waiting for members to be ready (after a jump, a join, a stall).
    Waiting,
    Paused,
    Playing,
}

/// A group, as listed or joined.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupInfo {
    pub id: String,
    pub name: String,
    pub state: GroupState,
    /// Members' user names (each once).
    pub members: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct GroupInfoDto {
    group_id: String,
    group_name: String,
    state: GroupState,
    #[serde(default)]
    participants: Vec<String>,
}

impl From<GroupInfoDto> for GroupInfo {
    fn from(dto: GroupInfoDto) -> Self {
        Self {
            id: dto.group_id,
            name: dto.group_name,
            state: dto.state,
            members: dto.participants,
        }
    }
}

/// What a group command asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
pub enum CommandKind {
    Unpause,
    Pause,
    Stop,
    Seek,
}

/// `SyncPlayCommand`: do `kind` at the server time `when`, at `position`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub group_id: String,
    pub playlist_item_id: String,
    pub kind: CommandKind,
    /// When to do it, on the server's clock.
    pub when: UnixMs,
    /// Where (ms in), if the command says.
    pub position_ms: Option<i64>,
    /// When the server sent it.
    pub emitted_at: UnixMs,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct CommandDto {
    group_id: String,
    playlist_item_id: String,
    command: CommandKind,
    when: String,
    position_ticks: Option<i64>,
    emitted_at: String,
}

impl Command {
    /// Reads the `Data` of a `SyncPlayCommand` message.
    pub fn parse(data: Value) -> Option<Self> {
        let dto: CommandDto = serde_json::from_value(data).ok()?;
        Some(Self {
            group_id: dto.group_id,
            playlist_item_id: dto.playlist_item_id,
            kind: dto.command,
            when: parse_utc(&dto.when)?,
            position_ms: dto.position_ticks.map(ticks_to_ms),
            emitted_at: parse_utc(&dto.emitted_at)?,
        })
    }
}

/// One entry of the group's queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueItem {
    pub item_id: String,
    /// The entry's own id: the same item can be queued twice.
    pub playlist_item_id: String,
}

/// `PlayQueue`: what the group plays, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Queue {
    pub items: Vec<QueueItem>,
    /// The entry playing now, if any.
    pub playing: Option<usize>,
    /// Where it is, ms in — already moved on by the time played, if the
    /// group is playing.
    pub start_ms: i64,
    pub is_playing: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct QueueDto {
    #[serde(default)]
    playlist: Vec<QueueItemDto>,
    playing_item_index: i64,
    #[serde(default)]
    start_position_ticks: i64,
    #[serde(default)]
    is_playing: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct QueueItemDto {
    item_id: String,
    playlist_item_id: String,
}

/// `SyncPlayGroupUpdate`, by its `Type`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum GroupUpdate {
    /// We are in this group now.
    Joined(GroupInfo),
    /// We left (or were removed from) the group.
    Left,
    UserJoined(String),
    UserLeft(String),
    /// The group's state changed; `reason` is the request that changed it
    /// (`Pause`, `Unpause`, `Seek`, `Buffer`, `Ready` …).
    State {
        state: GroupState,
        reason: String,
    },
    Queue(Queue),
    /// A request was made while not in a group.
    NotInGroup,
    /// The group to join doesn't exist (any more).
    GroupDoesNotExist,
    /// The group plays something this user may not see.
    LibraryAccessDenied,
    /// Anything else, by its type name.
    Other(String),
}

impl GroupUpdate {
    /// Reads the `Data` of a `SyncPlayGroupUpdate` message.
    pub fn parse(data: &Value) -> Option<Self> {
        let kind = data.get("Type")?.as_str()?.to_owned();
        let data = data.get("Data").cloned().unwrap_or(Value::Null);
        let text = || data.as_str().unwrap_or_default().to_owned();
        Some(match kind.as_str() {
            "GroupJoined" => {
                Self::Joined(serde_json::from_value::<GroupInfoDto>(data).ok()?.into())
            }
            "GroupLeft" => Self::Left,
            "UserJoined" => Self::UserJoined(text()),
            "UserLeft" => Self::UserLeft(text()),
            "StateUpdate" => Self::State {
                state: serde_json::from_value(data.get("State")?.clone()).ok()?,
                reason: data
                    .get("Reason")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
            },
            "PlayQueue" => {
                let dto: QueueDto = serde_json::from_value(data).ok()?;
                Self::Queue(Queue {
                    items: dto
                        .playlist
                        .into_iter()
                        .map(|item| QueueItem {
                            item_id: item.item_id,
                            playlist_item_id: item.playlist_item_id,
                        })
                        .collect(),
                    playing: usize::try_from(dto.playing_item_index).ok(),
                    start_ms: ticks_to_ms(dto.start_position_ticks),
                    is_playing: dto.is_playing,
                })
            }
            "NotInGroup" => Self::NotInGroup,
            "GroupDoesNotExist" => Self::GroupDoesNotExist,
            "LibraryAccessDenied" => Self::LibraryAccessDenied,
            _ => Self::Other(kind),
        })
    }
}

/// A `Buffering` or `Ready` report: where we are, and when we were there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// When (server time) we were at `position_ms`.
    pub when: UnixMs,
    pub position_ms: i64,
    pub is_playing: bool,
    pub playlist_item_id: String,
}

impl Report {
    fn to_json(&self) -> Value {
        json!({
            "When": format_utc(self.when),
            "PositionTicks": ms_to_ticks(self.position_ms),
            "IsPlaying": self.is_playing,
            "PlaylistItemId": self.playlist_item_id,
        })
    }
}

/// `GET /GetUtcTime`: when the server received the request and when it
/// sent the answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServerTime {
    pub received: UnixMs,
    pub sent: UnixMs,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct UtcTimeDto {
    request_reception_time: String,
    response_transmission_time: String,
}

impl Client {
    /// `POST /SyncPlay/New`: starts a group, and joins it. The server also
    /// sends `GroupJoined` over the socket.
    ///
    /// # Errors
    /// [`crate::Error::Http`] 403 without permission to create groups, or
    /// the usual network and decode errors.
    pub async fn syncplay_new(&self, name: &str) -> Result<GroupInfo> {
        let response = self
            .request(Method::POST, "/SyncPlay/New")
            .json(&json!({ "GroupName": name }))
            .send()
            .await?;
        let dto: GroupInfoDto = crate::client::check(response).await?.json().await?;
        Ok(dto.into())
    }

    /// `GET /SyncPlay/List`: the groups this user may join.
    ///
    /// # Errors
    /// The usual network, HTTP and decode errors.
    pub async fn syncplay_list(&self) -> Result<Vec<GroupInfo>> {
        let response = self.request(Method::GET, "/SyncPlay/List").send().await?;
        let groups: Vec<GroupInfoDto> = crate::client::check(response).await?.json().await?;
        Ok(groups.into_iter().map(Into::into).collect())
    }

    /// `POST /SyncPlay/Join`. The outcome (`GroupJoined`, or
    /// `GroupDoesNotExist`) arrives on the socket.
    ///
    /// # Errors
    /// The usual network and HTTP errors.
    pub async fn syncplay_join(&self, group_id: &str) -> Result<()> {
        self.syncplay_post("Join", Some(json!({ "GroupId": group_id })))
            .await
    }

    /// `POST /SyncPlay/Leave`.
    ///
    /// # Errors
    /// The usual network and HTTP errors.
    pub async fn syncplay_leave(&self) -> Result<()> {
        self.syncplay_post("Leave", None).await
    }

    /// `POST /SyncPlay/SetNewQueue`: the group plays `item_ids`, from entry
    /// `index`, `start_ms` in.
    ///
    /// # Errors
    /// The usual network and HTTP errors.
    pub async fn syncplay_set_queue(
        &self,
        item_ids: &[String],
        index: usize,
        start_ms: i64,
    ) -> Result<()> {
        let body = json!({
            "PlayingQueue": item_ids,
            "PlayingItemPosition": index,
            "StartPositionTicks": ms_to_ticks(start_ms),
        });
        self.syncplay_post("SetNewQueue", Some(body)).await
    }

    /// `POST /SyncPlay/Pause`.
    ///
    /// # Errors
    /// The usual network and HTTP errors.
    pub async fn syncplay_pause(&self) -> Result<()> {
        self.syncplay_post("Pause", None).await
    }

    /// `POST /SyncPlay/Unpause`. In a waiting group it starts without
    /// whoever isn't ready.
    ///
    /// # Errors
    /// The usual network and HTTP errors.
    pub async fn syncplay_unpause(&self) -> Result<()> {
        self.syncplay_post("Unpause", None).await
    }

    /// `POST /SyncPlay/Stop`.
    ///
    /// # Errors
    /// The usual network and HTTP errors.
    pub async fn syncplay_stop(&self) -> Result<()> {
        self.syncplay_post("Stop", None).await
    }

    /// `POST /SyncPlay/Seek`: everyone jumps to `position_ms`.
    ///
    /// # Errors
    /// The usual network and HTTP errors.
    pub async fn syncplay_seek(&self, position_ms: i64) -> Result<()> {
        let body = json!({ "PositionTicks": ms_to_ticks(position_ms) });
        self.syncplay_post("Seek", Some(body)).await
    }

    /// `POST /SyncPlay/Buffering`: we are waiting for data.
    ///
    /// # Errors
    /// The usual network and HTTP errors.
    pub async fn syncplay_buffering(&self, report: &Report) -> Result<()> {
        self.syncplay_post("Buffering", Some(report.to_json()))
            .await
    }

    /// `POST /SyncPlay/Ready`: we can play from `report.position_ms`.
    ///
    /// # Errors
    /// The usual network and HTTP errors.
    pub async fn syncplay_ready(&self, report: &Report) -> Result<()> {
        self.syncplay_post("Ready", Some(report.to_json())).await
    }

    /// `POST /SyncPlay/SetIgnoreWait`: whether the group should stop
    /// waiting for us.
    ///
    /// # Errors
    /// The usual network and HTTP errors.
    pub async fn syncplay_ignore_wait(&self, ignore: bool) -> Result<()> {
        self.syncplay_post("SetIgnoreWait", Some(json!({ "IgnoreWait": ignore })))
            .await
    }

    /// `POST /SyncPlay/Ping`: our round trip to the server; the group
    /// schedules ahead by twice the highest member's.
    ///
    /// # Errors
    /// The usual network and HTTP errors.
    pub async fn syncplay_ping(&self, ping_ms: i64) -> Result<()> {
        self.syncplay_post("Ping", Some(json!({ "Ping": ping_ms })))
            .await
    }

    /// `GET /GetUtcTime`, for the clock offset.
    ///
    /// # Errors
    /// The usual network and decode errors; [`crate::Error::Http`] 502 if
    /// the server's times are unreadable.
    pub async fn server_time(&self) -> Result<ServerTime> {
        let response = self.request(Method::GET, "/GetUtcTime").send().await?;
        let dto: UtcTimeDto = crate::client::check(response).await?.json().await?;
        let read = |text: &str| parse_utc(text).ok_or(crate::Error::Http { status: 502 });
        Ok(ServerTime {
            received: read(&dto.request_reception_time)?,
            sent: read(&dto.response_transmission_time)?,
        })
    }

    async fn syncplay_post(&self, action: &str, body: Option<Value>) -> Result<()> {
        let mut request = self.request(Method::POST, &format!("/SyncPlay/{action}"));
        if let Some(body) = body {
            request = request.json(&body);
        }
        crate::client::check(request.send().await?).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_group_command_reads_with_server_times_and_ms() {
        let command = Command::parse(json!({
            "GroupId": "g1",
            "PlaylistItemId": "p1",
            "When": "2026-11-27T22:54:12.7691920Z",
            "PositionTicks": 600_000_000_i64,
            "Command": "Unpause",
            "EmittedAt": "2026-11-27T22:54:12.2691920Z",
        }))
        .unwrap();
        assert_eq!(command.kind, CommandKind::Unpause);
        assert_eq!(command.position_ms, Some(60_000));
        assert_eq!(command.when - command.emitted_at, 500);
    }

    #[test]
    fn group_updates_read_by_type() {
        let joined = GroupUpdate::parse(&json!({
            "GroupId": "g1", "Type": "GroupJoined",
            "Data": {"GroupId": "g1", "GroupName": "Sam's group", "State": "Idle",
                     "Participants": ["Sam"], "LastUpdatedAt": "2026-11-27T22:00:00Z"}
        }));
        assert!(matches!(joined, Some(GroupUpdate::Joined(info)) if info.members == ["Sam"]));

        let queue = GroupUpdate::parse(&json!({
            "GroupId": "g1", "Type": "PlayQueue",
            "Data": {"Reason": "NewPlaylist", "LastUpdate": "2026-11-27T22:00:00Z",
                     "Playlist": [{"ItemId": "i1", "PlaylistItemId": "p1"}],
                     "PlayingItemIndex": 0, "StartPositionTicks": 50_000_000_i64,
                     "IsPlaying": true, "ShuffleMode": "Sorted", "RepeatMode": "RepeatNone"}
        }));
        let Some(GroupUpdate::Queue(queue)) = queue else {
            panic!("not a queue: {queue:?}");
        };
        assert_eq!(
            (queue.playing, queue.start_ms, queue.is_playing),
            (Some(0), 5_000, true)
        );

        let state = GroupUpdate::parse(&json!({
            "GroupId": "g1", "Type": "StateUpdate",
            "Data": {"State": "Waiting", "Reason": "Seek"}
        }));
        assert_eq!(
            state,
            Some(GroupUpdate::State {
                state: GroupState::Waiting,
                reason: "Seek".to_owned()
            })
        );
        assert_eq!(
            GroupUpdate::parse(&json!({"GroupId": "", "Type": "NotInGroup", "Data": ""})),
            Some(GroupUpdate::NotInGroup)
        );
    }

    #[test]
    fn a_ready_report_is_written_in_ticks_and_server_time() {
        let report = Report {
            when: 1_795_820_052_769,
            position_ms: 1_500,
            is_playing: false,
            playlist_item_id: "p1".to_owned(),
        };
        assert_eq!(
            report.to_json(),
            json!({"When": "2026-11-27T22:54:12.769Z", "PositionTicks": 15_000_000,
                   "IsPlaying": false, "PlaylistItemId": "p1"})
        );
    }
}
