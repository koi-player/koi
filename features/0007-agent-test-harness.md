# Feature 0007 — Agent test harness (headless UI tests + in-app scenario runner)

- **Status:** **Done.** In use for every feature since: headless tests under `cargo test` (`crates/app/src/ui_test.rs`) and scenarios with `cargo run -p koi -- --scenario <name>` (`crates/app/src/dev_scenario.rs`, scenarios in `crates/app/scenarios/`). The card-grid tests and screenshots it was first proved on (`library/tests.rs`, `library_grid.png`, `library_detail_open.png`) went with `library.rs` (features/0014); the scenarios' `open_card` step now opens Home's card.
- **Milestone:** tooling (no roadmap milestone; serves all of them)
- **Owner / last worked by:** AI agent session "silly-chaplygin" on 2026-11-23; status brought up to date 2026-11-29
- **Related docs:** [12 Testing §12.10](../docs/12-TESTING.md), [14 Dev Environment §14.7](../docs/14-DEV-ENVIRONMENT.md), [ADR-0007](../docs/decisions/0007-headless-ui-tests.md), [ADR-0006](../docs/decisions/0006-ui-thread-never-waits.md), [13 Lessons L-0017, L-0018](../docs/13-LESSONS-LEARNED.md), [03 Tech Stack §3.2, §3.8](../docs/03-TECH-STACK.md)

## Goal

An agent can build, test, look at and click Koi **with nothing but `cargo` and its own file and image tools** — no shell, PowerShell or Python script anywhere in the loop. Two tiers:

1. **Headless tests** under `cargo test`: render a screen or component with no window on screen, find widgets by name, click and type, compare with stored screenshots.
2. **Scenarios** in the running app (dev-tools builds): the app is started with a scenario file (data, not a script), runs it, writes its results to one directory and exits with a pass/fail exit code.

```
cargo test                                                        # tier one (and everything else)
cargo run -p koi -- --scenario smoke                          # tier two, no server needed
cargo run -p koi --profile perf -- --scenario perf-standard   # the performance scenario
```

## Scope

**In scope:** the two tiers; first real tests against the card grid; the standard performance scenario ported from `tools/dev/perf-run.ps1`; removal of `tools/dev/*.ps1` and of the command-file automation they drove; docs.

**Out of scope:** the "first trailer load after launch fails with HTTP 403" bug; any redesign of the UI; the component gallery (another session is designing it — the harness is built so a gallery page is tested exactly like a real screen); macOS/Linux for the headless renderer (M4).

## Spike 1 — does `egui_kittest` fit egui 0.34.3 with the glow backend?

**Yes for finding and driving widgets; its own screenshot renderer does not fit, and was replaced by a small one of ours.** Checked against the crate's source (`egui_kittest` 0.34.3, released alongside egui 0.34.3 — the newest is 0.37.0, which needs egui 0.37), not from memory.

