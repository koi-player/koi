# 07 — Roadmap

Phased milestones, simplest first. **Each milestone ends in something demonstrable**, has explicit exit criteria, and unlocks the next. We do not build infrastructure for milestones we haven't reached.

No dates are attached — this is a personal project; milestones gate on "it works," not a calendar. The ordering is the commitment.

```
M0 Skeleton ──▶ M1 Browse ──▶ M2 Playback ──▶ M3 Daily-driver ──▶ M4 Ship ──▶ M5+ Advanced
 connect &       libraries &     watch a movie    home rows, TV,     packaged,     quick connect,
 persist login   artwork grid    end to end       search, tracks     3 OSes        cast, music…
```

Feature-by-feature priority is in [doc 08](08-FEATURES.md); this doc is the *sequence*.

---

## M0 — Walking skeleton (connect & persist)

**Goal:** prove the foundations end-to-end with the thinnest possible UI. No browsing, no video.

**Build:**
- Workspace scaffold (`api` lib + `app` bin to start — see [doc 02 §2.2](02-ARCHITECTURE.md)), CI (`fmt`/`clippy`/`test`), `tracing` logging, `directories`-based config path, `rust-toolchain.toml`.
- Server-URL entry + validation via `GET /System/Info/Public` (http/https + base-path hygiene).
- Login via `POST /Users/AuthenticateByName`; fetch `GET /Users/Me`.
- Generate & persist a UUID **DeviceId**; store the **access token in the OS keychain**; store non-secret session info in config.
- The `Authorization: MediaBrowser …` header builder, used by every request.
- Minimal egui: a connect/login screen → a "Connected as {user} on {server}" screen with a logout button.

**Exit criteria:**
- [ ] Can connect to a real 10.11 server, log in, and see the username.
- [ ] Closing and reopening the app **restores the session** without re-login.
- [ ] Wrong URL / wrong password / server-down each show a clear, specific error.
- [ ] CI green; no `unwrap` in non-test code.

**Risks retired:** auth header correctness (the 10.11 `Authorization` change), secure persistence, the UI↔runtime (intent/event) bridge in its simplest form — Tokio runtime + `reqwest`, results marshalled back to egui.

This milestone's first feature is tracked in [`features/0001-server-connection-and-login.md`](../features/0001-server-connection-and-login.md).

---

## M1 — Browse (read-only, with artwork)

**Goal:** navigate the library visually. Still no playback.

**Build:**
- `GET /UserViews` → list libraries.
- `GET /Items` (ParentId, IncludeItemTypes, Recursive, SortBy, Fields, paging) → a **poster grid**.
- **Image pipeline**: fetch as tokio tasks (`reqwest`, bounded by a `Semaphore`), decode off the runtime (`spawn_blocking` + `image`), upload as egui texture, **cache** (memory + disk). Skeleton/placeholder while loading.
- Item **detail view**: artwork (Primary + Backdrop), metadata (overview, year, genres, runtime), from `GET /Items/{id}` with `Fields`.
- Basic in-app navigation/router (libraries ↔ grid ↔ detail, with back).
- Paging / lazy loading as the grid scrolls.

**Exit criteria:**
- [ ] Browse from libraries → a grid of real posters → an item detail page.
- [ ] Scrolling a large library stays smooth (no UI-thread jank from image work).
- [ ] Back navigation doesn't refetch already-loaded data.

**Risks retired:** the image/texture performance path (the other thing that can make egui feel bad), data modelling of `BaseItemDto`.

---

## M2 — Playback MVP (watch a movie end to end) ★ the pivotal milestone

**Goal:** select a movie and watch it, with the server's resume/watched state staying correct.

**Build (start with the spike — [doc 05 §5.8](05-MPV-INTEGRATION.md)):**
- `player` crate: `libmpv2` + render context into eframe's glow GL context (FBO-to-texture); fallback `wid` path documented if the spike stalls.
- `POST /Items/{id}/PlaybackInfo` with the **permissive DeviceProfile** → choose source → build the **DirectPlay** stream URL → MPV `loadfile`.
- Resume: seek to `UserData.PlaybackPositionTicks` on start.
- Transport: play/pause, seek (scrubber), stop, volume — as an egui overlay on the video.
- The **playback coordinator**: MPV `time-pos`/`pause`/`eof` → `POST /Sessions/Playing` (start), `/Progress` (~10 s + on pause/seek), `/Stopped` (final position). Tick conversion helpers, unit-tested.
- Mark-played heuristic at end-of-file (> ~90%).

