# 03 — Tech Stack

Every dependency, its role, its approximate current version (as of **2026-06**), and the *reasoning*. A core goal of this project is to **minimize dependencies** — each crate must earn its place, and where we take a heavier dependency we slim it via feature flags. Versions are starting points — pin and update via the lockfile. Where a choice is contested, the alternative and the trade-off are stated so a future reader can re-litigate it with the same information we had.

> Dependencies are listed here as a **plan**, not a `Cargo.toml`. Per the project's current phase, no manifest has been written.

## 3.1 The three load-bearing decisions

Three choices determine the architecture; everything else is conventional and low-risk.

### Decision A — GUI: **egui + eframe**, glow (OpenGL) backend

**Why:** the hard requirement is "draw our own UI *and* put MPV video behind/under it." MPV's preferred embedding mode is its **OpenGL render API** (it renders into *our* GL framebuffer), which requires the toolkit to expose an **OpenGL** context. egui + `glow` is the only mature, pure-Rust toolkit that fits directly (a working PoC, `mpv-egui`, exists). Alternatives weighed: iced (wgpu, no GL → harder), gtk4/relm4 (most-proven MPV path but heavy GTK runtime; the fallback if egui's render path fails), Slint (license gate), Dioxus/Tauri (webview — defeats "native"), Floem/Xilem (too immature). **egui trade-offs accepted:** immediate-mode repaint (fine for video) and weaker a11y/IME than a webview.

### Decision B — Video: **MPV via `libmpv2`**, render API

**Why `libmpv2`:** of three generations of Rust MPV bindings, only `libmpv2` (+`libmpv2-sys`, ~6.x, 2026) is maintained; `libmpv-rs` (ParadoxSpiral) is abandoned (last release 2020) and `mpv-rs` is dead. Requires libmpv ABI ≥ 2.0 (mpv ≥ 0.35). Enable the **`render`** feature. **License flag:** LGPL-2.1 — fine for OSS, respect dynamic-linking obligations if ever closed-source. Details and the render-vs-`wid` discussion in [doc 05](05-MPV-INTEGRATION.md).

### Decision C — Networking/concurrency: **Tokio runtime + `reqwest`** (rustls, trimmed features)

**Why** (reconsidered carefully — this briefly was "no runtime"; see [doc 10 §10.13](10-CONSIDERATIONS-AND-DECISIONS.md) and [ADR-0002](decisions/0002-async-runtime.md)):

- egui is synchronous, so background work returns via a channel + `request_repaint()` **whether or not** we use a runtime — the bridge is mandatory either way. Given that, a runtime is "free" architecturally and buys **first-class cancellation** (`JoinSet`/`CancellationToken`) for a fast-navigating media UI.
- The mature HTTP client (`reqwest`) and the credible WebSocket client (`tokio-tungstenite`) are **Tokio-based**; "async without Tokio" has no ergonomic HTTP client. Our planned remote-control **WebSocket** is the concrete reason ecosystem fit matters.
- Tokio's footprint is negligible next to egui + libmpv2; we still minimize via `default-features = false` + only the features we use.
- It's the validated egui stack (Rerun ships tokio + reqwest + poll-promise).

| Runtime/HTTP option | Notes | Verdict |
| --- | --- | --- |
| **Tokio + `reqwest`** (rustls) | Mainstream, batteries-included, future-proof; the egui-proven stack | **Chosen** |
| `smol` + async HTTP | Lighter runtime, but **no ergonomic HTTP client** and Tokio-centric WebSocket ecosystem; momentum weak | Considered, worse fit |
| No runtime (`ureq` + threads) | Minimal deps; fine for v1, but **can't cleanly cancel** in-flight work and **locks out** async-only crates (the WebSocket) | The minimal alternative we consciously did not take |
| `async-std` | — | **Dead** (discontinued; RUSTSEC-2025-0052) |
| `surf` (async HTTP) | — | **Unmaintained** (RUSTSEC-2025-0036) |
| `isahc` (async HTTP) | **libcurl** C dep | Avoid (defeats native-Rust simplicity) |

**Slimming:** plan `tokio = { default-features = false, features = ["rt-multi-thread","macros","time","net","sync"] }` and `reqwest = { default-features = false, features = ["json","rustls-tls","stream"] }`. Keep `core`/`ui` mostly free of `async`; confine it to the I/O layer ([doc 02 §2.7](02-ARCHITECTURE.md)).

## 3.2 Required vs optional dependencies

