# 03 — Tech Stack

Every dependency Koi uses, which crate uses it, its version, and why it is there. A core goal of the project is to **keep dependencies few**: each crate has to earn its place, and where we take a heavy one we trim it with feature flags. Where a choice was contested, the alternative and the trade-off are written down so a future reader can reopen it with the same information we had.

The manifests are the source of truth: versions are single-sourced in `[workspace.dependencies]` in the root `Cargo.toml`, and each crate opts in with `dep.workspace = true`. The versions below are those in `Cargo.lock` on 2026-11-29. The crates themselves are described in [doc 02 §2.1](02-ARCHITECTURE.md) and [ADR-0012](decisions/0012-crate-layout.md).

## 3.1 The three load-bearing decisions

Three choices shape the architecture; everything else is conventional and low-risk.

### Decision A — GUI: **egui + eframe**, glow (OpenGL) backend

**Why:** the hard requirement is "draw our own UI *and* put mpv's video under it." mpv's preferred way to embed is its **OpenGL render API** (it renders into *our* GL framebuffer), which needs the toolkit to expose an **OpenGL** context. egui on `glow` is the only mature, pure-Rust toolkit that fits directly. Alternatives weighed: iced (wgpu, no GL), gtk4/relm4 (the most proven mpv path, but a heavy GTK runtime), Slint (licence), Dioxus/Tauri (a webview — defeats "native"), Floem/Xilem (too young). **Trade-offs accepted:** immediate-mode repaint (fine for video) and weaker accessibility/IME than a webview.

It is built: the player renders through mpv's render API into egui's GL context, and the Liquid Glass material is a GL shader run from egui paint callbacks ([doc 05](05-MPV-INTEGRATION.md), [ADR-0005](decisions/0005-liquid-glass-unsafe-scope.md), [ADR-0010](decisions/0010-shared-glass-backdrop.md)). eframe defaults to wgpu, so it is built with `default-features = false` and `glow`.

### Decision B — Video: **mpv via `libmpv2`**, render API

**Why `libmpv2`:** of three generations of Rust mpv bindings, only `libmpv2` is maintained; `libmpv-rs` was abandoned in 2020 and `mpv-rs` is dead. It needs libmpv ABI ≥ 2.0 (mpv ≥ 0.35), with the **`render`** feature. **Licence:** libmpv is LGPL-2.1 — fine for open source; respect the dynamic-linking obligations. Details in [doc 05](05-MPV-INTEGRATION.md).

### Decision C — Networking and concurrency: **Tokio + `reqwest`** (rustls on `ring`, trimmed features)

**Why** ([ADR-0002](decisions/0002-async-runtime.md), [doc 10 §10.10](10-CONSIDERATIONS-AND-DECISIONS.md)):

- egui is synchronous, so background work comes back through a channel + `request_repaint()` **whether or not** there is a runtime. Given that bridge, a runtime costs nothing architecturally and gives first-class cancellation (`JoinSet`, aborting tasks) for a fast-moving media UI.
- The mature HTTP client (`reqwest`) and WebSocket client (`tokio-tungstenite`) are Tokio-based. The server's WebSocket — SyncPlay, live library changes, dashboard messages — is now in use ([features/0010](../features/0010-watch-together.md)), which is exactly why ecosystem fit mattered.
- Tokio's footprint is negligible next to egui and libmpv; it is still built with `default-features = false` and only the features each crate needs.

| Runtime/HTTP option | Notes | Verdict |
| --- | --- | --- |
| **Tokio + `reqwest`** (rustls) | Mainstream, the egui-proven stack | **Chosen** |
| `smol` + async HTTP | Lighter runtime, but no ergonomic HTTP client; the WebSocket ecosystem is Tokio's | Worse fit |
| No runtime (`ureq` + threads) | Fewest deps, but cannot cancel in-flight work cleanly and locks out async-only crates | Consciously not taken |
| `async-std` | — | **Dead** (RUSTSEC-2025-0052) |
| `surf` | — | **Unmaintained** (RUSTSEC-2025-0036) |
| `isahc` | libcurl C dependency | Avoid |

Async is confined to the I/O: `api` is async, the runtime is owned by `app`, and `koi-ui`, `koi-player` and the screens stay synchronous ([doc 02 §2.3–2.4](02-ARCHITECTURE.md)).

## 3.2 What each crate depends on

