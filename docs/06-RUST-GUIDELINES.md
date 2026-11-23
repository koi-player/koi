# 06 — Rust Guidelines

How we write Rust in this project. The aim is **idiomatic, readable, boring** code — a teaching codebase, not a showcase of cleverness. These rules are enforceable (CI checks most of them) and exist so reviews argue about design, not style.

These build on the established community references — keep them open:
- **The Rust Book** — <https://doc.rust-lang.org/book/>
- **Rust API Guidelines** — <https://rust-lang.github.io/api-guidelines/> (especially naming, interoperability, and the C-* checklist)
- **Rust Style Guide** (what `rustfmt` encodes) — <https://doc.rust-lang.org/nightly/style-guide/>
- **Clippy lint index** — <https://rust-lang.github.io/rust-clippy/>
- **The Rustonomicon** — <https://doc.rust-lang.org/nomicon/> (for the `unsafe` MPV FFI only)

## 6.1 Toolchain & edition — ride the newest Rust

Because this is a non-production experiment, we deliberately stay on the **cutting edge** (see the README) — the opposite of a conservative-MSRV library posture.

- **Latest edition, always.** Edition 2024 now; adopt the next edition promptly when it lands.
- **Track the newest toolchain and adopt new features eagerly.** When a feature stabilizes that makes code cleaner (e.g. new `let`-chains, async-fn-in-trait improvements, new std APIs), use it — and **refactor existing code to the newer idiom** ([retroactive policy](09-PROJECT-RULES.md), [doc 13](13-LESSONS-LEARNED.md)).
- **No MSRV floor.** We don't support old compilers — we *are* the only consumer. "Newest stable" is the minimum.
- **Nightly is allowed** (the old "no nightly" rule is lifted) when an unstable feature genuinely buys something. Accept that nightly can break — that's a tolerated cost here. Gate nightly-only features so a stable build still works where practical, and note the use.
- Still **pin in `rust-toolchain.toml`** for reproducibility — but bump it aggressively and often, not reluctantly.
- **Stay current overall:** keep dependencies updated too ([doc 09 §9.10](09-PROJECT-RULES.md)). Riding the newest is a standing goal, not a one-time setup.

## 6.2 Formatting & linting (non-negotiable, CI-enforced)

- **`cargo fmt`** with default `rustfmt` settings. No hand-formatting; no bikeshedding. CI runs `cargo fmt --check`.
- **`cargo clippy` is part of the build and must be clean.** We run `cargo clippy --all-targets --all-features -- -D warnings`. Warnings fail CI.
- Configure lints centrally in the workspace manifest so every crate inherits them:
  ```toml
  # Cargo.toml  [workspace.lints]
  [workspace.lints.rust]
  unsafe_code = "warn"          # allowed ONLY in the player crate's MPV FFI, with #[allow] + justification
  missing_debug_implementations = "warn"
  rust_2018_idioms = "warn"
  unreachable_pub = "warn"

  [workspace.lints.clippy]
  all = "warn"
  pedantic = "warn"             # curate: #[allow] the noisy ones per-crate with a reason
  unwrap_used = "warn"
  expect_used = "warn"
  todo = "warn"
  mod_module_files = "warn"     # enforce module.rs + module/ dir style, never mod.rs (verify lint name)
  ```
  (The exact set is tuned once real code exists; `pedantic` is opt-in-with-curation, not blind.)
- **Every `#[allow(...)]` carries a one-line reason.** No silent suppressions.
- **File/module organization rules** (small files, `module.rs`-not-`mod.rs`, visibility, the `pub use` facade, crate layering) have their own home: **[doc 11 — Code Organization](11-CODE-ORGANIZATION.md)**. Follow it.

## 6.3 Error handling

The single most important convention in the codebase.

- **Library crates (`core`, `api`, `player`): typed errors with `thiserror`.** Each crate defines its own `Error` enum with meaningful variants (e.g. for the API: `Network`, `Unauthorized`, `Http { status }`, `Decode`, `Server { message }`). Callers can `match` on them — e.g. the app re-authenticates on `Unauthorized`.
- **The binary (`app`): `anyhow`** at the top level for ergonomic context on startup/wiring failures. `anyhow` does **not** leak into library crates.
- **`.unwrap()` / `.expect()` are banned in non-test code** (lint-enforced). The rare justified exception (e.g. a mutex that cannot be poisoned by construction, or a statically-known invariant) uses `.expect("explanation of why this cannot fail")` with a real sentence, and is reviewed.
- **`panic!` is for unrecoverable programmer error only**, never for expected runtime conditions (a server being down is not a panic).
- **Add context as errors propagate** (`thiserror` `#[from]` / `#[source]`, or `anyhow::Context`) so a failure reads as a chain, not a bare string.
- **User-facing errors are translated at the UI boundary** into plain language with a retry affordance — never show a raw `Debug` dump to the user (principle: "fail loudly and clearly", [doc 01](01-VISION-AND-SCOPE.md)).

