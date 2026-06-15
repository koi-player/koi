# 12 — Testing Strategy

Solid tests that are **useful**, not bloat. The guiding principle, in the project owner's words: *"a single line of code should not have 20 tests."* We test **behavior and logic**, we don't test the compiler's job, and we don't write redundant or brittle tests. Grounded in the Rust Book, Effective Rust, and current community practice (2025–2026).

## 12.1 The philosophy in one paragraph

Test the things that can actually be *wrong*: parsing, math, URL/header construction, and the state machines that decide behavior. Don't test the things the type system already guarantees, and don't test trivial glue. For any one behavior, write a *small* set of tests — a representative case plus the edge cases that genuinely differ — not a pile of near-duplicates. A healthy suite is fast, deterministic, hits no network by default, and gives you confidence in the **core logic** without smothering the codebase.

## 12.2 Test organization

| Kind | Location | Sees | Use it for |
| --- | --- | --- | --- |
| **Unit tests** | same file, `#[cfg(test)] mod tests { use super::*; }` | private items too | logic close to the code: tick math, parsers, state-machine transitions, header/URL builders |
| **Integration tests** | `crates/<c>/tests/*.rs` (each file is its own crate) | **only the public API** | "does the crate behave correctly as a consumer sees it" |
| **Doctests** | `///` doc comments | public API | showing *and verifying* usage; keeps docs from drifting |

Notes:
- `#[cfg(test)]` keeps tests out of release artifacts.
- Unit tests *can* reach private items; integration tests *cannot* (they use the crate like any external consumer). Prefer testing public behavior; reach into internals only when the logic is genuinely hard to exercise through the public API.
- Shared integration-test helpers go in `tests/common/mod.rs` (subdirectory form) so they aren't compiled as a separate test crate.
- **Binary-crate gotcha:** you cannot write integration tests against `src/main.rs`. This is *why* `app` stays a thin shell and all real logic lives in library crates (`core`/`api`/`player`) — those are where the tests are.
- Consider `examples/` (run in CI via `cargo test --examples`) as public-API smoke tests for `api`/`core`.

## 12.3 What to test — and what NOT to

**Test (high value), mostly in `core` and `api`:**
- (De)serialization of Jellyfin JSON DTOs — round-trips, missing/optional fields, enum variants — against **real captured fixtures**.
- URL and header building — the `Authorization: MediaBrowser …` header format, query params, base-URL joining. Pure string logic, cheap, catches real bugs.
- **Tick / position math** — Jellyfin uses 100-ns "ticks"; the seconds↔ticks conversion is a classic off-by-10⁷ bug. One helper, thoroughly tested.
- **The playback-reporting state machine** — when to send Start/Progress/Stopped, throttling intervals, resume calculation, the DirectPlay-vs-Transcode decision. This branchy logic is exactly what earns tests, and it lives in `core` so it's testable with fake ports.

**Do NOT test (low or negative value):**
- Trivial getters/setters and `#[derive]`d impls — that's testing the compiler/derive macros.
- That a struct has a field or an enum has a variant.
- egui rendering pixels (see §12.7).
- The same behavior re-asserted redundantly at multiple layers.

**Avoiding brittle / redundant tests:**
- **Test public behavior, not private implementation**, wherever practical — tests that reach into internals break on harmless refactors.
- **A behavior needs a small set of tests, not 20.** Representative case + true edge cases (empty, boundary, error). If two tests can only ever fail together, keep one.
- One behavioral assertion per test where reasonable; name tests after the behavior (`reports_stopped_when_playback_ends`), not the method.

## 12.4 Mocking HTTP — use `wiremock`

Since `api` uses **`reqwest` on Tokio** ([Decision C](03-TECH-STACK.md), [ADR-0002](decisions/0002-async-runtime.md)), **`wiremock`** is the natural choice — it's async and the gold standard for testing reqwest clients (per-test isolated `MockServer`, parallel-safe, expectations auto-verified on drop). Tests are `#[tokio::test]`. (`httpmock` or `mockito` also work if you ever want a sync option.)

- Pattern: `MockServer::start().await`, mount a `Mock` matching method/path/query/headers → respond with a status + fixture body, point the client at `server.uri()`, assert it was hit.
- **Real JSON fixtures:** capture actual Jellyfin responses once, store them under `crates/api/tests/fixtures/*.json`, serve them as mock bodies, and deserialize in tests. This validates DTOs against *real* server output, not hand-written guesses. (Capturing fixtures is also flagged in [doc 10 §10.3](10-CONSIDERATIONS-AND-DECISIONS.md).)
- **No real network in the default `cargo test`.** All HTTP tests hit the local mock.

## 12.5 Property-based & snapshot testing — when they earn their keep

