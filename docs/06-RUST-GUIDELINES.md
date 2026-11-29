# 06 — Rust Guidelines

How we write Rust in this project. The aim is **idiomatic, readable, boring** code. Most of these rules are enforced by the compiler, Clippy or CI, so reviews argue about design, not style.

They build on the community references — keep them open:
- **The Rust Book** — <https://doc.rust-lang.org/book/>
- **Rust API Guidelines** — <https://rust-lang.github.io/api-guidelines/>
- **Rust Style Guide** (what `rustfmt` encodes) — <https://doc.rust-lang.org/nightly/style-guide/>
- **Clippy lint index** — <https://rust-lang.github.io/rust-clippy/>
- **The Rustonomicon** — <https://doc.rust-lang.org/nomicon/> (for the `unsafe` code, §6.6)

## 6.1 Toolchain & edition — ride the newest Rust

This is a non-production project, so we stay on the **cutting edge** — the opposite of a conservative-MSRV library.

- **Latest edition, always.** Edition 2024 now (`[workspace.package]`); adopt the next one promptly.
- **Adopt new language features and std APIs eagerly**, and **refactor existing code to the newer idiom** ([retroactive policy](09-PROJECT-RULES.md), [doc 13](13-LESSONS-LEARNED.md)).
- **No MSRV floor** (no `rust-version` in the manifest). We are the only consumer.
- **Nightly is allowed** when an unstable feature genuinely buys something. Gate it so a stable build still works where practical, and note the use. None is used today.
- **The toolchain is pinned to an exact release** in `rust-toolchain.toml` (now `1.100.0`, with `clippy` and `rustfmt`). A floating `stable` let each new release's lints break `clippy -D warnings` without a line of ours changing ([doc 16 §16.3](16-REVIEW-2026-11-25.md)). Move the pin on purpose and often, and fix what the new lints find in the same change.
- **Keep dependencies current too** ([doc 09 §9.10](09-PROJECT-RULES.md)).

## 6.2 Formatting & linting (CI-enforced)

- **`cargo fmt`** with default settings. CI runs `cargo fmt --all -- --check`.
- **Clippy must be clean**: `cargo clippy --all-targets --all-features -- -D warnings`. Warnings fail CI.
- **Lints live in the root `Cargo.toml`** under `[workspace.lints]`; every crate opts in with `[lints] workspace = true`:
  ```toml
  [workspace.lints.rust]
  unsafe_code = "warn"                  # only where a C/OS interface needs it (§6.6)
  missing_debug_implementations = "warn"
  rust_2018_idioms = "warn"
  unreachable_pub = "warn"

  [workspace.lints.clippy]
  all = "warn"
  pedantic = "warn"                     # curated: allow the noisy ones per crate, with a reason
  unwrap_used = "warn"
  expect_used = "warn"
  todo = "warn"
  mod_module_files = "warn"             # `module.rs` + `module/`, never `mod.rs`
  ```
- **`clippy.toml`** (workspace-wide) adds two things:
  - `doc-valid-idents` — names like `MediaBrowser`, `SyncPlay`, `WebSocket` that are not code, so `doc_markdown` stops flagging them. Extend it when a new one recurs.
  - `disallowed-methods` — the standard-library calls that wait (`thread::sleep`, `JoinHandle::join`, `mpsc::Receiver::recv`, `Command::output`/`status`, `fs::read`/`read_to_string`/`write`/`copy`). They are fine on a background thread, but each use must say where it runs (§6.4).
- **Per-crate allows**, at the top of each crate root, each with its reason:
  - **Tests may unwrap and block.** `api` (`lib.rs`), `koi-player` (`lib.rs`) and the app (`main.rs`) allow `unwrap_used` and `expect_used` (and, except `api`, `disallowed_methods`) under `cfg(test)`. `koi-ui` (`lib.rs`) does the same under `any(test, feature = "testing")`, because its test helpers serve the app's tests too.
  - **The libraries are internal, not published APIs.** `koi-ui` and `koi-player` allow `must_use_candidate`, `missing_errors_doc`, `missing_panics_doc` and `missing_debug_implementations` (`koi-ui` also `return_self_not_must_use`), with `reason = "an internal library of the Koi app, not a published API"` ([ADR-0012](decisions/0012-crate-layout.md)). `api` allows `must_use_candidate` alone.
