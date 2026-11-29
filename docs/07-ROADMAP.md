# 07 — Roadmap

Phased milestones, simplest first. **Each milestone ends in something demonstrable** and has explicit exit criteria. No dates are attached — this is a personal project; milestones gate on "it works", not a calendar.

```
M0 Skeleton ──▶ M1 Browse ──▶ M2 Playback ──▶ M3 Daily-driver ──▶ M4 Ship ──▶ M5+ Advanced
 connect &       libraries &     watch a movie    home rows, TV,     packaged,     media keys,
 persist login   artwork grid    end to end       search, tracks     3 OSes        cast, music…
```

Feature-by-feature state is in [doc 08](08-FEATURES.md); per-feature working notes are in [`features/`](../features/) and [`features/STATUS.md`](../features/STATUS.md).

## Where we actually are (2026-11-29)

The milestones were written before most of the code. **The work did not happen in this order.** The playback MVP was pulled forward to retire the mpv risk early; the UI foundation (features/0008) and the Liquid Glass material (features/0016) came before Home; and several M5+ items were built well before M4 — Quick Connect, several accounts with a window each, trickplay, intro skip, the server WebSocket — along with things the original plan had out of scope: watch together (SyncPlay), Discord presence, and a Windows installer with update check.

The ordering below is kept as the *logic* of what depends on what. Each milestone says what is **done**, **partly done** and **left**. "Live" means used against the owner's real Jellyfin server (v12); "headless" means only tested with the harness ([doc 12 §12.4–12.5](12-TESTING.md)) or preview data.

| Milestone | State |
| --- | --- |
| M0 Skeleton | Done in use, not formally signed off (errors only tested with a mock server; CI has never run) |
| M1 Browse | Mostly done — library pages are still placeholders |
| M2 Playback | Partly done — plays and reports; no `PlaybackInfo`, no client-side mark-watched |
| M3 Daily-driver | Mostly done — Home, TV, search, tracks, keys built; much of it not yet tried live |
| M4 Ship | Started — Windows installer and updates built; no transcoding, no macOS/Linux |
| M5+ Advanced | Several items done early (see below) |

---

## M0 — Walking skeleton (connect & persist)

**Goal:** prove the foundations end-to-end with the thinnest possible UI.

**State: done and in daily use; the formal sign-off in [features/0001](../features/0001-server-connection-and-login.md) was never written.** The plain login form of 0001 was later replaced by the setup screen of [features/0011](../features/0011-setup-and-sign-in.md).

**Built:**
- Workspace, `tracing` logging (to `koi.log` in the cache dir), `directories`-based config path, `rust-toolchain.toml`. The two starting crates have since become five ([doc 02 §2.1](02-ARCHITECTURE.md), [ADR-0012](decisions/0012-crate-layout.md)).
- CI workflow (`.github/workflows/ci.yml`: fmt / clippy / test on windows-gnu) — **written, never run on GitHub.**
- Server URL entry and validation via `GET /System/Info/Public`, with a warning step instead of a silent HTTP downgrade (features/0011).
- Login via `POST /Users/AuthenticateByName`; `GET /Users/Me`.
- A persisted DeviceId; the access token in the OS keychain; non-secret session data in config.
- The `Authorization: MediaBrowser …` header on every request.

**Exit criteria:**
- [x] Connect to a real server, log in, see the username — **live, on v12** (the owner uses it daily; two windows signed in as two users, features/0021). Not tried on a 10.11 server.
- [x] Closing and reopening the app restores the session without re-login — in daily use. A token the server refuses is dropped and the user signs in again.
- [ ] Wrong URL / wrong password / server down each show a clear, specific error — built and tested against a mock server (`wiremock`) and headless; not checked off live.
- [ ] CI green; no `unwrap` in non-test code — local fmt / clippy / test are green; **CI has not run** (features/0001, features/0019).

**Risks retired:** the `Authorization` header (10.11+), secure persistence, the UI ↔ runtime bridge (Tokio + `reqwest`, results marshalled to egui).

---

## M1 — Browse (read-only, with artwork)

**Goal:** navigate the library visually.

**State: mostly done.** Browsing happens through Home, search and the detail card/page; **a library's own page (a poster grid of one library) is still a placeholder.**

