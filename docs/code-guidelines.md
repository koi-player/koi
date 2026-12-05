# Code guidelines

How Rust is written in Koi: read this before writing code. The crates and threads themselves are in [architecture](architecture.md); tests in [testing](testing.md).

## Toolchain and lints

- **Newest Rust.** Edition 2024, resolver 3, the toolchain pinned to an exact release in `rust-toolchain.toml`. A floating `stable` let each release's new lints break `clippy -D warnings` with no change of ours, so move the pin on purpose, and fix what the new lints find in the same change. No MSRV; nightly only when it buys something.
- **`cargo fmt`** with default settings, and **Clippy clean** with `-D warnings`.
- **Lints live in the root `Cargo.toml`** (`[workspace.lints]`), and every crate opts in. Pedantic is on; `unwrap_used`, `expect_used`, `todo`, `unreachable_pub` and `mod_module_files` are on.
- **`clippy.toml`** has `doc-valid-idents` (names like `SyncPlay` that aren't code; extend it when one recurs) and `disallowed-methods`: the standard-library calls that wait (`thread::sleep`, `JoinHandle::join`, `Receiver::recv`, `Command::output`/`status`, `fs::read`/`write`/…). Each use carries `#[expect(clippy::disallowed_methods, reason = "runs on <which thread>: <why>")]`.
- **Every `#[allow]`/`#[expect]` has a reason**, preferably `reason = "…"`. Prefer `#[expect]` on one item: it warns once it is no longer needed.
- Tests may unwrap and block: each crate root allows that under `cfg(test)` (`koi-ui` also under its `testing` feature). `koi-ui` and `koi-player` are internal libraries, so they allow the lints meant for published APIs (`must_use_candidate`, missing error/panic docs, `Debug` everywhere).

## Files and modules

- **`module.rs` plus a `module/` folder, never `mod.rs`** (`clippy::mod_module_files`). Split a big module by moving code into `module/part.rs` and re-exporting from `module.rs`, so callers don't change.
- **Group by what changes together**, not one type per file. ~300–500 lines is a prompt to look for two concerns in one file, not a hard limit. A large `impl` can be split into several `impl super::T` blocks in the module's folder (`app.rs` and `app/group.rs` do this).
- **The most private thing that compiles.** Private by default, `pub(crate)` across a crate, `pub` only for another crate. `api` curates its surface in `lib.rs` (`api::Client`, not `api::client::Client`); `koi-ui` and `koi-player` expose their module trees whole; `app` is all private or `pub(crate)`.
- **`koi-ui` or `app`?** Anything any screen could use that knows nothing of Jellyfin, the player or Koi's state is a component in `koi-ui`. Anything that needs an `api` type, the app's state or a route stays in `app`. `koi-player` is the engine only; the player's screen is `app`'s `player_screen/`.
- **A new crate** needs a clean boundary and a measured reason: count what the part reaches back into the app for. No `core` crate, no trait with one implementation; pure logic worth testing is a plain module.
- **`app` is one module per area**, named after what it is (`trickplay`, `together`), never `utils`/`manager`. A new feature gets its own module, not more `app.rs`, with its pure logic in a separate file from its drawing (`together/machine.rs` beside `together_ui.rs`). Dev-only modules start with `dev_`.

## Errors

- **Libraries: typed errors with `thiserror`**, with variants callers can `match` (`api::Error::Unauthorized` makes the app sign in again). **`anyhow` only in `app`**, for start-up and wiring.
- **No `unwrap`/`expect` outside tests** (lint-enforced). The rare exception: `.expect("why this cannot fail")` under `#[expect(clippy::expect_used, reason = "…")]`.
- **`panic!` is for programmer error only.** A server being down is not one.
- **Add context as errors travel** (`#[source]`, `#[from]`, `anyhow::Context`).
- **Translate at the UI:** the user sees plain words and a way to retry, never a `Debug` dump.
- **A failed server response becomes an error only through `client::check`** (or `read_json`), never by hand from the status. That way the log carries the server's reason, not just "HTTP 400".

## The UI thread, async and concurrency

There is one Tokio runtime, owned by `app`. **The UI thread never waits.**

- **It may:** build the frame from state it holds; make GL calls (mpv's `render()`, the glass shader); poll (`try_recv`, atomics); start things (send a command, spawn a task).
- **It may not:** touch the network, disk or OS services (the credential store); run a subprocess; call mpv's client API (commands go through `koi-player`'s control thread); `sleep`, `join`, block on `recv` or `block_on`; take a lock a background thread may hold while working; `.await`.
- **How work leaves:** async I/O becomes a Tokio task. A blocking or CPU-bound one-shot (decoding a picture, the keychain) goes to `spawn_blocking`. A stateful thing whose calls must stay in order gets **one owner thread and a channel** (`player/control.rs`, `persist.rs`). Results come back as messages, or as atomics plus `request_repaint()`.
- **UI-thread work that grows with data is metered per frame** (`images::UPLOAD_BUDGET_BYTES`). Our own UI-thread work stays under ~4 ms a frame.
- **Guards:** every app function that can wait starts with `ui_thread::must_not_block("…")`, which trips when the UI thread reaches it. `disallowed-methods` (above) catches the standard calls.
- Inside tasks: blocking calls go through `spawn_blocking`; never hold a lock across `.await`. `api` is async; `koi-ui`, `koi-player` and the screens are not.
- **Cancel explicitly:** work that belongs to a screen is an abortable task or a dropped `JoinSet`; player loads and seeks are numbered so stale ones are ignored.
- **Bound concurrency** (image downloads go through a `Semaphore`). Clone `api::Client` per task rather than locking one. Prefer typed events over channels (`AppEvent`) to `Arc<Mutex<…>>`.

## Types and the egui side

- **Newtypes where values get mixed up**, always for secrets (`api::AccessToken` redacts its `Debug`).
- **Illegal states unrepresentable:** data that loads is an enum (`Loading`, `Ready`, `Failed`), not a pile of flags. Option structs or builders for calls with many optional parameters (`api::ItemFilter`).
- **One owned app state** (`KoiApp`). A screen borrows the part it shows and returns what the user did as an action; no logic hidden in drawing code.
- **Screens are built from `ui::components`**, every number from `ui::tokens`, every animation from `ui::motion`, every glass from `ui::material::Liquid` ([design-system](design-system.md)). A screen doesn't draw its own one-off button.
- **A component isn't done until it is in the gallery** (F2 in a dev build); `every_component_is_in_the_gallery` checks both ways.
- **Every interactive widget names itself** (`response.widget_info(…)`).

## `unsafe`

Allowed only at a C or OS boundary, at the smallest scope (`#[allow(unsafe_code, reason = "…")]` on the function or block), each block with a `// SAFETY:` comment, wrapped in a safe API so screens stay safe Rust. Keep logic apart from the raw calls so it is testable without a GPU (`widgets/glass/plan.rs`). Where it is today:

| Where | What |
| --- | --- |
| `koi-player` (`player.rs`, `player/surface.rs`, `player/fullscreen.rs`) | libmpv's FFI and render API, the video surface's GL, Windows calls for full screen |
| `koi-ui` (`widgets/glass.rs`, `glass/backdrop.rs`, `glass/drops.rs`) | the glass shader's raw GL |
| `koi-ui` (`ui/material/system.rs`, `ui/motion/policy.rs`) | Windows' contrast, transparency and animation settings |
| `app`, dev and test builds only (`dev_perf/gpu.rs`, `dev_scenario/capture.rs`, `ui_test/gl.rs`) | GPU timers, screen capture, the test renderer's GL |

A new place gets a row here.

## Secrets

The access token lives in the OS keychain (`secrets.rs`), never in the config or a log. A struct holding one wraps it in the redacting newtype, so `#[derive(Debug)]` can't print it. Stream URLs carry the token: never log one whole. TLS is always verified.

## Dependencies

- **Each crate costs** build time, maintenance and supply-chain risk. A new one gets a one-line reason in the change and a comment in `[workspace.dependencies]`, where versions are kept in one place. Check what it pulls with `cargo tree`; prefer one eframe or reqwest already builds; trim default features.
- **No C build tools beyond GCC:** no cmake, NASM or OpenSSL. That is why TLS is rustls on `ring` (`reqwest` uses `rustls-no-provider`, `api` installs `ring` once), not `aws-lc-rs` or native-tls. `Cargo.lock` must have no `aws-lc` crate.
- **Not crates, on purpose:** Discord's local pipe (`discord/ipc.rs`), the BlurHash decoder, the server's timestamps (`api::time`), the updater (`reqwest` + `ring` + the installer). No date library, no database, no GUI-state framework.
- **Rejected:** `egui_kittest`'s `wgpu` renderer (about 40 crates, and it can't run our glow paint callbacks); no runtime with `ureq` and threads (no clean cancellation, no WebSocket); `egui-twemoji` (a colour font does the same).
- `eframe` is built without `default_fonts`: Koi brings its own, and egui's drew flat symbols over Twemoji's colour ones. `glow` is pinned to `egui_glow`'s version, because a mismatch gives two incompatible `glow::Context` types. The test-only `glutin`/`winit` follow eframe's versions.
- **Keep them current:** `cargo update` and the load-bearing crates (`egui`, `libmpv2`, `reqwest`, `tokio`) upgraded promptly. When a newer idiom replaces an old one, move the existing code to it.

