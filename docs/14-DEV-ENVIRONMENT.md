# 14 — Development Environment & Editor / MCP Integration

How to set up a machine to build JellyRS, and how the AI assistant works with the editor (**RustRover**) and **MCP** tooling to open files, run builds, and guide the user.

## 14.1 Prerequisites

### All platforms
- **Rust toolchain** via `rustup`, **latest stable** — we ride the newest ([doc 06 §6.1](06-RUST-GUIDELINES.md)). Install from <https://rustup.rs>; keep current with `rustup update`. (Edition 2024 needs ≥ 1.85; `resolver = "3"` needs ≥ 1.84.)
- **Git.**
- **A real Jellyfin 10.11.x server** to develop and verify against — M0+ exit criteria require a live login/session ([doc 07](07-ROADMAP.md)).

### Windows (primary dev OS here) — GNU toolchain, no Visual Studio
We use the **`x86_64-pc-windows-gnu`** (MinGW) toolchain — **no Visual Studio / MSVC build tools** ([ADR-0003](decisions/0003-windows-toolchain.md)). Make it the default **toolchain *and* host**:

```
rustup default stable-x86_64-pc-windows-gnu
rustup set default-host x86_64-pc-windows-gnu
```

> **Set the default *host*, not just the default toolchain.** `rust-toolchain.toml` pins a portable `channel = "stable"` (so it resolves correctly on every OS), and a bare channel resolves against rustup's **default host triple** — which defaults to `…-msvc` even after `rustup default …-gnu`. If the host is left at MSVC, `channel = "stable"` silently selects the linker-less MSVC toolchain and every build fails with ``linker `link.exe` not found``. See [docs/13 L-0002](13-LESSONS-LEARNED.md). *(This machine: aligned to GNU on 2026-06-15.)*