### Required (the app cannot exist without these)

| Concern | Crate | ~Version | Why it's required |
| --- | --- | --- | --- |
| GUI + windowing | `eframe` (+ `egui`) | 0.37.x | The application *is* an egui app; eframe gives the window + glow GL context. Enable the **`glow`** feature. |
| Video | `libmpv2` (+ `libmpv2-sys`) | 6.x | The reason the project exists. `render` feature. Needs system/bundled **libmpv** (native lib). |
| Async runtime | `tokio` | 1.x | Runs all I/O + tasks; `default-features = false` + `rt-multi-thread,macros,time,net,sync`. |
| HTTP | `reqwest` | 0.13.x | Talks to Jellyfin (async). `default-features = false` + `json,rustls-tls,stream`. rustls (not OpenSSL). |
| Async trait sugar | `async-trait` | 0.1.x | If native async-fn-in-trait isn't ergonomic enough for the `core::Server` port. (Drop if not needed.) |
| JSON (de)serialization | `serde` + `serde_json` | 1.x | Jellyfin is JSON; serde is the universal standard. `serde(rename_all="PascalCase")`. |
| URL building | `url` | 2.x | Correct query/base-path handling; never string-concatenate URLs. |
| Image decoding | `image` | 0.25.x | Decode posters/backdrops (via `spawn_blocking`) to upload as egui textures. |
| Per-OS paths | `directories` | 6.x | Config/cache/data dirs across OSes. |
| Stable device id | `uuid` | 1.x | Persisted `DeviceId` (session continuity). |
| Server push (WebSocket) | `tokio-tungstenite` | 0.30.x | The server's live messages: SyncPlay commands, watched-state and library changes (features/0010). rustls on `ring`; see §3.8. |
| Logging | `tracing` (+ `tracing-subscriber`) | 0.1 / 0.3 | Structured, async-aware diagnostics; a log file. |
| Errors (lib) | `thiserror` | 2.x | Typed error enums in `core`/`api`/`player`. |
| Errors (app) | `anyhow` | 1.x | Ergonomic top-level errors in the `app` binary only. |
| Secret storage | keyring ecosystem | see §3.4 | OS keychain for the access token. |

We still **minimize**: no GUI-state framework, no DB, no HTTP server framework, and Tokio/reqwest are feature-trimmed.

### Optional (add only when a milestone needs it; each is justified at use)

| Concern | Crate | When | Notes |
| --- | --- | --- | --- |
| Pollable one-shot loads | `poll-promise` (`tokio` feature) | M1 | `Promise<T>` polled per frame — clean bridge for detail-panel loads. (Rerun uses it.) |
| Cancellation/util | `tokio-util` | M1 | `CancellationToken` for cancel-on-navigation. |
| HTTP ergonomics / wasm path | `ehttp` | optional | emilk's minimal client (native = `ureq` on a thread). Only if a future wasm build is wanted; otherwise reqwest covers it. |
| egui image helpers | `egui_extras` | M1 | Image loaders/tables for egui. |
| Date/time | `time` or `chrono` | M1 | `date-time` fields + tick helpers. Pick one, standardise. |
| Int-as-enum | `serde_repr` | as needed | Some Jellyfin enums serialize as integers. |
| WebSocket | `tokio-tungstenite` | M5 | Remote control — runs as a tokio task. (Reason Decision C went async.) |
| OS "now playing" / media keys | `souvlaki` | M5 | SMTC/MPRIS/macOS integration. |
| CPU data-parallelism | `rayon` | maybe M4+ | Only for CPU-bound image decode/resize — **never** for network I/O. |

### Dev-only (not shipped)

