//! Discord Rich Presence: "Watching *Dune*" on the user's Discord profile,
//! with the time left counting down (features/0020).
//!
//! Spoken to the Discord desktop app over its local IPC socket
//! ([`ipc`]); nothing goes over the network from here, and nothing happens
//! when Discord isn't running. One task on the tokio runtime owns the
//! connection (ADR-0006: the UI thread never waits): the UI only hands it
//! the latest [`Watching`] through a `watch` channel, which keeps the newest
//! value and drops the ones in between.

mod activity;
mod invite_test;
mod ipc;

use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::{mpsc, watch};
use tokio::time::Instant;

pub(crate) use activity::{Clock, Watching};

/// How long to wait before looking for Discord again after it wasn't there
/// or the connection dropped.
const RETRY: Duration = Duration::from_secs(15);

/// The least time between two updates. Discord takes about five every 20
/// seconds and queues the rest; the `watch` channel already folds a burst of
/// pauses and jumps into the newest one, this spaces what is left.
const MIN_GAP: Duration = Duration::from_secs(2);

/// The UI's handle: hand it what is being watched, every frame if need be.
#[derive(Debug)]
pub(crate) struct Presence {
    tx: watch::Sender<Option<Watching>>,
}

impl Presence {
    /// Starts the task that talks to Discord as the Discord application
    /// `client_id`.
    pub(crate) fn start(runtime: &tokio::runtime::Handle, client_id: String) -> Self {
        let (tx, rx) = watch::channel(None);
        if invite_test::enabled() {
            invite_test::register_protocol(runtime, &client_id);
        }
        runtime.spawn(run(client_id, rx));
        Self { tx }
    }

    /// A handle that shows nothing: presence is switched off, or no Discord
    /// application is configured.
    pub(crate) fn off() -> Self {
        Self {
            tx: watch::channel(None).0,
        }
    }

    /// What is being watched now; `None` clears the presence. Cheap when
    /// nothing changed — the task is only woken by a real change.
    pub(crate) fn set(&self, watching: Option<Watching>) {
        self.tx.send_if_modified(|current| {
            let same = match (current.as_ref(), watching.as_ref()) {
                (Some(a), Some(b)) => a.same_as(b),
                (None, None) => true,
                _ => false,
            };
            if !same {
                *current = watching;
            }
            !same
        });
    }
}

async fn run(client_id: String, mut rx: watch::Receiver<Option<Watching>>) {
    let mut last_error = String::new();
    loop {
        match session(&client_id, &mut rx).await {
            Ok(()) => return, // the app is closing
            Err(ipc::Error::NotRunning) => {}
            Err(error) => {
                let error = error.to_string();
                if error != last_error {
                    tracing::warn!(%error, "discord: presence connection ended");
                    last_error = error;
                }
            }
        }
        tokio::select! {
            () = tokio::time::sleep(RETRY) => {}
            changed = rx.changed() => if changed.is_err() { return },
        }
    }
}

/// One connection to Discord, until it drops (`Err`) or the app closes
/// (`Ok`).
async fn session(
    client_id: &str,
    rx: &mut watch::Receiver<Option<Watching>>,
) -> Result<(), ipc::Error> {
    let mut stream = ipc::connect().await?;
    ipc::write(
        &mut stream,
        ipc::Op::Handshake,
        &json!({ "v": 1, "client_id": client_id }),
    )
    .await?;
    match ipc::read(&mut stream).await? {
        (ipc::Op::Frame, ready) if ready["evt"] == "READY" => {
            tracing::info!(
                user = %ready["data"]["user"]["username"],
                "discord: connected for rich presence"
            );
        }
        (_, other) => return Err(ipc::Error::Protocol(refusal(&other))),
    }
    if invite_test::enabled() {
        for subscribe in invite_test::subscriptions() {
            ipc::write(&mut stream, ipc::Op::Frame, &subscribe).await?;
        }
    }

    // Reading has its own task: a read cut off half-way by an update would
    // lose its place in the stream.
    let (mut reader, mut writer) = tokio::io::split(stream);
    let (frames_tx, mut frames) = mpsc::channel(8);
    let reading = tokio::spawn(async move {
        loop {
            let frame = ipc::read(&mut reader).await;
            let failed = frame.is_err();
            if frames_tx.send(frame).await.is_err() || failed {
                return;
            }
        }
    });
    let result = async {
        rx.mark_changed(); // whatever is on screen now, Discord hasn't seen
        let mut next_send = Instant::now();
        loop {
            tokio::select! {
                changed = rx.changed() => {
                    if changed.is_err() {
                        return Ok(());
                    }
                    tokio::time::sleep_until(next_send).await;
                    let mut activity = rx
                        .borrow_and_update()
                        .as_ref()
                        .map_or(Value::Null, Watching::to_activity);
                    if invite_test::enabled() {
                        invite_test::decorate(&mut activity);
                    }
                    ipc::write(&mut writer, ipc::Op::Frame, &set_activity(&activity)).await?;
                    next_send = Instant::now() + MIN_GAP;
                }
                frame = frames.recv() => match frame {
                    Some(Ok((ipc::Op::Ping, body))) => {
                        ipc::write(&mut writer, ipc::Op::Pong, &body).await?;
                    }
                    Some(Ok((ipc::Op::Close, body))) => {
                        return Err(ipc::Error::Protocol(refusal(&body)));
                    }
                    Some(Ok((_, body))) if body["evt"] == "ERROR" => {
                        tracing::warn!(error = %body["data"], "discord: refused the presence");
                    }
                    Some(Ok((_, body))) => {
                        if invite_test::enabled()
                            && let Some(reply) = invite_test::on_frame(&body)
                        {
                            ipc::write(&mut writer, ipc::Op::Frame, &reply).await?;
                        }
                    }
                    Some(Err(error)) => return Err(error),
                    None => return Err(ipc::Error::Protocol("reader stopped".to_owned())),
                },
            }
        }
    }
    .await;
    reading.abort();
    result
}

fn set_activity(activity: &Value) -> Value {
    json!({
        "cmd": "SET_ACTIVITY",
        "args": { "pid": std::process::id(), "activity": activity },
        "nonce": uuid::Uuid::new_v4().to_string(),
    })
}

/// Discord's reason for closing, e.g. an unknown application id.
fn refusal(body: &Value) -> String {
    body["message"]
        .as_str()
        .map_or_else(|| body.to_string(), ToOwned::to_owned)
}
