# Feature 0001 — Server connection & username/password login

- **Status:** Done. The `api` sign-in (`crates/api/src/auth.rs`, `client.rs`), the token in the OS keychain and session restore are in daily use against the owner's v12 server. The plain login form built here was replaced by the setup screen in [features/0011](0011-setup-and-sign-in.md); several accounts came with [features/0021](0021-accounts-and-windows.md).
- **Milestone:** M0 — Walking skeleton ([docs/07-ROADMAP.md](../docs/07-ROADMAP.md#m0--walking-skeleton-connect--persist))
- **Owner / last worked by:** AI agent, 2026-06-15; status brought up to date 2026-11-29
- **Related docs:** [04 Jellyfin API §4.1–4.2](../docs/04-JELLYFIN-API.md), [02 Architecture](../docs/02-ARCHITECTURE.md), [03 Tech Stack](../docs/03-TECH-STACK.md)

> This file was **seeded as the worked example** of the per-feature handoff format ([AGENTS.md §3](../AGENTS.md)). It was the first feature built.

## Goal

The user enters their Jellyfin server URL and signs in with **username + password**. The session (server URL, user, device id, access token) **persists across restarts** so they don't log in every launch. This is the walking skeleton that proves the whole foundation works end-to-end.

## Scope

**In scope:**
- Server URL entry + validation via `GET /System/Info/Public` (http/https fallback, base-path handling, trailing-slash hygiene).
- Username/password login via `POST /Users/AuthenticateByName` (body uses `Pw`, not `Password`).
- Fetch current user via `GET /Users/Me`.
- Build and send the `Authorization: MediaBrowser …` header on every request.
- Persist: access **token → OS keychain**; server URL + user id + **device id (UUID, generated once)** → config (`directories`).
- Restore session on next launch (no re-login).
- Minimal egui: connect/login screen → "Connected as {user}" screen → logout.
- Clear, specific errors for: unreachable / non-Jellyfin URL, wrong credentials (401), server down.

**Out of scope (avoid creep):**
- Quick Connect (left for later at the time; built since in [features/0011](0011-setup-and-sign-in.md)).
- Browsing, images, playback (features 0002+).
- Multi-server / multi-user.

## Design / approach

- **Crates:** start with `api` (lib) + `app` (bin) per the [MVP shortcut](../docs/02-ARCHITECTURE.md). `core` and its port traits are **not** introduced yet — they arrive at M2.
- **`api`** gets: the `reqwest`-based async client, the `Authorization` header builder, serde DTOs for `PublicSystemInfo`, `AuthenticateUserByName` (request), `AuthenticationResult`, `UserDto` (only the fields used).
- **`app`** gets: the eframe app, the **tokio runtime** + a channel for login/validate tasks (no blocking on the UI thread), config load/save, keychain access (via `spawn_blocking` if it blocks).
- **Auth note:** username+password is the login flow; the **access token returned** is then used in the `Authorization` header — this is normal client behavior, *not* API-key auth ([AGENTS.md §2](../AGENTS.md)).
- **Async confined to the I/O layer** — the login call is a tokio task; result returns via channel + `request_repaint()`; the egui code stays synchronous ([ADR-0002](../docs/decisions/0002-async-runtime.md)).
- **New dependencies:** `tokio` + `reqwest` (feature-trimmed), `serde`/`serde_json`, `url`, `uuid`, `directories`, keyring crate, `eframe`/`egui`, `tracing`, `thiserror`/`anyhow` — all in the [required set](../docs/03-TECH-STACK.md#required-the-app-cannot-exist-without-these). No new deps beyond the plan.

## Task checklist

- [x] **Pre-flight — toolchain (DONE 2026-06-15).** Updated Rust 1.76 → **1.96.0** and switched the default host to **`x86_64-pc-windows-gnu`** (MinGW, no Visual Studio — [ADR-0003](../docs/decisions/0003-windows-toolchain.md)); verified a hello-world builds + links with no external tooling. **WinLibs** (GCC 16.1.0, UCRT) installed + on PATH, and **`ring` (the TLS C dep) validated** — compiles via WinLibs gcc, links into a windows-gnu binary, runs. **Remaining:** pin `channel = "stable"` in `rust-toolchain.toml` at scaffold.
- [x] **`git init` + Cargo workspace scaffold (DONE 2026-06-15).** `main` branch; root `Cargo.toml` (`resolver "3"`, `[workspace.dependencies]`, `[workspace.lints]`), `rust-toolchain.toml` (`channel = "stable"`), `crates/api` (lib) + `crates/app` (bin, `name = "koi"`). `clippy.toml` for `doc-valid-idents`. `.gitignore` pre-existing.
- [x] **CI (DONE).** `.github/workflows/ci.yml` — fmt/clippy/test on windows-gnu (aligns the runner default-host per L-0002; `gcc` diagnostic for ring). ⚠️ unverified until first push.
- [x] **`tracing` logging + log file (DONE).** `main.rs::init_tracing` → stderr + `koi.log` in the cache dir (`tracing-appender`), `RUST_LOG`-overridable.
- [x] **`api`: `Authorization` header builder (DONE).** `auth.rs` — `AuthContext::header_value` (MediaBrowser, `encodeURIComponent`-style value encoding), redacting `AccessToken`. 4 unit tests (format, token omit/append, structural encoding, redaction).
- [x] **`api`: server URL validation (DONE).** `server_url.rs` (https→http candidates, base-path preserved, trailing-slash trim — 5 unit tests) + `client.rs::public_system_info` / `connect`. `PublicSystemInfo` DTO. 5 wiremock tests (parse/ignore-unknown, 404→Http, 401→Unauthorized, malformed→Decode, discover).
- [x] **`api`: `AuthenticateByName` + `GetCurrentUser` (DONE).** `client.rs` — body uses `Pw`; `AuthenticationResult`/`UserDto` DTOs. Typed `Error` (`Network`/`Unauthorized`/`Http`/`Decode`/`InvalidUrl`/`NotJellyfin`), 401→`Unauthorized`. 3 wiremock tests (Pw body via `body_json`, token-in-header via `header_regex`, 401).
- [x] **`app`: device-id (DONE).** `config.rs` — UUID generated once on first run, persisted in `config.toml`.
- [x] **`app`: keychain + config + restore (DONE).** `secrets.rs` (token → OS keychain via `keyring`, graceful errors) + `config.rs` (server/user/device → TOML). `tasks::restore` validates a saved token via `Users/Me` on launch (401 → clear token; transient → fall back to login form).
- [x] **`app`: egui screens + tokio bridge (DONE).** `app.rs` — `Screen` state machine (Connect/Connecting/Connected), eframe `ui()` idiom, one tokio runtime, intent→task→`mpsc`→`request_repaint`. `tasks::user_message` maps errors to distinct messages (unit-tested).
- [x] **Tests (DONE — 20 total, right-sized).** `api`: 17 (header, URL hygiene, DTO parse / status mapping via `wiremock`). `app`: 3 (config TOML round-trip, partial-config load, distinct error messages). ⚠️ Fixtures under `crates/api/tests/fixtures/` are **spec-shaped, not captured from a live server** — replace during live verification.
- [x] **Docs + ADR (DONE).** [ADR-0004](../docs/decisions/0004-keyring-crate.md) (keyring 3.x). Updated docs/03 §3.4/§3.9, docs/10 §10.7 + ADR queue, docs/13 (L-0002), docs/14 §14.1, AGENTS.md §7.

## Decision log

- 2026-06-15 — Feature defined from the M0 plan. No decisions made yet.
- 2026-06-15 — **Toolchain host alignment.** Bare `channel = "stable"` resolved to the linker-less `…-msvc` toolchain (rustup default *host* ≠ default *toolchain*). Fixed with `rustup set default-host …-gnu`; committed `rust-toolchain.toml` keeps the portable `channel = "stable"`. Logged as [docs/13 L-0002](../docs/13-LESSONS-LEARNED.md); guard in [docs/14 §14.1](../docs/14-DEV-ENVIRONMENT.md).
- 2026-06-15 — **TLS = rustls + `ring`, verified.** `reqwest { default-features = false, features = ["json", "rustls-no-provider"] }` + `rustls { default-features = false, features = ["ring", "std", "tls12", "logging"] }`; ring provider installed once at client build. `cargo tree` confirms `ring` present, `aws-lc-rs`/`aws-lc-sys` absent → no cmake/NASM on windows-gnu (ADR-0003 risk retired).
- 2026-06-15 — **New dep `percent-encoding`** (workspace) to URL-encode header values per [docs/04 §4.1](../docs/04-JELLYFIN-API.md). Tiny, C-dep-free, by the `url` authors (already transitive). Header values use `encodeURIComponent` semantics so UUID `DeviceId` hyphens stay literal while quotes/commas/spaces are encoded.
- 2026-06-15 — **Lint tuning** (pedantic curation, [docs/06 §6.2](../docs/06-RUST-GUIDELINES.md)): crate-wide `#![allow(clippy::must_use_candidate)]` (noisy on getters/builders) with reason; `#[must_use]` added to the `with_token` builder; `clippy.toml` `doc-valid-idents = ["Koi","MediaBrowser","DeviceId", ".."]` so `doc_markdown` stays on to enforce backticking real type names. `#![cfg_attr(test, allow(unwrap_used, expect_used))]` in lib; `#![allow(…)]` in integration test files.
- 2026-06-15 — **`Error::NotJellyfin`** added so a reachable-but-wrong URL is distinct from unreachable (`Network`) and bad creds (`Unauthorized`) — serves the feature's "distinct errors" requirement. `connect()` requires `PublicSystemInfo.Id` present to accept a server.
- 2026-06-15 — **Package names:** `api` (crates/api) and `koi` (crates/app, so the binary is `koi` and `cargo run -p koi` works per [docs/14 §14.4](../docs/14-DEV-ENVIRONMENT.md)).
- 2026-06-15 — **Keyring = `keyring` 3.x, not `keyring-core`** ([ADR-0004](../docs/decisions/0004-keyring-crate.md)). The v4 split is real (4.x sample-only), but the mature batteries-included 3.6.3 (`windows-native` = `windows-sys`+`byteorder`, no cmake) beats adopting a freshly-split store crate for a security path. Built + linked on windows-gnu. macOS/Linux store features deferred to M4.
- 2026-06-15 — **`api::Error` is not `#[non_exhaustive]`** (reversed the initial choice): it's an internal crate, so exhaustive matching is wanted (a new variant should force the UI's `user_message` to handle it), and it lets `app` construct variants to unit-test the error→message mapping.
- 2026-06-15 — **eframe 0.34 API:** defaults to the **wgpu** backend, so we set `default-features = false` + `["glow", "default_fonts"]` (MPV needs GL). The `App` trait now requires `ui(&mut self, ui, frame)` (with `update` as a provided default) — adopted that newer idiom. App is windowed-only; not run-verified here (needs a display).

## Verification

Targets the **M0 exit criteria** ([roadmap](../docs/07-ROADMAP.md#m0--walking-skeleton-connect--persist)):
- Connect to a real 10.11 server, log in, see the username.
- Restart the app → session restored without re-login.
- Wrong URL / wrong password / server-down each show a distinct, clear error.

**Status:** automated checks all green — `cargo fmt --check`, `cargo clippy --all-targets -D warnings`, `cargo test` (20 tests). The three exit criteria above are **code-complete but need manual sign-off against a live 10.11 server** (a GUI + a server neither of which the building session had). The owner runs `cargo run -p koi`, logs in, restarts, and tries bad URL / wrong password / offline server — and swaps the synthetic fixtures for a real capture.

## Resume here 👈

**Done; nothing open here.** What changed since this was written:
- The connect/connected screens and `tasks::login` are gone; signing in is the setup flow of [features/0011](0011-setup-and-sign-in.md) (server first, then password or Quick Connect, no silent HTTP fallback).
- Signing in works against the owner's real server (v12, not 10.11) and the session is restored at start — used daily since 2026-11-25.
- The `core` crate and port traits planned below were never created; the crates are `api`, `koi-ui`, `koi-player`, `koi-perf` and `app` ([docs/02](../docs/02-ARCHITECTURE.md), [ADR-0012](../docs/decisions/0012-crate-layout.md)).
- CI (`.github/workflows/ci.yml`) runs on GitHub; whether it is green with libmpv on the runner is followed in [features/0019](0019-releases-installer-updates.md).
- Not done: replacing the spec-shaped fixtures in `crates/api/tests/fixtures/` with captured responses.

## History

### Resume note as of 2026-06-15


**M0 is fully implemented and all automated checks are green** — `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, and `cargo test` (20 tests). Both crates are done: `api` (header builder, discovery/validation, login, `Users/Me`, typed errors) and `app` (eframe glow UI: connect → connecting → connected/logout; tokio runtime + `mpsc` + `request_repaint` bridge; device-id + config TOML + keychain token; session restore on launch; tracing → stderr + cache-dir log). TLS = rustls + ring (no aws-lc/cmake, `cargo tree`-confirmed). Keyring = `keyring` 3.x ([ADR-0004](../docs/decisions/0004-keyring-crate.md)).

**The one thing left for M0 = the owner's manual sign-off** (needs a GUI display + a live 10.11 server, which the building session had neither of):
1. `cargo run -p koi` → the connect screen renders.
2. Enter server + username + password → "Connected as {user} on {server}".
3. Close + reopen → session restored **without** re-login (token from keychain validated via `Users/Me`).
4. Try a bad URL, a wrong password, and an offline server → each shows a **distinct** message.
5. Replace `crates/api/tests/fixtures/*.json` with responses captured from the real server.
6. Push to confirm the **CI workflow** is green (it's unverified — watch the `gcc`/ring step).

Then tick the [roadmap M0 exit criteria](../docs/07-ROADMAP.md#m0--walking-skeleton-connect--persist), flip this feature to **Done** in [STATUS.md](STATUS.md), and M1 (browse) is unblocked.

**Landmines / notes for the next session (M1):**
- Don't pull `aws-lc-rs` back in: keep reqwest `rustls-no-provider` + the direct `rustls` ring dep + the `install_crypto_provider()` once-call in `api::client`.
- `core`/`player`/`ui` crates and the port traits are **deliberately not created yet** (MVP 2-crate shortcut); introduce them at M2 ([docs/02 §2.2](../docs/02-ARCHITECTURE.md)).
- macOS/Linux keychain features + `eframe` `x11`/`wayland` features are **M4** (cross-platform) — the app is Windows-buildable only for now.
- Image pipeline for M1 (`egui_extras`, `image`, `Semaphore`-bounded fetch) is the next dependency addition.
