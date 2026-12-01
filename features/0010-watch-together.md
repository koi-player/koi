# Feature 0010 — Watch together (SyncPlay, done properly)

- **Status:** In progress — phases 1–3 built, much of phase 4's UI too, and merged into `main` 2026-11-29. Used live with two windows on the v12 server (features/0021). Built: the server WebSocket (`crates/api/src/socket.rs`, `crates/app/src/server_events.rs`), SyncPlay requests (`api::syncplay`), the clock and group machine (`crates/app/src/together/`), the Watch together button and popover (`together_ui.rs`), the members row, notices (`notice.rs`), the Rejoin bar (`together_bar.rs`), stalls, track switches and reconnects. Open: measurement against the targets, permission handling, next episode in a group, Discord joining, and starts ~1.4 s late from an inflated ping.
- **Milestone:** M2 playback, pulled forward (2026-11-27).
- **Last worked by:** Claude, 2026-11-27 to 2026-11-29 (branch `claude/watch-together`, merged); status brought up to date 2026-11-29
- **Related docs:** [docs/04](../docs/04-JELLYFIN-API.md) (API), [docs/05](../docs/05-MPV-INTEGRATION.md) (mpv), [ADR-0006](../docs/decisions/0006-ui-thread-never-waits.md) (UI thread never waits), [features/0020](0020-discord-rich-presence.md) (Discord invites)

## Goal

Watching with friends feels like watching alone. Pause, play and jumping anywhere in the film work every time, quickly, for everyone. No one ever has to pause and unpause to "fix" the group.

This is a headline feature. Existing clients are bad at it. Friends see it in Jellyfin Media Player, all on fast connections: after a jump, playback glitches until someone pauses and unpauses.

## Scope

**In scope:**
- Jellyfin's built-in **SyncPlay**, implemented properly, so friends on other clients (web, JMP, Android TV) can still join.
- **The server connection (WebSocket) at start-up.** SyncPlay needs it, and it also brings live watched-state and library changes for the whole app.
- Start or join a group at any time from the nav bar, and control it from the player too. Join from a list of the server's groups, or from Discord (features/0020).
- Reliability first: an explicit state machine, automatic recovery, and tests that simulate bad timing.

