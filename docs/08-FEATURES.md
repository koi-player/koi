# 08 — Features

The feature catalogue: what Koi does, what it will do, and the state of each. [Doc 07](07-ROADMAP.md) is the order; [`features/`](../features/) holds the working notes per feature.

**Priority** — **P0** must exist for Koi to be usable at all · **P1** needed for a good daily driver · **P2** valuable, not essential for v1 · **P3** later / backlog.

**State** (checked against the code, 2026-11-29) — **Built** · **Partly** (some of it exists; the notes say what is missing) · **Planned** (nothing built). "Live" in the notes means used against a real Jellyfin server (v12); "headless" means tested only with the harness or preview data.

---

## A. Connection & accounts

| Feature | Priority | Milestone | State | Notes / API |
| --- | --- | --- | --- | --- |
| Add server by URL, validate it | P0 | M0 | Built | `GET /System/Info/Public`; http/https + base-path hygiene; a warning step instead of a silent HTTP downgrade ([features/0011](../features/0011-setup-and-sign-in.md)) |
| **Username/password login (the default flow)** | P0 | M0 | Built (live) | `POST /Users/AuthenticateByName` (field `Pw`); the **user access token** goes in the header — *not* admin API keys ([doc 04 §4.1](04-JELLYFIN-API.md)) |
| Quick Connect login | P2 | M5 → built early | Built (headless) | `/QuickConnect/Enabled` → `/Initiate` → poll `/Connect` every 3 s → `/Users/AuthenticateWithQuickConnect`; handles expiry (features/0011) |
| Persist session across restarts | P0 | M0 | Built (in daily use) | Token in the OS keychain; DeviceId persisted; session data in config |
| Clear, specific connection errors | P0 | M0 | Built (mock server + headless) | bad URL / bad credentials (401) / server down each distinct |
| Sign out | P0 | M0 | Built | `POST /Sessions/Logout`; drops the token and the splash's poster cache |
| Several accounts and servers, switching | P3 | M5 → built early | Built | Accounts dialog, a shared `accounts.toml`, switch from the account menu, add an account, sign out of one ([features/0021](../features/0021-accounts-and-windows.md)) |
| A window per account | — | not in the plan | Built (dev builds only) | "New window" starts a second Koi as another account with its own folder and device; for testing watch together. Two windows as two users verified live |
| Token expiry → clean prompt to sign in again | P1 | M4 | Partly | At start-up a refused token is dropped and the user signs in; while signed in, not handled |
| Self-signed / custom-cert handling | P2 | M4 | Planned | explicit, scary opt-in ([doc 10](10-CONSIDERATIONS-AND-DECISIONS.md)) |

## B. Browsing & discovery

| Feature | Priority | Milestone | State | Notes / API |
| --- | --- | --- | --- | --- |
| List libraries (views) | P0 | M1 | Built | `GET /UserViews` → the tab bar ↔ sidebar, with overflow into More ([features/0012](../features/0012-app-shell.md)) |
| Poster grid for a library | P0 | M1 | Planned | A library's page is a placeholder. `GET /Items` (ParentId, Recursive, paging) |
| Async artwork with caching | P0 | M1 | Partly | Fetched on Tokio tasks behind a `Semaphore`, decoded off the UI thread, memory cache, `BlurHash` placeholders. No disk cache |
| Item detail (card and page) | P0 | M1 | Built (headless) | `GET /Items/{id}` with `Fields`; backdrop, logo, facts, synopsis, Play/Resume, Trailer in the browser; a card over the page or a page of its own, by setting ([features/0013](../features/0013-detail-page-and-quick-switcher.md)) |
| Back / forward history | P1 | M1 | Built | Through tabs and pages (`shell/nav.rs`); button, Escape, Alt+Left, mouse back |
| Paging / lazy scroll | P0 | M1 | Planned | No library grid yet; search stops at 60 results |
| Home: hero | — | M3 | Built (preview data) | The newest films by release date, sliding on their own ([features/0014](../features/0014-home.md)) |
| Home: Continue Watching | P1 | M3 | Built (preview data) | `GET /UserItems/Resume`, with Next up folded in |
| Home: Next Up | P1 | M3 | Built (preview data) | `GET /Shows/NextUp`, inside Continue watching |
| Home: Recently Added | P1 | M3 | Built (preview data) | `GET /Items/Latest`, a shelf per library |
| Suggestions row | P2 | M3 | Planned | `GET /Items/Suggestions` |
| TV: series → seasons → episodes | P1 | M3 | Built | In the series' detail card (`series.rs`) and the player's episode list (features/0017); `/Shows/{id}/Seasons`, `/Episodes` |
| Search | P1 | M3 | Built (headless) | A quick switcher (libraries, then films/series/episodes) and a search page; `GET /Items?SearchTerm=` |
| Sorting & filters | P1 | M3 | Built (headless) | On the search page: year, genre, watched, favourites, sort (`shell/refine.rs`, `/Items/Filters`) |
| Genre / studio / person browsing | P3 | M5 | Planned | |
| Collections / BoxSets | P3 | M5 | Planned | `IncludeItemTypes=BoxSet` |
| Playlists | P3 | M5 | Planned | |

