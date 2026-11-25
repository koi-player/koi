# Feature 0010 — Watch together (SyncPlay, done properly)

- **Status:** Planned
- **Milestone:** after M2 playback, including progress reporting (see [docs/07-ROADMAP.md](../docs/07-ROADMAP.md)). Needs the server WebSocket.
- **Owner / last worked by:** direction agreed with the owner on 2026-11-25; nothing built
- **Related docs:** [docs/04](../docs/04-JELLYFIN-API.md) (API), [docs/05](../docs/05-MPV-INTEGRATION.md) (mpv), [ADR-0006](../docs/decisions/0006-ui-thread-never-waits.md) (UI thread never waits)

## Goal

Watching with friends feels like watching alone. Pause, play and jumping anywhere in the film work every time, quickly, for everyone. No one ever has to pause and unpause to "fix" the group.

This is a headline feature. Existing clients are bad at it. The owner and friends see it in Jellyfin Media Player, all on fast connections: after a jump, playback glitches until someone pauses and unpauses.

## Scope

**In scope:**
- Jellyfin's built-in **SyncPlay**, implemented properly, so friends on other clients (web, JMP, Android TV) can still join.
- A one-button "Watch together" flow: start a group, invite, join.
- Reliability first: an explicit state machine, automatic recovery, and tests that simulate bad timing.

**Out of scope (for now):**
- Our own sync protocol through a server plugin (layer 2 below). Revisit only if measurements show SyncPlay's design is the limit.
- Chat, reactions, voice.
- Each member choosing their own quality or subtitles inside a group, beyond what SyncPlay allows.

## Why existing clients feel broken (researched 2026-11-25)

Read from the source: server `jellyfin` master @ `6b786b3` and `release-10.11.z` @ `1fbd8739`; web client `jellyfin-web` master @ `0ba6ca6`; desktop app `jellyfin-desktop` (formerly Jellyfin Media Player) master @ `7093013`. Points marked ✔ were also re-checked by hand. **Nothing has been reproduced live yet;** the explanation of the owner's bug is inferred from the code.

**The owner's server runs v12.x.** The server now numbers releases v12 (v12.4 is from 2026-10-26). The server bugs below are fixed in v12, so **the owner's glitch comes from the clients.** We target v12 and keep cheap workarounds for 10.11 servers.

### How SyncPlay works on the server

- **Four group states:** Idle, Waiting, Paused, Playing.
- **On a seek,** the group goes to Waiting, the server sends Seek to everyone, marks everyone as buffering, and waits for every member's **Ready**.
- **Checking a Ready:** the server compares the Ready's position with its own estimate. It allows 500 ms of difference; a member further off gets another Seek.
- **Resuming:** when everyone is ready, the server sends Unpause with a `When` (server time) and a `PositionTicks`.
- **v12 timeout:** a member that hasn't sent Ready within 30 s no longer holds the group. The group starts without them, or pauses.
- **Ready carries no request id,** only the item and position.
- **Messages and clock:** commands arrive over the WebSocket as `SyncPlayCommand` (`When`, `PositionTicks`, `Command`, `PlaylistItemId`, `EmittedAt`). Requests are REST calls under `/SyncPlay/*`. Clocks sync through `GET /GetUtcTime`, with NTP-style offset estimation on the client.

### Server bugs in 10.11 only (fixed in v12)

- ✔ **Stale Ready accepted:** a Ready that reports `IsPlaying=true` is never position-checked (`WaitingGroupState.cs:452`).
- ✔ **Resume can be scheduled for "now":** the 500 ms minimum compares ticks with milliseconds (`:503`).
- **No timeout for a missing Ready,** and pings are not clamped.

### Client bugs in the web client and the desktop app (the owner's bug)

1. ✔ **Ready is tied to the player's "playing" event, not to the seek finishing** (`PlaybackCore.js:114`). The desktop app's mpv bridge fires "playing" only when its coarse paused/idle state changes, and it ignores mpv's seek events.
   - **Seek while playing:** the state never changes, so **no Ready is ever sent** and the group stays in Waiting. **This matches the owner's bug.** Pause followed by Unpause is the next real state change, which finally sends Ready. On v12 the 30 s timeout would eventually start the group, but by then the stuck client is out of position.
   - **Seek while paused:** "playing" can fire before the seek lands, so a Ready with the old position goes out. The server sends another Seek, and the two can loop.