- **Interaction is renderer-agnostic.** `Harness` runs an `egui::Context` with accesskit switched on, looks widgets up in the accessibility tree (`get_by_role_and_label(Role::Button, "Play")`), and feeds clicks/keys/text in as ordinary `egui::Event`s. Nothing about it cares which backend draws.
- **Screenshots need a `TestRenderer`**, and the only one in the box is `wgpu` (feature `wgpu` → `egui-wgpu`, `wgpu` 29, `naga`, the `windows` crate, `ash`, …). Measured on this workspace for the Windows target: the app builds **212** crates today; kittest + its `snapshot` feature adds **15** (`kittest`, `accesskit_consumer`, `dify` and its `rayon`/`colored`/`getopts`, `open`, `tempfile`); turning `wgpu` on adds **42 more**, the heavy ones.
- **And wgpu would draw the wrong picture.** An `egui::PaintCallback` holding an `egui_glow::CallbackFn` is skipped by any other renderer. The glass material and the video surface are exactly that — a wgpu "screenshot" of the detail card would silently have no glass in it.
- **What was built instead** (`crates/app/src/ui_test/gl.rs`, test-only): a `TestRenderer` that paints with `egui_glow::Painter` — the app's own painter and shaders — into an offscreen framebuffer on a GL context owned by one hidden, never-shown window. It uses `glutin`, `glutin-winit` and `winit` directly, but eframe already compiles all three at the same versions and features, so they add **no** crate. Proof it renders the real thing: `crates/app/tests/snapshots/library_detail_open.png` shows the glass chips behind Play / Close / Add.
- **Costs to know about:** a GPU with OpenGL is required to run the screenshot tests (fine here; a GPU-less CI runner would need Mesa); only Windows is wired up (winit's "event loop on any thread" switch is per platform); `unsafe` appears in six small blocks to create the context and make GL calls — test-only, recorded in [ADR-0007](../docs/decisions/0007-headless-ui-tests.md) as an exception to "unsafe only in `player`"; one product-code fix was needed (`widgets::glass` rebound framebuffer 0 after its readback instead of whatever was bound).
- **Screenshot updates without a shell.** kittest's own switch is the `UPDATE_SNAPSHOTS` environment variable. Instead: a failing comparison leaves `<name>.new.png` and `<name>.diff.png`; `cargo test -p koi accept_new_snapshots -- --ignored` promotes the new ones.
- **Result:** 4 tests against the card grid (2 with screenshots) run in 0.3s; three consecutive runs identical at kittest's default threshold.

## Spike 2 — can synthetic input really click widgets, without OS focus, by name?

**Yes to all three.** Proven against a live window by the `smoke` scenario on its first run, and since by every step of `perf-standard`.

- **`eframe::App::raw_input_hook` is the place.** eframe calls it with the frame's `RawInput` immediately before `Context::run_ui` (`eframe-0.34.3/src/native/epi_integration.rs:275`), i.e. before egui works out pointer and hover state. A `PointerMoved`, a `PointerButton` press, its release and a `PointerGone`, fed in on four consecutive frames, go through hit-testing exactly like a mouse's: the card's own `response.clicked()` fires, the catcher closes a card on a click outside it, the glass controls show their press animation.
- **Why the earlier attempt failed:** it appended the events from inside `App::ui`, after that frame's input had been processed ([docs/13 L-0018](../docs/13-LESSONS-LEARNED.md)). The conclusion drawn then — "synthetic input does not work for this app" — was wrong; it was the wrong place.
- **Focus is not needed.** egui does not gate pointer events on `RawInput::focused`. Every scenario run so far reports "never had keyboard focus", and the clicks land.
- **Targeting by name works, through the accessibility tree** — the same thing kittest reads. An `egui::Plugin`'s `output_hook` sees each frame's `accesskit::TreeUpdate`; a node has a label, bounds in points and whether it accepts a click (`dev_scenario/widgets.rs`). accesskit is a non-optional dependency of egui 0.34, so this costs no crate; the tree is only built (`Context::enable_accesskit`) while a step is looking for a widget.
- **The same hook keeps people out.** Real pointer and keyboard events are dropped there while a scenario runs, so the owner clicking in the test window no longer changes what happens; the summary's `disturbed:` line counts what was ignored and whether the window was ever focused.
- **Resizing from inside:** `egui::ViewportCommand::InnerSize`. winit implements it with `SetWindowPos(… SWP_NOACTIVATE)` (`winit-0.30.13/src/platform_impl/windows/window_state.rs:475`), so it cannot take focus either.

## Design / approach

**Tier one — `crates/app/src/ui_test.rs` (+ `ui_test/gl.rs`), tests beside the code they test (`library/tests.rs`).** `ui_test::harness(size, state, |ui, state| screen(ui, state))` wraps kittest's `Harness` with the app's fonts and visuals, a root `Ui` built the way eframe builds the one it hands to `App::ui`, simulated time (1/60s a step) and the glow renderer. `run_until`, `settle`, `click_at`, `snapshot` cover the rest. The module doc is the how-to; [doc 12 §12.10](../docs/12-TESTING.md) is the policy.

**Tier two — `crates/app/src/dev_scenario.rs`** (module doc = the format reference) **and `dev_scenario/`:**

| File | Job |
| --- | --- |
| `format.rs` | The TOML format as serde types; validation (unknown keys, dangling references, impossible numbers are errors). |
| `input.rs` | Synthetic clicks/scrolls queued a frame at a time; real input dropped and counted. |
| `widgets.rs` | Accessibility-tree capture (an `egui::Plugin`) and lookup by name. |
| `capture.rs` | Screenshot: a GL readback inside egui's render pass. |
| `log_watch.rs` | A `tracing` layer counting warnings and errors by kind. |
| `results.rs` | The results thread (PNG encoding, file writes), the watchdog, the text summary, exit codes. |

Flow: `main` parses `--scenario` before anything else (a scenario that cannot run exits 2 without opening a window) → the window is created unactivated where the scenario says → `Runner::tick` runs at the top of every frame: it polls the current step, never waits (ADR-0006), and asks egui for the next frame only when it needs one → after the last step it builds the profiler report and the summary, hands both to the results thread and closes the window → `main` waits for the files, flushes the log and exits with the verdict. A watchdog thread ends the process with exit code 3 if a step overruns its own time limit by 15s — a hung app cannot report on itself.

**UI-thread rule (ADR-0006) table rows used:** the runner itself only polls and starts things. File writes and PNG encoding: *one owner thread + a channel* (`scenario-results`). The watchdog: a thread whose whole job is to wait. Log lines: the existing non-blocking writers, plus one more for the run's `app.log`.

**Other changes this needed:**
- Custom-painted widgets name themselves (`response.widget_info`): the grid's cards by title; the detail card's controls ("Close", "Play", "Add to list"); the player's "Close player" and "Video".
- `dev_perf`: the report is returned as bytes instead of written by a thread nobody waits for; per-segment figures are available as plain data; each frame records its measured work; late frames are split into the app's own, the tool's, and the rest; unpaced runs are detected.
- `ui_thread`: violations are counted, not only logged.
- `main.rs`: `init_tracing` builds the subscriber from layers (file + stderr, the run's `app.log`, the warning/error counter).
- `build.rs` passes the cargo profile's name to the crate (`KOI_PROFILE`), so every summary says which build produced it.
- `dev_chrome`: one switch hiding the dev-only on-screen extras in tests and scenarios.
- Removed: `dev_automation.rs`, `library::debug_apply_automation`, `tools/dev/koi-dev.ps1`, `tools/dev/perf-run.ps1`, the unused `AppPaths::cache_dir`.

**New dependencies (all dev-only; [doc 03 §3.2, §3.8](../docs/03-TECH-STACK.md)):** `egui_kittest` 0.34.3 with `snapshot` — 15 crates, the whole cost of headless UI tests. `glutin`, `glutin-winit`, `winit` as direct dev-dependencies — already compiled by eframe, no new crate. Nothing was added to the shipped app.

## Task checklist

- [x] Spike 1: `egui_kittest` vs egui 0.34.3 + glow
- [x] Spike 2: `raw_input_hook` synthetic input, targeting by label
- [x] Tier one: headless harness (`ui_test`), first tests on the card grid
- [x] Tier two: scenario format, runner, results directory, exit code
- [x] Scenario runnable from an integration test (`crates/app/tests/scenarios.rs`, `#[ignore]`d)
- [x] Port the standard performance scenario; run it on the `perf` profile
- [x] Delete `tools/dev/*.ps1`; update docs/14 §14.7, docs/12, docs/03/06/09, AGENTS.md, ADR-0006's references
- [x] Confirm `init_tracing`'s non-blocking writers put lines in `koi.log`
- [x] Tests (right-sized): scenario parsing and its error messages; widget lookup rules; input filtering; the summary's verdict; UTC formatting; screenshot orientation; log counting; violation counting; 4 headless card-grid tests
- [x] `fmt` / `clippy -D warnings` / `test` green

## Decision log

- 2026-11-23 — The worktree had been cut from `origin/main`, 8 commits behind local `main` (no `build.rs`, no dev tools). Fast-forwarded to `main` before starting, as instructed.
- 2026-11-23 — Headless tests live **inside the binary crate** as unit tests (`#[cfg(test)] mod ui_test`, `library/tests.rs`) rather than splitting `app` into lib + bin: unit tests see private screens and state, and no restructuring was needed beyond labels on widgets.
- 2026-11-23 — **The command file is gone, not kept beside the runner.** Two ways to drive the app is one too many, and the command file needs something outside the app to write to it. An ad-hoc exploration is a five-line scenario.
- 2026-11-23 — **Scenarios are TOML**, like the app's config: comments (each segment of `perf-standard` says why it exists), dotted keys for the settings, one inline table per step.
- 2026-11-23 — **Steps name widgets; the convenience steps are clicks.** `open_card`, `press_play`, `close_card`, `close_player`, `toggle_pause` are `click` with a fixed name each — no step changes application state directly any more.
- 2026-11-23 — **A scenario's window ignores real input.** The alternative — detect a person's click and declare the run void — still loses the run.
- 2026-11-23 — **Late-frame limits apply to late frames of the app's own doing** (more than 4ms of measured work, ADR-0006's budget), after three runs of one build gave 1, 19 and 31 late frames in steady playback. See "What the first live runs showed" and [docs/13 L-0017](../docs/13-LESSONS-LEARNED.md).
- 2026-11-23 — **`resize_sweep` resizes every frame.** A person dragging a window edge produces a new size per frame; the script this replaces managed a third of that during playback. The harsher number is the honest one, and it is flagged wherever old and new figures might be compared.
- 2026-11-23 — Dev builds stay **muted by default** (as the old tool made them); a scenario's `mute` step can lift it.
- 2026-11-23 — Dev-only on-screen extras (profiler readout, glass tuning panel) are hidden in tests and scenarios through `dev_chrome`, so screenshots show the product; `dev_overlays = true` in a scenario brings them back.
- 2026-11-23 — The scenario integration tests are `#[ignore]`d: they open a real window and (one of them) use the real server, which a default `cargo test` must not ([doc 12 §12.8](../docs/12-TESTING.md)).

## What the first live runs showed

All on the `perf` build, 2026-11-23, against the real server ("Alien: Covenant"), window on the second monitor, never focused. Every run — eight in all — completed all 69 steps with **0 UI-thread rule violations and 0 error-level log lines.** What varied was frame timing, and that turned out to be the main finding.

**1. Sometimes the display does not pace the app.** The first three launches of the evening drew ~1,400 frames a second in a visible, unobscured window (checked: topmost on its monitor, both monitors active, the owner at the keyboard). Minutes later, with nothing changed, three launches ran at 144.0. The profiler now reports this (`unpaced_hz`, "NOT PACED BY THE DISPLAY") and a scenario with late-frame limits fails as "cannot be judged". Cause not established — it is outside the app.

**2. Late-frame counts swing with what else the machine is doing.** The same build, three runs, total late frames per segment:

| Segment | Run 1 | Run 2 | Run 3 |
| --- | --- | --- | --- |
| steady-playback (10s) | 19 | 31 | 1 |
| resize-playback (8s) | 136 | 202 | 69 |
| close-and-reopen (21s) | 7 | 146 | 5 |

Run 2 had a 657ms stall with 0.3ms of app work in the frame. A limit on those totals would pass and fail at random, so late frames are now attributed: **ours** = more than 4ms of the app's own measured work in the frame (ADR-0006's budget). Limits apply to those.

