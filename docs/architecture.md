# Architecture

Read this before deciding where code goes or which thread it runs on. It covers the crates, what each one owns, the threads, and how the synchronous UI, the async network work and the video library talk to each other. Rules for writing the code are in [code-guidelines](code-guidelines.md).

## The crates

A Cargo workspace of six crates, plus `koi-glass` and `koi-brand` from their own repositories. Each arrow is a dependency; nothing points back up. `koi-brand`, which the app uses to draw the logo, sits on `koi-glass` and is left out of the drawing.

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
                              ┌─────▼──────┐ ┌─────▼──────┐
                              │ koi-glass   │ │ koi-perf    │  timing hooks
                              │ (own repo)  │ └────────────┘
                              └────────────┘
```

| Crate | Folder | Owns | Never touches |
| --- | --- | --- | --- |
| **`api`** | `crates/api` | The Jellyfin client: the `Authorization: MediaBrowser …` header, the `reqwest` client, the wire types, the server WebSocket (`socket`), SyncPlay (`syncplay`), playback reports (`playstate`), transcoding (`transcode`), releases. | egui, mpv, the app |
| **`koi-ui`** | `crates/ui` | The design system: tokens, motion, the Liquid Glass material (which glass where, and how much), fonts, icons, popups, the components ([design-system](design-system.md)). | Jellyfin, the player, any screen |
| **`koi-glass`** | repository `koi-player/koi-glass`, pinned to a commit | The glass itself: its shaders (`shaders/`, the one copy the website builds from too), the panel and drops that draw them, the glass corner, and the offscreen renderer the headless tests paint with. Its own timing hook, which the app points at the profiler. | everything of Koi's |
| **`koi-brand`** | repository `koi-player/koi-logos`, pinned to a commit | The logo: its drawing (wordmark, tile, the wordmark being built), its colours and its typefaces. Its `koi-brand-icons` crate, from the same commit, holds the app icon as pictures for the `.exe`, the window and the installer. | everything of Koi's |
| **`koi-player`** | `crates/player` | The video engine: libmpv driven through its render API into egui's GL context, its control and events threads, the video surface, full screen ([mpv](mpv.md)). | Jellyfin, the UI components, any screen |
| **`koi-perf`** | `crates/perf` | Timing hooks (`scope`, `add`) that `koi-player` and the app report their work through. | everything |
| **`koi-config`** | `crates/config` | The files Koi keeps: `config.toml` and `accounts.toml`, their typed schema, where they live (`AppPaths`), safe writes, their format version and the migrations between versions. What is *kept* is here; what a setting *does* is `app`'s. | the UI, the player, the server |
| **`app`** (package `koi`) | `crates/app` | Everything that is Koi itself: setup and sign-in, the shell, Home, the detail page, the player's screen, watch together, accounts and windows, Discord, notices, what each setting does (`config.rs`: `Prefs`) and secrets, the runtime and the UI ↔ runtime bridge, and the dev tools (scenarios, gallery, profiler, dev menu). | — |

**What the boundaries are for.** The compiler enforces them: `koi-ui` can't reach into a screen, and `koi-player` can't reach into the UI, because the dependency isn't there. That keeps the components reusable and the engine small. It also keeps the build fast: editing a screen recompiles only `app`.

**The app imports the libraries' modules at its root** (`use koi_ui::{ui, widgets}; use koi_player::player;`), so app code writes `crate::ui::…`, `crate::widgets::…` and `crate::player::…`.

**What is deliberately not a crate:**
- **A "core" with port traits** (`Server`, `Player`). Each would have one implementation, and the logic worth testing without a network or mpv is tested as plain modules: the watch-together machine (`together/machine.rs`), the playback-report tracker (`playstate.rs`), track picking (`tracks.rs`).
- **The player's screen** (`player_screen/`). It is built from the app's state (series and episodes, track choices, intro markers, the watch-together members), so it belongs with the app. The engine is the crate.
- **The dev tools.** They drive and inspect the app's own state everywhere.

## Where things live in `app`

| Area | Modules |
| --- | --- |
| Start-up and wiring | `main.rs`, `app.rs` (+ `app/`), `session.rs` (the UI ↔ runtime messages), `tasks.rs` (network work), `ui_thread.rs` (the never-wait guard) |
| Signing in | `setup.rs` (+ `setup/`), `splash.rs` (+ `splash/`), `accounts.rs`, `account_pictures.rs`, `config.rs`, `secrets.rs`, `persist.rs` |
| Browsing | `shell.rs` (+ `shell/`: tab bar, search, history, settings), `home.rs` (+ `home/`), `library.rs`, `detail.rs`, `series.rs`, `media.rs`, `images.rs`, `blurhash.rs` |
| Watching | `player_screen.rs` (+ `player_screen/`), `quality.rs`, `tracks.rs`, `languages.rs`, `segments.rs`, `trickplay.rs`, `playstate.rs`, `about.rs`, `os_media.rs` (+ `os_media/`: Windows' media card and keys, the taskbar's progress), `spatial.rs` (+ `spatial/`: whether Windows' spatial sound is on) |
| Watch together | `server_events.rs` (the live connection), `together.rs` (+ `together/`: clock, machine, driver), `together_ui.rs`, `together_bar.rs`, `notice.rs` |
| Elsewhere | `discord.rs` (+ `discord/`), `update.rs`, `whats_new.rs` (+ `whats_new/`), `external.rs`, `brand.rs` |
| Dev builds only | `dev_scenario`, `dev_gallery`, `dev_perf`, `dev_menu`, `dev_net`, `ui_test` (the headless test harness) |

## The threads

1. **The UI thread**: eframe's loop. egui is immediate mode: every frame redraws everything from the app's state. This thread owns the OpenGL context, so it also draws the video (mpv's `render()`) and the glass. **It never waits** on the network, the disk, the OS, a subprocess, mpv's client API, or a lock another thread holds while it works. `ui_thread::must_not_block` trips if it does, Clippy flags the standard-library calls that wait, and the `perf-standard` scenario counts violations.
2. **The Tokio runtime**: background threads, owned by `app`. All network work runs here as tasks: requests, image downloads (bounded by a semaphore), the server WebSocket, playback reports. CPU work such as decoding pictures goes to `spawn_blocking`.
3. **The player's threads**: `koi-player` runs a control thread that sends mpv its commands and an events thread that reads mpv's events. A blocking mpv call from the UI thread can wait on the UI thread itself, which is why the UI thread never calls mpv's client API. Loads and seeks are numbered, so stale ones are dropped and the app can ask "has seek N landed?".
4. **libmpv's own threads**: decoding and playback, managed by mpv.

Other ordered side effects get one owner thread and a channel too: config and credential writes (`persist.rs`), log output, and Windows' media controls and taskbar button (`os_media/win.rs`), whose calls go to the shell's process. The media controls' keys come back on a channel the app reads in `logic`, which eframe runs even while the window is minimised.

## The UI ↔ runtime bridge

1. A user action becomes an **intent**: the UI spawns a task on the runtime (with a clone of the `api` client and a sender), or pushes a command the app turns into one. The UI never calls the network or mpv directly.
2. The task does its work and **sends the result back** as an `AppEvent` over a channel (`session.rs`), then calls `egui::Context::request_repaint()` so the idle UI wakes.
3. At the start of every frame the app **drains** the channel without waiting and updates its state.

State is one owned app struct (`KoiApp`); screens borrow what they show and return actions. Data that loads is modelled as a state (`Loading`, `Ready`, `Failed`), and each state is drawn. Fetched items and decoded pictures are cached by id, so going back doesn't fetch again.

The server's live connection works the same way: `server_events.rs` reads the WebSocket on the runtime and sends typed events (library changes, SyncPlay commands and group updates, dashboard messages) to the UI thread. There the watch-together machine (pure, quick) decides what the player and the server should do next.

## Playing a film, end to end

```
UI: Play on item {id}
  │  (in a watch-together group: the group's queue is set instead, and the
  │   server's queue update starts it here and everywhere)
  ▼
app: the item's details are loaded (tracks, resume point) → the stream URL:
     Original plays the file directly (/Videos/{id}/stream?static=true…);
     any other quality asks the server for a transcode (PlaybackInfo → HLS)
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

## Cross-cutting

- **Paths and config:** `koi-config`. `directories` for the per-OS folders; a small TOML config per window; accounts shared across windows in `accounts.toml`. Every file says its format (`version = N`), is written beside itself, flushed and renamed over, and is brought up to date on reading by the migrations in `crates/config/src/migrations/`.
- **Secrets:** access tokens in the OS keychain (`keyring`), never in a file; written off the UI thread, because keychain calls can block.
- **Device identity:** a UUID made once per window and kept, so the server sees the same device each time.
- **Logging:** `tracing`, written by a background writer to the cache folder.
- **Errors and `unsafe`:** see [code-guidelines](code-guidelines.md).

## Testing seams

How to test each part is in [testing](testing.md). In short: `api` against `wiremock` with real captured JSON; the app's pure logic as plain modules; the UI headless (`ui_test`); the real app with scenarios (`cargo run -p koi -- --scenario <name>`); the player's engine with the `player` scenario and by hand.
