# 11 — Code Organization & Module Architecture

Where a line of code goes, and how files and modules are kept small and easy to find. These are the conventions the code follows now, across the five crates.

> The crates themselves — what each owns, the threads, the UI ↔ runtime bridge — are in [doc 02](02-ARCHITECTURE.md). The crate layout's decision record is [ADR-0012](decisions/0012-crate-layout.md). This doc is the coding-level "where does this go" guidance.

## 11.1 The module system — `module.rs` + `module/`

**Rule: a module with children is `foo.rs` with a sibling `foo/` directory. Never `mod.rs`.**

- `mod foo;` in a parent loads `foo.rs`; a `mod bar;` inside `foo.rs` loads `foo/bar.rs`.
- A tree full of files all called `mod.rs` is hard to navigate; this layout gives every file its own name.
- Enforced by `clippy::mod_module_files = "warn"` in `[workspace.lints.clippy]` (root `Cargo.toml`), with CI running Clippy with `-D warnings`. There is no `mod.rs` anywhere in `crates/`.

Examples in the tree: `crates/app/src/shell.rs` + `shell/` (`nav.rs`, `search.rs`, `switcher.rs`, …), `crates/ui/src/widgets/glass.rs` + `glass/` (`backdrop.rs`, `plan.rs`, `drops.rs`), `crates/player/src/player.rs` + `player/` (`control.rs`, `surface.rs`, `fullscreen.rs`).

**Splitting a module that grew too big** (a mechanical move, no API change):
1. Make a `client/` directory next to `client.rs` — keep `client.rs` as the module root.
2. Move the code out into `client/auth.rs`, `client/request.rs`.
3. In `client.rs`, declare `mod auth; mod request;` and re-export with `use`/`pub use` what callers used before.

## 11.2 File size — cohesion, not "one type per file"

**Rule: group items by what changes together.** Keep a type with its main `impl` and the free functions that belong to it. "One type per file" is not idiomatic Rust.

- **~300–500 lines is a smell, not a law.** It is a prompt to ask "are two concerns hiding here?" Some files are bigger and are fine because they are one thing (`widgets/icon/lucide.rs` is a table of icon paths); others are bigger than they should be (`app.rs`, ~2 000 lines) and are worth splitting the next time they are worked on.
- Split when a file has more than one reason to change, or when finding something means scrolling past unrelated code.
- Don't split so far that one behaviour is spread over ten 15-line files.

## 11.3 Taming a large `impl`

A type can have several `impl` blocks in different files of the same module tree. Use that to split a large `impl` by area rather than writing one long block:

```
// client.rs
pub struct Client { /* fields */ }
mod auth;       // more `impl Client` blocks live in client/
mod library;

// client/auth.rs
impl super::Client { /* sign-in */ }
```

(An illustration of the pattern, not project code. `app.rs` already does it once — the watch-together part of `impl KoiApp` is in `app/group.rs` — and is the obvious place to do it more.)

## 11.4 Visibility

**Rule: the most private thing that compiles, widened on purpose.** Private by default; `pub(crate)` for "used across this crate"; `pub` only for what another crate uses. `unreachable_pub` is a workspace lint (`[workspace.lints.rust]`) for every crate, so a `pub` that cannot actually leave its crate is flagged.

How each kind of crate does it:

- **`api`** curates its surface in `lib.rs`: private modules (`auth`, `client`, `models`, …) re-exported by name (`pub use client::Client;`), so callers write `api::Client`, not `api::client::Client`. Areas with many items of their own are public modules (`api::socket`, `api::syncplay`, `api::playstate`, `api::releases`, `api::time`).
- **`koi-ui` and `koi-player`** are internal libraries of one app, not published APIs. They expose their module trees (`pub mod ui; pub mod widgets;`, `pub mod player;`) and the items the app uses are `pub`. The Clippy lints written for published APIs (`must_use_candidate`, missing error/panic docs, `Debug` on every type) are allowed at the top of their `lib.rs`, with that reason.
- **`app`** is a binary: everything is private or `pub(crate)`. It imports the libraries' modules at its root (`use koi_ui::{ui, widgets}; use koi_player::player;` in `main.rs`), so app code writes `crate::ui::…`, `crate::widgets::…`, `crate::player::…`.

Keep struct fields private where a type has invariants; use newtypes over bare primitives where a mix-up is possible (`api::AccessToken`, ticks in `api::time`).

