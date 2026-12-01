//! The server's WebSocket: what the server pushes — watched state and
//! library changes, SyncPlay commands, restarts — instead of being asked
//! (features/0010, `docs/04`).
//!
//! What the server does, read from its source (v12 = master):
//! - Any WebSocket upgrade with valid auth is accepted; `/socket` is the
//!   convention. Auth is the same `Authorization: MediaBrowser …` header
//!   every request carries. The `api_key` query is refused on v12.
//! - The socket joins the *session* of the same token, `DeviceId` and
//!   `Client` — so SyncPlay messages for this device arrive here.
//! - On connecting the server sends `ForceKeepAlive` with a timeout in
//!   seconds (60). Only a `KeepAlive` from us counts: it reminds a socket
//!   quiet for 45 s, and drops one quiet for 60 s — and on v12 that ends the
//!   session, group membership included. Send [`ClientMessage::KeepAlive`]
//!   well within the timeout.
//!
//! Every message is `{"MessageType": …, "Data": …}` (the server adds
//! `ServerId` and `MessageId`).

use futures_util::{SinkExt as _, StreamExt as _, stream};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::{self, Message, client::IntoClientRequest as _};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

use crate::models::UserItemDataDto;
use crate::{Client, Error, Result};

type Stream = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// A message from the server, typed where Koi uses it.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum ServerMessage {
    /// Send a [`ClientMessage::KeepAlive`] at least this often (seconds) —
    /// the server's timeout.
    ForceKeepAlive { timeout_secs: u64 },
    /// The server's answer to our keep-alive.
    KeepAlive,
    /// Watched state, resume points or favourites changed — on any device.
    UserDataChanged(UserDataChanged),
    /// Items were added, changed or removed.
    LibraryChanged(LibraryChanged),
    /// A SyncPlay group command (pause, unpause, seek, stop at a server
    /// time).
    SyncPlayCommand(crate::syncplay::Command),
    /// A SyncPlay group update (joined, left, members, state, queue).
    SyncPlayGroupUpdate(crate::syncplay::GroupUpdate),
    /// The server is restarting or shutting down; the socket will drop.
    ServerGoingAway,
    /// The signed-in user was changed or deleted on the server.
    UserChanged { deleted: bool },
    /// A message to show, sent from the server's dashboard ("Send
    /// message" on a session): `GeneralCommand` `DisplayMessage`.
    Message {
        header: String,
        text: String,
        /// How long to show it, if the sender said.
        timeout_ms: Option<u64>,
    },
    /// Another session asking this one to play, pause, seek… (features/0030).
    Remote(crate::remote::RemoteCommand),
    /// Anything else (admin events …), by its type name.
    Other(String),
}

/// `UserDataChanged`: the user's data for each item that changed.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
#[non_exhaustive]
pub struct UserDataChanged {
    pub user_id: String,
    pub user_data_list: Vec<UserItemDataDto>,
}

/// `LibraryChanged`: which items moved (their ids).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
#[non_exhaustive]
pub struct LibraryChanged {
    pub items_added: Vec<String>,
    pub items_updated: Vec<String>,
    pub items_removed: Vec<String>,
}

/// A message to the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ClientMessage {
    KeepAlive,
}