**3. With that accounting — five more runs in a row, all passing** (exit 0). The first four:

| Segment | Late in all (4 runs) | Ours (4 runs) | Limit | What the app's own late frames are |
| --- | --- | --- | --- | --- |
| idle-grid | 0 0 0 0 | 0 0 0 0 | 0 | — |
| resize-grid | 1 8 10 5 | 0 0 0 0 | 2 | — |
| open-card | 3 19 1 1 | 0 2 0 0 | 5 | once, 15ms uploading the card's large art |
| zoom-to-fullscreen | 3 1 1 1 | 1 1 1 1 | 4 | the film's first frame: `mpv_render` 22–25ms |
| steady-playback | 0 0 0 3 | 0 0 0 0 | 1 | — (144.0fps) |
| resize-playback | 13 15 11 28 | 9 10 2 4 | 25 | `mpv_render` ~28–30ms at a size not rendered before |
| steady-after-resize | 0 0 0 0 | 0 0 0 0 | 1 | — |
| resize-paused | 1 6 7 7 | 0 0 0 0 | 4 | — |
| close-and-reopen | 6 5 8 6 | 6 5 4 6 | 15 | each reload's first frame: `mpv_render` 19–27ms |
| settle | 1 1 2 1 | 1 1 1 1 | 3 | one `mpv_render` of 20–35ms just after the player closes |

