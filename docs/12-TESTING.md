# 12 — Testing

What Koi tests, how, and what it does not test. The rule is in §12.1; everything after it describes the tests that exist and how to write the next one.

## 12.1 The rule: test the core only

**Test the core, not everything.** The tests that are worth having are:

- **The API client** (`api`) — every endpoint the app uses, against a mock server (§12.3).
- **Pure logic** — the code that decides things and can be wrong in ways nobody sees on screen:
  - the watch-together state machine (`crates/app/src/together/machine.rs`, tests in `together/machine/tests.rs`),
  - the playback-report tracker (`crates/app/src/playstate.rs`, `Tracker`),
  - track picking (`crates/app/src/tracks.rs`, `Streams::pick`),
  - config loading, saving and migrating (`crates/config`: every release's files in `crates/config/fixtures/<release>/` are migrated and read),
  - and logic of that kind: tick/time conversion, URL and header building, parsers.
- **Core components:** the design system's building blocks and the player's state, where a mistake would show on every screen.
- **A few key flows** headless, with a stored screenshot where the look is what is being protected (§12.4): the shell, sign-in, the detail page, search, watch together.

**Not tested:** every UI element or page, every state of a component, every visual tweak, trivial getters and `#[derive]`d code, the same behaviour again at another layer. A behaviour gets a representative case and its real edge cases, not twenty near-copies: one line of code never needs 20 tests. If two tests can only ever fail together, keep one.

**Tests an agent writes to check its own work are fine — and are deleted before it finishes** unless they test the core as above. A test stays only if it protects something that matters and could break.

**When to run the full checks:** `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test` and accepting screenshots are for when a change is **about to be merged** ([doc 09 §9.6](09-PROJECT-RULES.md)). While iterating, `cargo check` and launching the build is enough.

When fixing a bug in core logic, write the failing test first.

## 12.2 Where tests live

| Kind | Location | Used for |
| --- | --- | --- |
| **Unit tests** | `#[cfg(test)] mod tests` in the file, or a `<module>/tests.rs` beside it when long | pure logic, close to the code; private items are reachable |
| **Integration tests** | `crates/api/tests/*.rs` | the API client through its public interface, against `wiremock` |
| **Headless UI tests** | unit tests in `crates/app` using `crate::ui_test` | a screen built with no window, clicked by name, compared with a stored PNG |
| **Scenarios** | `crates/app/scenarios/*.toml`, run with `cargo run -p koi -- --scenario <name>` | the real app in its real window: video, the real server, frame timing |

Unit tests exist in each crate: `api` (auth header, server URL, time, socket and SyncPlay messages), `koi-ui` (motion, layout, the material's frost rules, a few components), `koi-player` (the control thread, the render surface), and `koi` (the logic listed in §12.1, plus the dev tools' own parsers). `koi-perf` has none.

`app` is a binary crate, so nothing outside it can test its internals; its tests are all unit tests inside the crate (`crates/app/tests/` holds only the scenario wrapper and the stored screenshots).

## 12.3 The API client — `wiremock`

`api` uses `reqwest` on Tokio ([ADR-0002](decisions/0002-async-runtime.md)), so its tests use **`wiremock`**: async, one isolated `MockServer` per test, safe in parallel, expectations checked when it drops. Tests are `#[tokio::test]`.

- Pattern: `MockServer::start().await`, mount a `Mock` matching method, path, query and headers, answer with a status and a body, point the client at `server.uri()`, assert on the result.
- **Real JSON:** responses captured from a real server live in `crates/api/tests/fixtures/*.json` (authentication result, user, public system info) and are served as mock bodies, so the DTOs are checked against what a server really sends.
- The files: `auth_flow.rs`, `quick_connect.rs`, `system_info.rs`, `browse.rs`, `item_and_search.rs`, `media_segments.rs`, `playstate.rs`, `socket.rs`, `releases.rs`.
- **No real network** in `cargo test`. A test against a live server would be `#[ignore]`d and run on purpose; none exist.

## 12.4 Headless UI tests

`crates/app/src/ui_test.rs` is the harness (on `egui_kittest`) and its module doc is the reference; `crates/app/src/shell/tests.rs` is the worked example. It runs under plain `cargo test` and needs a GPU with OpenGL — no server, no login. With `KOI_UI_TEST_NO_GL` set, the tests run without comparing screenshots: CI does that, because GitHub's Windows runners have no OpenGL 2.0. So a changed picture is only caught on a developer's machine.

```rust
let mut harness = ui_test::harness([1000.0, 700.0], state, |ui, s| my_screen(ui, s));
harness.get_by_role_and_label(Role::Button, "Play").click();
harness.run_steps(10);
assert!(harness.state().play_requested);
ui_test::snapshot(&mut harness, "my_screen_playing");
```

- **A widget is findable when it says what it is.** Stock egui widgets do. A custom-painted one (`ui.interact` + a painter) calls `response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Play"))`. The same name is what a scenario clicks and what a screen reader reads — so every interactive widget gets one.
- **Time only moves when the harness steps** (`ui_test::STEP_DT` per step), so animations are deterministic. A screen that repaints forever never settles: use `run_steps` or `ui_test::settle`, not `Harness::run`.
- **Screenshots** live in `crates/app/tests/snapshots/<name>.png`, drawn by the app's own `egui_glow` painter, glass included. When a frame differs, the test fails and leaves `<name>.new.png` and `<name>.diff.png` beside it: **look at both.** If the new picture is right, accept it with

  ```
  cargo test -p koi accept_new_snapshots -- --ignored
  ```

  and commit the PNG. Never accept a picture you have not looked at.
- One test per behaviour that matters ("a result opens the detail page"), and a screenshot only where the look itself is being protected — not one per state.

## 12.5 Scenarios — the real app

A scenario is a TOML file of steps (`wait_for`, `click`, `open_card`, `press_play`, `resize`, `screenshot`, `segment`, …) and what must hold at the end (no UI-thread violations, no error lines, late-frame limits per profiler segment). `crates/app/src/dev_scenario.rs`'s module doc is the format reference; the bundled ones are in `crates/app/scenarios/`:

| Scenario | Data | What it walks |
| --- | --- | --- |
| `smoke` | preview | open a card with a real click, screenshot, close |
| `home` | preview | Home: hero, rows, the zoom in and back, scrolled under the bar |
| `card`, `series` | preview | the detail card; a show's episodes and season list |
| `player`, `episodes`, `tracks` | preview | the player's controls, chapters, subtitle and audio lists, skip button, episode list |
| `episodes-live`, `seek-end` | session | the same against the real server |
| `perf-standard` | session | the performance walk ([doc 14 §14.7](14-DEV-ENVIRONMENT.md)) |

`data = "preview"` needs no server; `data = "session"` needs the saved login and the server.

```
cargo run -p koi -- --scenario smoke
```

Results go to `target/scenario-runs/<name>/` — read `summary.txt` first. Exit code 0 is a pass. `smoke` and `perf-standard` can also be run as ignored tests (`crates/app/tests/scenarios.rs`: `cargo test -p koi --test scenarios -- --ignored smoke`). [Doc 14 §14.7](14-DEV-ENVIRONMENT.md) covers running them and reading the results.

**Which one?** A headless test for anything made-up data can show: a screen's logic, a layout. A scenario for what only the running app has: video, the real server's data, frame timing, the UI-thread rule, the window itself.

## 12.6 The player

`koi-player` unit-tests what is pure: the control thread's handling of numbered loads (stale commands dropped) and the render surface's buffer sizing. Real decoding, rendering and mpv calls are not unit-tested; the `player`, `episodes` and `tracks` scenarios and daily use cover them.

## 12.7 Speed and determinism

- `cargo test` makes no network calls (local mock servers only) and opens no window.
- No wall-clock `now()` or randomness inside logic under test: pass time in. The playback-report tracker takes `now` as an argument (`Tracker::step(now, seen)`), and the watch-together machine is driven by timelines of events.
- Anything that needs a window, the real server or a particular build is `#[ignore]`d and run on purpose.
- **In a git worktree**, the tests find libmpv with no help: `crates/player/build.rs` copies the DLL where cargo looks when it runs them ([doc 14 §14.8](14-DEV-ENVIRONMENT.md)).

## 12.8 Not used, on purpose

- **`insta` / `proptest`** are not dependencies. Reach for them only if a case comes up that plain `assert_eq!`s handle badly (a very large DTO round-trip; a round-trip invariant over many inputs), with the justification [doc 03](03-TECH-STACK.md) asks for.
- **Coverage targets.** Coverage is a diagnostic for finding an untested branch in core logic, never a number to reach. (`cargo-llvm-cov` works on Windows if it is ever wanted.)

## 12.9 The rules, condensed

1. Test the core: the API client, pure logic (watch together, playback reports, track picking, config), a few key screens. Not every component or tweak.
2. Delete throwaway tests before finishing.
3. Full checks before a merge, not after every edit.
4. A behaviour gets a small set of tests — representative case plus true edge cases.
5. HTTP is mocked with `wiremock`; real server JSON lives in `crates/api/tests/fixtures/`.
6. Every interactive widget names itself with `widget_info`. Look at a changed screenshot before accepting it.
7. Headless tests for what made-up data can show; scenarios for what only the running app has.
8. `cargo test` is hermetic and deterministic: no network, no window, time passed in.

---

*See also: [02 §2.7 Testing seams](02-ARCHITECTURE.md), [06 — Rust Guidelines](06-RUST-GUIDELINES.md), [09 — Project Rules](09-PROJECT-RULES.md), [14 §14.7](14-DEV-ENVIRONMENT.md), [ADR-0007](decisions/0007-headless-ui-tests.md).*