- **Every `#[allow]` or `#[expect]` carries a reason** — preferably `reason = "…"` in the attribute, otherwise a comment on the line above. Prefer `#[expect]` on a single item: it warns when the allow is no longer needed.
- **File and module organization** (small files, `module.rs` not `mod.rs`, visibility, crate layering) has its own doc: **[doc 11 — Code Organization](11-CODE-ORGANIZATION.md)**.

## 6.3 Error handling

- **Library crates (`api`, `koi-ui`, `koi-player`): typed errors with `thiserror`.** An error enum with meaningful variants that callers can `match` — `api::Error` has `Network`, `Unauthorized`, `Http { status }`, `Decode`, `InvalidUrl`, `NotJellyfin`, …, and the app signs in again on `Unauthorized`. The app's own modules use `thiserror` too where a caller matches on the error (`discord/ipc.rs`).
- **The binary (`app`): `anyhow`** for start-up and wiring failures. `anyhow` is a dependency of `app` only and never appears in a library.
- **`.unwrap()` and `.expect()` are banned in non-test code** (lint-enforced). The rare justified exception uses `.expect("why this cannot fail")` with a real sentence, under `#[expect(clippy::expect_used, reason = "…")]`.
- **`panic!` is for programmer error only**, never for a runtime condition (a server being down is not a panic).
- **Add context as errors travel** (`#[source]`/`#[from]`, or `anyhow::Context`) so a failure reads as a chain.
- **Translate at the UI**: the user sees plain language and a way to retry, never a `Debug` dump ([doc 01](01-VISION-AND-SCOPE.md)).

## 6.4 The UI thread, async and concurrency

There is **one Tokio runtime**, owned by `app` ([doc 03 Decision C](03-TECH-STACK.md), [ADR-0002](decisions/0002-async-runtime.md), [doc 02 §2.3–2.4](02-ARCHITECTURE.md)).