**Exit criteria (this is the project's first real success — see [doc 01 §1.8](01-VISION-AND-SCOPE.md)):**
- [ ] Play a movie start-to-finish via **DirectPlay** (server CPU shows no transcode).
- [ ] Pause/seek/resume work; the in-app scrubber tracks position.
- [ ] After stopping mid-movie, the server shows the **correct resume point**, and re-opening offers resume.
- [ ] Finishing a movie marks it **watched** on the server.

**Risks retired:** the #1 risk — MPV ↔ egui ↔ GL — and the full play→report loop.

---

## M3 — Daily-driver UX

**Goal:** good enough that the author actually uses it for movies *and* TV.

**Build:**
- **Home screen** rows: Continue Watching (`GET /UserItems/Resume`), Next Up (`GET /Shows/NextUp`), Recently Added (`GET /Items/Latest`), maybe Suggestions.
- **TV navigation:** series → `GET /Shows/{id}/Seasons` → `GET /Shows/{id}/Episodes`; play episodes; "play next episode."
- **Search** (`GET /Items?SearchTerm=…`).
- **Audio & subtitle track selection** in the player (MPV `aid`/`sid` + report indices); external subtitle support.
- **Mark played/unplayed**, **favourite/unfavourite** (`/UserPlayedItems`, `/UserFavoriteItems`).
- Fullscreen toggle; keyboard shortcuts (space/seek/fullscreen/escape).
- Loading/error states polished across all screens.

**Exit criteria:**
- [ ] Author can find, start, and finish both a movie and a TV episode without touching another client.
- [ ] Track switching works on a multi-audio/multi-sub file.
- [ ] Continue Watching and Next Up reflect reality after sessions.

---

## M4 — Ship it (robustness & packaging)

**Goal:** an installable build on all three OSes.

**Build:**
- **Transcoding/HLS fallback** for the rare source DirectPlay can't handle ([doc 04 §4.5 step 3](04-JELLYFIN-API.md)); release transcodes on stop.
- Network **resilience**: retries with backoff, token-expiry → silent re-auth or clear re-login prompt, offline/again-online handling.
- **Settings screen**: server/account management, playback prefs (max bitrate, preferred audio/sub language, `hwdec`), self-signed-cert opt-in (handled deliberately — [doc 10](10-CONSIDERATIONS-AND-DECISIONS.md)).
- **Packaging**: `cargo-dist` pipeline; **bundle libmpv** per OS (Windows DLL, macOS dylib + **notarization**, Linux AppImage/dep); code-signing where feasible.
- Theming/light-dark; app icon.
- `cargo deny`/`cargo audit` in CI; basic crash/log diagnostics in the cache dir.

**Exit criteria:**
- [ ] A clean machine on each OS can install and run JellyRS **without a separate mpv install**.
- [ ] A codec/container DirectPlay can't handle still plays (via fallback) instead of failing.
- [ ] Token expiry doesn't dump the user to a cryptic error.

---

## M5+ — Advanced (backlog, prioritised when M4 ships)

Pulled from "Later" in [doc 08](08-FEATURES.md). Likely order:

1. **Quick Connect** login ([doc 04 §4.1](04-JELLYFIN-API.md)) — small, high-quality-of-life.
2. **OS "now playing" / media keys** via `souvlaki` (SMTC/MPRIS/macOS).
3. **Multi-server / multi-user** profile switching.
4. **WebSocket remote control** + being a **cast target** ("play on this device").
5. **Music** playback (and, much later, a real music UX).
6. **Trickplay** thumbnails on the scrubber; **intro/credit skip**.
7. **Remote subtitle search/download**.
8. **Offline downloads & sync** (needs a local DB — a whole subsystem; biggest single item).

Each M5+ item is independent; pick by value, not order. Anything that adds a major dependency or subsystem (offline, DB, web frontend) gets an **ADR** first ([doc 10](10-CONSIDERATIONS-AND-DECISIONS.md)).

---

## What "start simple" means in practice

- M0/M1 use a **2-crate** layout (`api` + `app`), not the full 5-crate workspace. Split out `core`/`player`/`ui` later ([doc 02 §2.2](02-ARCHITECTURE.md)).
- M0/M1 model only the `BaseItemDto`/auth fields they need — not all 357 schemas.
- **Tokio + `reqwest`** from day one, but feature-trimmed and with `async` confined to the I/O layer ([doc 03 Decision C](03-TECH-STACK.md), [ADR-0002](decisions/0002-async-runtime.md)).
- The video render strategy is proven by a **throwaway spike** before player UI is built.
- No DB, no WebSocket, no offline, no music until their milestone — they're explicitly deferred, not "architected for" early.
- **Every feature gets a [`features/`](../features/) file** so work is resumable across sessions ([AGENTS.md §3](../AGENTS.md)).

---

*See next: [08 — Features](08-FEATURES.md).*