Six crates: `api`, `koi-ui` (`crates/ui`), `koi-player` (`crates/player`), `koi-perf` (`crates/perf`), `koi-config` (`crates/config`) and `app` (package `koi`). `koi-perf` has no dependencies at all; `koi-config` only `serde`, `toml`, `directories`, `uuid`, `thiserror` and `tracing`, all already in the app's build.

### Runtime dependencies

| Concern | Crate | Version | Used by | Why |
| --- | --- | --- | --- | --- |
| GUI + window | `eframe` (+ `egui`) | 0.37.0 | ui, player, app | The app *is* an egui app; eframe gives the window and the glow GL context. Features: `glow`, `clipboard`. Not `default_fonts`: Koi brings its own fonts, and egui's drew flat symbols before Twemoji's colour ones (features/0039). |
| Raw GL | `egui_glow`, `glow` | 0.37.0 / 0.17.0 | ui, player, app | GL calls inside egui's own render pass (paint callbacks): the glass shader and the video surface. `glow` is pinned to egui_glow's own version — a mismatch gives two incompatible `glow::Context` types. |
| Video | `libmpv2` (+ `libmpv2-sys`) | 7.0.1 (4.0.1) | player (also listed by app) | The video engine; `render` feature. Needs the native libmpv (`vendor/mpv/` for development, bundled by the installer). |
| OS calls (Windows) | `windows-sys` | 0.61.2 | ui, player, app | Loading GL functions for mpv, the system's animation, contrast and transparency settings (motion and glass follow them), the monitor for full screen, the local time of day (the player's "Ends at"). |
| OS calls (Unix) | `libc` | 0.2.191 | ui | The same local time of day (`localtime_r`) where the standard library only knows UTC. Already in the build through other crates. |
| Window handle | `raw-window-handle` | 0.6.2 | player (also listed by app) | The window's handle for the player's own full screen (`player/fullscreen.rs`). Already built for eframe. |
| Async runtime | `tokio` | 1.54.1 | api, app | Runs all I/O. No default features; `api` takes `net`, `time`, `macros`; `app` adds `rt-multi-thread`, `sync`, `io-util` (Discord's pipe). |
| HTTP | `reqwest` | 0.13.5 | api | Talks to Jellyfin and to GitHub's releases (the update check). `default-features = false` + `json`, `rustls-no-provider`. |
| TLS | `rustls` | 0.23 | api | Pinned to reqwest's rustls; the `ring` provider only (§3.5). |
| Crypto | `ring` | 0.17.14 | api | The TLS provider, and SHA-256 of a downloaded update ([features/0019](../features/0019-releases-installer-updates.md)). Already built for rustls. |
| Server WebSocket | `tokio-tungstenite` | 0.30.0 | api | The server's live messages: SyncPlay, library and watched-state changes, dashboard messages (`api::socket`). `connect` + `rustls-tls-native-roots`, default features off. |
| Stream helpers | `futures-util` | 0.3 | api | `StreamExt`/`SinkExt` for the WebSocket. `sink` + `std` only. |
| JSON | `serde` + `serde_json` | 1.x | api, ui, app | Jellyfin is JSON; the config is serde too. |
| URLs | `url`, `percent-encoding` | 2.5 / 2.3 | api | Building URLs correctly; encoding the values in the `Authorization: MediaBrowser …` header. |
| Images | `image` | 0.25.10 | ui, app | Decoding posters and backdrops (on `spawn_blocking`). Only `jpeg`, `png`, `webp` — all pure-Rust decoders. |
| Config | `toml` | 1.2 | app | The config and accounts files. |
| Per-OS paths | `directories` | 6.0.0 | app | Config, cache and data folders. |
| Device id | `uuid` | 1.29 | app | The persisted device id, one per window. |
| Secrets | `keyring` | 4.2.0 | app | The OS keychain for access tokens (§3.4). |
| File picker | `rfd` | 0.18.0 | app | The system's own Open dialog for a profile picture (features/0036): IFileDialog, NSOpenPanel, the desktop portal. Default features off, `xdg-portal`, so no GTK. |
| Logging | `tracing`, `tracing-subscriber`, `tracing-appender` | 0.1 / 0.3 / 0.2 | all but perf (`tracing`); app (the rest) | Structured logs, written to a file in the cache folder by a background writer. |
| Errors (libraries) | `thiserror` | 2.x | api, ui, player, app | Typed error enums. |
| Errors (app) | `anyhow` | 1.x | app only | Top-level errors in the binary. |

Things that are **not** crates, on purpose: Discord presence talks to Discord's local pipe directly (`discord/ipc.rs`, on Tokio's named pipe); the BlurHash decoder is our own (`blurhash.rs`); the server's timestamps are parsed by `api::time` (no date library); the updater is `reqwest` + `ring` + the installer.

