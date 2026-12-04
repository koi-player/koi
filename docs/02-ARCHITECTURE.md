# 02 — Architecture

How the code is put together as it stands: the crates, what each owns, the threads things run on, and how the synchronous UI, the async network work and the video library talk to each other. File and module conventions are in [11 — Code Organization](11-CODE-ORGANIZATION.md); the crate layout's decision record is [ADR-0012](decisions/0012-crate-layout.md).

## 2.1 The crates

A Cargo workspace of six crates. Each arrow is a dependency; nothing points back up.

```
                 ┌─────────────────────────────────────────────────────┐
                 │ app (bin "koi")                                      │  screens, watch together, accounts,
                 │                                                      │  wiring, the runtime, dev tools
                 └──┬──────────────┬──────────────┬──────────────┬─────┘
                    │              │              │              │
            ┌───────▼──────┐ ┌─────▼───────┐ ┌────▼────────┐ ┌───▼─────────┐
            │ api           │ │ koi-ui      │ │ koi-player  │ │ koi-config  │
            │ Jellyfin      │ │ design      │ │ libmpv      │ │ settings    │
            │ client        │ │ system      │ │ engine      │ │ files       │
            └───────────────┘ └─────┬───────┘ └────┬────────┘ └─────────────┘
                                    └──────┬────────┘
                                     ┌─────▼──────┐
                                     │ koi-perf    │  timing hooks
                                     └────────────┘
```

| Crate | Folder | Owns | Never touches |
| --- | --- | --- | --- |
| **`api`** | `crates/api` | The Jellyfin client: the `Authorization: MediaBrowser …` header, the `reqwest` client, the wire types, the server WebSocket (`socket`), SyncPlay requests and messages (`syncplay`), playback reports (`playstate`), releases. | egui, mpv, the app |
| **`koi-ui`** | `crates/ui` | The design system: tokens, motion, the Liquid Glass material and its shader, fonts, icons, popups, the components ([features/0008](../features/0008-ui-foundation-and-motion.md), ADR-0008/0009/0010). | Jellyfin, the player, any screen |
| **`koi-player`** | `crates/player` | The video engine: libmpv driven through its render API into egui's GL context, its control and events threads, the video surface, full screen ([doc 05](05-MPV-INTEGRATION.md)). | Jellyfin, the UI components, any screen |
| **`koi-perf`** | `crates/perf` | Timing hooks (`scope`, `add`) that `koi-ui` and `koi-player` report their work through. | everything |
| **`koi-config`** | `crates/config` | The files Koi keeps: `config.toml` and `accounts.toml`, their typed schema and the kinds of value a setting takes, where they live (`AppPaths`), safe writes, their format version and the migrations between versions ([features/0040](../features/0040-config-crate.md)). | the UI, the player, the server, what a setting does |
| **`app`** (package `koi`) | `crates/app` | Everything that is Koi itself: setup and sign-in, the shell, Home, the detail page, the player's screen, watch together, accounts and windows, Discord, notices, what each setting does (`config.rs`: `Prefs`) and secrets, the runtime and the UI ↔ runtime bridge, and the dev tools (scenarios, gallery, profiler, dev menu). | — |

**What the boundaries are for.** The compiler enforces them: `koi-ui` cannot reach into a screen, and `koi-player` cannot reach into the UI, because the dependency simply isn't there. That keeps the components reusable and the engine small. It also keeps the build fast: editing a screen recompiles only `app` (a dev build went from 44 s to 14 s when the split was made).

**Inside the libraries, paths keep their old names.** The app imports the crates' modules at its root (`use koi_ui::{ui, widgets}; use koi_player::player;`), so code in the app still writes `crate::ui::…`, `crate::widgets::…` and `crate::player::…`.

**What is deliberately not a crate:**
- **A "core" with port traits** (`Server`, `Player`) for every outside thing. Each has exactly one implementation, and the logic worth testing without a network or mpv is tested as plain modules: the watch-together machine (`together/machine.rs`), the playback-report tracker (`playstate.rs`), track picking (`tracks.rs`). A trait earns its place when there is a second implementation.
- **The player's screen** (`player_screen/`): it is built from the app's state — series and episodes, item details, track choices, intro markers, the watch-together members — so it belongs with the app. The engine is the crate.
- **The dev tools**: they drive and inspect the app's own state everywhere.

**When to split again.** When a part of `app` gains a clean boundary and a reason: it rebuilds too often for what it is, or something outside the app needs it (for example types shared with the Koi Enhanced server plugin, ADR-0011, if that ever becomes Rust). Not before.

## 2.2 Where things live in `app`

The biggest parts of `crates/app/src`, by what they do:

| Area | Modules |
| --- | --- |
| Start-up and wiring | `main.rs`, `app.rs` (+ `app/`), `session.rs` (the UI ↔ runtime messages), `tasks.rs` (network work), `ui_thread.rs` (ADR-0006's guard) |
| Signing in | `setup.rs` (+ `setup/`), `splash.rs` (+ `splash/`), `accounts.rs`, `account_pictures.rs`, `config.rs`, `secrets.rs`, `persist.rs` |
| Browsing | `shell.rs` (+ `shell/`: tab bar, search, history), `home.rs` (+ `home/`), `detail.rs`, `series.rs`, `media.rs`, `images.rs`, `blurhash.rs` |
| Watching | `player_screen.rs` (+ `player_screen/`), `tracks.rs`, `languages.rs` (ISO 639 names and codes), `segments.rs`, `trickplay.rs`, `playstate.rs`, `about.rs` |
| Watch together | `server_events.rs` (the live connection), `together.rs` (+ `together/`: clock, machine, driver), `together_ui.rs`, `together_bar.rs`, `notice.rs` |
| Elsewhere | `discord.rs` (+ `discord/`), `update.rs`, `whats_new.rs` (+ `whats_new/`: the notes and their examples), `external.rs`, `brand.rs` |
| Dev builds only | `dev_scenario`, `dev_gallery`, `dev_perf`, `dev_menu`, `dev_net`, `ui_test` (the headless test harness) |

## 2.3 The threads

1. **The UI thread** — eframe's loop. egui is immediate mode: every frame redraws everything from the app's state. This thread owns the OpenGL context, so it also draws the video (mpv's `render()`) and the glass. **It never waits** — on the network, the disk, the OS, a subprocess, mpv's client API, or a lock another thread holds while it works ([ADR-0006](decisions/0006-ui-thread-never-waits.md)). `ui_thread::must_not_block` trips if it does, Clippy flags the standard library calls that wait, and the `perf-standard` scenario counts violations.
2. **The Tokio runtime** — background threads, owned by `app`. All network work runs here as tasks: requests, image downloads (bounded by a semaphore), the server WebSocket, playback reports. CPU work such as decoding pictures goes to `spawn_blocking`.
3. **The player's threads** — `koi-player` runs a control thread that sends mpv its commands and an events thread that reads mpv's events, so the UI thread never calls mpv's client API ([docs/13 L-0010](13-LESSONS-LEARNED.md)). Loads and seeks are numbered, so stale ones are dropped and the app can ask "has seek N landed?".
4. **libmpv's own threads** — decoding and playback, managed by mpv.

Other ordered side effects get one owner thread and a channel too: config and credential writes (`persist.rs`), log output.

## 2.4 The UI ↔ runtime bridge

1. A user action becomes an **intent**: the UI spawns a task on the runtime (with a clone of the `api` client and a sender), or pushes a command the app turns into one. The UI never calls the network or mpv directly.
2. The task does its work and **sends the result back** as an `AppEvent` over a channel (`session.rs`), then calls `egui::Context::request_repaint()` so the idle UI wakes.
3. At the start of every frame the app **drains** the channel without waiting and updates its state.

State is one owned app struct (`KoiApp`); screens borrow what they show and return actions. Data that loads is modelled as a state (`Loading`, `Ready`, `Failed`) and each state is drawn. Fetched items and decoded pictures are cached by id, so going back does not fetch again.

The same pattern carries the server's live connection: `server_events.rs` reads the WebSocket on the runtime and sends typed events (library changes, SyncPlay commands and group updates, dashboard messages) to the UI thread, where the watch-together machine (pure, quick) decides what the player and the server should do next.

## 2.5 Playing a film, end to end

```
UI: Play on item {id}
  │  (in a watch-together group: the group's queue is set instead, and the
  │   server's queue update starts it here and everywhere)
  ▼
app: the item's details are loaded (tracks, resume point) → the stream URL
     (/Videos/{id}/stream?static=true…) and the chosen tracks
  ▼
koi-player: load → the control thread tells mpv; the events thread reports
     the first frame, seeks landing, position, pause, the end
  ▼
UI thread, every frame: mpv renders into egui's GL context; the player screen
     draws the controls on glass; playstate.rs decides what to report
  ▼
runtime: POST /Sessions/Playing, /Progress (every 10 s and at once on a pause,
     a play or a jump), /Stopped (the resume point)
```

Not yet built: `POST /Items/{id}/PlaybackInfo` with a device profile (the server's choice of stream and a play-session id) and the transcoding fallback ([doc 04 §4.5](04-JELLYFIN-API.md)).

## 2.6 Cross-cutting

- **Paths and config** — `koi-config`: `directories` for the per-OS folders; a small TOML config per window, accounts shared across windows in `accounts.toml` (features/0021). Every file says its format (`version = N`), is written to a file beside it, flushed and renamed over it, and is brought up to date on reading by the migrations in `crates/config/src/migrations/` (features/0040).
- **Secrets** — access tokens in the OS keychain (`keyring`, [ADR-0004](decisions/0004-keyring-crate.md)), never in a file; written off the UI thread.
- **Device identity** — a UUID made once per window and kept, so the server sees the same device each time.
- **Logging** — `tracing`, written by a background writer to the cache folder.
- **Errors** — `thiserror` in the libraries, `anyhow` only in the app; errors carry enough to show the user what went wrong ([doc 06 §6.3](06-RUST-GUIDELINES.md)).
- **`unsafe`** — only where a C or OS interface needs it: the mpv FFI (`koi-player`), the glass shader's GL calls ([ADR-0005](decisions/0005-liquid-glass-unsafe-scope.md)) and two system queries (`koi-ui`), and the dev tools' GPU timers and screen capture. Each block has a `// SAFETY:` comment.

## 2.7 Testing seams

Full strategy in [doc 12](12-TESTING.md).

- **`api`** is tested against a mock server (`wiremock`) with real JSON captured from a server.
- **Pure logic** in the app is tested as plain modules: the watch-together machine against timelines of what the server and the player say, the playback-report tracker, track picking, config.
- **The UI** is tested headless (`ui_test`, on `egui_kittest`): screens are built with no window, widgets found by name and clicked, frames compared with stored screenshots drawn by the app's own painter.
- **The real app** is driven by scenarios (`cargo run -p koi -- --scenario <name>`), which click its real window without taking focus and write a summary, a performance report and screenshots.
- **The player's engine** is checked by the `player` scenario and by hand; its FFI is not unit-tested.

---

*See next: [03 — Tech Stack](03-TECH-STACK.md). Module/file conventions: [11 — Code Organization](11-CODE-ORGANIZATION.md).*
