# Feature 0020 — Discord Rich Presence, and joining a watch-along from Discord

- **Status:** In progress — presence merged into `main` 2026-11-29 and seen in Discord (Watching *title*, the poster, time left; local IPC, no new crates). Not built: Playing with a party while in a watch-together group, joining a group from Discord. Settings → Discord is built (features/0023): on/off, films/shows/music, while paused, poster, invites (stored; it takes effect when joining from Discord is built).
- **Milestone:** presence alongside M2 playback; joining after [0010 — Watch together](0010-watch-together.md)
- **Last worked by:** Claude, 2026-11-27; status brought up to date 2026-11-29
- **Related docs:** [ADR-0006](../docs/decisions/0006-ui-thread-never-waits.md) (UI thread never waits), [features/0010](0010-watch-together.md) (SyncPlay), [docs/03](../docs/03-TECH-STACK.md) (dependency budget)

## Goal

1. **Presence:** while the player is open, the user's Discord profile says "Watching *Dune*", with the year or `S2 · E1`, and the time left counting down. "Paused" when paused. Gone when the player closes or the app quits.
2. **Joining (later):** when the user is in a watch-together group, friends see **Join** on that presence in Discord. Pressing it opens Koi and puts them in the same SyncPlay group.

## Scope

**In scope:** step 1 now. Step 2 is designed below; it needs SyncPlay groups (0010) first.

**Out of scope:** The Discord Social SDK (see "Research"). A settings-page switch, which comes when Settings is built (the config key exists now).

## Research (2026-11-27)

An earlier agent's write-up on this could not be found (not in the repo, the worktrees, or past session transcripts), so this was redone from Discord's docs.

**Two ways to talk to Discord:**
- **Local IPC.** This is what nearly every media app's presence uses (Plex Rich Presence, Jellyfin-RPC, PreMiD). The Discord desktop app listens on `\\.\pipe\discord-ipc-0…9` (Windows), or a Unix socket in `$XDG_RUNTIME_DIR` (also in Flatpak and Snap subfolders). Each frame is an opcode and a length, both little-endian `u32`, then JSON. The app sends a handshake `{v:1, client_id}`, waits for `READY`, then sends `SET_ACTIVITY {pid, activity}`. No OAuth and no extra library. Discord's RPC page says unapproved apps can only use RPC with listed testers. That is about the authenticated RPC commands; plain `SET_ACTIVITY` over IPC works for any application ID, as all the apps above show.
- **Discord Social SDK** (March 2025, replaces the old Game SDK). This is a C++ library. It supports invites, lobbies, and accounts that aren't linked to Discord. It would need FFI and a binary dependency per OS: too much for presence, but the fallback for joining if IPC joining turns out not to work any more.

**Activity fields used:**
- `type: 3` shows "Watching".
- `status_display_type: 2` makes the member list show the `details` line, so people see "Watching Dune" instead of "Watching Koi".
- `details` and `state` must each be 2–128 characters.
- `timestamps.start` and `timestamps.end` are in Unix milliseconds. With both set, Discord shows the time left. The docs don't promise a progress bar; recent clients draw one for Watching.
- `assets.large_image` is a key of an image uploaded to the application, or an external `https` URL.
- Discord accepts about 5 updates per 20 s and queues the rest.

**Joining a watch-along (how invites work):** Discord says invites are "powered entirely by Rich Presence".
- The activity carries `party {id, size: [current, max]}` and `secrets.join`. Discord then shows **Ask to join** and lets members **Invite** from the chat's + menu.
- The secret goes only to someone a party member accepts. Discord starts their copy of the app through a registered launch command and sends it an `ACTIVITY_JOIN` event with the secret. The app has to `SUBSCRIBE` to `ACTIVITY_JOIN` (and `ACTIVITY_JOIN_REQUEST` for Ask to Join) after connecting.
- The old `discord-rpc` library registered the launch command as a URL protocol, `discord-<application id>://`, under `HKCU\Software\Classes` on Windows (a `.desktop` file on Linux, and `RegisterURL` on macOS). The Social SDK's `RegisterLaunchCommand` does the same. A friend therefore needs Koi installed and started at least once.
- A cold start holds the join for 180 s.
- **Unverified:** whether join over plain IPC still works in 2026 (the IPC docs list the commands and events but recommend the Social SDK). Custom buttons are known not to show alongside join secrets.

## Design / approach