No GUI-state framework, no database, no HTTP server framework.

### Dev-only (not shipped)

| Concern | Crate | Used by | Notes |
| --- | --- | --- | --- |
| Mock HTTP server | `wiremock` 0.6.5 | api | Async; the standard for testing `reqwest` clients ([doc 12](12-TESTING.md)). |
| A WebSocket server in tests | `tokio-tungstenite` (`handshake`), `futures-util` | api | `tests/socket.rs`. |
| Headless UI tests | `egui_kittest` 0.37.0 (`snapshot`) | app | Finds widgets through egui's accessibility tree, clicks and types, compares frames with stored PNGs. Its `wgpu` feature is **not** used — frames are drawn by our own `egui_glow` test renderer ([ADR-0007](decisions/0007-headless-ui-tests.md), [doc 12](12-TESTING.md)). |
| A GL context for those tests | `glutin` 0.32.3, `glutin-winit` 0.5.0, `winit` 0.30.13 | app | Only so the test renderer can make a hidden GL context. eframe already builds all three at the same versions and features: no new crate. Keep them in step with eframe's when it is upgraded. |
| Test helpers | `koi-ui` with the `testing` feature | app | `ui::testing` and a fonts check, for the app's tests. |

Tools, not dependencies: `cargo-llvm-cov` (coverage, a diagnostic) and `cargo-nextest` (faster runs) are optional. `insta` and `proptest` were planned and are not used; add them only when a test needs them.

### Not used — and when they would be

| Crate | Status |
| --- | --- |
| `souvlaki` | **Planned** for media keys and the OS's now-playing panel (not built). |
| `serde_repr` | Add if a Jellyfin enum that is sent as an integer is ever needed. |
| `tokio-util` (`CancellationToken`) | Not needed so far: tasks are cancelled with `JoinSet` and `abort`. |
| `poll-promise`, `egui_extras`, `ehttp`, `async-trait`, `rayon`, `chrono`/`time` | Planned once, never needed. Dropped. |

## 3.3 API models: hand-written, not generated

The Jellyfin OpenAPI spec is large (300+ paths, 350+ schemas) and known to break full code generators. We use a few dozen endpoints. The DTOs in `api` are **hand-written serde structs with only the fields we use** (serde ignores the rest), checked against real captured JSON (`crates/api/tests/fixtures/`, [doc 12](12-TESTING.md), [doc 10 §10.10](10-CONSIDERATIONS-AND-DECISIONS.md)).

## 3.4 Secret storage

The access token is a secret: OS keychain, never the config or the logs. Koi uses **`keyring` 4.2 with its `v1` feature** ([ADR-0004](decisions/0004-keyring-crate.md), revised 2026-11-25): the familiar `Entry` API, with the Windows Credential Manager, macOS Keychain and Linux Secret Service stores, each compiled only on its own OS. It names Windows credentials exactly as 3.x did, so tokens saved before the upgrade still load. (At M0 the choice was `keyring` 3.6, because 4.0 was sample code only; 4.2 is batteries-included again.) Keychain calls can block, so they run off the UI thread (`spawn_blocking`, the persist thread); a missing token just means "sign in again".

## 3.5 TLS — rustls on `ring`

- **rustls, not OpenSSL**: one statically linked TLS that builds the same everywhere.
- **`ring`, not `aws-lc-rs`**: rustls and reqwest default to `aws-lc-rs`, which needs cmake and NASM — not on the windows-gnu toolchain ([ADR-0003](decisions/0003-windows-toolchain.md)). So `reqwest` uses `rustls-no-provider`, `rustls` is a direct dependency with `ring`, `std`, `tls12`, `logging`, and `api` installs the `ring` provider once when it builds its client (`client.rs`). `tokio-tungstenite` uses the same provider. `Cargo.lock` has no `aws-lc` crate.
- **Trust anchors**: the system's certificates (reqwest's `rustls-platform-verifier`; `rustls-native-certs` for the WebSocket).
- **Self-signed certificates** — *planned, not built*: a deliberate, per-server, visibly scary opt-in, never a global "don't verify" ([doc 10 §10.2](10-CONSIDERATIONS-AND-DECISIONS.md)).

## 3.6 Packaging and distribution

The native libmpv makes this a real cost.