**Built:**
- `GET /UserViews` → the libraries, as the tab bar ↔ sidebar ([features/0012](../features/0012-app-shell.md)).
- Image pipeline: fetched on Tokio tasks bounded by a `Semaphore`, decoded off the UI thread, uploaded as egui textures, kept in a memory cache; `BlurHash` placeholders while loading (`images.rs`, `blurhash.rs`). **No disk cache** for artwork (only the splash's small poster cache).
- Item detail as a card over the page or a page of its own, by setting (`detail.rs`, [features/0013](../features/0013-detail-page-and-quick-switcher.md)); details are kept per item, so going back does not refetch them.
- Navigation with a back/forward history through tabs and pages (`shell/nav.rs`): button, Escape, Alt+Left, mouse back.

**Left:**
- The library page: `GET /Items` by `ParentId` as a paged poster grid with lazy loading.
- Search results stop at 60; paging past that is not built.

**Exit criteria:**
- [ ] Libraries → a grid of real posters → an item detail page — the library grid is not built. Home and search lead to the detail card or page; tested headless, not checked off live in features/0013 and 0014.
- [x] Scrolling stays smooth (no UI-thread jank from image work) — measured on the old card grid (features/0006 Round 10: 143.8 fps browsing) and kept by ADR-0006's rule and its guards. Not measured on a large library, which has no page yet.
- [x] Back navigation doesn't refetch already-loaded data — details are cached per item.

**Risks retired:** the image/texture performance path; modelling `BaseItemDto` for what we use.

---

## M2 — Playback MVP (watch a movie end to end) ★ the pivotal milestone

**Goal:** select a movie and watch it, with the server's resume/watched state staying correct.

**State: partly done.** The mpv risk is retired and films play every day; the server negotiation and mark-watched are not built.

**Built:**
- `koi-player` (`crates/player`): libmpv's render API into eframe's glow context, on the UI thread at ~1 ms a frame (`video-timing-offset=0`, docs/13 L-0009); mpv's client API only from a control thread (docs/13 L-0010). The render spike is done and all four of its checks held ([doc 05 §5.8](05-MPV-INTEGRATION.md)); the `wid` fallback was never needed.
- A **direct stream URL** (`/Videos/{id}/stream?static=true`) handed to mpv — without `PlaybackInfo`.
- Resume from `UserData.PlaybackPositionTicks`.
- Controls on glass over the video ([features/0015](../features/0015-player.md)): play/pause, a seek bar with chapter marks and trickplay preview, volume, full screen.
- Playback reporting (`playstate.rs`, `api::playstate`): start, progress every 10 s and at once on pause/play/jump, stopped. Merged 2026-11-29.

**Left:**
- `POST /Items/{id}/PlaybackInfo` with the permissive DeviceProfile, and choosing the media source from it ([doc 04 §4.5](04-JELLYFIN-API.md)).
- Marking watched past ~90 % from the client.
- Audio/subtitle stream indices in the reports.

**Exit criteria:**
- [x] Play a movie start to finish by direct play — **live**, films and episodes on the v12 server (direct stream URL, not negotiated).
- [x] Pause/seek/resume work; the scrubber tracks position — **live**.
- [ ] After stopping mid-movie, the server shows the correct resume point and reopening offers resume — reporting is built and merged; not yet checked off live.
- [ ] Finishing a movie marks it watched on the server — not built in the client.

**Risks retired:** mpv ↔ egui ↔ GL. The full play → report loop is built but not yet signed off.

---

## M3 — Daily-driver UX

**Goal:** good enough that the owner uses it for movies *and* TV.

**State: mostly built; much of it tried only headless or with preview data.**

**Built:**
- **Home** ([features/0014](../features/0014-home.md)): a hero of the newest films, Continue watching with Next up folded in (`/UserItems/Resume`, `/Shows/NextUp`), a shelf of the latest items per library (`/Items/Latest`). No Suggestions row. Seen with preview data; not tried live.
- **TV:** a series' seasons and episodes in its detail card (`series.rs`); in the player, an episode list, Skip intro/recap/credits from `/MediaSegments`, and Next episode with a countdown ([features/0017](../features/0017-skip-and-episodes.md)).
- **Search:** a quick switcher and a search page with filters (year, genre, watched, favourites, sort — `shell/refine.rs`).
- **Tracks:** audio and subtitle selection, external subtitles, speed, a quality menu that offers only Original so far (`tracks.rs`, `player_screen/parts.rs`). Track picks carry over to the next episode.
- **Mark played/unplayed, favourite/unfavourite** — from search results (`/UserPlayedItems`, `/UserFavoriteItems`).
- **Full screen and keys:** Space/K, J/L and the arrows (seek, volume), Page Up/Down, M, F, Escape, double-click.

**Left:**
- Play state and favourite actions on the detail card/page and Home.
- Reporting the chosen track indices.

**Exit criteria:**
- [ ] Find, start and finish both a movie and an episode without another client — films and episodes are watched **live**; a whole episode run with Next episode and skip on the real server is not yet checked off (features/0017).
- [ ] Track switching works on a multi-audio/multi-sub file — subtitle picks seen working **live** (also within a watch-together group); not checked off in features/0015.
- [ ] Continue Watching and Next Up reflect reality after sessions — depends on the M2 reporting sign-off.

---

## M4 — Ship it (robustness & packaging)

**Goal:** an installable build on all three OSes.

**State: started — Windows only.**

**Built:**
- **Windows installer and updates** ([features/0019](../features/0019-releases-installer-updates.md)): a version tag builds a per-user Inno Setup installer with libmpv inside (`packaging/windows/`, `.github/workflows/release.yml`) and publishes a GitHub release; Koi checks the latest release on start, asks, downloads, verifies and installs it (`update.rs`, `api::releases`). Tested locally; **the workflows have not run on GitHub yet.**
- **Settings page** (`shell/settings.rs`): what the search button opens, card or page for items, skipping, and the glass amount. No playback preferences yet.
- App icon and name ([features/0018](../features/0018-koi-name-and-logo.md)).
- Logging to a file in the cache dir.
- The live server connection reconnects with backoff (`server_events.rs`).

**Left:**
- Transcoding/HLS fallback ([doc 04 §4.5 step 3](04-JELLYFIN-API.md)), and the quality selector on top of it ([features/0009](../features/0009-quality-selector.md), designed, not built).
- Token expiry while signed in → a clear prompt to sign in again (today only handled at start-up).
- Retries for ordinary requests; offline / back-online handling.
- Playback settings: bitrate cap, preferred languages, `hwdec`. A deliberate self-signed-certificate opt-in ([doc 10](10-CONSIDERATIONS-AND-DECISIONS.md)).
- macOS and Linux builds (libmpv per OS, notarisation); code signing.
- `cargo deny` / `cargo audit` in CI.

**Exit criteria:**
- [ ] A clean machine on each OS installs and runs Koi without a separate mpv install — Windows installer built and tried locally only; no macOS/Linux.
- [ ] A codec/container direct play can't handle still plays (via fallback) — not built.
- [ ] Token expiry doesn't dump the user to a cryptic error — handled at start-up only.

---

## M5+ — Advanced (backlog)

The original list, with its real state:

1. **Quick Connect** login — **done** (features/0011; headless, not tried live).
2. **OS "now playing" / media keys** (`souvlaki`) — not built.
3. **Several servers / users** — **done**: accounts dialog, switching, a window per account in dev builds (features/0021). Two windows as two users verified live.
4. **WebSocket** — **partly**: the server connection is built (`api::socket`) and used for SyncPlay and dashboard messages (`DisplayMessage`). Being a cast target or a remote-controlled player is not built; the player's Cast button is a placeholder.
5. **Music** — not built.
6. **Trickplay** thumbnails on the seek bar — **done** (features/0015); **intro/credit skip** — **done** (features/0017).
7. **Remote subtitle search/download** — not built.
8. **Offline downloads & sync** — not built (needs a local DB; an ADR first).

**Built that the plan did not have:**
- **Watch together** via SyncPlay ([features/0010](../features/0010-watch-together.md)) — used live by the owner with two windows on the v12 server. Who is still watching needs the Koi Enhanced server plugin (scaffolded only, a separate repo).
- **Discord rich presence** ([features/0020](../features/0020-discord-rich-presence.md)) — Watching *title*, poster, time left, over local IPC. Joining a group from Discord is not wired up.
- **Notices** (`notice.rs`): watch-together events and the server dashboard's messages.

Anything that adds a major dependency or subsystem (offline, a DB, music) still gets an **ADR** first ([doc 10](10-CONSIDERATIONS-AND-DECISIONS.md)).

---

## What "start simple" means in practice

- Model only the `BaseItemDto`/auth fields we use — not all 357 schemas.
- **Tokio + `reqwest`**, feature-trimmed, with `async` confined to the I/O layer ([doc 03 Decision C](03-TECH-STACK.md), [ADR-0002](decisions/0002-async-runtime.md)).
- New crates only when a boundary earns one ([ADR-0012](decisions/0012-crate-layout.md)); no `core` crate or port traits until something needs them.
- No DB, no offline, no music until they are chosen — deferred, not "architected for" early.
- **Every feature gets a [`features/`](../features/) file** so work is resumable across sessions ([AGENTS.md §3](../AGENTS.md)).

---

*See next: [08 — Features](08-FEATURES.md).*
