//! The live connection to the server (features/0010, phase 1): one task on
//! the tokio runtime keeps the server's WebSocket open for as long as the
//! user is signed in, and hands what the server pushes to the UI as
//! [`AppEvent::Server`] (ADR-0006: the UI never waits on it).
//!
//! - **Keep-alive:** the server drops a socket that has been quiet for its
//!   `ForceKeepAlive` timeout (60 s) — and on v12 that ends the session and
//!   any watch-together group with it. We send one every
//!   [`KEEP_ALIVE`], and at once when the server asks.
//! - **Reconnect:** after a drop or a failed connect, again after
//!   [`BACKOFF`] (the last step repeating). A server that refuses the token
//!   stops it: signing in again starts a new one.
//! - **Stops** when dropped: on signing out, or switching server or user.

use std::time::Duration;

use api::socket::{ClientMessage, ServerMessage, SocketReceiver, SocketSender};

use crate::session::{AppEvent, Sink};

/// How often we send a keep-alive: a third of the server's 60 s timeout,
/// so two can be lost without the server dropping us.
const KEEP_ALIVE: Duration = Duration::from_secs(20);

/// Waits before each reconnect attempt; the last repeats.
const BACKOFF: [Duration; 4] = [
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(5),
    Duration::from_secs(10),
];

/// What the server told us, for the UI.
#[derive(Debug, Clone)]
pub(crate) enum Event {
    /// The connection is up (again).
    Connected,
    /// The connection dropped; reconnecting.
    Disconnected,
    /// Watched state, resume points or favourites changed for these items.
    UserDataChanged(Vec<String>),
    /// Items were added, changed or removed.
    LibraryChanged,
    /// The server is restarting or shutting down.
    ServerGoingAway,
    /// A message sent from the server's dashboard, to show.
    Message {
        header: String,
        text: String,
        timeout_ms: Option<u64>,
    },
}

/// What the server's dashboard may ask of Koi (`GeneralCommand` names).
const COMMANDS: [&str; 1] = ["DisplayMessage"];

/// The running connection; dropping it closes it.
#[derive(Debug)]
pub(crate) struct ServerEvents {
    task: tokio::task::JoinHandle<()>,
}

impl ServerEvents {
    pub(crate) fn start(runtime: &tokio::runtime::Handle, client: api::Client, sink: Sink) -> Self {
        Self {
            task: runtime.spawn(run(client, sink)),
        }
    }
}

impl Drop for ServerEvents {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn run(client: api::Client, sink: Sink) {
    let mut failures = 0usize;
    let mut last_error = String::new();
    loop {
        match client.open_socket().await {
            Ok((sender, receiver)) => {
                tracing::info!("server: live connection open");
                // Who Koi is, for the server's device list, and what it
                // can be sent — again on every connection: a server that
                // restarted forgot.
                if let Err(error) = client
                    .report_capabilities(crate::brand::LOGO_URL, &COMMANDS)
                    .await
                {
                    tracing::warn!(%error, "server: couldn't report what Koi can do");
                }
                failures = 0;
                last_error.clear();
                sink.send(AppEvent::Server(Event::Connected));
                let ended = session(sender, receiver, &sink).await;
                match ended {
                    Ok(()) => tracing::info!("server: the server closed the live connection"),
                    Err(error) => tracing::warn!(%error, "server: live connection lost"),
                }
                sink.send(AppEvent::Server(Event::Disconnected));
            }
            Err(api::Error::Unauthorized) => {
                tracing::warn!("server: refused the token for the live connection; not retrying");
                return;
            }
            Err(error) => {
                let error = error.to_string();
                if error != last_error {
                    tracing::warn!(%error, "server: couldn't open the live connection");
                    last_error = error;
                }
            }
        }
        let wait = BACKOFF[failures.min(BACKOFF.len() - 1)];
        failures += 1;
        tokio::time::sleep(wait).await;
    }
}

/// One open connection, until it ends: `Ok` when the server closed it.
async fn session(
    mut sender: SocketSender,
    mut receiver: SocketReceiver,
    sink: &Sink,
) -> api::Result<()> {
    let mut keep_alive = tokio::time::interval(KEEP_ALIVE);
    keep_alive.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            _ = keep_alive.tick() => sender.send(ClientMessage::KeepAlive).await?,
            message = receiver.next() => match message {
                None => return Ok(()),
                Some(Err(error)) => return Err(error),
                Some(Ok(ServerMessage::ForceKeepAlive { timeout_secs })) => {
                    tracing::debug!(timeout_secs, "server: keep-alive asked for");
                    sender.send(ClientMessage::KeepAlive).await?;
                }
                Some(Ok(message)) => handle(message, sink),
            },
        }
    }
}

fn handle(message: ServerMessage, sink: &Sink) {
    let event = match message {
        ServerMessage::UserDataChanged(changed) => Event::UserDataChanged(
            changed
                .user_data_list
                .into_iter()
                .filter_map(|data| data.item_id)
                .collect(),
        ),
        ServerMessage::LibraryChanged(changed) => {
            tracing::debug!(
                added = changed.items_added.len(),
                updated = changed.items_updated.len(),
                removed = changed.items_removed.len(),
                "server: library changed"
            );
            Event::LibraryChanged
        }
        ServerMessage::ServerGoingAway => Event::ServerGoingAway,
        ServerMessage::Message {
            header,
            text,
            timeout_ms,
        } => Event::Message {
            header,
            text,
            timeout_ms,
        },
        // Watch together (features/0010, phase 2) takes these over.
        ServerMessage::SyncPlayCommand(command) => {
            tracing::debug!(?command, "server: SyncPlay command (not handled yet)");
            return;
        }
        ServerMessage::SyncPlayGroupUpdate(update) => {
            tracing::debug!(?update, "server: SyncPlay group update (not handled yet)");
            return;
        }
        ServerMessage::UserChanged { deleted } => {
            tracing::info!(deleted, "server: the signed-in user was changed");
            return;
        }
        other => {
            tracing::trace!(?other, "server: message not used");
            return;
        }
    };
    sink.send(AppEvent::Server(event));
}