- **Windows (built, [features/0019](../features/0019-releases-installer-updates.md))**: an **Inno Setup** installer (`packaging/windows/koi.iss`) with `libmpv-2.dll` inside, built and published by `.github/workflows/release.yml`; the app checks GitHub's releases for an update. The workflows have not run on GitHub yet. Code signing (SmartScreen) is not done.
- **macOS and Linux — planned**: bundle `libmpv.2.dylib`, fix `@rpath`, codesign and notarize on macOS; declare a `libmpv` dependency or bundle it in an AppImage on Linux. Detail in [doc 05 §5.7](05-MPV-INTEGRATION.md).

## 3.7 Rust toolchain and edition — newest, always

Full policy in [doc 06 §6.1](06-RUST-GUIDELINES.md):

- **Edition 2024**, **resolver "3"**.
- The toolchain is pinned to an exact release in `rust-toolchain.toml` (now **1.100.0**, with `clippy` and `rustfmt`) and moved on purpose, fixing whatever new lints find in the same change. No MSRV floor; nightly is allowed when it buys something.
- On Windows the host is `x86_64-pc-windows-gnu` (MinGW, no Visual Studio — [ADR-0003](decisions/0003-windows-toolchain.md)).
- **Keep dependencies current** ([doc 09 §9.10](09-PROJECT-RULES.md)); they were last all updated on 2026-11-25.

## 3.8 Dependency budget — what each major choice costs

`Cargo.lock` holds 507 packages (dev-dependencies included).

| Choice | Pulls | C/system deps? | Verdict |
| --- | --- | --- | --- |
| `eframe` (glow) + `egui_glow` | egui, winit, glutin, accesskit | The system's OpenGL | **In use** — the toolkit |
| `libmpv2` | `libmpv2-sys` | **libmpv** (native, LGPL) | **In use** — the reason the project exists |
| `tokio` (trimmed) | mio | None | **In use** — cost negligible next to egui and mpv |
| `reqwest` (rustls, trimmed) | hyper, `tokio-rustls` | None on `ring`; cmake + NASM with `aws-lc-rs` | **In use**, on `ring` |
| rustls + `ring` | — | A C compiler for `ring` (GCC from WinLibs on Windows) | **In use** |
| rustls + `aws-lc-rs` (the default) | — | cmake + NASM | Avoided |
| native-tls | — | OpenSSL / Schannel / Security framework | Avoided |
| `tokio-tungstenite` (`ring`) | `tungstenite`, `rustls-native-certs`, `sha1`, `data-encoding`, `rand`, `futures-util`; `tokio-rustls` was already in through reqwest | None (no aws-lc, no OpenSSL — checked with `cargo tree -i`) | **In use** since features/0010 |
| `image` (jpeg, png, webp) | pure-Rust decoders | None | **In use** |
| `epaint`'s `color_fonts` | Nothing new: `vello_cpu`'s `png` and `text` features, on crates already built | None | **In use** since features/0039: Twemoji in colour |
| `egui-twemoji`, `twemoji-assets` | `egui_extras` + an SVG renderer; or about 3.5 MB of PNGs | None | Rejected: a colour font does the same with no widget changes (features/0039) |
| `keyring` 4.2 (`v1`) | `keyring-core` + one store crate per OS | None | **In use** |
| `rfd` 0.18 (`xdg-portal`) | On Windows nothing new (`windows-sys`, `raw-window-handle`, `log` were in); on Linux `ashpd` over D-Bus | None (no GTK) | **In use** since features/0036 |
| `egui_kittest` + `snapshot` (dev-only) | `kittest`, `accesskit_consumer`, `dify` (+ `rayon`, `colored`, `getopts`), `open`, `tempfile` | None | **In use** — the whole cost of headless UI tests |
| `egui_kittest`'s `wgpu` renderer | `wgpu`, `wgpu-core`, `wgpu-hal`, `naga`, `windows`, `ash`, … (about 40 more) | None | Rejected — heavy, and cannot run our glow paint callbacks (no glass, no video in a screenshot). [ADR-0007](decisions/0007-headless-ui-tests.md) |
| no runtime (`ureq` + threads) | — | None | Rejected — no clean cancellation; locks out the WebSocket |
| `rayon` for I/O | its own pool | None | Wrong tool for I/O |

**Adding a crate**: give it a one-line justification in the change and a comment in `[workspace.dependencies]` (the manifest has one per dependency), check what it pulls with `cargo tree`, prefer one that eframe or reqwest already builds, and update the tables above.

---

*See next: [04 — Jellyfin API](04-JELLYFIN-API.md).*