impl ClientMessage {
    fn to_json(self) -> String {
        match self {
            Self::KeepAlive => json!({ "MessageType": "KeepAlive" }).to_string(),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Envelope {
    message_type: String,
    #[serde(default)]
    data: Value,
}

/// Reads one text frame from the server. `None` for a message that is not
/// JSON in the expected envelope (logged by the caller as noise).
pub fn parse(text: &str) -> Option<ServerMessage> {
    let Envelope { message_type, data } = serde_json::from_str(text).ok()?;
    Some(match message_type.as_str() {
        "ForceKeepAlive" => ServerMessage::ForceKeepAlive {
            timeout_secs: data.as_u64().unwrap_or(60),
        },
        "KeepAlive" => ServerMessage::KeepAlive,
        "UserDataChanged" => {
            ServerMessage::UserDataChanged(serde_json::from_value(data).unwrap_or_default())
        }
        "LibraryChanged" => {
            ServerMessage::LibraryChanged(serde_json::from_value(data).unwrap_or_default())
        }
        "SyncPlayCommand" => match crate::syncplay::Command::parse(data) {
            Some(command) => ServerMessage::SyncPlayCommand(command),
            None => ServerMessage::Other("SyncPlayCommand (unreadable)".to_owned()),
        },
        "SyncPlayGroupUpdate" => match crate::syncplay::GroupUpdate::parse(&data) {
            Some(update) => ServerMessage::SyncPlayGroupUpdate(update),
            None => ServerMessage::Other("SyncPlayGroupUpdate (unreadable)".to_owned()),
        },
        "ServerRestarting" | "ServerShuttingDown" => ServerMessage::ServerGoingAway,
        "UserUpdated" => ServerMessage::UserChanged { deleted: false },
        "UserDeleted" => ServerMessage::UserChanged { deleted: true },
        "GeneralCommand" if data["Name"] == "DisplayMessage" => {
            let argument = |name: &str| data["Arguments"][name].as_str().unwrap_or_default();
            ServerMessage::Message {
                header: argument("Header").to_owned(),
                text: argument("Text").to_owned(),
                timeout_ms: argument("TimeoutMs").parse().ok(),
            }
        }
        // Another session driving this one (features/0030).
        "Play" => match crate::remote::RemoteCommand::parse_play(&data) {
            Some(command) => ServerMessage::Remote(command),
            None => ServerMessage::Other("Play (unreadable)".to_owned()),
        },
        "Playstate" => match crate::remote::RemoteCommand::parse_playstate(&data) {
            Some(command) => ServerMessage::Remote(command),
            None => ServerMessage::Other("Playstate (unreadable)".to_owned()),
        },
        "GeneralCommand" => match crate::remote::RemoteCommand::parse_general(&data) {
            Some(command) => ServerMessage::Remote(command),
            None => ServerMessage::Other("GeneralCommand (unreadable)".to_owned()),
        },
        _ => ServerMessage::Other(message_type),
    })
}

/// The sending half of an open socket.
#[derive(Debug)]
pub struct SocketSender(stream::SplitSink<Stream, Message>);

/// The receiving half of an open socket.
#[derive(Debug)]
pub struct SocketReceiver(stream::SplitStream<Stream>);

impl SocketSender {
    /// # Errors
    /// [`Error::Socket`] if the connection is gone.
    pub async fn send(&mut self, message: ClientMessage) -> Result<()> {
        self.0
            .send(Message::text(message.to_json()))
            .await
            .map_err(socket_error)
    }

    /// Closes the socket politely (the server ends the session's socket
    /// without waiting for its timeout).
    pub async fn close(mut self) {
        let _ = self.0.close().await;
    }
}

impl SocketReceiver {
    /// The next message; `None` once the server has closed the socket.
    /// Cancel-safe: dropping the future loses nothing.
    ///
    /// # Errors
    /// [`Error::Socket`] if the connection broke.
    pub async fn next(&mut self) -> Option<Result<ServerMessage>> {
        loop {
            match self.0.next().await? {
                Ok(Message::Text(text)) => {
                    if let Some(message) = parse(&text) {
                        return Some(Ok(message));
                    }
                    tracing::debug!(len = text.len(), "socket: unreadable message");
                }
                Ok(Message::Close(_)) => return None,
                // Pings are answered by tungstenite itself; binary is unused.
                Ok(_) => {}
                Err(error) => return Some(Err(socket_error(error))),
            }
        }
    }
}

impl Client {
    /// Opens the server's WebSocket for this client's session.
    ///
    /// # Errors
    /// [`Error::Unauthorized`] if the server refused the token,
    /// [`Error::Socket`] for anything else that stopped it opening.
    pub async fn open_socket(&self) -> Result<(SocketSender, SocketReceiver)> {
        crate::client::install_crypto_provider();
        let url = socket_url(self.base_url())?;
        let mut request = url.as_str().into_client_request().map_err(socket_error)?;
        let auth = self
            .auth()
            .header_value()
            .parse()
            .map_err(|_| Error::Socket("the auth header is not valid".to_owned()))?;
        request.headers_mut().insert("Authorization", auth);
        let (stream, _) = tokio_tungstenite::connect_async(request)
            .await
            .map_err(|error| match error {
                // 403 too: the token's session was ended — signed out
                // elsewhere (features/0021). Retrying can't help.
                tungstenite::Error::Http(response)
                    if matches!(response.status().as_u16(), 401 | 403) =>
                {
                    Error::Unauthorized
                }
                other => socket_error(other),
            })?;
        let (sink, stream) = stream.split();
        Ok((SocketSender(sink), SocketReceiver(stream)))
    }
}

/// `https://host/base/` → `wss://host/base/socket` (and `http` → `ws`).
fn socket_url(base: &str) -> Result<url::Url> {
    let base = url::Url::parse(base).map_err(|e| Error::InvalidUrl(format!("{base}: {e}")))?;
    let mut url = crate::server_url::endpoint_url(&base, "/socket");
    let scheme = if base.scheme() == "https" {
        "wss"
    } else {
        "ws"
    };
    url.set_scheme(scheme)
        .map_err(|()| Error::InvalidUrl(base.to_string()))?;
    Ok(url)
}

#[allow(clippy::needless_pass_by_value, reason = "used as a map_err function")]
fn socket_error(error: tungstenite::Error) -> Error {
    Error::Socket(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_socket_address_follows_the_server_address() {
        assert_eq!(
            socket_url("https://jf.example.com/").unwrap().as_str(),
            "wss://jf.example.com/socket"
        );
        assert_eq!(
            socket_url("http://192.168.1.5:8096/jellyfin/")
                .unwrap()
                .as_str(),
            "ws://192.168.1.5:8096/jellyfin/socket"
        );
    }

    #[test]
    fn server_messages_are_read_by_type() {
        let keep_alive = parse(r#"{"MessageType":"ForceKeepAlive","Data":60,"MessageId":"x"}"#);
        assert!(matches!(
            keep_alive,
            Some(ServerMessage::ForceKeepAlive { timeout_secs: 60 })
        ));
        let watched = parse(
            r#"{"MessageType":"UserDataChanged","Data":{"UserId":"u1","UserDataList":
               [{"ItemId":"i1","Played":true,"PlaybackPositionTicks":0}]}}"#,
        );
        let Some(ServerMessage::UserDataChanged(changed)) = watched else {
            panic!("not read as UserDataChanged: {watched:?}");
        };
        assert_eq!(changed.user_data_list[0].item_id.as_deref(), Some("i1"));
        assert!(changed.user_data_list[0].played);
        assert!(matches!(
            parse(r#"{"MessageType":"GeneralCommand","Data":{"Name":"SetVolume"}}"#),
            Some(ServerMessage::Remote(crate::remote::RemoteCommand::General { name, .. }))
                if name == "SetVolume"
        ));
        let message = parse(
            r#"{"MessageType":"GeneralCommand","Data":{"Name":"DisplayMessage",
               "Arguments":{"Header":"Hi","Text":"Dinner's ready","TimeoutMs":"5000"}}}"#,
        );
        assert!(matches!(
            message,
            Some(ServerMessage::Message { header, text, timeout_ms: Some(5_000) })
                if header == "Hi" && text == "Dinner's ready"
        ));
        assert!(parse("not json").is_none());
    }
}