- **The UI thread never waits on anything.** [ADR-0006](decisions/0006-ui-thread-never-waits.md) is the normative text; read it before writing code that touches the network, the disk, the OS, a subprocess or mpv. In short:
  - *May:* build the egui frame from state it holds; make GL calls (including mpv's `render()` and the glass shader); poll (`try_recv`, atomics); start things (send a command, spawn a task).
  - *May not:* network, disk, OS services (the credential store), a subprocess, another library's synchronous API (mpv's client API — commands go through `koi-player`'s control thread), `sleep`/`join`/blocking `recv`/`block_on`, or a lock a background thread may hold while it works. No `.await` either — egui code is synchronous.
  - *How work leaves:* async I/O → a Tokio task; blocking or CPU-bound one-shots (decoding a picture, the keychain) → `spawn_blocking`; a stateful thing whose calls must stay ordered → **one owner thread + a channel** (`koi-player`'s `player/control.rs`, the app's `persist.rs`). Results come back as messages or atomics + `request_repaint()`; the UI keeps its own record of what it asked for and never waits for the answer.
  - *Unavoidable UI-thread work that scales with data* is metered per frame (`images::UPLOAD_BUDGET_BYTES`: decoded pictures go to the GPU 1 MB a frame).
  - *Budget:* our own UI-thread work stays under ~4 ms a frame, checked with `cargo run -p koi --profile perf -- --scenario perf-standard` ([doc 14 §14.7](14-DEV-ENVIRONMENT.md)), which must report 0 violations.
  - *Guards:* every function of the app's that can wait starts with `ui_thread::must_not_block("…")` (`crates/app/src/ui_thread.rs`), which trips at run time when the UI thread reaches it. Clippy's `disallowed-methods` (§6.2) makes each standard-library call that waits carry `#[expect(clippy::disallowed_methods, reason = "runs on <which thread>: <why>")]` — in every crate, so even `koi-ui`'s font loading says it runs before the first frame.
- **Never block the runtime.** Blocking calls inside a task go through `spawn_blocking`.
- **Never hold a lock across an `.await`.** Acquire, copy, drop, then await.
- **Keep `async` in the I/O.** `api` is async; `koi-ui`, `koi-player` and the screens are synchronous. Don't let `async` colour the whole codebase.
- **Cancel explicitly.** Work that belongs to a screen or a load is a task the app can abort, or a `JoinSet` that is dropped, so navigating away does not update stale UI. Loads and seeks in the player are numbered so stale ones are ignored.
- **Bound concurrency.** Image downloads go through a `tokio::sync::Semaphore` (`images.rs`), not one unbounded task per item.
- **Share the client.** `api::Client` is cheap to clone; give each task its own clone rather than locking one.
- **Prefer message passing** (typed events over channels — `session.rs`'s `AppEvent`) over a web of `Arc<Mutex<…>>`.
- Dropping the runtime for a minimal build would be an [ADR](decisions/) revisit: the no-runtime model was rejected because of cancellation and the WebSocket.

## 6.5 API & type design

Follow the Rust API Guidelines. What we care about most:

- **Newtypes where values get mixed up**, and always for secrets (`api::AccessToken`, which also redacts its `Debug`). Add one when two `String`s or `i64`s of different meaning travel together.
- **Make illegal states unrepresentable.** Model data that loads as an enum (`Loading`, `Ready`, `Failed`) and draw each state, not a pile of `Option`/`bool` flags.
- **Accept borrowed, return owned** where it fits.
- **Builders or option structs** for calls with many optional parameters (`api::ItemFilter` for `GET /Items`). Don't make callers pass ten `Option`s positionally.
- **Derive the usual traits** — `Debug` is lint-enforced outside `koi-ui` and `koi-player` (§6.2); keep `Debug` from leaking secrets (§6.8).
- **Name modules by domain** (`api::syncplay`, `api::playstate`, `together`, `player_screen`, `ui::components`), not by kind (`structs`, `traits`).
- **`pub` is intentional.** `unreachable_pub` is on. `api` re-exports its public surface from `lib.rs`. `koi-ui` and `koi-player` expose their modules (`ui`, `widgets`, `player`) whole, because the app imports them at its root ([doc 02 §2.1](02-ARCHITECTURE.md)).
- **No trait with one implementation.** A trait earns its place when there is a second implementation ([ADR-0012](decisions/0012-crate-layout.md)); logic worth testing without a network or mpv is a plain module.

## 6.6 `unsafe` policy

`unsafe_code = "warn"` workspace-wide, so every use stands out. It is allowed only where a C or OS interface needs it ([doc 02 §2.6](02-ARCHITECTURE.md)):

| Where | What | Record |
| --- | --- | --- |
| `koi-player` (`player.rs`, `player/surface.rs`, `player/fullscreen.rs`) | The libmpv FFI and render API, the video surface's GL, the Windows calls for full screen | [doc 05](05-MPV-INTEGRATION.md) |
| `koi-ui` (`widgets/glass.rs`, `widgets/glass/backdrop.rs`, `widgets/glass/drops.rs`) | The Liquid Glass shader's raw GL | [ADR-0005](decisions/0005-liquid-glass-unsafe-scope.md) |
| `koi-ui` (`ui/material/system.rs`, `ui/motion/policy.rs`) | Reading Windows' contrast, transparency and animation settings | [ADR-0010](decisions/0010-shared-glass-backdrop.md), [ADR-0008](decisions/0008-motion-system.md) |
| `app`, dev builds and tests only (`dev_perf/gpu.rs`, `dev_scenario/capture.rs`, `ui_test/gl.rs`) | GPU timers, screen capture, the test renderer's GL | ADR-0005's addendum (the GPU timer); the rest is dev/test-only |

The rules:

- **Allow it at the smallest scope** — the function or block — with `#[allow(unsafe_code, reason = "…")]`, never crate-wide.
- **Every `unsafe` block has a `// SAFETY:` comment** stating the invariant it relies on.
- **Wrap it in a safe API** at the smallest reasonable boundary; the screens use only safe Rust.
- **Keep logic apart from the raw calls** (the player's command and event mapping, the glass's sharing plan in `widgets/glass/plan.rs`) so it can be tested without a GPU.
- **A new place needs a reason on record** — an ADR or an addendum to ADR-0005 — and a row in the table above.

## 6.7 Dependencies

- **Add deliberately.** Each crate is a maintenance, build-time and supply-chain cost. A new one gets a one-line justification in the change and a comment in `[workspace.dependencies]`, and must fit the [dependency budget](03-TECH-STACK.md#38-dependency-budget--what-each-major-choice-costs). Prefer one that eframe or reqwest already builds.
- **Single-source versions** in `[workspace.dependencies]`; members write `dep.workspace = true` and add features per crate.
- **`Cargo.lock` is committed** (this is an application).
- **No C build tools beyond GCC**: no cmake, no NASM, no OpenSSL ([ADR-0003](decisions/0003-windows-toolchain.md)). That is why TLS is on `ring` ([doc 03 §3.5](03-TECH-STACK.md)).
- **No unmaintained crates** for load-bearing roles (why `libmpv2`, not `libmpv-rs`).
- **Audit** — *planned*: `cargo deny` / `cargo audit` for advisories and licences (the LGPL libmpv linkage, [doc 10](10-CONSIDERATIONS-AND-DECISIONS.md)). Not in CI yet; there is no `deny.toml`.

## 6.8 Security & secrets in code

- **The access token is a secret.** It lives in the OS keychain (`secrets.rs`, `keyring`), never in a config file or a log.
- **Never log secrets.** A type holding a token has a redacting `Debug` (`api::AccessToken` prints `AccessToken("***")`). Watch that `#[derive(Debug)]` on a struct holding one does not print it — wrap it in the redacting newtype.
- **Scrub tokens** from error messages and anything written to disk. Stream URLs carry the token: never log one whole.
- **TLS is always verified.** Accepting a self-signed certificate is *planned* as a per-server, visibly scary opt-in ([doc 10 §10.5](10-CONSIDERATIONS-AND-DECISIONS.md)); it does not exist yet.

## 6.9 Documentation

- **Every module starts with a `//!` doc** saying what it is for; each crate root explains the crate's role.
- **Public items in the libraries get `///` docs**: what it does, and anything non-obvious.
- **Comments explain why**, not what the code already says. Link the feature file, ADR or lesson behind a choice (`features/0010`, `ADR-0006`, `docs/13 L-0031`).
- Doc examples that can compile should be doctests; otherwise mark them `text`/`ignore` honestly.

## 6.10 Testing

**Full strategy: [doc 12 — Testing](12-TESTING.md).** The headline rules:

- Test **behaviour and the bugs that were found**, not the type system. A behaviour gets a *few* tests that matter — not one per tweak.
- **Unit tests** (`#[cfg(test)]` beside the code) for logic: the watch-together machine, the playback-report tracker, track picking, URL and header building, the server's timestamps.
- **`api`** is tested against **`wiremock`** with real JSON captured from a server (`crates/api/tests/`).
- **The UI** is tested headless (`ui_test`, on `egui_kittest`); **the real app** with scenarios (`cargo run -p koi -- --scenario <name>`). No scripts ([ADR-0007](decisions/0007-headless-ui-tests.md)).
- **`koi-player`'s FFI** is checked by the `player` scenario and by hand, not by unit tests.
- **No flaky tests; no network in the default `cargo test`.**

## 6.11 Performance posture

- **Correct first, then measure.** No speculative optimisation.
- **Architecture, not micro-optimisation:** nothing slow on the UI thread (§6.4); decoded pictures cached by id; nothing fetched again on going back.
- Clone cheap handles (the client, `Arc`s) freely; avoid cloning large data in the frame.
- **Performance claims come from the `perf` profile** (`cargo build --profile perf`: release plus the dev tools), never a debug build. Even the everyday `dev` build compiles dependencies optimized (`[profile.dev.package."*"] opt-level = 3`), because unoptimized egui is 10–25× slower ([docs/13 L-0011](13-LESSONS-LEARNED.md), [doc 14 §14.7](14-DEV-ENVIRONMENT.md)).

## 6.12 The checks before merging

While iterating, `cargo check` and running the app are enough. Before a change is merged, these pass (they are what CI runs):

```
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all
```

plus the scenarios the change touches. The full **Definition of Done** is [doc 09 §9.6](09-PROJECT-RULES.md).

---

*See next: [07 — Roadmap](07-ROADMAP.md).*