## 11.5 The crates, and when to make another

Six crates ([doc 02 §2.1](02-ARCHITECTURE.md)): `api`, `koi-ui` (`crates/ui`), `koi-player` (`crates/player`), `koi-perf` (`crates/perf`), `koi-config` (`crates/config`), and `app` (package `koi`). Dependencies point one way: `app` uses the other five; `koi-ui` and `koi-player` use only `koi-perf`; `api` and `koi-config` use none of ours.

**What goes in `koi-config` and what stays in `app`:** what is *kept* (a field of `config.toml` or `accounts.toml`, the kind of value it takes, its default, its migration) is `koi-config`'s. What a setting *does* (a type scale, a theme, the `Prefs` the Settings screen edits) is `app`'s, as free functions or the `ConfigPrefs` trait, since `app` can't add methods to another crate's types. Nothing points back up, and the compiler enforces it — a library cannot reach a screen because the dependency isn't in its `Cargo.toml`.

**What goes in `koi-ui` and what stays in `app`:**

| Goes in `koi-ui` | Stays in `app` |
| --- | --- |
| Anything that is the same in any screen and knows nothing of Jellyfin, the player or Koi's state: tokens, motion, the glass material and shader, fonts, icons, popups, layout helpers, the components (`ui/components/`) | Anything that shows or changes Koi's data: screens (`home/`, `detail.rs`, `shell/`, `player_screen/`, `setup/`, …), app-specific pieces drawn from components (the splash, the brand mark, the together bar, notices) |

If a new piece needs an `api` type, the app's state or a screen's route, it belongs in `app`. If it would be useful on any screen and needs none of those, it is a component in `koi-ui`. `koi-player` is the engine only — the player's *screen* (controls, chapters, episodes, tracks) is `app`'s `player_screen/`.

**When to split a crate off** ([ADR-0012](decisions/0012-crate-layout.md)): only when a part of `app` has a clean boundary *and* a reason — it rebuilds too often for what it is, or something outside the app needs it (for example types shared with the Koi Enhanced plugin, if that ever becomes Rust). Measure first: count what the part reaches back into the app for. There is no `core` crate and there are no port traits; a trait earns its place when there is a second implementation. Pure logic worth testing without a network or mpv is a plain module in `app` (`together/machine.rs`, `playstate.rs`, `tracks.rs`).

## 11.6 How `app` is organised

`app` is organised by **area**, one module (with its `module/` directory when it grows) per screen or concern, all declared in `main.rs`. The full table is [doc 02 §2.2](02-ARCHITECTURE.md); in short:

- start-up and wiring — `main.rs`, `app.rs`, `session.rs`, `tasks.rs`, `ui_thread.rs`;
- signing in — `setup/`, `splash/`, `accounts.rs`, `config.rs`, `secrets.rs`, `persist.rs`;
- browsing — `shell/`, `home/`, `detail.rs`, `series.rs`, `images.rs`;
- watching — `player_screen/`, `tracks.rs`, `segments.rs`, `trickplay.rs`, `playstate.rs`;
- watch together — `server_events.rs`, `together/`, `together_ui.rs`, `together_bar.rs`, `notice.rs`;
- elsewhere — `discord/`, `update.rs`, `external.rs`, `brand.rs`;
- dev builds only — the `dev_*` modules and `ui_test` (behind `cfg(debug_assertions)` or `cfg(test)`).

A new feature gets its own module named after what it is, not added to `app.rs`. Its pure logic goes in a separate file from its drawing code, so it can be tested without a UI (`together/machine.rs` beside `together_ui.rs`; `shell/nav.rs` beside `shell.rs`).

## 11.7 The egui side: thin screens, shared components

egui redraws everything every frame, so the drawing code stays thin.