2. ✔ **The seek-wait timeout doesn't recover:** after 30 s without Ready it only seeks again. It neither pauses nor sends Ready (`PlaybackCore.js:395-398`).
3. ✔ **Drift correction is off by default** (`enableSyncCorrection = false`, `PlaybackCore.js:69`). A client that ends up out of position stays there.
4. **A past-due Unpause waits for "unpause" with no timeout,** and can later seek to a stale position.
5. **No debouncing:** every seek-bar change and every arrow-key press sends its own `/SyncPlay/Seek`, and each restarts the wait.
6. **Only Pause acts locally at once;** Unpause and Seek wait for the server.
7. **Requests are fire-and-forget,** so errors are ignored, and commands have no ordering check.
8. **Recent desktop-app fixes show the fragility.** Builds before November 2026 reported positions 1000× too small (#1290 / PR #1292) and never sent Buffering (PR #1273).

### What this means for us

- **Send Ready only after mpv's `playback-restart`,** when the seek has really finished, with the real position read at that moment. Never tie it to a play/pause state change.
- **Every wait has a timeout that recovers:** it still pauses and sends Ready, or resyncs from the group state.
- **Turn drift correction on by default:** adjust speed first, and skip only when far off.
- **Handle late commands:** use our own minimum lead time, and catch a late command up by seeking to the extrapolated position.
- **Run a client-side watchdog for a stuck Waiting state.** v12 servers recover on their own; 10.11 servers need it.
- **Send one seek per scrub,** when the drag ends.
- **Drop stale commands:** ignore commands for another playlist item, and drop stale duplicates by `When` and `EmittedAt`.
- **Check and retry every request,** and show a failure in the UI.

## Design / approach

### Reliability (most important)

- **One explicit state machine** for the group (idle, waiting, paused, playing), in its own module with no UI and no I/O, so every transition can be unit-tested.
- **One owner thread** for SyncPlay. It holds the state, receives server messages and sends commands to the player. The UI only sends intentions and reads the state (ADR-0006).
- **Report ready only when it's true:** mpv has finished the seek and has a frame ready at the target position, not when the seek command was sent.
- **Scheduled actions are run at the server's time,** using a measured clock offset, not "when the message arrived".
- **Automatic recovery:** if the group stays waiting longer than expected, or our position is off the group's by more than a threshold, resync on our own: re-report state, or ask the server for the group state and follow it. This does automatically what the owner now does by hand with pause and unpause.
- **Log every SyncPlay message and state change** with timestamps, so a glitch from a real session can be replayed in a test.

### Feel

- **Act locally at once:** pause and seek show on screen immediately. If the server decides otherwise, correct quietly.
- **Scrubbing sends one seek** when the drag ends. While dragging, show thumbnail previews (Jellyfin trickplay images).
- **A large buffer around the playhead** (mpv's back and forward cache), so most jumps need no network request.
- **Drift correction by speed:** adjust playback speed by about 1–5 % to catch up, and only jump when far off. Never a visible skip for small errors.
- **Clock sync** against the server's time endpoint, repeated during play, keeping the lowest-latency samples.

### UI

- "Watch together" on the detail card and in the player: start a group, see who's in it, leave.
- Show who paused or jumped ("Sam paused") so actions don't feel random.
- Show who the group is waiting for, if anyone.
- **Always show what's happening (owner, 2026-11-25).** Waiting is far less frustrating when you can see why. Every state where playback isn't running gets a clear, specific status, never a frozen frame:
  - "Sam jumped to 1:02:10 · getting everyone ready…", then each member's status as they become ready ("Sam ✓ · Alex loading…").
  - "Waiting for Alex (buffering)" with their progress if we have it.
  - "Starting in 3… 2… 1" style feedback for a scheduled resume, so the moment playback starts isn't a surprise.
  - "Reconnecting…" or "Resyncing…" when automatic recovery runs, so it reads as the app fixing things, not breaking.
  - If something takes unusually long, say so and offer an action ("Alex is taking a while · Continue without Alex").
- Statuses appear only after a short delay (about 200–300 ms), so fast actions don't flash a loader.

### Layer 2: only if needed

If measurements show SyncPlay's wait-for-everyone design itself is too slow, add a small server plugin with our own protocol: the person who acts goes first and the others follow within about 100 ms. Use it only when every member runs JellyRS; otherwise fall back to SyncPlay.

- Crates/modules touched: `api` (SyncPlay endpoints, the server WebSocket, time sync), `app` (SyncPlay owner thread, state machine, player hooks, UI).
- Endpoints: SyncPlay group endpoints (new/join/leave, pause/unpause, seek, buffering/ready, queue), the server time endpoint, the WebSocket for group commands. **Exact names to be confirmed from the 10.11 OpenAPI spec.**
- New dependencies: likely a WebSocket client (e.g. `tokio-tungstenite`). Justify against the dependency budget (docs/03) when the time comes.

## Task checklist

- [x] Research: server and web-client SyncPlay code read (2026-11-25); see "Why existing clients feel broken". Owner's server is v12.x.
- [ ] Reproduce the owner's "jump, then glitches" bug with the desktop app and two clients, and capture the message sequence, to confirm client bug 1.
- [ ] `api`: WebSocket connection, SyncPlay endpoints, time sync.
- [ ] State machine module and unit tests, including delayed, reordered and missing messages.
- [ ] Player hooks: true "ready" detection, timed actions, speed-based drift correction.
- [ ] Automatic recovery from a stuck group.
- [ ] UI: start, join, leave, member list, "who did what".
- [ ] Measure with two JellyRS clients over the internet: pause-to-pause delay, seek-to-resume time, drift over a full film, and how often recovery runs.
- [ ] Test a mixed group (JellyRS plus web or JMP).
- [ ] Docs: docs/04 (SyncPlay), docs/05 (timed actions, speed correction).

## Targets (to confirm once measured)

- Pause and play: under 200 ms between members on good connections.
- A jump within the buffer: everyone playing again within 1 s.
- Drift: within 50 ms after the first minute.
- Never stuck: no state needs a manual pause and unpause to leave.

## Decision log

- 2026-11-25 — Use SyncPlay, not a plugin, so friends on other clients can join (owner agreed). A plugin protocol is layer 2, only if measurements call for it.
- 2026-11-25 — Reliability before features: getting stuck after a jump is the bug to beat (owner).

## Verification

Not built. Proven by the measurements in the checklist, and by the owner and friends using it for a whole film without anyone pausing to fix the group.

## Resume here 👈

Design only; the code research is done and the owner's server is v12.x. Next: reproduce the stuck-after-jump bug with the desktop app and capture the server's messages, then start on the state machine and its tests (no server needed). Re-fetch sources from the commits named above if needed.
