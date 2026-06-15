# 08 — Features

The full feature catalogue, prioritised and mapped to the milestones in [doc 07](07-ROADMAP.md). This is the "what," the roadmap is the "when/in what order."

**Priority legend**
- **P0** — must exist for the thing to be usable at all.
- **P1** — needed for a genuinely good daily-driver.
- **P2** — clearly valuable, not essential for v1.
- **P3** — later / backlog / nice-to-have.

**Status:** all features are currently **Planned** (no code yet).

---

## A. Connection & accounts

| Feature | Priority | Milestone | Notes / API |
| --- | --- | --- | --- |
| Add server by URL, validate it | P0 | M0 | `GET /System/Info/Public`; http/https + base-path hygiene |
| **Username/password login (the default flow)** | P0 | M0 | `POST /Users/AuthenticateByName` (field is `Pw`); returns the **user access token** we then carry in the header — this is *not* admin-API-key auth ([doc 04 §4.1](04-JELLYFIN-API.md)) |
| Persist session across restarts | P0 | M0 | Token in OS keychain; DeviceId (UUID) persisted; session meta in config |
| Clear, specific connection errors | P0 | M0 | bad URL / bad creds (401) / server down each distinct |
| Logout | P0 | M0 | drop token, clear keychain entry |
| Quick Connect login (alternative) | P2 | M5 | convenience only; password login remains the default. `/QuickConnect/Initiate` → poll `/Connect` → `/Users/AuthenticateWithQuickConnect` |
| Multiple servers | P3 | M5 | switch between saved servers |
| Multiple users / profile switching | P3 | M5 | per-user token & state |
| Self-signed / custom-cert handling | P2 | M4 | explicit, scary opt-in ([doc 10](10-CONSIDERATIONS-AND-DECISIONS.md)) |
| Token-expiry → silent re-auth or clean prompt | P1 | M4 | distinguish 401 in the API error enum |

## B. Browsing & discovery

| Feature | Priority | Milestone | Notes / API |
| --- | --- | --- | --- |
| List libraries (views) | P0 | M1 | `GET /UserViews` |
| Poster grid for a library | P0 | M1 | `GET /Items` (ParentId, Recursive, paging) |
| Async artwork with caching | P0 | M1 | `/Items/{id}/Images/{type}` + tag; decode off-thread, cache |
| Item detail page (movie) | P0 | M1 | `GET /Items/{id}` with `Fields` |
| Paging / lazy scroll | P0 | M1 | `StartIndex`/`Limit` + `TotalRecordCount` |
| Sorting & basic filters | P1 | M3 | `SortBy`/`SortOrder`/`Filters` |
| Home screen: Continue Watching | P1 | M3 | `GET /UserItems/Resume` |
| Home screen: Next Up | P1 | M3 | `GET /Shows/NextUp` |
| Home screen: Recently Added | P1 | M3 | `GET /Items/Latest` |
| Suggestions row | P2 | M3 | `GET /Items/Suggestions` |
| TV: series → seasons → episodes | P1 | M3 | `GET /Shows/{id}/Seasons`, `/Episodes` |
| Search | P1 | M3 | `GET /Items?SearchTerm=` |
| Genre / studio / person browsing | P3 | M5 | dedicated tags exist in the spec |
| Collections / BoxSets | P3 | M5 | `IncludeItemTypes=BoxSet` |
| Playlists | P3 | M5 | `Playlists` tag |

## C. Playback (the core)

