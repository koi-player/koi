//! A test of Discord's invite flow over the local IPC (features/0020,
//! "Invite test"): does Discord offer Join and Ask to Join for a Koi
//! presence, and does a join reach the friend's Koi? Nothing is joined:
//! the secret is a dummy, and every event is only written to the log.
//! Joining for real waits on watch-together groups (features/0010), whose
//! group the secret will carry.
//!
//! On with `KOI_DISCORD_INVITE_TEST=1`. Then:
//! - the presence gets a party ("1 of 4") and a dummy join secret;
//! - Koi subscribes to `ACTIVITY_JOIN` (a friend pressed Join),
//!   `ACTIVITY_JOIN_REQUEST` (a friend asked to join) and
//!   `ACTIVITY_INVITE` (someone invited this user);
//! - an Ask to Join is accepted at once (`SEND_ACTIVITY_JOIN_INVITE`), to
//!   see whether Discord allows that without OAuth;
//! - on Windows, the `discord-<application id>://` launch protocol is
//!   registered for the current user, which Discord uses to start the game
//!   of a friend who presses Join without it running.

use std::sync::OnceLock;

use serde_json::{Value, json};

const ENV: &str = "KOI_DISCORD_INVITE_TEST";

/// The dummy secret; a join that carries it back proves the round trip.
const SECRET: &str = "koi-invite-test";

pub(super) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os(ENV).is_some_and(|v| v != "0"))
}

/// The `SUBSCRIBE` commands to send after `READY`.
pub(super) fn subscriptions() -> Vec<Value> {
    ["ACTIVITY_JOIN", "ACTIVITY_JOIN_REQUEST", "ACTIVITY_INVITE"]
        .into_iter()
        .map(|evt| json!({ "cmd": "SUBSCRIBE", "evt": evt, "nonce": nonce() }))
        .collect()
}

/// Adds the party and the dummy secret to an activity, keeping it
/// "Watching" (the owner's choice). With `KOI_DISCORD_INVITE_PLAYING=1` it
/// becomes "Playing" instead, to compare: the first try (2026-11-27, as
/// Watching) showed "supports game invites" but offered no invite from the
/// chat's + menu, and invites are a game feature in Discord. Ask to Join
/// was not tried then. `instance` is what Discord's own SDK sent for a
/// joinable session.
///
/// The second try adds what apps with working invites send (research,
/// 2026-11-27: osu! over the same IPC, Lachee's `discord-rpc-csharp`):
/// `party.privacy` — `1` public ("Join" for friends), `0` private ("Ask to
/// Join"); without it Discord kept the party invite-only (`flags` 3, no
/// privacy flag) — and `supported_platforms`, which decides where the join
/// buttons appear. `KOI_DISCORD_INVITE_PRIVATE=1` tries the private party.
/// No `match` secret: even a null one broke invites for osu!.
pub(super) fn decorate(activity: &mut Value) {
    if activity.is_object() {
        if std::env::var_os("KOI_DISCORD_INVITE_PLAYING").is_some_and(|v| v != "0") {
            activity["type"] = json!(0);
        }
        let private = std::env::var_os("KOI_DISCORD_INVITE_PRIVATE").is_some_and(|v| v != "0");
        activity["instance"] = json!(true);
        activity["supported_platforms"] = json!(["desktop"]);
        activity["party"] = json!({
            "id": format!("koi-test-{}", std::process::id()),
            "size": [1, 4],
            "privacy": i32::from(!private),
        });
        activity["secrets"] = json!({ "join": SECRET });
    }
}

/// Logs a frame from Discord; returns the command to answer it with, if any.
pub(super) fn on_frame(body: &Value) -> Option<Value> {
    let evt = body["evt"].as_str().unwrap_or_default();
    let cmd = body["cmd"].as_str().unwrap_or_default();
    match evt {
        "ACTIVITY_JOIN" => {
            let secret = body["data"]["secret"].as_str().unwrap_or_default();
            tracing::info!(
                secret,
                round_trip = secret == SECRET,
                "discord invite test: JOIN received — a friend pressed Join"
            );
            None
        }
        "ACTIVITY_JOIN_REQUEST" => {
            let user = &body["data"]["user"];
            tracing::info!(
                user = %user["username"],
                user_id = %user["id"],
                "discord invite test: ASK TO JOIN received — accepting it"
            );
            let user_id = user["id"].as_str()?;
            Some(json!({
                "cmd": "SEND_ACTIVITY_JOIN_INVITE",
                "args": { "user_id": user_id },
                "nonce": nonce(),
            }))
        }
        "ACTIVITY_INVITE" => {
            tracing::info!(
                from = %body["data"]["user"]["username"],
                "discord invite test: INVITE received — this user was invited"
            );
            None
        }
        // What Discord kept of the activity: shows whether the party and the
        // secret survived.
        "" if cmd == "SET_ACTIVITY" => {
            tracing::info!(
                kept = %body["data"],
                "discord invite test: SET_ACTIVITY answer"
            );
            None
        }
        _ if cmd == "SUBSCRIBE" || cmd == "SEND_ACTIVITY_JOIN_INVITE" => {
            tracing::info!(cmd, evt, data = %body["data"], "discord invite test: answer");
            None
        }
        _ => None,
    }
}

fn nonce() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// Registers `discord-<client_id>://` to start this executable, for the
/// current user only (no administrator rights), as Discord's own libraries
/// do. Off the UI thread; a failure is only logged.
pub(super) fn register_protocol(runtime: &tokio::runtime::Handle, client_id: &str) {
    #[cfg(windows)]
    {
        let client_id = client_id.to_owned();
        drop(runtime.spawn_blocking(move || {
            crate::ui_thread::must_not_block("registering the Discord launch protocol");
            let Ok(exe) = std::env::current_exe() else {
                return;
            };
            let key = format!(r"HKCU\Software\Classes\discord-{client_id}");
            let command = format!("\"{}\"", exe.display());
            let steps: [Vec<String>; 3] = [
                vec![
                    key.clone(),
                    "/ve".into(),
                    "/d".into(),
                    format!("URL:Run game {client_id} protocol"),
                ],
                vec![
                    key.clone(),
                    "/v".into(),
                    "URL Protocol".into(),
                    "/d".into(),
                    String::new(),
                ],
                vec![
                    format!(r"{key}\shell\open\command"),
                    "/ve".into(),
                    "/d".into(),
                    command,
                ],
            ];
            for args in steps {
                let mut reg = std::process::Command::new("reg");
                reg.arg("add").args(&args).arg("/f");
                {
                    use std::os::windows::process::CommandExt as _;
                    /// `CREATE_NO_WINDOW`: no console window for `reg`.
                    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                    reg.creation_flags(CREATE_NO_WINDOW);
                }
                #[allow(
                    clippy::disallowed_methods,
                    reason = "inside spawn_blocking, never on the UI thread"
                )]
                let output = reg.output();
                match output {
                    Ok(out) if out.status.success() => {}
                    Ok(out) => {
                        tracing::warn!(
                            stderr = %String::from_utf8_lossy(&out.stderr),
                            "discord invite test: couldn't register the launch protocol"
                        );
                        return;
                    }
                    Err(error) => {
                        tracing::warn!(%error, "discord invite test: couldn't run reg");
                        return;
                    }
                }
            }
            tracing::info!(%key, "discord invite test: launch protocol registered");
        }));
    }
    #[cfg(not(windows))]
    {
        let _ = (runtime, client_id);
        tracing::info!("discord invite test: launch protocol is registered on Windows only");
    }
}