- **Pure Rust links with zero external tooling** — rustup's gnu toolchain bundles the MinGW linker. *Verified 2026-06-15:* a hello-world built with **no `gcc`/`cc` on PATH**. So **M0/M1 (egui + reqwest, rustls + ring) build as-is.**
- **TLS:** use the rustls **`ring`** provider so no cmake/NASM is needed (the `aws-lc-rs` default would require them) — [doc 03 §3.5](03-TECH-STACK.md).
- **WinLibs — installed** (the full GCC/MinGW-w64 toolchain, [winlibs.com](https://winlibs.com/)) for crates that compile C and for **M2** libmpv linking (`dlltool`). Set up proactively 2026-06-15: **GCC 16.1.0, UCRT, x86_64** at `%LOCALAPPDATA%\Programs\winlibs\mingw64\bin` (on user PATH); `gcc`/`g++`/`dlltool` verified. *(A new shell/session picks up the PATH automatically; an already-open RustRover needs a restart to see it.)*
  - **CRT note:** WinLibs here is **UCRT** (the latest WinLibs release is UCRT-only); the Rust target is classic `windows-gnu` (**MSVCRT**). This is safe because **(a)** pure-Rust links via rustup's *self-contained* MSVCRT MinGW (WinLibs isn't invoked), and **(b)** libmpv loads as a **DLL via its CRT-safe C API** (CRT-agnostic — we just need `dlltool`/linker). The only residual risk is *statically* linking C (a `cc`-rs crate) compiled UCRT into the MSVCRT binary; if that ever bites, switch the Rust target to **`x86_64-pc-windows-gnullvm`** (UCRT) to match. See [ADR-0003](decisions/0003-windows-toolchain.md).
  - **RustRover link error (``cannot find -lshlwapi``)?** A build launched from the IDE can resolve a *different* `x86_64-w64-mingw32-gcc` than your shell (whatever is first on the IDE process' PATH) — an incomplete MinGW missing the Windows import libs, so the project links from the CLI but not from RustRover. Fix: pin the linker to WinLibs in a **gitignored `.cargo/config.toml`** — `[target.x86_64-pc-windows-gnu]` `linker = "…/winlibs/mingw64/bin/x86_64-w64-mingw32-gcc.exe"` (cargo reads it for every launcher). See [docs/13 L-0004](13-LESSONS-LEARNED.md).

### macOS / Linux (for cross-platform later)
- macOS: Xcode Command Line Tools (`xcode-select --install`).
- Linux: a C toolchain (`build-essential` / `gcc`) + `pkg-config`.

### M2+ only — libmpv (NOT needed for M0/M1)
Required once video work begins ([doc 05 §5.7](05-MPV-INTEGRATION.md)):
- Windows: `libmpv-2.dll` from official mpv shared/dev builds, placed beside the exe.
- macOS: `brew install mpv` for dev; bundle `libmpv.2.dylib` for release.
- Linux: `libmpv-dev` (or distro equivalent).

## 14.2 Preferred editor — RustRover (JetBrains)

**RustRover is the preferred IDE for this project** (first-class Rust analysis, integrated debugger, and an MCP/automation surface the assistant can drive).

By default the assistant should:
- **Open the file (and line) under discussion in RustRover** so the user sees exactly what's referenced or changed.
- **Run builds/tests through the editor or terminal** and surface the diagnostics.
- Treat RustRover's inspections + the compiler as the source of truth for "does it build."

*(VS Code + rust-analyzer is an acceptable fallback, but these instructions assume RustRover.)*

## 14.3 MCP integration — RustRover (JetBrains IDE)

The assistant drives the **running RustRover instance** through JetBrains' built-in MCP server (`com.intellij.mcpserver`), so it can open files, read diagnostics, and run actions in the IDE rather than editing blind.

**Server:** `rustrover`, configured in **`.mcp.json`** at the repo root. RustRover's built-in MCP server exposes a standard **MCP HTTP+SSE** endpoint, and Claude Code connects to it **directly by URL** — no helper process:
```json
{
  "mcpServers": {
    "rustrover": {
      "type": "sse",
      "url": "http://127.0.0.1:64342/sse"
    }
  }
}
```

**Prerequisites to use it:**
- RustRover is **running with this project open**, and the **MCP Server plugin/setting is enabled** (Settings → Tools → **MCP Server**).
- The port in the URL (**64342**) **matches** RustRover's MCP Server port (Settings → Tools → MCP Server) — re-check that setting if it won't connect. Verify quickly with `curl http://127.0.0.1:64342/sse` → it should stream `event: endpoint`.
- Claude Code loads MCP servers at **session start** and asks to **approve** new ones once. So `rustrover` becomes available in a **fresh session** after approval — **not** the session that just edited `.mcp.json`. Restart Claude Code after changing it.

**`.mcp.json` is gitignored** (machine-specific port). Recreate it from the snippet above.

> **⚠️ Do not use the `McpStdioRunnerKt` stdio-bridge config** (the older approach: launch the bundled JBR `java` against the `mcpserver-frontend` classpath with `IJ_MCP_SERVER_PORT`). On this machine that bridge dies at startup with `java.io.IOException: Unable to establish loopback connection` — a freshly-spawned JBR `java` can't create the loopback self-pipe its NIO selector needs (independent of the selector provider, IPv4/IPv6, and the Claude Code sandbox; security/firewall software blocking the JVM's loopback self-connection is the likely cause). The bridge then hangs "connecting" forever and no tools appear. The SSE URL above sidesteps the JVM entirely. See [docs/13 L-0003](13-LESSONS-LEARNED.md).

**Once connected, the assistant uses it to:** open files/lines in the IDE so the user follows along; read the IDE's diagnostics/inspections; run build/run/test actions; and navigate the project — mapping results back to concrete fixes (see [§14.5](#145-how-the-assistant-should-work-with-the-editor-conventions)). Exact tool names appear under the `rustrover` server once it's loaded.

## 14.4 Standard commands

From the workspace root:
```
cargo build                                  # debug build
cargo run -p jellyrs                         # run the app binary (crates/app) — once it exists
cargo test                                   # unit + integration tests, headless UI tests included
cargo clippy --all-targets --all-features -- -D warnings
cargo fmt --all
cargo run -p jellyrs -- --scenario smoke                          # drive the real app; results in target/scenario-runs/smoke/
cargo run -p jellyrs --profile perf -- --scenario perf-standard   # the performance scenario
```
For a performance question use the `perf` profile (optimized, dev tools kept), not `--release` and never the everyday build — [§14.7](#147-testing-driving-and-measuring-the-app--with-cargo-alone) says why, and covers everything about testing and looking at the UI.

## 14.5 How the assistant should work with the editor (conventions)

- **Show, don't just tell.** When explaining or changing code, open the file/line in RustRover via MCP so the user follows along.
- **Verify by building.** After a change, run `build` + `clippy` + the relevant `test` (via MCP/terminal) and report the *actual* result — never claim it compiles without checking ([Definition of Done, doc 09 §9.6](09-PROJECT-RULES.md)).
- **Surface errors verbatim.** Paste the compiler/clippy output that matters, then map it to the fix.
- **Respect the workflow.** Keep the active [`features/`](../features/) file current; if a mistake surfaces, log it in [docs/13](13-LESSONS-LEARNED.md) ([AGENTS.md](../AGENTS.md)).

## 14.6 Verifying the toolchain (run once on a new machine)

A minimal end-to-end build proves Rust **and** the native linker are present:
```
rustup show          # confirm latest stable is active
cargo new --bin _toolchain_check && cd _toolchain_check && cargo build
# success ⇒ rustc + the (MSVC/clang/gcc) linker work. Then delete the throwaway.
```
If linking fails on Windows, ensure the **gnu** toolchain is the default (`rustup default stable-x86_64-pc-windows-gnu`); for C-compiling crates / libmpv add **WinLibs** (§14.1). *This machine is verified* (2026-06-15: gnu default, hello-world links with no external tooling) — see [features/0001](../features/0001-server-connection-and-login.md) pre-flight.

---
*See also: [03 Tech Stack](03-TECH-STACK.md) (deps & TLS), [05 §5.7](05-MPV-INTEGRATION.md) (libmpv per OS), [AGENTS.md](../AGENTS.md) (workflow).*

## 14.7 Testing, driving and measuring the app — with `cargo` alone

**An agent needs nothing but `cargo` and its own file and image tools** to build JellyRS, test it, look at it and click it. There are no scripts — no shell, PowerShell or Python — and none should be added: if something is missing, it belongs in the app's dev tools or in a test, where the next agent gets it with the checkout ([ADR-0007](decisions/0007-headless-ui-tests.md), [features/0007](../features/0007-agent-test-harness.md)).

| I want to… | Command | Then read |
| --- | --- | --- |
| run every test, the headless UI ones included | `cargo test` | the test output; on a screenshot mismatch, `crates/app/tests/snapshots/<name>.new.png` and `.diff.png` |
| accept changed screenshots (after looking at them) | `cargo test -p jellyrs accept_new_snapshots -- --ignored` | — |
| see and click the real app, no server needed | `cargo run -p jellyrs -- --scenario smoke` | `target/scenario-runs/smoke/summary.txt`, then the PNGs beside it |
| measure performance | `cargo run -p jellyrs --profile perf -- --scenario perf-standard` | `target/scenario-runs/perf-standard/summary.txt` |
| try something of my own in the real app | write a scenario file (below), `cargo run -p jellyrs -- --scenario path/to/it.toml` | `target/scenario-runs/<its name>/` |

The scenario commands **exit 0 when every check passed, 1 when a step or check failed, 2 when the scenario could not be run** (bad file; window closed by hand) **and 3 when the app hung** and its watchdog ended it. `cargo run` passes that code on. Writing headless tests is [doc 12 §12.10](12-TESTING.md).

### Two builds — and which one counts

Scenarios and the profiler exist only in builds with debug assertions on (`cfg(debug_assertions)`). There are two, and which one you measure with matters:

| Build | Command | Use it for |
| --- | --- | --- |
| `dev` | `cargo build` / `cargo run` | Everyday work. Our crates unoptimized, **dependencies optimized** (`[profile.dev.package."*"] opt-level = 3`), so the UI behaves close to a release build. |
| `perf` | `cargo build --profile perf` | **Any performance question.** A release build with the dev tools kept (`target/perf/jellyrs.exe`). |

A build with unoptimized dependencies is 10–25× slower at exactly the things a UI does every frame (measured: 45–75ms to fill the grid with placeholder art and ~85ms to open a card, against 3ms and 7ms). That is why dependencies are optimized even in `dev`, and why a number from anything but `perf` is not evidence ([docs/13 L-0011](13-LESSONS-LEARNED.md)). Every scenario summary names the build it ran on, on its fifth line.

### Scenarios — the real app, driven from a file

`jellyrs --scenario <path, or the name of a file in crates/app/scenarios/>` starts the app, runs the scenario against its own window, writes the results and exits. A scenario is **data** — TOML: where the window goes, which data to show, a list of steps, and what must hold at the end:

```toml
description = "Open a card and look at it"
data = "preview"                  # built-in placeholder items, no server; "session" = saved login + real server
window.position = [-2400, 100]    # the second monitor on the dev machine
window.size = [1280, 800]
expect.errors = 0                 # the default, like expect.ui_thread_violations = 0

steps = [
  { do = "wait_for", condition = "home_loaded" },
  { do = "segment", label = "open" },            # a named stretch in the frame profile
  { do = "open_card", title = "Glasswing 3" },   # a real click on the widget with that name
  { do = "wait_for", condition = "card_open" },  # waits for the thing itself — never sleep and hope
  { do = "screenshot", name = "card" },
]
```

**`crates/app/src/dev_scenario.rs`'s module doc is the reference** — every step (`wait_for`, `wait`, `segment`, `click`, `open_card`, `press_play`, `close_card`, `close_player`, `toggle_pause`, `scroll`, `resize`, `resize_sweep`, `screenshot`, `mute`), every condition and every `expect` key. Unknown keys are errors. `crates/app/scenarios/smoke.toml` is the shortest working example.

**The results directory** (`target/scenario-runs/<name>/`, or `--out <dir>`), replaced on each run:

| File | What it is |
| --- | --- |
| `summary.txt` | Read this first, and usually only this. Verdict and exit code on line one; then the build, the window, whether anyone touched it; every step with its result and timing (a failed one says why, and what *was* on screen); the checks; the frame profile per segment; the warnings and errors logged. |
| `perf.json` | The frame profiler's full report. Starts with a `guide` block explaining every field. |
| `app.log` | This run's log lines only. |
| `<name>.png` | Each `screenshot` step — the window's real rendered frame, glass and video included. `failure.png` is taken automatically when a step fails. |

**How it clicks.** Steps name widgets, never pixels: the runner finds the widget in egui's accessibility tree and feeds a real move–press–release into egui's input (`eframe::App::raw_input_hook`), so a click goes through hit-testing like a person's. A widget is findable when it says what it is — stock egui widgets do; a custom-painted one calls `response.widget_info(…)` ([doc 12 §12.10](12-TESTING.md)). The headless tests find widgets the same way, so one name serves both.

**The rule that shapes all of it: never take keyboard/mouse focus from whoever is using the machine.** A scenario's window is created without being activated and never given focus; the cursor never moves; resizing is asked of the app itself (an egui viewport command), not done to it from outside. And while a scenario runs, the *real* mouse and keyboard are ignored by the app — so a person clicking in the test window cannot change what the scenario does. The summary's `disturbed:` line says whether anyone did; if so the steps are still valid, but treat the timings with suspicion.

| Environment variable | Effect |
| --- | --- |
| `JELLYRS_MPV_LOG=<file>` | mpv writes its own verbose log there — the way to see what mpv is doing or waiting for. |
| `JELLYRS_DEV_REFRESH_HZ=<hz>` | Override the profiler's estimate of the display's refresh rate. |
| `JELLYRS_DEV_NO_ACTIVATE=1`, `JELLYRS_DEV_WINDOW_POS=x,y` | For a run *without* a scenario: open the window unactivated, at a position. A scenario needs neither. |
| `JELLYRS_DEV_PREVIEW_SHELL=1` | For a run without a scenario: placeholder items instead of the saved session (a scenario says `data = "preview"`). |

Dev builds start **muted** and stay so unless a scenario's `mute` step says otherwise.

### The component and motion gallery (`dev_gallery`)

One page showing every shared component in every state and every motion preset (features/0008 §1). Dev builds only.

- **F2** toggles it from any screen; it needs no server and no login. F3 (the profiler) works on top of it.
- `JELLYRS_DEV_GALLERY=1` starts the app in it; `JELLYRS_DEV_GALLERY=slider` (a component's file name, or `motion`, `transitions`, `neighbours`, `stress`) also scrolls to that section — which is how to screenshot one section without a pointer.
- `JELLYRS_MOTION=full|reduced|off|system` sets the motion policy for one run (it otherwise comes from `motion` in the config file, default `system`). **A test or a scenario should always set it**: with `system`, a machine with Windows animations switched off runs with motion off.
- `JELLYRS_GLASS=0`…`1` sets how frosted the standard glass is for one run (it otherwise comes from `glass_intensity` in the config file, default `0`, clear). The gallery bar has the same control as a slider.
- `JELLYRS_GLASS_MODE=flat` draws glass flat (no shader) for one run — the baseline a measurement of the material is set against; the dev menu's "Glass off" is the same switch. `JELLYRS_GLASS_DISPERSION=0`…`1` sets how far colours part at the edge of glass for one run (otherwise `tokens::liquid::DISPERSION`; the dev menu has a slider). `JELLYRS_GLASS_CORNERS=0`…`1` sets how much glass's corners are smoothed for one run (`0` is plain circular corners; otherwise `tokens::liquid::CORNER_SMOOTHING`), also a slider in the dev menu.
- `JELLYRS_DEV_VSYNC=off` (dev-tools builds only) draws as fast as the app can instead of at the display's rate — **for a benchmark's headroom only**: "how many frames a second with this on screen" shows differences that a rate held at 144 cannot. Frames tear, the summary says `NOT PACED BY THE DISPLAY`, and "late" means nothing; read `frames / seconds` and `gpu_ms` from `perf.json`. Never judge smoothness with it. The stress benchmark and its numbers are in [docs/17 §17.10](17-LIQUID-GLASS-RESEARCH-2026-11-26.md).
- `JELLYRS_CONTROL_FONT=Geist:medium` (typeface, then weight) sets the font of button labels for one run, and `JELLYRS_TEXT=hinting=0,subpixel=0` how glyphs are fitted to pixels — the same switches the gallery's Typography page has, for screenshots and scenarios. Section names for `JELLYRS_DEV_GALLERY` now include `typography`.
- Candidate typefaces for the Typography page are read from the app's cache folder, never from the repository: `font-candidates/` (`Family-Weight.ttf`).
- `JELLYRS_GALLERY_BACKDROP=moving` (or any backdrop's name) starts the gallery on that backdrop. The moving one keeps the app drawing, which is what a benchmark of steady animation needs.
- **The splash screen** plays when the app starts and covers the window for about two seconds. A scenario run (`--scenario`) starts without it unless `JELLYRS_SPLASH` is set, so screenshots and measurements do not begin under it; for a run by hand, `JELLYRS_SPLASH=off` skips it. `JELLYRS_SPLASH=hold` keeps it loading for ever, for looking at it; **F4** in a dev build shows it, to stay, and sends it away again. A splash held that way has two sliders, bottom-left — how fast the drop turns and changes, and how fast the droplets go round; the numbers go in `tokens::splash::DROP_SPEED` and `DROPLETS_SPEED`.
- **The dev menu (F1)** holds every dev setting, remembered from one run to the next in `dev-tools.toml` in the cache folder (a scenario starts from the defaults and saves nothing): **Glass** — override the card grid's control glass, Clear ↔ Frosted; **Frame readout** — graph, text or off (F3 still cycles it), and **the readout can be dragged anywhere** — it stays there; **Art loading**, for pictures from the server: *Hold art* shows only the placeholders (each picture's `BlurHash`, blurred) and never the pictures; *Placeholders* off shows the plain grey instead, to compare; *Slow fetch* waits up to 5s before each picture is fetched; *Reload art* forgets every picture and loads them all again, to watch them arrive and fade in. It counts pictures loading, shown and failed, and placeholders. `JELLYRS_ART` sets the same for one run, a comma list: `hold`, `noblur`, `slow=<seconds>` (`JELLYRS_ART=hold`, `JELLYRS_ART=slow=2`). The dev preview's made-up items (`JELLYRS_DEV_PREVIEW_SHELL`) carry `BlurHash`'s sample hashes, so with `hold` the placeholders show without a server. Code: `dev_menu.rs` (the menu), `dev_loading.rs` (`JELLYRS_ART`).
- `JELLYRS_MOTION_SPEED=0.2` runs every animation at a fifth of its speed for one run (any positive number). With screenshots taking about half a second each, that is how a two-second animation is photographed frame by frame.
- **Measure on a quiet graphics card.** A game, a video or a second copy of the app running beside a measurement takes frames from it (docs/13 L-0016). **Nothing names the other program for you any more:** the PowerShell check that did (`Test-JellyGpuQuiet`) went with `tools/dev/` when the scenario runner replaced the scripts (features/0007), and has not been rebuilt inside the app. What a scenario's `summary.txt` does say: its late frames are split into `ours` and the rest, and many late frames that are not `ours` mean the machine was busy, not the app (see "Frame pacing" below, docs/13 L-0017). Close the game first, and rerun before believing a regression.
- **Reading the profiler for glass.** The `perf` profile builds the renderer (egui_glow) without debug assertions, as a release build does; with them it would call `glGetError` after every draw and pace the app quite differently from what ships (docs/13 L-0015). The consequence: the `glass` slice is only the time to *issue* the GL calls — the driver carries them out afterwards, on its own thread — so judge glass by UI-thread time per frame and by late frames. Judge pace with steady animation, not with the resize benchmark: resizing misses frames for its own reasons.
- `JELLYRS_GALLERY_POPUP=1` opens the sample Select's list on the first frame, so a screenshot can show an open list. Section names for `JELLYRS_DEV_GALLERY` now also include `checkbox`, `radio`, `select`, `menu`, `progress` and `badge`. `JELLYRS_GALLERY_POPUP=menu` opens the sample Menu instead. Either waits until its control has scrolled into view — a list whose control is out of sight closes at once.
- `JELLYRS_GALLERY_DIALOG=1` starts with the sample alert open, for the same reason. More section names: `search_field`, `tooltip`, `popover`, `dialog`. And `list_row`, `sidebar`, `toolbar`, `tab_bar`.
- `JELLYRS_GALLERY_SIDEBAR=1` starts with the sample tab bar open as a sidebar; `JELLYRS_GALLERY_SIDEBAR=cycle` makes it open and close on its own, for catching the change in a screenshot or measuring it; `JELLYRS_GALLERY_SIDEBAR=held` draws the bar as if it were being held, its pill lifted into a lens.
- The bar at the top of the gallery acts on the whole app — motion policy, slow motion, pause and step, which spring the card zoom uses — so set it there, press F2, and the real screens run that way.

### Frame pacing — the model

The app draws **on demand, paced to the display**: a frame is produced when something asks for one (an animation step, a video frame, input), and vsync aligns it to the display's refresh. That is the same model as `requestAnimationFrame` in a browser — while anything is moving the app runs at the display's rate (measured: 143.9–144.0fps on a 144Hz display through playback), and when nothing is, it sleeps. There is deliberately no always-on render loop.

Consequences for reading numbers:
- An idle app draws nothing at all, so a plain frames-per-second figure reads near zero. That is the app asleep, not slow.
- The number that means "is it smooth" is **`active_fps`** (frame rate over the time the app was trying to draw) together with **late frames** (an "active" frame — one the previous frame asked for immediately — whose gap exceeded 1.5 refresh intervals).
- **A late frame is only the app's fault if the app was working.** Each frame records its measured UI-thread work (`work_ms`: `App::ui` plus the paint callbacks). A late frame with more than 4ms of it (the [ADR-0006](decisions/0006-ui-thread-never-waits.md) budget) is counted as **ours**; one without spent its time in the compositor, on a GPU busy with something else, or not running at all. This machine is in use while agents test on it, and the second kind comes and goes by the minute — so a scenario's late-frame limits apply to **ours** only, and the rest are shown beside them. Many "other" late frames means *the machine was busy; rerun before concluding anything*.
- **Sometimes the display does not pace the app at all** ([docs/13 L-0017](13-LESSONS-LEARNED.md)): the same visible window was seen running at ~1,400 frames a second for several launches and at 144.0 a few minutes later. Then "late" has no meaning. The profiler detects it (a sustained rate above 400Hz), the summary says `NOT PACED BY THE DISPLAY`, and a scenario with late-frame limits fails with "cannot be judged". Rerun it.

### The frame profiler (`dev_perf`)

Records every frame: the gap to the next one, time inside `App::ui`, its total measured work, whether it was active/late, and named slices of UI-thread time (`mpv_render`, `mpv_update`, `mpv_init`, `ui_screen`, `egui_pre_paint` — egui's own tessellation and texture/glyph uploads — plus the tooling's own `scenario`, `screenshot` and `perf_dump`), and how many bytes of new texture were handed to egui that frame. Its module doc is the reference; in short:

- **On screen** (top right; **F3** cycles graph → text → off; hidden during a scenario unless it says `dev_overlays = true`): frame rate while drawing or "idle", late frames and the worst gap in the last 5s, video frame rate and render cost, and a strip chart of recent frames.
- **In `jellyrs.log`**: an `fps` line every half second while drawing, and a `jank: late frame` warning for a hitch, naming the slices that frame spent its time in.
- **As a report**: every scenario ends by writing `perf.json` (overall and per-segment statistics — segments are the scenario's `segment` steps — and the 40 worst frames with their slices) and printing the per-segment table in `summary.txt`.

To attribute time in code that isn't covered yet, wrap it: `let _s = crate::dev_perf::scope("name");` (behind `#[cfg(debug_assertions)]` outside the dev modules).

### One command: the standard performance scenario

```
cargo run -p jellyrs --profile perf -- --scenario perf-standard
```

Walks startup → idle grid → resizing the grid → opening a card (its art, and its trailer playing in the card) → the zoom into fullscreen playback → steady playback → resizing while playing → resizing while paused → closing and reopening the player three times, each as its own segment (`crates/app/scenarios/perf-standard.toml`; about 70 seconds). It needs the saved login and its title in the server's "Recently Added".

It **fails** on any UI-thread rule violation ([ADR-0006](decisions/0006-ui-thread-never-waits.md)), any error-level log line, a step that cannot be carried out, or more late frames *of the app's own doing* in a segment than that segment's limit. The limits in the file are not targets: each is what the app does today plus headroom, so a regression fails while the known hitches below do not. When you fix one, lower its limit in the same change.

The resize segments resize the window on **every frame**. That is harder on the app than the `SetWindowPos` loop of the script this replaced (which managed a third as many steps a second during playback), so their on-time figures are not comparable with numbers recorded before 2026-11-23.

### Working a lag report (for a person or an agent)

1. **Reproduce it in numbers first**, on unchanged code: run the standard scenario, or a copy of it with the reported situation as its own `segment`. No reproduction, no fix.
2. Find the segment with late frames of the app's own (`ours`); read `worst frames` for it. The slices say where the UI thread was. Nothing covering the work ⇒ add a `scope` around the suspect and rerun.
3. Before building around a slow call, **read that library's documentation for it** ([docs/13 L-0009](13-LESSONS-LEARNED.md) is what happens otherwise).
4. Change one thing; rerun the same scenario; compare segment by segment. Say what "fixed" should look like beforehand — `active_fps` at the display rate and `ours` at 0 in the affected segment — not "better".
5. Measure with the `perf` build, and mind the tool's own footprint: a screenshot's GL readback is a few milliseconds on the UI thread (the `screenshot` slice; such frames are listed under `tool` and never counted).
6. **Check the run was a fair one** before explaining an anomaly: `disturbed: no`, no `NOT PACED` warning, and few late frames outside `ours`. If the machine was busy, rerun — two runs that agree are worth more than one that is explained.

**Known hitches as of 2026-11-23** (`perf` build, `perf-standard`, four passing runs; none fixed — each is a limit in the scenario file, to be lowered when it is):
- **~125–135ms `mpv_init`, once, at startup** (before the first segment, so not held against a limit). 294–355ms when the machine was busy.
- **The first frame of every newly loaded stream is late**: one `mpv_render` of 19–35ms — on the zoom into fullscreen, on every reopen, and once more just after the player closes.
- **Resizing during playback**: with the window resized on every frame, 97.5–99.0% of frames were on time (11–28 late of ~1,150; 2–10 of those the app's own — `mpv_render` of ~28–30ms at a size it has not rendered at before). On a busy machine the same segment ran 76–94% on time, nearly all of the difference outside the app's code.
- **Opening a card**: once in four runs, 15ms in `egui_pre_paint` as the card's large art was uploaded (a single image over the 1MB-a-frame share cannot be split).
- **The trailer preview is not measured by these runs.** In three of them `yt-dlp` could not resolve either of the title's trailers (its JavaScript-challenge step failed). In two it did — and `card-open.png`, taken two seconds later, still shows the backdrop with no video in the card: consistent with the open bug "the first trailer load after launch never shows" ([features/0006](../features/0006-ui-reset-and-card-grid.md) "Round 7"), which was not investigated here. So "open-card" is the cost of opening a card *without* a trailer playing in it.

Steady playback itself: 144.0fps, and no late frame of the app's own in 10 seconds, in all four runs (0, 0, 0 and 3 late in all).

Fixed earlier, and still fixed: the 210–235ms freezes on close/reopen ([docs/13 L-0010](13-LESSONS-LEARNED.md)); worst frame there now 25–45ms, and never of the app's own doing beyond the first-frame render above. Found to be debug-build artifacts, not real: "image uploads stall for 45–75ms" and "opening a card takes 85ms" ([L-0011](13-LESSONS-LEARNED.md)).

## 14.8 Worktrees and the shared build directory

Several agents work on this repo at once, each in its own git worktree (under `.claude/worktrees/`). Two things make a fresh worktree usable with no setup and without rebuilding the world:

**1. `.cargo/config.toml` is inherited.** Cargo reads `.cargo/config.toml` from the current folder *and every parent folder*, so a worktree under `.claude/worktrees/` picks up the main checkout's (gitignored, machine-specific) file by itself: the linker pin, the libmpv link path, and the setting below. Nothing needs copying. A worktree created somewhere else on disk does not get this.

**2. One shared build directory.** That file sets

```toml
[build]
build-dir = "C:/Users/Gebruiker/Projects/JellyRS/target/shared-build"
```

Cargo's `build-dir` holds *intermediate* artifacts — compiled dependencies, incremental data — separately from the *final* ones (the exe), which still go to each checkout's own `target/`. With every checkout pointing at the same build directory, the ~400 dependency crates are compiled once per profile for the whole machine, and a fresh worktree compiles only our own two crates. Measured (cargo 1.96, `dev` profile): a full build 2m50s; the first build in a new worktree 33s, compiling `api` and `jellyrs` only; rebuilding in either checkout afterwards compiles nothing — they do not invalidate each other.

**libmpv comes along too.** `vendor/mpv/` is gitignored, so worktrees have none. `crates/app/build.rs` finds the main checkout's through the worktree's `.git` file (or `JELLYRS_MPV_DIR`), adds it to the link path, and copies `libmpv-2.dll` both next to the worktree's own exe and onto cargo's library path for `cargo run`/`cargo test`.

Things to know:
- **Cargo does not document sharing a build directory between checkouts**; the layout is described as internal and subject to change. It works on 1.96 as measured above, and on 1.100. If a toolchain update breaks it, delete the `build-dir` line — everything falls back to per-checkout builds. (Cargo's documented tool for this is `sccache`; not installed here, and it would not share proc-macro crates.)
- Two builds running at the same moment from different worktrees are expected to queue on the directory's lock rather than run in parallel. Not measured.
- `cargo clean` in any checkout may empty the shared directory for all of them; the next build anywhere is a full one.
- On a new machine: create `.cargo/config.toml` in the main checkout with the linker pin ([§14.1](#141-prerequisites)), the `-L` to `vendor/mpv`, and this `[build]` section with that machine's own absolute path.