| Concern | Crate | Notes |
| --- | --- | --- |
| Mock HTTP server | **`wiremock`** | Async; the gold standard for testing `reqwest`/tokio clients. (`httpmock`/`mockito` also work if you want a sync option.) |
| Headless UI tests | **`egui_kittest`** (`snapshot` feature) | Finds widgets through egui's accessibility tree, clicks and types, compares frames with stored PNGs. Versioned with egui. Its `wgpu` feature is **not** used — frames are rendered by our own `egui_glow` test renderer ([ADR-0007](decisions/0007-headless-ui-tests.md), [doc 12 §12.10](12-TESTING.md)). |
| A GL context for those tests | `glutin`, `glutin-winit`, `winit` | Direct dev-dependencies only so the test renderer can make a hidden GL context. eframe already compiles all three at the same versions and features: **no new crate**. Keep the versions in step with eframe's when it is upgraded. |
| Snapshot tests | `insta` | Serde round-trips of big DTOs (`assert_json_snapshot!` + redactions). |
| Property tests | `proptest` (or `quickcheck`) | Only for round-trips/invariants (tick math, DTO round-trips). |
| Coverage | `cargo-llvm-cov` (tool) | Windows-friendly (unlike tarpaulin's ptrace backend). A diagnostic, not a target. |
| Test runner | `cargo-nextest` (tool) | Optional, faster runs. |

Full testing rationale: [doc 12](12-TESTING.md).

## 3.3 API models: hand-write, don't fully codegen

The Jellyfin OpenAPI spec is large (315 paths, 357 schemas) and is **known to break full codegen** (`openapi-generator` has documented failures; `progenitor` can choke on big specs). We use only ~25–30 endpoints. Plan: **hand-write serde DTOs** in `api` for the models we touch, **modelling only the fields we use** (serde ignores unknown fields by default — don't transcribe all 357 schemas). Seed from the spec or the `jellyfin_api` crate's generated DTOs if helpful (that crate exposes models-only and lags at server 10.9.x). Validate the DTOs against **real captured JSON fixtures**, not just the schema ([doc 12](12-TESTING.md), [doc 10 §10.3](10-CONSIDERATIONS-AND-DECISIONS.md)).

## 3.4 Secret storage (the keyring v4 caveat)

The token is a secret → OS keychain, never config/logs. **The `keyring` crate split at v4:** `keyring` 4.x is now sample-only code, and `keyring-core` (1.0) is an API crate needing a separate, freshly-split per-OS store crate. **Decided at M0 ([ADR-0004](decisions/0004-keyring-crate.md)): use the mature batteries-included `keyring` 3.6.3** with per-OS target features (`windows-native` = `windows-sys` + `byteorder`, no cmake; `apple-native` / `linux-native` switched on at M4). `keyring-core` is reconsidered only if 3.x is abandoned. Handle the **keychain-unavailable** case (headless/locked) gracefully — a missing token just means "log in again"; if a call blocks, run it via `spawn_blocking`.

## 3.5 TLS — rustls (not OpenSSL)

- Use **`reqwest`'s `rustls-tls`** feature, not `native-tls`. rustls gives **one statically-linked TLS that builds the same on all three OSes** — no system OpenSSL (the classic Linux headache), no Schannel/Secure-Transport quirks. reqwest 0.13 already defaults to rustls.
- **Crypto-provider caveat:** rustls 0.23 / reqwest 0.13 default the provider to **`aws-lc-rs`**, which pulls a **cmake + C-compiler** build dependency (can bite on Windows/CI). If that's painful, configure the **`ring`** provider instead. **Verify at scaffolding time** ([§3.9](#39-version-verification-checklist-do-this-when-scaffolding)) and pick whichever builds cleanly across our targets.
- Trust anchors via `rustls-platform-verifier` (OS trust store) or `webpki-roots` (bundled).
- **Self-signed certs** (common for self-hosters) are handled as a deliberate, per-server, visibly-scary opt-in — never a global "disable verification" ([doc 10 §10.5](10-CONSIDERATIONS-AND-DECISIONS.md)).

## 3.6 Packaging & distribution

A real cost because of the native libmpv dependency.

| Tool | Role | Notes |
| --- | --- | --- |
| **cargo-dist** (now `dist`) | Cross-OS release CI + installers + updater | Recommended backbone. |
| `cargo-packager` / `cargo-wix` | Windows MSI/NSIS, macOS DMG, Linux AppImage | Fine-grained control. |
| AppImage (linuxdeploy) | Self-contained Linux bundle | Bundle `libmpv.so.2` + codecs. |

**libmpv-shaped problems** (detail in [doc 05 §5.7](05-MPV-INTEGRATION.md)):
- **Windows:** ship `libmpv-2.dll` from *official* mpv shared/dev builds (stripped builds lose codecs); code-sign to dodge SmartScreen. Most setup-heavy.
- **macOS:** bundle `libmpv.2.dylib`, fix `@rpath`, then **codesign + notarize** — the fiddliest CI step.
- **Linux:** declare a `libmpv` runtime dependency or bundle it in the AppImage. Easiest.

## 3.7 Rust toolchain & editions — newest, always

This is a non-production experiment, so we **ride the cutting edge** (full policy in [doc 06 §6.1](06-RUST-GUIDELINES.md)):

- **Edition 2024** now, latest edition always; **resolver "3"** at the workspace root.
- **Track the newest toolchain**, adopt newly-stabilized features eagerly, and **no MSRV floor** (we're the only consumer). **Nightly permitted** when a feature is worth it.
- Pin in `rust-toolchain.toml` for reproducibility, but bump aggressively.
- **Stay current with dependencies too** ([doc 09 §9.10](09-PROJECT-RULES.md)).

## 3.8 Dependency budget — what each major choice costs

| Choice | Pulls | C/system deps? | Maintained? | Verdict |
| --- | --- | --- | --- | --- |
| `tokio` (trimmed) | async runtime (mio) | None | Active | **Pick** — cost negligible vs egui+mpv |
| `reqwest` (rustls, trimmed) | hyper + Tokio | None (rustls); **cmake if aws-lc provider** | Active | **Pick** — prefer `ring` provider if cmake is a problem |
| no-runtime `ureq`+threads | — | None | Active | Rejected — can't cancel cleanly; WebSocket lock-out |
| `smol` + hyper | smol stack | None | Active-ish | Rejected — no ergonomic HTTP client |
| `tokio-tungstenite` (rustls, `ring`) | 0.30, default features off, `connect` + `rustls-tls-native-roots`: `tungstenite`, `rustls-native-certs`, `sha1`, `data-encoding`, `rand`, `futures-util`; `tokio-rustls` was already in via reqwest | None (no aws-lc, no OpenSSL — checked with `cargo tree -i`) | Active | **In use** since features/0010 (2026-11-27): the server's WebSocket for live changes and SyncPlay |
| `rayon` (for I/O) | own pool | None | Active | **Wrong tool** for I/O; OK for CPU decode |
| rustls + **ring** | — | **None** | Active | Provider to prefer if aws-lc cmake bites |
| rustls + aws-lc-rs (default) | — | **cmake + C** | Active | Default; switch to ring if build pain |
| native-tls | — | OpenSSL/Schannel/SecTransport | Active | Avoid (Linux OpenSSL pain) |
| `serde`/`serde_json` | — | None | Universal | **Pick** |
| `egui_kittest` + `snapshot` (dev-only) | 15 crates: `kittest`, `accesskit_consumer`, `dify` (+ `rayon`, `colored`, `getopts`), `open`, `tempfile` | None | Active (egui's own) | **Pick** — the app builds 212 crates; this is the whole cost of headless UI tests |
| `egui_kittest`'s `wgpu` renderer | 42 more: `wgpu`, `wgpu-core`, `wgpu-hal`, `naga`, `windows`, `ash`, … | None | Active | Rejected — heavy, and cannot run our glow paint callbacks (no glass, no video in a screenshot). See [ADR-0007](decisions/0007-headless-ui-tests.md) |

## 3.9 Version-verification checklist (do this when scaffolding)

Researched 2026-06; **reconfirmed at M0 scaffolding (2026-06-15)** — outcomes recorded inline:

- [x] `reqwest` **0.13.4**: defaults pull `aws-lc-rs` (cmake/NASM). **`ring` is needed** — use `default-features = false` + `["json", "rustls-no-provider"]` and a direct `rustls` dep with `["ring", "std", "tls12", "logging"]`, installing the ring provider once at client build. `cargo tree` confirmed no `aws-lc-*`.
- [x] `tokio` **1.52.3**: `app` uses `["rt-multi-thread", "net", "time"]`; `api` tests use `["macros", "rt-multi-thread"]`. No `full`.
- [ ] `libmpv2` / `libmpv2-sys` latest + minimum libmpv ABI — **deferred to M2** (no video yet).
- [x] `eframe` **0.34.3**: **defaults to the `wgpu` backend** — for MPV's GL render API we need `default-features = false` + `["glow", "default_fonts"]` (the feature is `glow`). Built + linked on windows-gnu.
- [x] **keyring**: the v4 split is real (4.x sample-only). Chose `keyring` **3.6.3** + `windows-native` — [ADR-0004](decisions/0004-keyring-crate.md).
- [x] `directories` **6.0.0** API (`ProjectDirs::from`) fine; `wiremock` **0.6.5**; **`async-trait` not needed** (no port traits until M2; `api` uses inherent async methods). New small dep added: `percent-encoding` (auth-header encoding).

---

*See next: [04 — Jellyfin API](04-JELLYFIN-API.md).*