**Out of scope (for now):**
- Our own sync protocol through a server plugin (layer 2 below).
- Chat, reactions, voice.
- Each member choosing their own quality or subtitles inside a group, beyond what SyncPlay allows. (Each member keeps their own audio and subtitle choice: SyncPlay doesn't share tracks.)
- Group queues beyond the item being watched (shuffle, reorder). The next episode comes in phase 6.
- Remote control from other devices (`Play`, `Playstate`, `GeneralCommand`). They arrive on the same socket and are easy to add later.

## Why existing clients feel broken (researched 2026-11-25)

Read from the source: server `jellyfin` master @ `6b786b3` and `release-10.11.z` @ `1fbd8739`; web client `jellyfin-web` master @ `0ba6ca6`; desktop app `jellyfin-desktop` (formerly Jellyfin Media Player) master @ `7093013`. Points marked ✔ were also re-checked by hand. **Nothing has been reproduced live yet;** the explanation of the observed bug is inferred from the code.

**The test server runs v12.x.** The server now numbers releases v12 (v12.4 is from 2026-10-26). The server bugs below are fixed in v12, so **the observed glitch comes from the clients.** We target v12 and keep cheap workarounds for 10.11 servers.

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

### Client bugs in the web client and the desktop app (the observed bug)

1. ✔ **Ready is tied to the player's "playing" event, not to the seek finishing** (`PlaybackCore.js:114`). The desktop app's mpv bridge fires "playing" only when its coarse paused/idle state changes, and it ignores mpv's seek events.
   - **Seek while playing:** the state never changes, so **no Ready is ever sent** and the group stays in Waiting. **This matches the observed bug.** Pause followed by Unpause is the next real state change, which finally sends Ready. On v12 the 30 s timeout would eventually start the group, but by then the stuck client is out of position.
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

## The protocol, as read from the server (2026-11-27)

Read from `jellyfin/jellyfin` master and `jellyfin-web` master. **Every SyncPlay, WebSocket and auth file is identical on master and `release-12.z`**, so this is v12, the test server. Differences on 10.11 are noted.

### Connection

- **Socket:** any WebSocket upgrade with valid auth (`/socket` by convention).
- **Auth:** the `Authorization: MediaBrowser Token=…, DeviceId=…, Client=…` header Koi already sends, or the `ApiKey` query. **The `api_key` query is refused on v12** (`EnableLegacyAuthorization` defaults to false; it was on in 10.11).
- **One session:** the socket and every REST call must use the same token, `DeviceId` and `Client`. The server keys a session on app + device + user, and sends SyncPlay messages to that session's socket. No `/Sessions/Capabilities` call is needed for SyncPlay.
- **Message format:** `{MessageType, Data, ServerId, MessageId}` from the server; `{MessageType, Data}` from us.
- **Keep-alive:** on connecting, the server sends `ForceKeepAlive` with `Data = 60` (seconds).
  - Only a client `{"MessageType":"KeepAlive"}` counts as a keep-alive.
  - The server reminds a socket that has been quiet for 45 s, and drops it after 60 s.
  - **On v12, a dropped socket ends the session, and with it the group membership.** So keep-alives must be reliable (we send one every 20 s), and a reconnect has to rejoin the group.

### Requests (`/SyncPlay/…`, all POST unless noted)

- **Group:**
  - `New {GroupName}` returns `GroupInfoDto`.
  - `Join {GroupId}`, `Leave`, `GET List`, `GET {id}`.
- **Queue:**
  - `SetNewQueue {PlayingQueue: [ItemId], PlayingItemPosition, StartPositionTicks}`.
  - `SetPlaylistItem`, `NextItem` / `PreviousItem {PlaylistItemId}`, `Queue`, `RemoveFromPlaylist`, `MovePlaylistItem`, `SetRepeatMode`, `SetShuffleMode`.
- **Playback:**
  - `Unpause`, `Pause`, `Stop`, `Seek {PositionTicks}`.
  - `Buffering` / `Ready {When, PositionTicks, IsPlaying, PlaylistItemId}`.
  - `SetIgnoreWait {IgnoreWait}`.
- **Clock:** `Ping {Ping: ms}`, and `GET /GetUtcTime`, which needs no auth and returns `{RequestReceptionTime, ResponseTransmissionTime}`.
- **Who may:** the user's `SyncPlayAccess` is `CreateAndJoinGroups`, `JoinGroups` or `None`. Creating needs the first; listing and joining need either.
- **Errors arrive on the socket,** not as HTTP errors: `NotInGroup`, `GroupDoesNotExist`, `LibraryAccessDenied`.

### Messages from the server

- **`SyncPlayCommand`:** `{GroupId, PlaylistItemId, When (UTC), PositionTicks, Command, EmittedAt}`. `Command` is `Unpause`, `Pause`, `Stop` or `Seek` (strings).
- **`SyncPlayGroupUpdate`:** `{GroupId, Type, Data}`.

| `Type` | `Data` |
| --- | --- |
| `GroupJoined` | `GroupInfoDto {GroupId, GroupName, State, Participants: [user name], LastUpdatedAt}` |
| `UserJoined`, `UserLeft` | user name |
| `GroupLeft` | group id |
| `StateUpdate` | `{State: Idle/Waiting/Paused/Playing, Reason}` |
| `PlayQueue` | `{Reason, Playlist: [{ItemId, PlaylistItemId}], PlayingItemIndex, StartPositionTicks, IsPlaying, …}` |
| `NotInGroup`, `GroupDoesNotExist`, `LibraryAccessDenied` | (none) |

`StartPositionTicks` already includes the time played since the group started, so a joiner can start at the right spot.

### What the server does

- **When it schedules things:** `When = now + max(2 × the highest member ping, 500 ms)`. On 10.11 the 500 ms floor is broken, so there is effectively none.
- **Seek while playing:** the group goes to Waiting, sends Seek to everyone, marks everyone buffering, and waits for every Ready. Then it sends Unpause at a `When`.
- **Checking a Ready:**
  - The position is extrapolated: `PositionTicks + (now − When)`, ignoring that elapsed part if it is beyond ±2 s, or if not playing.
  - Allowed off by **±500 ms**. v12 widens that to ±60 s for a member that is playing and didn't jump (catching up after buffering). 10.11 skips the check when `IsPlaying`.
  - Too far off, and the member gets another Seek.
  - A Ready for the wrong playlist item gets a PlayQueue.
- **v12 wait timeout:** a group waiting 30 s for someone's Ready starts (or pauses) without them; the server checks every second. **10.11 has no timeout.**
- **Joining while playing:**
  - The group goes to Waiting, and the others get Pause.
  - The joiner gets `GroupJoined`, then `PlayQueue` (with the current position).
  - Once the joiner sends Ready, everyone gets Unpause.
- **Buffering while playing:** everyone else is paused until that member sends Ready.

### How the web client does it (for comparison, not to copy)

- **Clock:** NTP-style offset from `/GetUtcTime`. It keeps the lowest-delay of the last 8 samples, sampling every 1 s for the first 3, then every 60 s, and sends `Ping = delay / 2`.
- **A late `Unpause`:** it plays at once, then jumps to the extrapolated position.
- **Drift correction is off by default.** When turned on: speed `1 + diff/1000` for 60 ms–3 s off; a jump at 400 ms or more.

## Design

### Pieces and threads (ADR-0006: the UI thread never waits)

```
                 ┌──────────── api crate ────────────┐
                 │ socket.rs   WebSocket, typed msgs  │
                 │ syncplay.rs REST requests, DTOs    │
                 │ time.rs     /GetUtcTime            │
                 └────────────────────────────────────┘
                          ▲                ▲
   server_events task ────┘                │
   (connect, keep-alive, reconnect,        │
    hands out messages)                    │
        │ UserDataChanged / LibraryChanged │
        │ / server restarting → UI events  │
        │                                  │
        │ SyncPlay messages                │
        ▼                                  │
   together task ── owns the group ────────┘
   ├─ machine.rs  pure state machine (no I/O, no clock reads)
   ├─ clock.rs    server-time offset, ping
   └─ timers      runs scheduled commands at server time
        │ player commands             ▲ player observations
        ▼                             │ (seek done at X, buffering,
   player (mpv control/events threads)   paused, position)
        ▲
   UI: intentions (pause, seek, leave…) → together task; reads a
       snapshot (members, state, "Sam paused") to draw
```

- **`server_events`** starts after sign-in or a restored session, and stops on sign-out.
  - It reconnects with backoff: 1 s, 2 s, 5 s, then every 10 s.
  - It sends `KeepAlive` every 20 s, and at once when the server sends `ForceKeepAlive`.
  - A reconnect while in a group triggers a rejoin (v12 dropped us from it).
  - A new dependency: **`tokio-tungstenite`** with rustls, using the `ring` provider we already have. To be justified in docs/03; nothing in the tree speaks WebSocket.
- **`together/machine.rs`** is the heart, and all of it is unit-tested.
  - Inputs: server messages, player observations, the user's intentions, timer firings, and the current server time (always passed in, never read).
  - Outputs: player commands (now, or at a time), server requests, and status for the UI.
  - Group states: `Idle`, `Waiting`, `Paused`, `Playing`, mirroring the server. Our own sub-states: `Seeking { target, since }` and `Starting { at }`.
- **`together` task:** one owner for the group. It runs the machine, owns the timers and the clock, and makes the REST calls. It checks and retries every request, and turns a failure into a status the UI shows.

### The rules that fix what other clients get wrong

1. **Ready only when it's true.** After a Seek command, send `Ready` only once mpv's `playback-restart` for *that* seek has come (numbered, like loads already are), with the position read at that moment. Never tie it to play/pause state changes. This was the observed bug in JMP.
2. **Every wait recovers on its own.**
   - A seek that hasn't finished in 10 s: send `Ready` with the real position anyway, and let the server correct us.
   - A group in Waiting for longer than 10 s: the status says so and offers "Continue without them". That is simply our Play: `Unpause` in a waiting group starts without whoever isn't ready. *(Changed while building, 2026-11-27: no automatic Unpause. It would wrongly start a group that meant to stay paused. On v12 the server's own 30 s timeout does it properly; on 10.11 the user has the button.)*
   - No status is ever a frozen frame (see UI).