| Feature | Priority | Milestone | Notes / API |
| --- | --- | --- | --- |
| Play video via MPV (DirectPlay) | P0 | M2 | PlaybackInfo + permissive DeviceProfile → `/Videos/{id}/stream?static=true` |
| Permissive "plays-everything" DeviceProfile | P0 | M2 | empty Codec/Container profiles, broad DirectPlay, generous subs |
| Resume from last position | P0 | M2 | seek to `UserData.PlaybackPositionTicks` |
| Transport: play/pause/seek/stop/volume | P0 | M2 | MPV commands; egui overlay |
| Report start/progress/stopped | P0 | M2 | `/Sessions/Playing[/Progress|/Stopped]`; ticks = 100 ns; ~10 s cadence |
| Auto-mark watched at end | P0 | M2 | > ~90% heuristic |
| In-video overlay controls (OSD) | P1 | M2/M3 | render-API compositing |
| Fullscreen + keyboard shortcuts | P1 | M3 | space/seek/F/Esc |
| Audio track selection | P1 | M3 | MPV `aid` + report `AudioStreamIndex` |
| Subtitle track selection (embedded) | P1 | M3 | MPV `sid` + report `SubtitleStreamIndex` |
| External subtitle files | P1 | M3 | `/Videos/{id}/{src}/Subtitles/{idx}/Stream.{fmt}` |
| Transcoding / HLS fallback | P1 | M4 | `/Videos/{id}/master.m3u8`; release on stop |
| "Play next episode" / autoplay | P1 | M3 | NextUp / season episode list |
| Bitrate cap setting | P2 | M4 | `MaxStreamingBitrate` |
| Hardware decoding control | P2 | M4 | MPV `hwdec` setting |
| Trickplay scrubber thumbnails | P3 | M5 | `Trickplay` tag |
| Intro / credit skip | P3 | M5 | media segments / plugin data |
| Chapter navigation | P3 | M5 | chapters in `BaseItemDto` |
| Audio passthrough config | P3 | M5 | MPV audio device/passthrough |

## D. Library interactions

| Feature | Priority | Milestone | Notes / API |
| --- | --- | --- | --- |
| Mark played / unplayed | P1 | M3 | `POST`/`DELETE /UserPlayedItems/{id}` |
| Favourite / un-favourite | P1 | M3 | `POST`/`DELETE /UserFavoriteItems/{id}` |
| User rating | P3 | M5 | `/UserItems/{id}/Rating` |
| Reflect played %/state in UI badges | P1 | M3 | `UserData` on items |

## E. Platform integration & app shell

| Feature | Priority | Milestone | Notes |
| --- | --- | --- | --- |
| Settings screen | P1 | M4 | server/account/playback prefs |
| Light/dark theming + app icon | P2 | M4 | |
| Logging to file + diagnostics | P1 | M4 | `tracing` → cache dir |
| Packaged installers (Win/macOS/Linux) | P0 (for "ship") | M4 | `cargo-dist`; bundle libmpv |
| Code-signing / notarization | P1 | M4 | macOS notarize; Windows sign |
| OS "now playing" / media keys | P2 | M5 | `souvlaki` (SMTC/MPRIS/macOS) |
| Auto-update | P3 | M5 | `cargo-dist` updater |

## F. Remote control / casting (later)

| Feature | Priority | Milestone | Notes |
| --- | --- | --- | --- |
| WebSocket connection (`/socket`) | P3 | M5 | keep-alive handling |
| Be a cast target ("play on this device") | P3 | M5 | listen for `Play`/`Playstate`/`GeneralCommand`; advertise `/Sessions/Capabilities/Full` |
| Control other sessions from JellyRS | P3 | post-v1 | `/Sessions/{id}/Playing` etc. |

## G. Explicitly NOT planned (see [doc 01 §1.7](01-VISION-AND-SCOPE.md))

- Embedded web UI / browser engine.
- Non-Jellyfin backends (Emby/Plex/Subsonic).
- Server administration (dashboard, user mgmt, library scans, plugins).
- Live TV / DVR, SyncPlay.
- Mobile/TV form factors.
- Servers older than 10.11.

## H. Big-ticket backlog items (each needs an ADR before starting)

These are large enough to warrant an [ADR](10-CONSIDERATIONS-AND-DECISIONS.md) because they add a subsystem or major dependency:

- **Offline downloads & sync** — local DB (`rusqlite`/`sqlx`), download manager, sync reconciliation, storage management. The single biggest post-v1 effort. Design reference: Finamp (Dart).
- **Music as a first-class experience** — queue, gapless, now-playing bar, lyrics; a different UX from video.
- **Cast-target / remote control** — the WebSocket protocol and session capabilities.

---

## Feature count sanity check

The Jellyfin spec exposes 315 endpoints across 61 tags. JellyRS v1 deliberately uses **~25–30** of them (listed in [doc 04 §4.10](04-JELLYFIN-API.md)). The gap is the point: we are a focused consumer client, not a port of the server's entire surface.

---

*See next: [09 — Project Rules](09-PROJECT-RULES.md).*