## Settings files

Settings files have versions, because an installed Koi must read whatever an older one wrote.

- **A new setting** is a field with a default in a section of `crates/config` (`schema/sections.rs`, never at the top level), and needs nothing else. Every setting is written to the file, defaults included: no `skip_serializing_if` on a setting.
- **Names** are `snake_case` and never start with a group's name: settings that would share a prefix are a table of their own (`[playback.autoplay] countdown`, not `autoplay_countdown`). An account's own choices go under `[account."<id>"]`.
- **Renaming or removing a field, or changing what its values mean,** needs a migration: the next `crates/config/src/migrations/NNNN.rs`, whose `operations()` lists every change (`Rename`, `Remove`, or `Run` for code), added to `ALL`. One migration per change to `main`. A migration on `main` is never edited, because betas ship `main` nightly; a later change is a later migration. If two branches add the same number, the one merged second renumbers.
- **Before tagging a release,** add `crates/config/fixtures/<X.Y.Z>/` with the `config.toml` and `accounts.toml` that build writes. A test runs every release's files through every migration.

## Docs in code

Every module starts with a `//!` saying what it is for; public library items get `///`. Comments explain why, in their own words, never by pointing at a plan, an issue or a doc's section number.

## Pitfalls

Mistakes that happened here and can happen again anywhere. Mistakes tied to one place have a comment or a test at that place instead.