**4. Not comparable with earlier numbers.** `resize_sweep` resizes on every frame; the old script's `SetWindowPos` loop managed about a third as many steps a second during playback. "96–98% on time while resizing during playback" (features/0006) and "97.5–99.0%" here are different tests.

**5. The trailer preview was not measured.** In the three calibration runs `yt-dlp` failed to resolve either of the title's trailers (its JavaScript-challenge step errored). In the last two runs it resolved about four seconds after the card opened — and the scenario's `card-open.png`, taken two seconds after that, still shows the backdrop with no video in the card. That is consistent with the open bug "the first trailer load after launch never shows" (features/0006 "Round 7"); it was not investigated — out of scope — but it means "open-card" here is the cost of a card *without* a trailer playing, and nobody should read its numbers otherwise.

**6. Pre-existing warnings every run logs** (not caused by this work, not fixed): egui's "Widget rect … changed id between passes" for grid cards (their ids are index-based and the list changes from placeholders to real items) and for the full-window rect (the detail catcher and the player's video surface on consecutive passes); epaint's "Failed to find replacement characters" (the icon font family has no fallback glyph).

## Verification

**Checked, with the result:**

- `cargo fmt --all --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test`: green — 61 tests pass, 3 are `#[ignore]`d on purpose (`accept_new_snapshots`, and the two live scenarios).
- **Tier one:** the 4 card-grid tests pass headless in 0.3s, repeatedly. Looked at both stored screenshots: the grid, and the open detail card with its glass controls. Provoked a mismatch (swapped a stored PNG): the test failed naming `library_grid.new.png` / `.diff.png` and the accept command; `cargo test -p koi accept_new_snapshots -- --ignored` restored a byte-identical file.
- **Tier two, no server:** `cargo run -p koi -- --scenario smoke` → exit 0, `summary.txt` + 3 screenshots; also through `cargo test -p koi --test scenarios -- --ignored smoke`.
- **Tier two, real server, `perf` build:** `cargo run -p koi --profile perf -- --scenario perf-standard` → **exit 0**, five runs in a row with the final accounting; `playing.png` shows the film playing fullscreen. Zero rule violations in every run.
- **Failure paths:** a step naming a widget that is not there → exit 1, `failure.png`, and a message listing what *was* clickable; an invalid scenario file → exit 2 with the TOML error in `summary.txt`; an unknown argument, a missing file → exit 2; `--out` pointing at a directory with other files in it → exit 2, directory untouched.
- **Focus:** every summary reports "opened without being activated" and the window never had keyboard focus. In two runs the owner's mouse crossed the window (14 and 46 events): ignored, no effect on the steps.
- **`init_tracing`'s non-blocking writers** (unverified since features/0006 "Round 10"): confirmed live — `koi.log` in the cache directory receives the run's lines up to and including the last one before exit, and so does the run's own `app.log`.