- **The UI thread never waits** ([ADR-0006](decisions/0006-ui-thread-never-waits.md)): network work is a Tokio task, blocking one-shots go to `spawn_blocking`, ordered side effects to an owner thread with a channel. Results come back over the channel and are drained each frame ([doc 02 §2.4](02-ARCHITECTURE.md)). A function that can block starts with `ui_thread::must_not_block`; `clippy.toml`'s `disallowed-methods` flags the standard calls that wait.
- **One owned app state** (`KoiApp`); a screen borrows the part it shows and returns what the user did, as an action the app handles. No logic hidden in drawing code.
- **Screens are built from `ui::components`.** Every number comes from `ui::tokens`, every animation from `ui::motion` with a named preset, every glass surface from `ui::material::Liquid` with a role ([docs/15 §15.5](15-DESIGN-SYSTEM.md) has the glass rules). A screen does not draw its own one-off button or list.
- **A component is not done until it is in the gallery** (F2 in a dev build; [ADR-0009](decisions/0009-ui-foundation-and-gallery.md)). The test `every_component_is_in_the_gallery` (`crates/app/src/dev_gallery/specimens.rs`) checks that every file in `crates/ui/src/ui/components/` has a gallery entry of the same name, and the reverse. The gallery lives in `app` because it is a dev tool; the components live in `koi-ui`.
- **Every interactive widget names itself** — stock egui widgets do; a custom-painted one calls `response.widget_info(…)`. Tests and scenarios find widgets by that name.

## 11.8 Where tests live

| Kind | Where |
| --- | --- |
| Unit tests | Beside the code, in a `#[cfg(test)] mod tests` at the end of the file, or in `module/tests.rs` when they are long (`shell/tests.rs`, `setup/view/tests.rs`, `together/machine/tests.rs`). |
| `api` against a mock server | `crates/api/tests/*.rs` (integration tests with `wiremock`), real server JSON in `crates/api/tests/fixtures/`. |
| Headless UI tests | In `app`, beside the screen they test, using the harness in `crates/app/src/ui_test.rs` (on `egui_kittest`). Stored screenshots are in `crates/app/tests/snapshots/`. |
| Component tests | In `koi-ui`, beside the component, using `ui::testing::Stage` (plays pointer and key events at a component with no window). |
| Scenarios (the real app) | TOML files in `crates/app/scenarios/`, run with `cargo run -p koi -- --scenario <name>`; `crates/app/tests/scenarios.rs` can run them from `cargo test`, `#[ignore]`d so a plain test run never opens a window. |

**`koi-ui`'s `testing` feature.** `ui::testing` (the `Stage`) is compiled for `koi-ui`'s own tests and, with the `testing` feature, for other crates' tests: `app` turns it on in its `[dev-dependencies]` only (`koi-ui = { path = "../ui", features = ["testing"] }`), so it is never in a normal build. The feature also allows `unwrap`/`expect` and the disallowed file calls in the helpers, as tests may.

Test behaviour, not the type system; a few tests that matter, not one per tweak ([doc 12](12-TESTING.md)).

## 11.9 Naming

`snake_case` for modules, functions and variables; `UpperCamelCase` for types and traits; `SCREAMING_SNAKE_CASE` for constants. Conversions follow `as_`/`to_`/`into_` (API Guidelines C-CONV). Modules are named after what they are (`trickplay`, `segments`, `together`), not after a pattern (`utils`, `helpers`, `manager`). Dev-only modules start with `dev_`.

## 11.10 The rules, condensed (for review)

1. `module.rs` + `module/`; never `mod.rs` (`clippy::mod_module_files`).
2. Group by cohesion, not one type per file. ~300–500 lines is a smell, not a limit.
3. Split a large `impl` into several `impl super::T` blocks in the module's directory.
4. Private by default, `pub(crate)` across a crate, `pub` only for another crate; `unreachable_pub` is on everywhere. `api` curates its surface in `lib.rs`.
5. Dependencies point one way: `app` → `api`, `koi-config`, `koi-ui`, `koi-player` → `koi-perf`. Libraries never know the app.
6. In `koi-ui`: what any screen could use and that knows nothing of Jellyfin or Koi's state. Everything else in `app`. The player's screen is `app`'s; the engine is `koi-player`.
7. A new crate needs a clean boundary and a measured reason (ADR-0012). No `core`, no port traits with one implementation.
8. `app` is one module per area; pure logic in its own file, tested without a UI.
9. The UI thread never waits; screens borrow state and return actions.
10. Screens are built from components, tokens and motion presets; a component is in the gallery or the test fails.
11. Unit tests beside the code; `api` integration tests in `crates/api/tests/`; UI tests through `ui_test` and `ui::testing`; scenarios in `crates/app/scenarios/`.

---

*See also: [02 — Architecture](02-ARCHITECTURE.md), [06 — Rust Guidelines](06-RUST-GUIDELINES.md), [12 — Testing](12-TESTING.md).*