**Presence (built):**
- `discord.rs`: one tokio task owns the IPC connection (ADR-0006). If Discord isn't there, it tries again every 15 s, quietly. The UI hands it the newest `Watching` through a `watch` channel. A change is only a change when the title, subtitle, play/pause, or the clock moves by more than 2 s, so a film playing normally sends nothing. Updates are at least 2 s apart.
- `discord/ipc.rs` handles frames and connecting; `discord/activity.rs` turns `Watching` into Discord's JSON (pure, tested).
- `app.rs` (`KoiApp::watching`) builds `Watching` every frame from the open player: the item's card title and subtitle, plus `player::playback()`.
- Config: a `[discord]` table with `enabled` (default on) and `client_id` (empty means Koi's own application). `KOI_DISCORD_CLIENT_ID` overrides it for one run. Scenario runs never show presence.

**Joining (next, after 0010):**
- When in a SyncPlay group, set:
  - `party.id`: a hash of the server ID and group ID, so it reveals neither.
  - `party.size`: `[members, 0]`.
  - `secrets.join`: the server address and the group ID, encoded.
- On connect, register the `discord-<id>://` protocol (`HKCU`, no admin rights) pointing at the running exe, and `SUBSCRIBE` to `ACTIVITY_JOIN` and `ACTIVITY_JOIN_REQUEST`.
- On `ACTIVITY_JOIN`: decode the secret. If the friend is signed in to that server, join the group (`/SyncPlay/Join`). Otherwise, open the setup at that server with a note ("Sign in to *Server* to join Sam"). Jellyfin needs everyone in a group to have an account on that server; Discord can't change that.
- Ask to Join requests show in the app as a prompt (accept or decline → `SEND_ACTIVITY_JOIN_INVITE` / `CLOSE_ACTIVITY_REQUEST`).
- One instance only: a second launch from the protocol passes its secret to the running app instead of opening a second window.

- Crates/modules touched: `app` (`discord.rs`, `discord/`, `config.rs`, `app.rs`).
- New dependencies: **none**. The pipe and socket come from tokio's `net` (already enabled); tokio's `io-util` feature was added for `read_exact` and `split`. JSON uses `serde_json`, and message nonces use `uuid`.

## Task checklist

- [x] Research: IPC protocol, activity fields, the invite/join flow, Social SDK vs IPC.
- [x] IPC client (Windows pipe, Unix socket), reconnect, ping/pong, rate spacing.
- [x] "Watching" activity from the open player, with the time left and Paused.
- [x] Config `[discord]` (`enabled`, `client_id`), env override; off in scenarios.
- [x] Tests: frame encoding, activity JSON, change detection (6).
- [x] Koi application registered (ID `1575144366723309588`, in `DISCORD_CLIENT_ID`). Icon asset `koi`: still to confirm it is uploaded.
- [x] The poster as the picture (per server since 2026-12-03, `[servers."<address>"] discord_posters`, off by default; only for an `https` server), the app icon as the small badge. `api::Client::public_image_url` builds the URL without the token.
- [x] Invite test switch (`KOI_DISCORD_INVITE_TEST=1`, `discord/invite_test.rs`): a dummy party and secret, subscribing to join, join-request and invite events, auto-accepting Ask to Join, logging all of it; launch protocol registered under `HKCU`. `KOI_DISCORD_PIPE=N` picks Discord's socket N (a second Discord on the same PC).
- [x] Invite test, sending side: **works** as Playing with a public party (see "Invite test results").
- [ ] Invite test, receiving side: a friend's Koi receiving `ACTIVITY_JOIN` with the secret (round trip).
- [x] Decide: Playing whenever joinable (invites), or Watching without invites. **Decided 2026-11-29: Playing while in a watch-together group, Watching otherwise.**
- [~] Verify live with Discord running: shown with its poster during the invite tests (2026-11-27); counting down, Paused, clearing on close and on quit not recorded.
- [x] Settings → Discord (features/0023): on/off applied live, per kind (films, shows, music), while paused, poster, invites. Config `[discord]` keys `enabled`, `invites`, `movies`, `shows`, `music`, `while_paused`.
- [ ] Joining, after 0010's groups exist (design above).

## Decision log

- 2026-11-27 — IPC, not the Social SDK: no FFI or binary dependency, and it covers presence fully. The SDK stays the fallback for joining.
- 2026-11-27 — Posters: the server's own image URL, without the token. This sends the server's address to Discord; Discord shows viewers its own proxied copy. `posters = false` turns it off.
- 2026-11-27 — Invites need type Playing (test above). Watching gets none. Open: show Playing while in a watch-together group, Watching otherwise.
- 2026-11-29 — Playing (with the party and Join) while in a watch-together group, Watching otherwise.
- 2026-11-29 — Joining needs a single-instance hand-off that doesn't exist: every Koi start, release or not, is its own process and opens a main window (extra windows are processes too, features/0021). A second start from `discord-<id>://` must find the running Koi (a lock per data folder), hand it the secret over a local pipe, and quit. The launch protocol is registered by official builds only (the installer for an installed Koi, the app itself when portable), never by Koi Dev outside the invite test.
- 2026-11-27 — The join secret is **not** wired to anything yet: it will carry the native SyncPlay group (0010), not an item and position. Only the invite test exists, to find out whether invites work over IPC at all.
- 2026-11-27 — The clock is sent as wall-clock start and end times, so Discord counts by itself; we send only on play, pause, or a jump.
- 2026-12-02 — Koi's icon links to the repository (`small_url`, or `large_url` when the icon is the large image), so friends who see the presence can find out what Koi is. The poster links nowhere. Discord documents both fields as making the image a clickable link (1–256 characters; Social SDK `ActivityAssets`, checked 2026-12-02), and IPC libraries send them the same way. Not yet seen live; the docs don't say whether the user can click their own status, only that buttons show to others only.
- 2026-12-03 — The poster is off by default and chosen per server (Settings → Discord, *On this server*, with a warning). Discord's proxied copy still carries the server's original address in its link, so the address is visible to anyone who looks; that is a choice per server, not a default. The old `[discord] posters` key is no longer read.

## Invite test

Needs two Discord accounts. Either two PCs, or one PC with Discord and Discord Canary (or PTB) signed in to different accounts. Canary usually takes socket 1.

1. **Host:** start Koi with `KOI_DISCORD_INVITE_TEST=1`, and play something. Account A's profile should show "Watching …", with a party ("1 of 4").
2. **Friend:** start a second Koi with `KOI_DISCORD_INVITE_TEST=1` and `KOI_DISCORD_PIPE=1`, so it talks to account B's Discord.
3. Try each:
   - **Invite:** in a DM with B, A uses + → "Invite to Watch Koi". B presses Join.
   - **Ask to Join:** B opens A's profile and asks to join.
4. Read the log (`%LOCALAPPDATA%\Koi Dev\cache\logs\koi.log` for a local build, `Koi\cache\logs` for a release, lines with `discord invite test`):
   - `JOIN received … round_trip=true` on the friend's side means joining over IPC works end to end.
   - An `ERROR` answer to `SUBSCRIBE` or `SEND_ACTIVITY_JOIN_INVITE` means IPC doesn't allow it, and the Social SDK is the way.

## Invite test results (2026-11-27)

| Try | Discord's flags | + menu invite | Notes |
| --- | --- | --- | --- |
| Watching, party `[1,4]`, secret, no privacy | 3 (instance, join) | no | Banner "Koi supports game invites" shown |
| Playing, the same | 3 | no | |
| Watching + `party.privacy: 1` + `supported_platforms: ["desktop"]` | 195 (+ friends, + voice channel) | no | |
| **Playing + privacy 1 + desktop** | 195 | **yes** | Friend's card said "joined" |

What this shows:
- Discord offers invites only for a **Playing** activity, and only with a **public party** (`privacy: 1`) and the desktop platform. Watching never offered one.
- This all works over the local IPC: no Social SDK, no OAuth, and an unverified application.
- **Not seen yet:** the friend's Koi receiving `ACTIVITY_JOIN`. On the first run no Koi was running on the friend's side, so nothing on this PC received the join. Next run: the friend runs Koi with `KOI_DISCORD_INVITE_TEST=1` and presses Join, then checks their log for `JOIN received … round_trip=true`. Also try it with Koi closed: Discord should start Koi through `discord-<id>://`, but a Koi started that way has the test off, so it won't subscribe. The real version must subscribe always, not only in the test.
- Other details: the poster is pixelated in Discord even at 1024px. The server sends it sharp; Discord fits a tall image into a square. Jellyfin can only squash an image to a square (`width`+`height`), not crop it.

## Verification

6 unit tests (`cargo test -p koi discord`). Seen in Discord with Koi's own application ID during the invite tests (2026-11-27).

## Resume here 👈

Presence is merged and works. Next:
1. While in a watch-together group: Playing with a public party, a join secret carrying the server and group (features/0010's "Discord" section), and subscribing to `ACTIVITY_JOIN` always, not only in the invite test.
2. Handle `ACTIVITY_JOIN`: join the group if signed in to that server, otherwise "Sign in to *Server* to join"; one instance only.
3. The receiving side of the invite test was never seen (`JOIN received … round_trip=true`).
4. A switch on the Settings page.
5. A window opened for another account (features/0021) has presence off on purpose.

## History

### Resume note as of 2026-11-27

Presence is built with posters, using the registered Discord application. It reads `player::playback()` from origin/main's new player. Next: run the invite test above and write down what Discord did. Then, once SyncPlay groups exist (0010), put the group in the secret and handle `ACTIVITY_JOIN` for real.
