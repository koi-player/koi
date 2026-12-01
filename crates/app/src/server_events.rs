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
/// How often a dropped-on-purpose connection is looked at (dev menu).
const DOWN_POLL: Duration = Duration::from_millis(250);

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
    /// Items whose user data changed, each with whether it is watched now.
    UserDataChanged(Vec<(String, bool)>),
    /// Items were added, changed or removed.
    LibraryChanged,
    /// The server is restarting or shutting down.
    ServerGoingAway,
    /// A watch-together group command (features/0010).
    SyncPlayCommand(api::syncplay::Command),
    /// A watch-together group update.
    SyncPlayUpdate(api::syncplay::GroupUpdate),
    /// One round trip to the server's clock: local times (Unix ms) before
    /// and after, and the server's.
    Clock {
        sent: i64,
        received: i64,
        server: api::syncplay::ServerTime,
    },
    /// Another session driving this one: play, pause, seek, volume…
    /// (features/0030).
    Remote(api::remote::RemoteCommand),
    /// A message sent from the server's dashboard, to show.
    Message {
        header: String,
        text: String,
        timeout_ms: Option<u64>,
    },
}

/// The clock against the server's (features/0010): a few samples a
/// second apart at first, then one now and then.
const CLOCK_STARTUP: u32 = 5;
const CLOCK_STARTUP_EVERY: Duration = Duration::from_secs(1);
const CLOCK_EVERY: Duration = Duration::from_secs(30);

/// What the server's dashboard may ask of Koi (`GeneralCommand` names).
const COMMANDS: [&str; 10] = [
    "DisplayMessage",
    "SetVolume",
    "Mute",
    "Unmute",
    "ToggleMute",
    "ToggleFullscreen",
    "GoHome",
    // Jellyfin's name is "Back" (`GeneralCommandType`): "GoBack" made the
    // server refuse the whole report with a 400 (docs/13 L-0046).
    "Back",
    "SetAudioStreamIndex",
    "SetSubtitleStreamIndex",
];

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
        // Dropped on purpose (dev menu): back once that is over.
        while crate::dev_net::connection_down() {
            tokio::time::sleep(DOWN_POLL).await;
        }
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
                let ended = session(&client, sender, receiver, &sink).await;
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
    client: &api::Client,
    mut sender: SocketSender,
    mut receiver: SocketReceiver,
    sink: &Sink,
) -> api::Result<()> {
    let mut keep_alive = tokio::time::interval(KEEP_ALIVE);
    keep_alive.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut samples = 0u32;
    let clock = tokio::time::sleep(Duration::ZERO);
    tokio::pin!(clock);
    let mut down = tokio::time::interval(DOWN_POLL);
    loop {
        tokio::select! {
            _ = down.tick() => if crate::dev_net::connection_down() {
                tracing::info!("server: live connection dropped on purpose (dev menu)");
                return Ok(());
            },
            _ = keep_alive.tick() => sender.send(ClientMessage::KeepAlive).await?,
            () = &mut clock => {
                sample_clock(client, sink).await;
                samples += 1;
                let next = if samples < CLOCK_STARTUP { CLOCK_STARTUP_EVERY } else { CLOCK_EVERY };
                clock.as_mut().reset(tokio::time::Instant::now() + next);
            }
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

/// One round trip to `GET /GetUtcTime`, for the group's clock.
async fn sample_clock(client: &api::Client, sink: &Sink) {
    let sent = crate::together::clock::now_ms();
    // A slow line on purpose (`dev_net`): half the delay each way.
    let half = crate::dev_net::delay() / 2;
    tokio::time::sleep(half).await;
    let answer = client.server_time().await;
    tokio::time::sleep(half).await;
    match answer {
        Ok(server) => {
            let received = crate::together::clock::now_ms();
            sink.send(AppEvent::Server(Event::Clock {
                sent,
                received,
                server,
            }));
        }
        Err(error) => tracing::debug!(%error, "server: no clock sample"),
    }
}

/// A watch-together message to the app — late or lost on purpose when the
/// dev menu says so (`dev_net`).
fn deliver_late(sink: &Sink, event: Event) {
    if crate::dev_net::dropped() {
        tracing::info!("together: a message dropped on purpose (dev menu)");
        return;
    }
    let delay = crate::dev_net::delay();
    if delay.is_zero() {
        sink.send(AppEvent::Server(event));
        return;
    }
    let sink = sink.clone();
    drop(tokio::spawn(async move {
        tokio::time::sleep(delay).await;
        sink.send(AppEvent::Server(event));
    }));
}

fn handle(message: ServerMessage, sink: &Sink) {
    let event = match message {
        ServerMessage::UserDataChanged(changed) => Event::UserDataChanged(
            changed
                .user_data_list
                .into_iter()
                .filter_map(|data| Some((data.item_id?, data.played)))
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
            tracing::info!(?command.kind, when = command.when, position = ?command.position_ms, "together: command");
            return deliver_late(sink, Event::SyncPlayCommand(command));
        }
        ServerMessage::SyncPlayGroupUpdate(update) => {
            tracing::info!(?update, "together: group update");
            return deliver_late(sink, Event::SyncPlayUpdate(update));
        }
        ServerMessage::Remote(command) => Event::Remote(command),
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