**Property-based (`proptest` / `quickcheck`)** — narrow, high-value uses only:
- Use for **round-trips and invariants**: `serialize → deserialize → assert_eq` on DTOs; tick-math identities like `ticks_to_secs(secs_to_ticks(x)) ≈ x`.
- It increases input coverage but does **not** prove correctness — a confidence multiplier, not a proof.
- **Don't** reach for it on ordinary branchy logic with a few clear cases — a handful of explicit `assert_eq!`s is clearer and faster.

**Snapshot testing (`insta`)** — for large, structured output you don't want to hand-assert:
- Sweet spot: **serde round-trips of big DTOs** (`assert_json_snapshot!`) — far better than 80 lines of field assertions.
- Use **redactions** to replace volatile fields (ids, timestamps) with stable placeholders (needs the serde serializer, not `Debug`).
- Workflow: `cargo insta review` to accept/reject diffs; never hand-edit `.snap` files; set `CI=1` so CI *fails* on stale snapshots instead of writing them.
- **Overkill for** small values or when you want to assert *meaning* not *shape* — just assert directly. Snapshots complement unit tests, they don't replace them.

## 12.6 Coverage philosophy

**Coverage is a diagnostic, never a target.** Chasing a percentage is a trap: 100% line coverage proves lines *ran*, not that behavior is *correct*, and the last 10–20% is usually error paths and FFI glue where tests cost the most and find the least.

- Aim for **high, meaningful coverage of `core` and `api` logic**; **don't sweat coverage of `ui`/FFI**. Use coverage to *find untested branches in core logic*, then decide case-by-case.
- Tooling: prefer **`cargo-llvm-cov`** (broad platform support — matters on **Windows**; tarpaulin's native backend is Linux-only and under-reports elsewhere).

## 12.7 Testing the MPV / FFI layer

- **Testable in `player`:** the *safe-wrapper logic* — command/argument string construction, option formatting, mapping MPV property values to domain types, error translation, state bookkeeping. Keep this logic separate from the raw `unsafe` calls (behind the `core::Player` port) so it's unit-testable as pure functions, with a **fake `Player`** standing in for real MPV.
- **Validated manually, not unit-tested:** actual decoding, GPU rendering, audio output, real `mpv_*` calls. These need a display/GPU and a media file — integration/manual-QA territory (the M2 spike, [doc 05 §5.8](05-MPV-INTEGRATION.md)), optionally a tiny feature-gated smoke test run by hand.

## 12.8 Speed & determinism

- **Default `cargo test` makes no network calls** and is hermetic (local mock server only).
- **Gate live-server tests** (against a real Jellyfin) behind `#[ignore]` or a feature flag; run them explicitly (`cargo test -- --ignored`) in a separate CI job, never in the default run.
- **Determinism:** no wall-clock `now()` or randomness in logic under test — **inject a clock/seed**. The reporting throttle takes "now" as a parameter so time can be advanced deterministically in tests.
- When fixing a bug, **write the failing test first**.

## 12.9 The rules, condensed (for quick reference / PR review)

1. Unit tests (`#[cfg(test)] mod tests`) for logic near the code, incl. private fns: tick math, parsers, URL/header builders, state-machine transitions.
2. Integration tests in `tests/` exercise only each crate's public API. Shared helpers in `tests/common/mod.rs`.
3. Keep `app`/`main.rs` thin; real logic lives in library crates so it's testable.
4. Test behavior, not the type system. Never test trivial getters/setters or `#[derive]`d code.
5. A behavior needs a *small* set of tests (representative + true edge cases), **not 20**. If two tests always fail together, delete one.
6. Mock HTTP with **`wiremock`** (async; `#[tokio::test]`) — the gold standard for `reqwest`. Store real Jellyfin responses as JSON fixtures under `crates/api/tests/fixtures/`.
7. `insta` (`assert_json_snapshot!` + redactions) for serde round-trips of large DTOs; assert directly for small values. `cargo insta review`; `CI=1` in CI.
8. `proptest`/`quickcheck` only for round-trips and invariants; plain branchy logic gets explicit asserts.
9. Coverage is a diagnostic, never a target. Cover `core`/`api` logic well; don't chase % on `ui`/FFI. Use `cargo-llvm-cov`.
10. For libmpv2: unit-test the safe wrapper's pure logic behind the `core::Player` port; validate real playback/GPU manually.
11. Default `cargo test` makes no network calls and is deterministic (inject clock + seed). Live-server tests are `#[ignore]`d / feature-gated in a separate job.

---

*See also: [06 — Rust Guidelines](06-RUST-GUIDELINES.md), [02 §2.8 Testing seams](02-ARCHITECTURE.md), [09 — Project Rules](09-PROJECT-RULES.md).*