**Not verified** (said plainly):

- The **watchdog** (exit code 3) and the **window-closed-by-hand** path (exit code 2, "NOT FINISHED" summary): written, never triggered — the app did not hang, and closing the window needs a person.
- **Typing** in the headless tier: `egui_kittest` supports it; no test here types (the card screen has nothing to type into).
- **`scroll`** and **`mute`** steps: implemented, not used by either bundled scenario, not exercised live.
- The headless renderer on **any machine but this one** (RTX 3080, Windows 11); stored screenshots may need re-accepting on another GPU or driver.
- That `ViewportCommand::InnerSize` never activates the window was read from winit's source and is consistent with every run's `disturbed:` line; it was not tested against a foreground-lock edge case.
- A trailer preview actually playing inside a card: never seen in these runs (see "What the first live runs showed", point 5). The HTTP 403 bug itself was not looked into.
- `cargo test --profile perf --test scenarios -- --ignored perf_standard` (the integration-test route to the perf scenario) was not run; the `cargo run` route was, and the test only wraps it.
- No CI existed yet at the time, so nothing here had run anywhere but locally. (CI now runs on GitHub; whether the headless renderer works on its runner is open — features/0019.)

## Merged with features/0008 (2026-11-25)

This branch and the UI foundation's were merged on `main`. The harness was written against egui 0.34.3; the app is on **0.37** now. What the port took:

- `egui_kittest` 0.34.3 → 0.37.0 (it is versioned with egui).
- `TestRenderer::handle_delta` takes `&mut TexturesDelta` and each texture can carry several updates; `ui_test/gl.rs` takes the delta and drains it.
- `Plugin::output_hook` gained a `ctx` argument (`dev_scenario/widgets.rs`).
- `RawInput` has no `modifiers` field any more: held modifier keys arrive as `Event::ModifiersChanged`, which `dev_scenario/input.rs` drops with the rest of the real input (not counted as an action). `Event::MouseWheel` gained `source`.
- `WidgetType` is now `egui::Role`; `Id::new` for a global id is `Id::unique`.
- `app::prepare_context` installs the UI foundation's fonts (`ui::fonts`), so a test frame is still styled like the app's; the headless harness forces full motion, whatever the machine's animation setting.
- A scenario run starts **without the splash screen** (0008) unless `KOI_SPLASH` is set.
- `AppPaths::cache_dir` is back: the splash and the gallery use it.
- The glass material was rewritten by 0008 and no longer binds a framebuffer of its own, so this branch's "restore what was bound" fix to it had nothing left to fix.
- Both stored screenshots were looked at and re-accepted: the only differences were egui 0.37's own (the "Log out" button's corners and the size of the close glyph).
- The two lessons this feature logged are **L-0017** and **L-0018** now (0008 had taken 12–16).

**Checked after the merge:** `fmt`, `clippy -D warnings`, `cargo test` (180 tests, three runs), and `cargo run -p koi -- --scenario smoke` — passed: a real click opened the card, three screenshots, window never focused, 0 UI-thread violations, 0 errors. **Not run after the merge:** `perf-standard` (needs the saved login, the real server and a `perf` build), so the scenario runner has not driven real playback on egui 0.37; and nothing in the gallery is covered by a scenario or a headless screenshot yet.

**Lost in the merge, on purpose:** 0008 had added a GPU check to the PowerShell scripts (`Test-JellyGpuQuiet`: warn, naming the program, when something else is using the graphics card — docs/13 L-0016). The scripts are deleted and the check was not rebuilt in the app.

## Resume here 👈

Done; nothing is half-finished. For whoever builds on it:

- **Start at** [docs/14 §14.7](../docs/14-DEV-ENVIRONMENT.md) (how to run and read) and [docs/12 §12.10](../docs/12-TESTING.md) (how to write a test). The two reference module docs are `crates/app/src/ui_test.rs` and `crates/app/src/dev_scenario.rs`. The design system's own headless stage, for components without a picture, is `crates/ui/src/ui/testing.rs`.
- **Adding a screen or component?** Give every interactive widget a name (`response.widget_info`), add a headless test beside it, and a screenshot where its look matters.
- **A scenario's limits are data.** When a known hitch is fixed, lower the number in `crates/app/scenarios/perf-standard.toml` in the same change.
- **Steps today:** `wait_for`, `wait`, `segment`, `click`, `open_card`, `press_play`, `close_card`, `close_player`, `toggle_pause`, `scroll`, `resize`, `resize_sweep`, `screenshot`, `mute`, `seek` (`crates/app/src/dev_scenario/format.rs`); `KOI_DEV_PLAY=<item id>` plays one real item (features/0017).
- **Good next steps, none started:** a `type`/`key` step (the setup screen, features/0011, needs it); gallery steps; the GPU-busy check the deleted scripts had (docs/13 L-0016); the headless renderer on macOS/Linux at M4; a `kittest.toml` threshold if screenshots differ between machines; why the compositor sometimes stops pacing the window ([docs/13 L-0017](../docs/13-LESSONS-LEARNED.md)).
- **Landmine:** frame timings from a busy machine. Read `disturbed:`, the `NOT PACED` warning and the `late` vs `ours` columns before believing any number, and rerun before explaining one.