- **Measure performance on the `perf` build.** A debug build is 10–25× slower in egui. Frame timings depend on the machine: check the run was fair (no game started, frames paced), and trust two runs that agree over one that is explained.
- **Builds that only show their problems in release:** console windows, closing hanging on background work, code that doesn't compile. Build the release profile before calling something done.
- **Never ask egui anything from inside a closure that writes to its own memory** (`ctx.memory_mut`, `data_mut`). It deadlocks on the first frame.
- **A repaint that looks needless may be the only one keeping an animation going.** Request repaints only while something moves, and check the animation still finishes after taking one out.
- **What appears on hover must not take room in the layout,** or the rows jump.
- **Ask "is something open?" before closing it,** or Escape closes the popover and goes back a page at once.
- **A pop-up goes on its own layer,** or it falls behind the window it came from when that window is clicked.
- **To draw over space already taken, use `new_child`, not `put`**, or what follows moves.
- **A time "since" is stored when first seen,** never defaulted to now each frame.
- **Whatever replaces a picture on screen keeps the old one until the new one is there.** One source per picture (the signed-in person's picture is `Shell::picture`), never a second loader.
- **A setting's line never depends on its value;** what changes goes on the control.
- **Anything that carries on something already on screen is not a new `Area`**, or it flashes as it fades in.
- **`Context::add_font` ignores a font it already knows.** Check what the text renderer supports (kerning) before judging a font.
- **A GL paint callback's viewport is not always the rectangle you asked for.** New GL textures are uninitialised: clear them before sampling.
- **Frosted glass calms what is behind it, never boosts it.**
- **A build script never uses `env!` for a path of the checkout.** Worktrees share one build folder.
- **"X doesn't work" is one failed attempt until shown otherwise.** Write down what was tried and where, not a conclusion.
