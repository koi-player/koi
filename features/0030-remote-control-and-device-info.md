# Feature 0030 — Remote control, device info and honest sessions

- **Status:** In progress. Built 2026-11-30, checked by `cargo test` and clippy only; not yet tried against a real server or a second device.
- **Milestone:** M5 (docs/08 §G)
- **Last worked by:** Claude on 2026-11-30
- **Related docs:** [docs/04](../docs/04-JELLYFIN-API.md), [docs/08 §G](../docs/08-FEATURES.md), [0010](0010-watch-together.md), [0015](0015-player.md), [0017](0017-skip-and-episodes.md)

## Goal

Koi is a device other Jellyfin clients can send things to (a phone, the dashboard, Home Assistant) and one that can send what it plays to another device. The server is told as much as possible about what Koi is and what it plays, and what Koi played is never left showing as "playing" after the window closed.

## Scope

**In scope:**
- Koi as a cast target: `Play`, `Playstate` and `GeneralCommand` over the server's socket (`api::remote`, `app/remote.rs`).
- Koi driving another session: a Cast button in the player lists the sessions this user may drive; picking one plays what plays here, from here, on it; pause, resume and stop there.
- The device profile and the full command list sent with the capabilities; the audio and subtitle stream numbers, a play session id, the queue, repeat and order in every playback report.
- Reporting a stop when the window is closed by its X (or the session is left), and marking an item watched past 90 %.
- A film started by a group, joined, gets its title once the details are here.

**Out of scope for now:**
- A queue (`PlayNext` and `PlayLast` are ignored while something plays; only the first of several items plays).
- A remote-control panel with a position bar for the device cast to (the list has pause, resume, stop).
- Cleaning up a session left behind by a crash or a kill (nothing is written to disk while playing).

## Design / approach

- `api::remote`: `RemoteCommand` (read by `socket::parse`), `SessionDto` and `Client::sessions`, `session_play`, `session_playstate`, `session_command`.
- `app/remote.rs`: `on_remote` does what was asked as if the controls had been used; `refresh_cast_devices` asks for the sessions every 10 s while a film plays; `cast_act` sends and drives.
- `playstate.rs`: the tracker gives each playback a `PlaySessionId`, reports a change of audio or subtitles at once, and the sender can be flushed (`on_exit`, `leave_session`) so the last "stopped" is sent before the runtime goes.
- Settings: none yet.

## Task checklist

- [x] Cast target: play, pause, unpause, play/pause, stop, seek, rewind, fast forward, next and previous episode, volume, mute, full screen, go home, audio and subtitle stream.
- [x] Cast to another device and drive it from the Cast button (the one at the top right of the player, beside Watch together; it was a "coming soon" placeholder, and with no other device signed in it now says so).
- [x] Device profile (direct play of everything, every subtitle format), commands, capabilities.
- [x] Stream numbers, play session id, queue in the reports.
- [x] Stop reported on exit; mark watched past 90 % (`watched_to_the_end`).
- [x] Title for a film joined from a group.
- [x] Tests: remote commands read from the socket, `device_profile` not tested (data).
- [ ] Try it live: a phone as the remote, Koi casting to another Koi, the dashboard's Play.
- [ ] A queue; a position bar for the cast device; recovering after a crash.

## Decision log

- 2026-11-30: the player closes the loop at exit with `Sender::flush` (3 s at most). The server kept showing a film playing after the window was closed because the final "stopped" died with the runtime.
- 2026-11-30: the server is meant to mark an item watched from the stop report; it did not, so Koi marks it itself past 90 % of the length (what Jellyfin's own clients use).
- 2026-11-30: `DeviceProfile` lists no transcoding profiles. Koi plays what mpv plays; the quality menu offers only Original until transcoding exists (0009).

## Resume here

Try a cast from the Jellyfin web client to Koi and from Koi to it, and look at the dashboard while a film plays and after the window is closed with its X.

2026-12-01: the server had refused the capabilities report on every connection (HTTP 400, "GoBack" is not a `GeneralCommandType`; it is "Back", docs/13 L-0046), so nothing of remote control could have worked before. Fixed; the report is accepted against the real server. Casting itself is still untried.
