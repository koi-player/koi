# 02 — Architecture

This document describes the intended structure of the codebase, the boundaries between its parts, and the cross-cutting concern that shapes everything: how a synchronous immediate-mode UI, an async runtime doing network I/O, and a C video library coexist.

> Nothing here is built yet. This is the target. The [Roadmap](07-ROADMAP.md) describes which parts exist at which milestone. Detailed module/file/crate conventions live in [11 — Code Organization](11-CODE-ORGANIZATION.md).

## 2.1 Layering (the mental model)

We use a **layered / ports-and-adapters ("hexagonal")** shape. The key idea: a **dependency-free core** of domain types and pure logic, with the outside world (the Jellyfin server, MPV, the GUI) plugged in through **traits ("ports")**. Dependencies point **inward** toward `core`.

```
        ┌──────────────────────────────────────────────┐
        │  app (bin)  — wiring, runtime, channels, eframe │   depends on all
        ├───────────────┬───────────────┬────────────────┤
        │   ui (egui)    │   api (HTTP)   │  player (mpv)  │   adapters
        │                │  implements    │  implements    │
        │                │  core::Server  │  core::Player  │
        ├────────────────┴───────────────┴────────────────┤
        │  core — domain types, pure logic, PORT TRAITS     │   depends on NOTHING of ours
        │  (Item, Session, Ticks, playback state machine,   │   (no egui, no mpv, no http)
        │   trait Server, trait Player)                     │
        └───────────────────────────────────────────────────┘
```

**The golden rule:** `core` depends on none of our other crates and on no GUI/MPV/HTTP crate. `api` and `player` are *adapters* that depend on `core` and implement its port traits. `ui` and `app` sit on top. **Lower layers never depend on `ui`.** Because these are separate crates, this isn't a convention we hope to follow — **the compiler enforces it** (a forbidden dependency simply isn't in that crate's `Cargo.toml`, so it won't build).

Why this matters concretely: it's what makes the [testing strategy](12-TESTING.md) possible. The playback-reporting state machine in `core` is tested against a *fake* `Server`/`Player`, with no network and no MPV. The `api` mapping is tested with a mock HTTP server and JSON fixtures. Neither needs a GUI.

## 2.2 Crate layout (Cargo workspace)

A **workspace** so the layer boundaries are compiler-enforced. Crates are added as milestones reach them (see "MVP shortcut").

```
JellyRS/                      (workspace root)
├── Cargo.toml                ([workspace], resolver "3", shared [workspace.dependencies] & [workspace.lints])
├── crates/
│   ├── core/                 lib: domain types, pure logic, port traits. ZERO of our deps; no egui/mpv/http.
│   ├── api/                  lib: Jellyfin HTTP client (reqwest, async) + serde DTOs + auth; implements core::Server.
│   ├── player/               lib: MPV wrapper over libmpv2; implements core::Player. Confines all `unsafe`.
│   ├── ui/                   lib: egui views/widgets/router. No I/O of its own.
│   └── app/                  bin: the application — eframe entry, wiring, the tokio runtime, channels, tracing.
├── features/                 per-feature handoff docs (see AGENTS.md)
└── docs/                     these documents
```

### Crate responsibilities