## C. Playback (the core)

| Feature | Priority | Milestone | State | Notes / API |
| --- | --- | --- | --- | --- |
| Play video via MPV (direct play) | P0 | M2 | Partly (live) | Plays every day through a direct stream URL (`/Videos/{id}/stream?static=true`), **without** `POST /Items/{id}/PlaybackInfo` |
| Permissive "plays-everything" DeviceProfile | P0 | M2 | Planned | Comes with `PlaybackInfo` ([doc 04 §4.5](04-JELLYFIN-API.md)) |
| Resume from last position | P0 | M2 | Built (live) | seek to `UserData.PlaybackPositionTicks` |
| Transport: play/pause/seek/stop/volume | P0 | M2 | Built (live) | On glass over the video ([features/0015](../features/0015-player.md)); volume remembered |
| Report start / progress / stopped | P0 | M2 | Built | `playstate.rs`, `api::playstate`: start, every 10 s and at once on pause/play/jump, stopped. Merged 2026-11-29; resume point after a stop not yet checked off live |
| Mark watched at the end | P0 | M2 | Planned | > ~90 % heuristic, in the client |
| Fullscreen + keyboard shortcuts | P1 | M3 | Built | Space/K, J/L and the arrows, Page Up/Down, M, F, Escape; double-click for full screen |
| Audio track selection | P1 | M3 | Partly | MPV `aid`; the index is not yet in the reports |
| Subtitle track selection (embedded) | P1 | M3 | Partly (live) | MPV `sid`; the index is not yet in the reports |
| External subtitle files | P1 | M3 | Built | `/Videos/{id}/{src}/Subtitles/{idx}/0/Stream.{fmt}` |
| Playback speed | — | M3 | Built | In the player's right pill |
| Chapter navigation | P3 | M5 → built early | Built | Marks on the seek bar and a chapter strip |
| Trickplay seek-bar thumbnails | P3 | M5 → built early | Built | `/Videos/{id}/Trickplay/…` |
| Intro / recap / credit skip | P3 | M5 → built early | Built (headless + preview) | `/MediaSegments`; Settings → Skipping: Button · Automatic · Never ([features/0017](../features/0017-skip-and-episodes.md)) |
| "Next episode" / autoplay | P1 | M3 | Built | A Next episode button in the credits, counting down when skipping is Automatic; track picks carry over |
| Episode list in the player | — | M3 | Built | Seasons as chips, switch without leaving the player |
| Transcoding / HLS fallback | P1 | M4 | Built (headless) | `POST /Items/{id}/PlaybackInfo`, the `TranscodingUrl` (HLS, H.264, AAC); the stop report ends the encoding ([features/0009](../features/0009-quality-selector.md)) |
| Quality selector | P2 | M4 | Built (headless) | A panel in the player: Original, Auto, or a resolution then Low / Medium / High; the choice is kept |
| Bit rate test | — | M4 | Built (headless) | `GET /Playback/BitrateTest` at the start and from the panel; remembered; Auto goes by it |
| Hardware decoding control | P2 | M4 | Planned | MPV `hwdec` setting |
| Audio passthrough config | P3 | M5 | Planned | |

## D. Library interactions

| Feature | Priority | Milestone | State | Notes / API |
| --- | --- | --- | --- | --- |
| Mark played / unplayed | P1 | M3 | Partly | From search results; not yet on the detail card/page. `POST`/`DELETE /UserPlayedItems/{id}` |
| Favourite / un-favourite | P1 | M3 | Partly | From search results. `POST`/`DELETE /UserFavoriteItems/{id}` |
| User rating | P3 | M5 | Planned | `/UserItems/{id}/Rating` |
| Played state in the UI | P1 | M3 | Partly | A progress bar on cards with a resume point (`UserData.PlayedPercentage`); search results know watched for their menu. No played badge on Home's cards |

## E. Watching together & social