## 6.4 Async & concurrency rules (Tokio)

**We use one Tokio runtime** ([doc 03 Decision C](03-TECH-STACK.md), [ADR-0002](decisions/0002-async-runtime.md), [doc 02 §2.3–2.7](02-ARCHITECTURE.md)). The rules:

- **The UI thread never waits on anything** — [ADR-0006](decisions/0006-ui-thread-never-waits.md) is the normative text; read it before writing code that touches the network, disk, the OS, a subprocess or mpv. In short:
  - *May:* build the egui frame from state it holds; make GL calls (incl. mpv's `render()`); poll (`try_recv`, atomics); start things (send a command, spawn a task).
  - *May not:* network, disk, OS services (the credential store), a subprocess, another library's synchronous API (mpv's `loadfile`/`stop`/properties), `sleep`/`join`/blocking `recv`/`block_on`, or a lock a background thread may hold across any of those. No `.await` either — egui code is synchronous.
  - *How work leaves:* async I/O → a Tokio task; blocking or CPU-bound one-shots → `spawn_blocking`; a stateful thing whose calls must stay ordered → **one owner thread + a channel** (`player/control.rs`, `persist.rs`). Results return as messages/atomics + `request_repaint()`; the UI keeps its own record of what it asked for and never waits for an answer.
  - *Unavoidable UI-thread work that scales with data* is metered per frame (`images::UPLOAD_BUDGET_BYTES`).
  - *Budget:* our own UI-thread work stays under ~4ms a frame, checked with the standard scenario, `cargo run -p jellyrs --profile perf -- --scenario perf-standard` ([doc 14 §14.7](14-DEV-ENVIRONMENT.md)).
  - *Guards:* start every function of ours that can wait with `ui_thread::must_not_block("…")`; Clippy's `disallowed_methods` makes each std call that waits carry `#[expect(clippy::disallowed_methods, reason = "runs on <thread>: …")]`.
- **Never block the runtime.** Heavy CPU (image decode/resize) and blocking syscalls (keyring if it blocks) go through **`spawn_blocking`** (or `rayon` for parallel CPU work — **never** `rayon` for network I/O).
- **Never hold a lock across an `.await`.** Acquire, copy what you need, drop, then await.
- **Confine `async` to the I/O/data layer.** `core` stays mostly pure; `ui` stays synchronous. Don't let `async` "color" the whole codebase — that preserves debuggability and keeps stack traces clean.
- **Model cancellation explicitly.** Use a `CancellationToken` / `JoinSet` per screen so navigating away cancels in-flight work instead of updating stale UI. (This is *why* we chose a runtime — [ADR-0002](decisions/0002-async-runtime.md).)
- **Bound concurrency.** Concurrent image loads are tasks gated by a `tokio::sync::Semaphore`, not an unbounded spawn-per-item.
- **One runtime**, owned by `app`; share the `Clone`-cheap `reqwest`-based client into tasks rather than locking one instance.
- **Prefer message passing** (typed intents/events over channels) over a web of `Arc<Mutex<…>>`.
- If you ever feel the urge to drop the runtime for a minimal build, that's an [ADR](decisions/) revisit — the no-runtime/threads model is the documented fallback, rejected for now because of cancellation + the WebSocket ecosystem.

## 6.5 API & type design

Follow the Rust API Guidelines. Highlights we care about:

- **Newtypes over primitive obsession.** `ItemId(String)`, `Ticks(i64)`, `ServerUrl(Url)` — not bare `String`/`i64` everywhere. This prevents "passed the user id where the item id goes" bugs and documents intent.
- **Make illegal states unrepresentable.** Model async data as an enum (`NotLoaded | Loading | Loaded(T) | Failed(E)`), not a pile of `Option`/`bool` flags. Model the session as `Disconnected | Connecting | Authenticated(Session)`.
- **Accept borrowed, return owned** where it fits (`&str` params, `String` returns) per the guidelines.
- **Builders** for the genuinely-many-optional-params calls (`GET /Items` query, the `DeviceProfile`). Don't make callers pass ten `Option`s positionally.
- **Derive the usual traits** (`Debug` everywhere — it's lint-enforced; `Clone`, `PartialEq`, `serde` derives as needed). Keep `Debug` from leaking secrets (see §6.8).
- **Keep modules shallow and named by domain** (`api::items`, `api::auth`, `player`, `core::session`, `ui::library`), not by type-kind (`structs`, `traits`).
- **`pub` is intentional.** `unreachable_pub` is on; expose the minimum. Re-export a crate's public surface from its `lib.rs`.

## 6.6 `unsafe` policy

- **`unsafe` is confined to the MPV FFI in the `player` crate** and nowhere else. `unsafe_code = "warn"` workspace-wide makes any other use stick out in review.
- Every `unsafe` block has a **`// SAFETY:` comment** stating the invariant being upheld (per the Rustonomicon norm).
- Wrap FFI in a **safe abstraction** at the smallest reasonable boundary; the rest of the player crate (and the whole app) uses only safe Rust.
- Keep FFI *logic* (command/event mapping) separate from raw `unsafe` calls so the logic is unit-testable without a GPU.

## 6.7 Dependencies

- **Add deliberately.** Each new dependency is a maintenance, build-time, and supply-chain cost. Prefer a well-maintained crate over hand-rolling *and* over a sprawling micro-dependency tree — judge case by case.
- **Pin via `Cargo.lock`** (committed — this is an application). Use `[workspace.dependencies]` so versions are single-sourced across crates.
- **Audit:** run `cargo deny` / `cargo audit` in CI for advisories and license compliance (we care about the LGPL libmpv linkage — see [doc 10](10-CONSIDERATIONS-AND-DECISIONS.md)).
- **No unmaintained crates** for load-bearing roles (this is exactly why `libmpv2`, not `libmpv-rs`).

## 6.8 Security & secrets in code

- The **access token is a secret.** Store it in the OS keychain, never in config files or logs.
- **Never log secrets.** Custom `Debug`/`Display` for types holding tokens must redact (e.g. `Token("***")`). Be careful that `#[derive(Debug)]` on a session struct doesn't print the token — wrap it in a redacting newtype.
- Scrub tokens from any error messages or telemetry before they're shown or written.
- TLS on by default; treat "user disabled cert validation" as an explicit, scary, opt-in setting (many self-hosters use self-signed certs — handle it deliberately, see [doc 10](10-CONSIDERATIONS-AND-DECISIONS.md)).

## 6.9 Documentation

- **Public items in library crates get doc comments** (`///`). What it does, non-obvious behaviour, and panics/errors if any.
- **Crate-level docs** (`//!`) explain each crate's role and entry points.
- **`cargo doc` builds clean** (broken intra-doc links fail CI once we turn that on).
- Doc examples that can compile should be doctests; otherwise mark them `text`/`ignore` honestly.
- Comments explain **why**, not **what** the code already says. Match the surrounding density.

## 6.10 Testing strategy

**Full strategy: [doc 12 — Testing](12-TESTING.md).** The headline rules:

- Test **behavior and logic**, not the type system. A behavior gets a *small, useful* set of tests — **not 20**.
- **Unit tests** (`#[cfg(test)] mod tests`) for logic near the code: tick math, resume calculation, DirectPlay-vs-Transcode decision, URL/header building, progress-throttle timing — mostly in `core`.
- **`api`** is tested against **`wiremock`** (async — the gold standard with `reqwest`/tokio) with **real JSON fixtures** captured from a live 10.11 server; `insta` for big-DTO round-trips.
- **`player`**: test the command/event-mapping logic behind the `core::Player` port; the raw FFI/render path is validated by the M2 spike and manual smoke runs, not unit tests.
- **No flaky tests; no network in the default `cargo test`.** Live-server tests are `#[ignore]`d / feature-gated.
- **CI runs** `fmt --check`, `clippy -D warnings`, `test`, and `cargo deny` on every PR (see [doc 09](09-PROJECT-RULES.md)).

## 6.11 Performance posture

- **Correct first, then measure.** No speculative optimisation; profile before optimising.
- Known hot paths to respect from day one (these are *architecture*, not micro-opt): keep network and image-decode off the UI thread; cache decoded textures; don't refetch on every navigation.
- Avoid needless `.clone()` of large data in render loops; clone cheap handles (Arc'd client) freely.
- `cargo build --release` for any performance impression; debug builds of egui/video are misleadingly slow.

## 6.12 The pre-commit checklist (what "done" looks like locally)

Before pushing, the following pass:

```
cargo fmt --all
cargo clippy --all-targets --all-features -- -D warnings
cargo test
cargo doc --no-deps        # (once enabled)
```

A change isn't ready for review until these are green. See the full **Definition of Done** in [doc 09 §Definition of Done](09-PROJECT-RULES.md).

---

*See next: [07 — Roadmap](07-ROADMAP.md).*