- **`core`** — Domain types (`ItemId`, `Ticks`, `Item`, `Session`, `PlaybackState`…), the **playback-reporting state machine** and other pure logic (tick math, resume calculation, DirectPlay-vs-Transcode decision), and the **port traits**: `Server` (authenticate, list views, fetch items, report playback) and `Player` (load/play/pause/seek/observe). Port traits are `async` where the implementation is I/O-bound (`#[async_trait]` or native async-fn-in-trait). **No serde wire formats, no egui, no MPV, no HTTP.** This crate could be reused by a CLI or TUI. It is where most unit tests live.
- **`api`** — The adapter for Jellyfin. Owns the `Authorization: MediaBrowser …` header builder, the **serde DTOs** for the wire, the async HTTP client (**`reqwest`**), and the mapping between wire DTOs and `core` domain types. **Implements `core::Server`.** Depends on `core`. No GUI, no MPV.
- **`player`** — The adapter for video. A thin, safe, toolkit-agnostic wrapper over `libmpv2` (commands, property observation, the render-context glue). **Implements `core::Player`.** **All `unsafe` in the project lives here** ([doc 06 §6.6](06-RUST-GUIDELINES.md)). Depends on `core`.
- **`ui`** — egui views (login, library grid, item detail, player overlay, settings), reusable widgets (poster card, async image), the screen router. Organized by **feature** (a `library/`, `player/`, `settings/` module each owning its views + view-state — [doc 11](11-CODE-ORGANIZATION.md)). Reads app state, emits **commands**; performs no I/O itself and stays **synchronous** — it only ever *polls* for results.
- **`app`** — The binary. Sets up `tracing`, the eframe window (glow backend), the **tokio runtime + channels** (§2.4), constructs the concrete `api`/`player` adapters and injects them where `core` expects the port traits. Smallest crate; it's wiring.

### MVP shortcut (respecting "start simple")

For **M0–M1** we do not need five crates. Start with:

- `api` (lib) — worth isolating from day one, and
- `app` (bin) — containing UI and the little logic there is, as modules.

Introduce **`core` and its port traits at M2**, exactly when the playback coordinator appears and we want to test it without MPV/network — that's when the traits *earn their place*. Split out `player` at M2 and `ui` when `app` strains. The layout above is the destination, reached by refactoring. Premature crate-splitting is its own over-engineering ([doc 11 §when-to-split](11-CODE-ORGANIZATION.md)).

## 2.3 The execution contexts

There are three kinds of execution:

1. **The UI thread** — eframe's main loop. egui is *immediate mode*: every frame it re-emits the entire UI from current state. This thread owns the **OpenGL context** and therefore **must** own the MPV render context (GL calls happen on the GL thread). It must **never block** on I/O and stays **synchronous** (no `.await` in render code — it only polls channels/promises).
2. **The tokio runtime** — a multi-threaded async executor running on its own background thread(s), owned by `app`. It runs all network I/O (`reqwest`), image fetching, the playback-reporting tasks, and (later) the WebSocket. CPU-heavy work (image decode) is offloaded with `spawn_blocking` (or `rayon`).
3. **libmpv's internal threads** — MPV decodes/manages playback on its own threads; we interact through its C client API (commands + property observation) and the render callback. We don't manage these.

Later, the WebSocket for remote control runs as a **tokio task** (`tokio-tungstenite`), not a separate hand-managed thread.

### Why an async runtime (and why Tokio)

This was reconsidered carefully (it had briefly been "no runtime"; see [doc 10 §10.13](10-CONSIDERATIONS-AND-DECISIONS.md) and [ADR-0002](decisions/0002-async-runtime.md)). The reasoning:

- **A runtime adds no architectural layer we'd otherwise avoid.** egui is synchronous, so background work — blocking *or* async — must run off the UI thread and return via a channel + `request_repaint()`. **That bridge is mandatory either way.** The only question is what executes behind it: blocking calls on a thread pool, or async tasks on a runtime. Async tasks give us **first-class cancellation** (`JoinSet`/`AbortHandle`/`CancellationToken`) for a fast-navigating media UI, which OS threads can't cleanly offer (you can't abort a blocking socket read).
- **The HTTP ecosystem is async.** `reqwest` (the mature, batteries-included client) is Tokio-based; the credible WebSocket client (`tokio-tungstenite`) is too. "Async without Tokio" has no ergonomic HTTP client (`surf` is unmaintained; `smol` has none first-party). So committing to a runtime means Tokio.
- **The cost is negligible here.** Tokio's "heavy" reputation comes from serverless/embedded contexts. This app already links egui (wgpu/glow) and libmpv2 (a large C lib); Tokio + reqwest-rustls is a rounding error in binary size and compile time. We still **minimize**: `tokio` and `reqwest` with `default-features = false` and only the features we use.
- **It's the validated egui stack.** Rerun — the canonical large egui app — ships tokio + reqwest + poll-promise.

## 2.4 The UI ↔ runtime bridge (intents & events)

The pattern (the idiomatic egui + tokio approach):

1. In response to a user action, the UI dispatches an **intent** — spawning a tokio task (holding a clone of the `api` client and a result sender) or pushing a `Command` the `app` layer turns into a task. The UI does **not** call the network or MPV synchronously.
2. The task runs on the runtime, does the async request, and **delivers the result back** over a channel (`tokio::sync::mpsc`/`watch`, or `std::sync::mpsc`) — or wraps the whole thing in a `poll_promise::Promise`.
3. It then calls **`egui::Context::request_repaint()`** so the otherwise-idle UI wakes and renders.
4. At the top of each frame, the UI does **non-blocking** `try_recv()` (or `promise.ready()`) to drain completed results and update state.

**Concurrency & cancellation:**
- **Cancellation is the main reason we chose a runtime:** keep a `tokio_util::sync::CancellationToken` (or a `JoinSet`) per screen; on navigation, cancel/abort in-flight work so it doesn't update stale UI. This is the capability the threads-only model couldn't cleanly match.
- **Concurrent image loads** are spawned tasks bounded by a `tokio::sync::Semaphore` (so a 100-poster grid doesn't hammer the server), not a hand-managed thread pool.
- **CPU-bound work** (image decode/resize, possibly keyring access if it blocks) uses `spawn_blocking` so it never stalls the async runtime. `rayon` is an option for parallel decode — never for network I/O.
- Optional ergonomic helper: `poll-promise` (with its `tokio` feature) for one-shot loads like a detail panel.

**State-management stance:**
- **Single owned app-state struct**, not a god-object of widgets. View functions *borrow* slices of it. Logic does **not** live in the `App` impl or in `update()` — it lives in `core`.
- Model async data explicitly as a state machine: `NotLoaded → Loading → Loaded(T) | Failed(Error)`. The UI renders each variant (skeleton, spinner, content, error-with-retry) — directly serving "fail loudly" from [doc 01](01-VISION-AND-SCOPE.md).
- The intent/event flow is one-directional (Elm-ish). Keep an in-memory **cache** of fetched items and decoded image textures, keyed by id, so navigating back doesn't refetch.
- **Confine async to the I/O/data layer.** The egui render code stays synchronous and only polls — this preserves most of the debuggability that a threads-only design would have given, and avoids "async coloring" spreading into UI code.

### MPV events back to the UI

`libmpv2` exposes MPV's event queue. **It is read on a dedicated events thread, never the UI thread** ([ADR-0006](decisions/0006-ui-thread-never-waits.md)): that thread feeds position/pause/eof changes to the playback coordinator as messages, which updates UI state (scrubber) and triggers Jellyfin progress-report tasks on the runtime. Property *observation* (`time-pos`, `duration`, `pause`, `eof-reached`) is the mechanism — never a per-frame property read, which is a synchronous call into MPV and can freeze the window for 200ms ([docs/13 L-0010](13-LESSONS-LEARNED.md)). Commands go the other way through a control thread (`player/control.rs`). See [doc 05](05-MPV-INTEGRATION.md).

## 2.5 Data flow: "user plays a movie" (end to end)

This single flow touches every layer and is the M2 integration test:

```
UI: click Play on item {id}  ── intent ─▶ tokio task
                                            │
task (async reqwest, via api → core::Server):│
   1. POST /Items/{id}/PlaybackInfo  with permissive DeviceProfile
   2. choose MediaSource; get PlaySessionId; decide DirectPlay vs Transcode   (core logic)
   3. build stream URL: /Videos/{id}/stream?static=true&mediaSourceId=…&playSessionId=…&api_key=…
        │  send Event::PlaybackResolved(url, resumeTicks)  + request_repaint()
        ▼
UI thread → player: queue "load <url>, seek to resumeTicks" to the mpv control thread (never a direct mpv call)
        │  property changes (time-pos, pause, eof) arrive from the mpv events thread as messages
        ▼
core playback coordinator decides reports → spawn task: POST /Sessions/Playing[/Progress|/Stopped]
        ▼
UI: render video (MPV render context) + overlay transport controls; scrubber follows time-pos
```

Ticks are in **100-nanosecond units** (1 s = 10,000,000 ticks). See [doc 04 §4.5](04-JELLYFIN-API.md).

## 2.6 Cross-cutting concerns

- **Configuration & paths** — `directories` crate for per-OS config/cache/data dirs (`ProjectDirs`). Config is a small TOML file (server URL, last user, playback prefs). Never hand-roll `%APPDATA%`/`~/.config`.
- **Secrets** — the access token is a credential; store it in the OS keychain via the `keyring` ecosystem, **not** in TOML. (Note the keyring v4 split — [doc 03](03-TECH-STACK.md).) If keychain access blocks, do it via `spawn_blocking`. Non-secret session metadata (server URL, user id, device id) lives in config.
- **Device identity** — generate a UUID **once on first run and persist it** as the stable `DeviceId`. Reusing it keeps server-side sessions and resume continuity intact; regenerating orphans sessions.
- **Logging** — `tracing` + `tracing-subscriber`; spans around tasks and playback (`tracing` is async-aware — instrument the tasks). A `--verbose` flag and a log file in the cache dir.
- **Errors** — `thiserror` for typed errors in `core`/`api`/`player`; `anyhow` only at the `app` top level. Errors carry enough context to show the user a real message ([doc 06 §6.3](06-RUST-GUIDELINES.md)).
- **Image loading** — fetch on the runtime (`reqwest`), decode with `image` via `spawn_blocking`, upload as an egui texture, and **cache** decoded thumbnails (memory + a disk cache in the cache dir). Posters dominate the home/library screens; this path must not jank.

## 2.7 Async & threading rules

The **full, normative list** lives in **[doc 06 §6.4](06-RUST-GUIDELINES.md)** (no `.await` on the UI thread, never block the runtime / use `spawn_blocking`, no lock across `.await`, explicit cancellation, bounded concurrency, confine `async` to the I/O layer). Two of those are *architectural* invariants worth restating here:

- **All GL / MPV-render calls happen on the UI thread**, inside the paint path (the GL context lives there) — and they must be work, not waiting (`video-timing-offset=0`).
- **Nothing else that can wait does.** The UI thread never waits on the network, disk, the OS, a subprocess or MPV's client API; ordered side effects get one owner thread and a channel. [ADR-0006](decisions/0006-ui-thread-never-waits.md) is the rule, with its enforcement.
- **One tokio runtime**, owned by `app`; share the `Clone`-cheap `api` client (`reqwest::Client` is `Arc` inside) into tasks rather than locking one instance.

## 2.8 Testing seams

The layering exists partly to make testing possible without a GUI, a real server, or a GPU (full strategy in [doc 12](12-TESTING.md)):

- **`core`** logic (tick math, resume, DirectPlay decision, the reporting state machine) is **pure** and unit-tested against **fake `Server`/`Player`** implementations — no network, no MPV. This is the bulk of the valuable tests.
- **`api`** is tested against a **mock HTTP server** (`wiremock` — async, the gold standard with `reqwest`/tokio) with **real JSON fixtures** captured from a live 10.11 server, asserting URLs/headers/params and DTO mapping.
- **`player`**: its *logic* (command building, event→`PlayerEvent` mapping) is separated from the raw `unsafe` FFI so the logic is unit-testable; the real render/FFI path is validated by the M2 spike and manual smoke runs.

---

*See next: [03 — Tech Stack](03-TECH-STACK.md). Module/file conventions: [11 — Code Organization](11-CODE-ORGANIZATION.md).*