3. **Scheduled commands run at server time,** using the measured clock offset.
   - **Late Unpause:** play at once and jump to `PositionTicks + (serverNow − When)`.
   - **Late Pause:** pause and jump to the group's position.
4. **Drift correction is on by default.** Compare our position with the group's every second while playing.
   - Under 50 ms: nothing.
   - 50 ms–2 s: speed 0.95–1.05 until within 20 ms. (Never the web client's up-to-±100%; it is audible.)
   - Over 2 s: a jump, then Ready.
5. **One request per user action.** Scrubbing sends one Seek, when the drag ends. Arrow-key jumps within 400 ms fold into one.
6. **Stale or duplicate commands are dropped:** another `PlaylistItemId`, or the same `(When, Command, PositionTicks)` again.
7. **Act locally at once.**
   - Pause pauses here immediately; the server's own Pause then lines us up.
   - A jump moves the picture here at once. The server's Seek to the same spot is then already done, and we only report Ready.
8. **The clock:**
   - `/GetUtcTime` every 1 s for 5 samples, then every 30 s. Keep the lowest-delay sample of the last 8.
   - Send `Ping` after each sample. The server uses the highest member ping to decide how far ahead to schedule.

### Player hooks needed (`player.rs`, `player/control.rs`)

- **Numbered seeks,** with the event "seek N finished at position X" taken from `PlaybackRestart`. Loads are already numbered this way.
- **mpv's own pause state** (observe `pause`), next to the UI's record of what it asked for.
- **`paused-for-cache`** is already observed. It becomes `Buffering` / `Ready` for the group.
- **A "group mode"** in which `Act::Pause` / `Act::Seek` in `app.rs` go to the together task instead of straight to mpv. The local feel still applies (rule 7).

### UI (decided 2026-11-27)

- **A Watch together entry in the nav bar,** always there (the shell's bar, features/0012). It opens a panel with two choices:
  - **Start a group.** It is created at once and starts empty (the server's Idle state). Whatever anyone then plays, from Home, a detail card or search, plays for the whole group (`SetNewQueue` with that item and its start point).
  - **Join a group:** the server's groups (`GET /SyncPlay/List`) with their members and what they're watching.
- **While in a group,** the nav-bar entry shows that: the group's name and the members' avatars. From it you can see who's in, copy or send an invite (Discord), and **leave**.
- **In the player,** the group's controls too:
  - the members, and a leave button;
  - **who did what:** "Sam paused" or "Sam jumped to 1:02:10", for 3 s. The server doesn't say who did it, so we infer it from `StateUpdate.Reason` and our own actions, and fall back to plain "Paused" / "Jumped to 1:02:10";
  - **waiting:** a status that always says why. It appears after 250 ms, so fast actions don't flash it:
    - "Getting everyone ready…", with each member as they are ready;
    - "Waiting for Alex";
    - "Starting…";
    - "Reconnecting…" / "Resyncing…";
    - after 10 s, "Alex is taking a while · Continue without them" (`SetIgnoreWait` for that wait).
- **Closing the player keeps you in the group,** which goes back to idle, ready for the next pick. Only Leave leaves.
- **No permission** (`SyncPlayAccess: None`): no Watch together entry. `JoinGroups` only: Join, but no Start.

### Discord (features/0020)

- **While a group is active,** the presence becomes **Playing** with a public party, because invites only work for Playing (tested 2026-11-27). Outside a group it stays **Watching** (2026-11-27).
  - Party id: a hash of the group id.
  - Size: `[members, max(10, members + 1)]`, since SyncPlay has no limit.
  - Join secret: server address and group id.
- **Join from Discord:** Koi is signed in to that server → `Join`. Signed in elsewhere → "Sign in to *Server* to join Sam". Every member needs an account on the host's server; Discord can't change that.

### Testing

- **Unit tests on `machine.rs`:**
  - seek while playing;
  - seek while paused;
  - late Unpause;
  - a Ready that never comes;
  - commands reordered or repeated;
  - joining mid-film;
  - another member buffering;
  - the socket dropping during Waiting.
  
  Each test is a scripted timeline of messages and observations, with the expected commands and requests.
- **`api` tests with `wiremock`** for the REST calls. The socket gets a small local test server (`tokio-tungstenite` can serve too).
- **Two Koi on one PC as two users:** needs a dev setting for a separate data folder (config, device id, cache), e.g. `KOI_DATA_DIR`. Without it, both copies share one config and one device.
- **Live:** two Koi over the internet, then Koi plus the web client.
  - Measure: pause-to-pause delay, seek-to-resume time, drift over a whole film, and how often recovery runs.
- **Every SyncPlay message and state change is logged with timestamps,** so a glitch from a real evening can be turned into a test.

## Phases and task checklist

- [x] Research: server and web-client code (2026-11-25); exact protocol from v12 source (2026-11-27).
- [x] **1. Server connection** (2026-11-27). Built, tested, and **seen working against the test v12 server**: connected at start-up, held for over 2.5 min (past the 60 s timeout), and a watched-state change reloaded Home 2.0 s later (the reload took 0.4 s).
  - [x] `api::socket`: WebSocket, `Authorization` header, typed messages. Tests: message parsing, the address, and a local WebSocket server that checks the header and the keep-alive answer (`crates/api/tests/socket.rs`).
  - [x] `app::server_events` task: starts with the signed-in client (sign-in and restore), keep-alive every 20 s and on `ForceKeepAlive`, reconnect 1/2/5/10 s, stops when dropped (sign-out, failed client). A refused token stops it.
  - [x] `UserDataChanged` and `LibraryChanged` reload Home 2 s later, folded together; so does reconnecting after a drop. A server restart is logged only; no notice on screen yet.
  - [x] docs/03 (dependency) and docs/04 §4.8 (the socket, corrected: no `api_key` on v12).
  - [x] (2026-11-28) On each connection, Koi reports its capabilities (`POST /Sessions/Capabilities/Full`):
    - its logo as `IconUrl` (the Discord CDN copy, `brand::LOGO_URL`; the repository is private);
    - `DisplayMessage` as a supported command.
    
    The dashboard's "Send message" now shows in Koi as a dialog, closing by itself after the time the sender set. Remote control is not offered yet (`SupportsMediaControl: false`).
- [x] **2. SyncPlay core, no UI** (2026-11-27). Built and tested; not wired to anything yet.
  - [x] `api::syncplay`: every request in "The protocol", `GET /GetUtcTime`, and `Command`, `GroupUpdate` and `Report` typed. The socket now hands out typed SyncPlay messages. `api::time` reads and writes the server's timestamps to the millisecond, with no date library.
  - [x] `together/clock.rs`: NTP-style offset and ping, from the lowest-delay of the last 8 samples. Five samples a second apart, then one every 30 s.
  - [x] `together/machine.rs` (+ `machine/commands.rs`, `machine/timing.rs`): the pure state machine. `step(now, input) → [player commands, server requests]`, `next_deadline()`, and `status()` for the UI.
  - [x] Timeline tests (`machine/tests.rs`, 9):
    - a jump while playing (Ready only after the seek lands, with where it landed);
    - a seek that never lands;
    - an on-time and a late Unpause;
    - repeated and stale commands;
    - joining mid-film;
    - drift by speed and by a jump;
    - our own jumps (shown at once, folded, not redone);
    - a stall against a blip;
    - reconnect and a long wait.
    
    One of them caught a real bug while building: after a scheduled Pause, the machine still thought the player was playing, and "corrected" 15 s of drift that wasn't there.
- [x] **3. Wired up** (2026-11-28), with a plain dialog to test it. Not yet tried live.
  - **Driven from the UI thread** (`together/driver.rs`, `app/group.rs`), not a task of its own. *Changed while building:* the machine is pure and takes microseconds, the player is already driven from there without waiting, and network requests still go to the runtime. A task would have added two channels and nothing else.
  - **Player:**
    - numbered seeks that report when they land (`player::seek` returns the number; `seek_landed`, from mpv's `playback-restart`);
    - `set_paused`;
    - a group's item loads unmuted but paused (`hold_paused`, `unmute_paused`);
    - the first frame (`video_ready`) is reported as the machine's `Loaded`;
    - `paused-for-cache` is reported as `Stalled`;
    - the position goes to the machine every frame.
  - **The live connection** passes SyncPlay commands and updates to the app, and samples the server's clock: five times a second apart, then every 30 s. Each sample sends `Ping` while in a group.
  - **Group mode:** in a group, the player's pause and jumps go to the machine (`group_act`), and Play anywhere sets the group's queue (`group_play`, `SetNewQueue`). The server's queue update then loads the item everywhere. Requests are tried twice.
  - **A Watch together button in the bar, beside search** (2026-11-28), lit while in a group. It opens a plain dialog: start a group (`<user>'s group`), join one of the server's, or see who's in yours and leave.
  - **A status line over the player:** "Getting ready…", "Waiting for everyone…", "Starting…", "Paused", "Jumped to 1:02:10", "Sam joined".
  - **A reconnect rejoins the group.**
- [x] **Feedback after the first live run** (2026-11-28):
  - **Popover:** the group opens as a popover from the bar's button and from a new one in the player (`together_ui.rs`), not a dialog.
  - **Members as pictures,** with the name on hover. Pictures come from looking the server's users up by name (`api::Client::users`: `/Users` for an admin, otherwise `/Users/Public`), loaded once per name.
  - **Over the player's play pill:** the members' pictures, each with a state badge (ready ✓, loading, playing, paused, waiting).
    - Only our own badge is exact. SyncPlay reports the group's state, not each member's, so the others show the group's.
    - The row stays up while someone is loading or the group waits.
  - **Closing the film stops it for the whole group** (`Request::Stop`). SyncPlay has no host, so anyone closing does it.
  - **Player buttons:** Watch together and a Cast placeholder are glass buttons at the player's top right, mirroring Back. The members' row sits at the right, over the bar.
  - **A notice at the top of the window** (`notice.rs`): a glass drop falls from the top edge and widens into a capsule with its words; it narrows and rises away when done. It shows:
    - the group's states and happenings ("Getting ready…", "Waiting for everyone…", "Sam joined", "Paused", "Jumped to 1:02:10"), on any screen;
    - messages from the server (in place of their dialog).
  - **The first live run, measured:**
    - pressing Play to playing (alone): about 2 s;
    - joining mid-film to both playing: about 2.8 s;
    - pause and play: all members get the same command, to the millisecond.
    - **Open issue:** the server schedules starts 1.35 s ahead, twice the highest reported ping (about 675 ms), where a real round trip is far shorter. Likely a clock sample that included opening a connection. To fix, so starts and jumps don't wait about a second longer than needed.
- [~] **4. UI:** start, members, status line (now notices), join list and leave are built — see the feedback above and `git log` 2026-11-28/29. Left: permission handling (`SyncPlayAccess`), the group's name and copy/send invite.
- [ ] **5. Testing setup and measurement:** `KOI_DATA_DIR`, two-client runs, the targets below, a mixed group with the web client.
- [ ] **6. Next episode in a group** (the group queue, `NextItem`).
- [ ] **7. Discord:** party, secret and Join (features/0020).
- [ ] Docs: docs/04 (socket, SyncPlay), docs/05 (timed actions, speed correction), docs/03 (dependency).

## Targets (to confirm once measured)

- Pause and play: under 200 ms between members on good connections.
- A jump within the buffer: everyone playing again within 1 s.
- Drift: within 50 ms after the first minute.
- Never stuck: no state needs a manual pause and unpause to leave.

### Layer 2: only if needed

If measurements show SyncPlay's wait-for-everyone design itself is too slow, add a small server plugin with our own protocol, in which the person who acts goes first and the others follow within about 100 ms. Use it only when every member runs Koi; otherwise fall back to SyncPlay.

## Decision log

- 2026-11-25 — Use SyncPlay, not a plugin, so friends on other clients can join. A plugin protocol is layer 2, only if measurements call for it.
- 2026-11-25 — Reliability before features: getting stuck after a jump is the bug to beat.
- 2026-11-27 — Connect to the server's WebSocket at start-up, not only for watch-together. It is the first phase.
- 2026-11-27 — Target v12, the test server. Keep 10.11 working where it's cheap: our own wait watchdog, plus `SetIgnoreWait`.
- 2026-11-27 — Drift correction on by default, by speed within ±5%.
- 2026-11-27 — Discord: Watching outside a group, Playing (joinable) while a group is active.
- 2026-11-27 — A group is started from the nav bar at any time, before anything is picked; it is controlled from the nav bar and the player.
- 2026-11-27 — The first version covers one film or episode; the next episode in a group comes later (phase 6).
- 2026-11-27 — `tokio-tungstenite` approved for the server WebSocket.
- 2026-11-28 — v12 ends a member's stall with **state updates only** (Waiting → Playing, no Unpause for the one who stalled; seen in the logs). The machine now plays on by itself when the group is Playing again and it is standing still with an anchor and nothing pending (`play_with_group`).
- 2026-11-28 (trade-off chosen here) — Pausing more than 1 s behind the group **takes the group back** to the pauser (Pause, then Seek to where they are) instead of jumping them past what they haven't seen. The others rewind that much.
- 2026-11-28 — Closing the film **no longer stops it for everyone** (reverses the earlier rule): the group goes on without waiting for us (`SetIgnoreWait`), its menu offers *Back to the film* (loads it where the group is, playing), and playing something else in the group brings us in again.
- 2026-11-28 — Small offsets are taken up by speed, not a jump: under 0.3 s at a pause or start; and an Unpause that cancels a Pause not yet due (the server letting someone join) never jumps back. A group started over a playing film keeps playing (its queue is set ahead by the server's start delay).
- 2026-11-28 — A dropped connection is not leaving: the group is kept, "Reconnecting…" shows, and it is rejoined on reconnect. Dev menu (F1): *Drop the connection for 5 s*.

## Verification

Phases 1–3: timeline tests on the machine, `api` tests, and live runs with two windows (numbers above). The feature is proven by the measurements above, and by friends using it for a whole film without anyone pausing to fix the group.

## Resume here 👈

Merged and used live with two windows (a dev or `perf` build; New window is in the account menu, features/0021). 2026-12-01: tried by four people; a jump to the film's end made everyone seek over and over (L-0043: fixed, with a guard test). The same log shows the speed correction hunting every frame; it is now at most every half second. Not yet tried live again, and the next film in a group after one that ended is still to look at. Next:
1. **The late start:** the server schedules starts about 1.4 s ahead because the reported ping is inflated (likely a clock sample that included opening a connection). Fix the sampling, then measure.
2. **Phase 5, measurement:** two clients over the internet, then Koi with the web client; check the targets below. `KOI_DATA_DIR` was not needed — windows have their own folders (`KOI_WINDOW`).
3. **Permission handling:** no Watch together entry without `SyncPlayAccess`; Join only with `JoinGroups`.
4. **Phase 6:** next episode in a group (`NextItem`, the group queue).
5. **Phase 7:** Discord party and joining ([features/0020](0020-discord-rich-presence.md)).
6. **Who is still watching** after someone closes the film needs the Koi Enhanced server plugin ([ADR-0011](../docs/decisions/0011-koi-server-plugin.md)); playback reporting, which it reads, is built (`crates/app/src/playstate.rs`).
7. Docs: check that docs/04 (the socket, SyncPlay) and docs/05 (timed actions, speed correction) cover what was built.

The log (`together:` lines) shows every command and group update.

## History

### Resume note as of 2026-11-28


**Phase 3 is wired up** (2026-11-28). To try it, with two windows (features/0021, a dev or `perf` build):
1. The first account: the **Watch together** button (beside search) → **Start a group**.
2. Window 2 as TestUser: **Watch together** → **Join**.
3. Either one plays a film: both should load it, get ready, and start together. Pause, play and jumps from either should follow in both.

The log (`together:` lines) shows every command and group update. Next: try it live and measure; then phase 4, the proper nav-bar entry and statuses.