| Feature | Priority | Milestone | State | Notes / API |
| --- | --- | --- | --- | --- |
| Server WebSocket | — | (was M5) | Built | `/socket` with keep-alive and reconnect with backoff (`api::socket`, `server_events.rs`) |
| Watch together (SyncPlay) | — | not in the plan | Built (live) | Start, join, leave; a server-synced clock and a tested group machine; members and their states; stalls, track switches and reconnects handled; Rejoin after closing the film ([features/0010](../features/0010-watch-together.md)). Who is still watching needs the Koi Enhanced plugin |
| Notices | — | not in the plan | Built | A glass drop from the top: group events and the server dashboard's messages (`GeneralCommand` `DisplayMessage`; `notice.rs`) |
| Discord rich presence | — | not in the plan | Built | Watching *title*, poster, time left, over Discord's local IPC; no new crates ([features/0020](../features/0020-discord-rich-presence.md)) |
| Join a group from Discord | — | not in the plan | Planned | Invites tried; work only as Playing with a public party |

## F. App shell, settings & platform

| Feature | Priority | Milestone | State | Notes |
| --- | --- | --- | --- | --- |
| Settings screen | P1 | M4 | Partly | Search button, card or page for items, skipping, glass amount (`shell/settings.rs`). No server, account or playback settings |
| Splash screen | — | not in the plan | Built | Real loading steps over a wall of the user's posters (`splash.rs`) |
| App name, logo and icon | P2 | M4 | Built | [features/0018](../features/0018-koi-name-and-logo.md) |
| Light/dark theming | P2 | M4 | Planned | The glass follows Windows' transparency and contrast settings; no light theme |
| Logging to file | P1 | M4 | Built | `tracing` → `koi.log` in the cache dir |
| Windows installer | P0 (for "ship") | M4 | Built (not run on GitHub) | Inno Setup, per user, libmpv inside; a version tag builds it and publishes a release ([features/0019](../features/0019-releases-installer-updates.md)) |
| Update check and install | P3 | M5 → built early | Built (local tests) | Checks the latest GitHub release on start, asks, downloads, verifies, installs (`update.rs`, `api::releases`) |
| macOS / Linux packages | P0 (for "ship") | M4 | Planned | bundle libmpv per OS; notarisation |
| Code signing | P1 | M4 | Planned | |
| Keep the computer awake while playing | P1 | M4 | Built (Windows) | `SetThreadExecutionState` (`player/awake.rs`): no sleep while something plays, the screen stays on while there is a picture; paused or ended, the system's settings apply. Nothing yet on macOS and Linux |
| OS "now playing" / media keys | P2 | M5 | Planned | `souvlaki` (SMTC/MPRIS/macOS) |

## G. Remote control / casting (later)

| Feature | Priority | Milestone | State | Notes |
| --- | --- | --- | --- | --- |
| Session capabilities | P3 | M5 | Partly | `/Sessions/Capabilities/Full` is sent (Koi's icon, `DisplayMessage`, media control) |
| Be a cast target ("play on this device") | P3 | M5 | Built (headless) | `Play`/`Playstate`/`GeneralCommand` over the socket: play, transport, volume, mute, full screen, streams. One item at a time, no queue ([features/0030](../features/0030-remote-control-and-device-info.md)) |
| Control other sessions from Koi | P3 | post-v1 | Built (headless) | The player's Cast button lists the sessions this user may drive; sends what plays; pause, resume, stop there. `/Sessions`, `/Sessions/{id}/Playing` |
| Device profile and full playback reports | P2 | M5 | Built | Direct play of everything, stream numbers, play session id; the stop reported when the window closes |

## H. Explicitly NOT planned (see [doc 01 §1.7](01-VISION-AND-SCOPE.md))

- Embedded web UI / browser engine.
- Non-Jellyfin backends (Emby/Plex/Subsonic).
- Server administration (dashboard, user management, library scans, plugin management). The Koi Enhanced server plugin is a companion that serves Koi, not an admin tool.
- Live TV / DVR.
- Mobile/TV form factors.
- Servers older than 10.11.

## I. Big-ticket backlog items (each needs an ADR before starting)

These add a subsystem or a major dependency, so each needs an [ADR](10-CONSIDERATIONS-AND-DECISIONS.md) first:

- **Offline downloads & sync** — local DB (`rusqlite`/`sqlx`), download manager, sync reconciliation, storage management. The single biggest post-v1 effort. Design reference: Finamp (Dart).
- **Music as a first-class experience** — queue, gapless, now-playing bar, lyrics; a different UX from video.
- **Cast target / remote control** — the WebSocket side exists; being driven by other sessions is the work.
- **The Koi Enhanced server plugin** — a C#/.NET Jellyfin plugin of our own (ratings, requests, upcoming episodes, who is still watching in a group). Scaffolded in a separate repository; not usable yet.

---

## Feature count sanity check

The Jellyfin spec exposes 315 endpoints across 61 tags. Koi deliberately uses about 40 of them, SyncPlay included (listed in [doc 04 §4.10](04-JELLYFIN-API.md)). The gap is the point: we are a focused consumer client, not a port of the server's entire surface.

---

*See next: [09 — Project Rules](09-PROJECT-RULES.md).*
