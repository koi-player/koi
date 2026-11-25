# ADR-0007 — The agent test harness: kittest on a glow renderer, and scenarios inside the app

- **Status:** Accepted
- **Date:** 2026-11-23
- **Deciders:** Project owner (the requirement: agents build, test, view and click the app with no external tooling), via the AI agent that built [features/0007](../../features/0007-agent-test-harness.md)
- **Related:** [12 Testing §12.10](../12-TESTING.md), [14 Dev Environment §14.7](../14-DEV-ENVIRONMENT.md), [03 Tech Stack §3.2, §3.8](../03-TECH-STACK.md), [ADR-0005](0005-liquid-glass-unsafe-scope.md), [ADR-0006](0006-ui-thread-never-waits.md)

## Context

JellyRS is meant to be built by AI agents. Until now an agent could compile it and run unit tests, but to *see* the UI or *click* it, it needed two PowerShell scripts (`tools/dev/`) that launched the app, appended JSON commands to a file the app tailed, resized the window with `SetWindowPos`, and parsed the log afterwards. Three things were wrong with that:

- It was external tooling — a shell, Win32 P/Invoke, a second language — that every agent had to have, trust and understand. The owner's requirement is the opposite: **an agent runs a `cargo` command and reads the result with its own file and image tools.** Shell, PowerShell and Python scripts all count as external. A scenario file in the app's own data format does not.
- The commands did not click anything. They changed application state directly (`open_card` set the selected card), because an earlier attempt at synthetic input had not worked. So the path a real click takes — hit-testing, hover, the widget's own `clicked()` — was never exercised.
- Nothing could be tested without a window on screen, a logged-in session and a real server.

Two questions had to be answered before building (the spikes in features/0007): whether `egui_kittest` fits egui 0.34.3 with the glow backend, and whether synthetic input can really click widgets in a window that does not have focus.

## Decision

**Two tiers, both driven only through `cargo`.**

**1. Headless tests: `egui_kittest` for finding and driving widgets, our own `egui_glow` renderer for screenshots.**
`egui_kittest` (the release that matches our egui: 0.34.3 when this was written, 0.37.0 since the merge with features/0008) runs an `egui::Context` with no window, finds widgets through the accessibility tree and feeds input in as ordinary events. That part is renderer-agnostic and is used as is, with its `snapshot` feature for image comparison.
Its only built-in renderer is wgpu. It is **not** used: we render with `egui_glow::Painter` — the app's own painter — into an offscreen framebuffer, on a GL context owned by one hidden, never-shown window (`crates/app/src/ui_test/gl.rs`).
Tests live in the binary crate as unit tests (`#[cfg(test)]`), so they see private screens and state.

**2. Scenarios: a runner inside the app (`dev_scenario`, dev-tools builds only).**
`jellyrs --scenario <file>` runs a TOML scenario against the app's real window and exits with a pass/fail code, leaving `summary.txt`, `perf.json`, `app.log` and screenshots in one directory. It replaces the command file and both scripts.
Its clicks are **real egui input**, injected in `eframe::App::raw_input_hook` — which runs before egui processes the frame's input, the one place where injected events go through hit-testing like any others — and aimed at widgets found **by name** in the accessibility tree, the same way the headless tier finds them. While a scenario runs, input from the real mouse and keyboard is dropped in the same hook.
Resizing is an egui viewport command. Nothing involves the OS: no focus, no cursor movement, no window messages from outside.

**One naming rule ties the tiers together:** a widget is findable when it says what it is. Stock egui widgets do; a custom-painted one calls `response.widget_info(|| WidgetInfo::labeled(…))`. That one call serves the headless tests, the scenario runner and a screen reader.

**The exception this makes to "unsafe only in `player`"** ([AGENTS.md §4](../../AGENTS.md), extended once before by [ADR-0005](0005-liquid-glass-unsafe-scope.md)): three `unsafe` blocks in `ui_test/gl.rs` create the GL context and load its symbols (glutin's API is unsafe there), and three make plain GL calls. Test-only code, never compiled into the app; each has a `// SAFETY:` comment.

## Alternatives considered

- **kittest's wgpu renderer.** Rejected on two counts. *Cost:* measured on this workspace for the Windows target, the app compiles 212 crates; kittest with `snapshot` adds 15; `wgpu` adds 42 more, including `wgpu-core`, `wgpu-hal`, `naga` and the `windows` crate — against a project rule to minimise dependencies, for a backend the app does not ship. *Fidelity:* a paint callback holding an `egui_glow::CallbackFn` is skipped by any other renderer, and the glass material and the video surface are exactly that. A wgpu screenshot of the detail card would silently have no glass in it — for an app whose look is that material. What wgpu would have bought is needing no window at all and running on a GPU-less machine through a software adapter.
- **A CPU renderer.** Deterministic to the bit and needs no GPU, but has the same blind spot (no GL callbacks) and is one more dependency.
- **Our own image comparison instead of kittest's `snapshot` feature** (which brings `dify`, and through it `rayon`, `colored` and `getopts`, plus `open` and `tempfile`). Considered, to save ~12 small dev-only crates. Kept kittest's: it is the documented path, the diff images are good, and the next agent will find it in kittest's own docs. Its one shell-shaped habit — `UPDATE_SNAPSHOTS=1` — is replaced by an ignored test that promotes `*.new.png` files.
- **Splitting `app` into a library and a thin binary** so integration tests could reach the screens. Not needed: unit tests inside the binary crate reach everything, and the dev-dependencies are available to them. Revisit when the `ui` crate is split out at M2.
- **Keeping the command file beside the scenario runner**, for ad-hoc poking. Rejected: two ways to drive the app is one too many, the command file needs something outside the app to write to it, and an ad-hoc exploration written as a five-line scenario is repeatable where a sequence of appended lines is not.
- **Synthetic OS input (`SendInput`, `PostMessage`).** Rejected, as before: it needs the window focused or fights the foreground lock, and taking focus from the person at the machine is forbidden.

## Consequences

- **Positive:** `cargo test` renders and clicks real screens in a third of a second with no window, server or login; one `cargo run … --scenario` command exercises the real app and answers with an exit code and a directory an agent can read cold. Clicks go through the same code a person's do. A person clicking in the test window can no longer change what a scenario does, and the summary says whether anyone did. The dev tools' PowerShell is gone. Custom widgets gained accessible names.
- **Negative / costs:** 15 dev-only crates. The screenshot tests need a GPU with OpenGL (any developer machine; a CI runner without one would need Mesa) and are wired up for Windows only so far — winit's "event loop on any thread" switch is per platform. GPU rendering is not bit-identical across drivers: stored screenshots are compared with kittest's default tolerance, and a different machine may need its own accepted set or a looser threshold (`kittest.toml`). A hidden window exists in the test process. The scenario runner and its accessibility-tree capture run on the UI thread (they poll, and never wait — ADR-0006); their cost is the profiler's `scenario` slice, and the tree is only built while a step is looking for a widget.
- **Not covered:** typing in a scenario (the headless tier types; no scenario has needed to yet). A widget that does not name itself is invisible to both tiers — by design, but it means new custom widgets must be labelled to be testable. Frame-timing figures depend on the display pacing the app; the runner detects when it is not and refuses to judge, rather than fixing it ([docs/13 L-0017](../13-LESSONS-LEARNED.md)).
- **Follow-ups:** the component gallery ([features/0008](../../features/)) is tested through tier one page by page, and through a scenario for what needs the live window; the motion system's "off" policy will make animated components deterministic in screenshots. Wire the headless renderer up for macOS/Linux with cross-platform packaging (M4).
