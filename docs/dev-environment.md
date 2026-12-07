# Dev environment

Read this to set up a machine, build and run Koi, work in a worktree, or drive and measure the app. Everything is done with `cargo`: there are no scripts, and none should be added. If something is missing, it belongs in the app's dev tools or a test, where the next agent gets it with the checkout.

## Setup

Install **Rust** (`rustup`) and **Git**, then, in the checkout:

```
cargo run -p xtask -- setup
```

It gets and checks the rest, and says how to install whatever is missing (`xtask/src/main.rs`):

| | What it does |
| --- | --- |
| **Windows** | Downloads the pinned libmpv build (the one releases ship) into `vendor/mpv/<arch>/`, checked against its SHA-256. Checks for MinGW's `gcc` (for `ring`'s C code) and `windres` (the app's icon); if missing: `winget install --id BrechtSanders.WinLibs.POSIX.UCRT -e`. Checks that Rust's default host is the GNU toolchain. |
| **Linux** | Checks for libmpv through `pkg-config` and a C compiler; if missing: `sudo apt install libmpv-dev pkg-config build-essential` (Fedora: `mpv-libs-devel pkgconf`). |
| **macOS** | The same; if missing: `brew install mpv pkg-config`, `xcode-select --install`. |

Then `cargo run -p koi` builds and starts Koi. CI uses the same command, so developers and releases use the same libmpv. Linux and macOS compile in CI but aren't shipped.

- **After changing dependencies**, run `cargo run -p xtask -- licenses`. It rewrites the shipped crates and their licences in `crates/app/assets/third-party.tsv` (Settings → About → Acknowledgements) and `packaging/windows/THIRD-PARTY-NOTICES.txt`.
- **The toolchain** is pinned in `rust-toolchain.toml`; `rustup` installs it on the first build.
- **A Jellyfin server** to develop against: 12.x is in use; 10.11 is kept working where it is cheap. Most UI work needs none: preview data (`KOI_DEV_PREVIEW_SHELL=1`, or a scenario with `data = "preview"`) stands in for it.
- **Where libmpv is found** (`crates/player/build.rs`): on Windows `KOI_MPV_DIR`, else `vendor/mpv/<arch>/`, else the main checkout's from a worktree; on Linux and macOS `pkg-config`. `crates/app/build.rs` copies the DLL next to the program, and cargo finds it for tests. Nothing goes on `PATH`.

### Windows: GNU toolchain, no Visual Studio

```
rustup set default-host x86_64-pc-windows-gnu
```

**Set the default host, not just the default toolchain.** `rust-toolchain.toml` names only a version, and a bare version resolves against rustup's default host, which stays `…-msvc` even after `rustup default …-gnu`. Left at MSVC, every build fails with ``linker `link.exe` not found``.

WinLibs is UCRT while the Rust target is classic `windows-gnu` (MSVCRT). That's safe because libmpv is loaded as a DLL through its C API. If statically linking UCRT-compiled C ever bites, move to `x86_64-pc-windows-gnullvm`.

### `.cargo/config.toml` (gitignored, per machine)

```toml
[target.x86_64-pc-windows-gnu]
# Pin the linker to WinLibs, for an IDE that starts builds with a PATH holding
# an incomplete MinGW ("cannot find -lshlwapi").
linker = "C:/Users/<you>/AppData/Local/Programs/winlibs/mingw64/bin/x86_64-w64-mingw32-gcc.exe"

[build]
# One build directory for this checkout and all its worktrees (see Worktrees).
build-dir = "C:/<checkout>/target/shared-build"
```

The shared build directory grows, because cargo never deletes a build it no longer needs and every worktree, branch and feature set leaves its own copy of our crates (~100 GB in five days). `cargo run -p xtask -- clean` (`xtask/src/clean.rs`) keeps the 8 newest builds of each crate and removes the `target/` of any worktree not built in 7 days; a folder in use is skipped until next time. A SessionStart hook in `.claude/settings.json` runs it in the background; run it by hand if the disk fills between sessions. `cargo clean` still empties the whole folder.

### Where Koi keeps its data

Installed: settings and accounts in `%APPDATA%\Koi\config\` (macOS `~/Library/Application Support/Koi/`, Linux `~/.config/koi/`); logs and the splash's posters in `%LOCALAPPDATA%\Koi\cache\` (`~/Library/Caches/Koi/`, `~/.cache/koi/`); a second window's under `windows\N\`. **Portable** (a file named `portable` beside `koi.exe`): `data\config\` and `data\cache\` beside the program. Sign-in tokens are in the system's credential store under the service `Koi`. Pictures are cached in memory only.

**Dev builds are kept apart.** Only CI sets `KOI_OFFICIAL`. Any other build is **Koi Dev**: its own folders (`Koi Dev`, `Koi-Dev`, `koidev`), sign-ins under `Koi Dev/<build name>`, "Koi Dev" in the title, and no update check. So trying something never touches the installed Koi (`config::OFFICIAL`, `config::APP_NAME`).

**A dev build runs on a copy of the installed Koi's settings.** The first time a build name starts, it copies the installed Koi's `config.toml` and `accounts.toml` into `%APPDATA%\Koi Dev\<build name>\` and runs on that: real accounts and choices, migrations included, while the installed files are only read. Each build name has its own copy, kept from then on, so what a dev build changes is still there at its next start; Reset Koi in that build empties it, and the next start copies again (`config/src/paths/live_copy.rs`). Each copy signs in as a device of its own (`Koi Dev\<build name>\device-id`) and keeps its sign-ins in the credential store under `Koi Dev/<build name>` (`config::credential_service`), because Jellyfin ends a device's other sign-ins when it signs in again: builds sharing a device would keep signing each other out. Each account signs in once per build name, the first time that build sees it. A scenario, a portable build and a machine with no installed Koi use `Koi Dev`'s own folders (`AppPaths::discover_live_copy`).

**Each build name logs on its own:** `%LOCALAPPDATA%\Koi Dev\cache\builds\<build name>\logs\koi.log` (`AppPaths::with_build_logs`), a second window's under `windows\N\`. A portable dev build keeps its log in its own `data` folder.

**A dev build reports nothing it plays.** It sends the server no start, progress or stop and marks nothing watched at the end (`playstate::REPORTS`), because it signs in to real accounts and would move their resume points and Continue watching. Watch together, which learns from those reports who is still watching, can't be tried fully in a dev build. There is no setting for it.

## Editor

RustRover is preferred; VS Code with rust-analyzer works. The assistant drives RustRover through its MCP server, configured in `.mcp.json` at the repo root (gitignored, because the port is per machine):

```json
{ "mcpServers": { "rustrover": { "type": "sse", "url": "http://127.0.0.1:64342/sse" } } }
```

RustRover must be running with the project open and Settings → Tools → **MCP Server** on, at the same port (`curl http://127.0.0.1:64342/sse` streams `event: endpoint`). Use the SSE URL, not the `McpStdioRunnerKt` stdio bridge: on this machine the bridge fails with `Unable to establish loopback connection` and hangs. A changed `.mcp.json` takes effect in the next session.

## Building and running

```
cargo check                                  # while iterating — usually all you need
cargo run -p koi                             # run the app (dev build, dev tools included)
cargo build --profile perf                   # optimized, dev tools kept: target/perf/koi.exe
cargo build --release -p koi                 # what ships: no dev tools
```

Before a merge (CI runs the same on Windows):

```
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test
```

| Build | Use it for |
| --- | --- |
| `dev` | Everyday work. Our crates unoptimized, **dependencies optimized** (`[profile.dev.package."*"] opt-level = 3`): unoptimized egui is 10–25× slower at exactly what a UI does every frame. Dev tools included. |
| `perf` | **Any performance question.** Release with debug assertions on, so the dev tools stay. A number from any other build is not evidence. |
| `release` | What ships. No dev tools, no scenarios. |

In `dev` and `perf`, `egui_glow` is built without debug assertions, as in release. With them it calls `glGetError` after every draw, making the driver catch up each time and pacing the app differently from what ships.

### Dev tools in a running dev build

Behind `cfg(debug_assertions)`: in `dev` and `perf`, never in `release`.

| Key | What it does | Code |
| --- | --- | --- |
| **F1** | **The dev menu**: every dev setting, remembered in `dev-tools.toml` in the cache folder (a scenario starts from defaults and saves nothing). *Glass*: off (flat, to see what the shader costs), colour fringes and corner smoothing. *Art loading*: hold art (placeholders only), placeholders on/off, slow fetch, reload art, with counts; a picture memory readout (what the artwork holds on the graphics card against what is kept before the longest undrawn are let go, `dev_memory.rs`). *Frame readout*: what it shows; drag it anywhere. | `dev_menu.rs` |
| **F2** | **The gallery**: every shared component in every state and every motion preset; no server needed. Its bar acts on the whole app (motion policy, slow motion, pause and step, glass), so set it there and press F2 again to see real screens that way. | `dev_gallery.rs` |
| **F3** | **The frame readout**: graph → text → off. | `dev_perf.rs` |
| **F4** | Shows the splash screen, to stay, and sends it away again. | `app.rs`, `splash.rs` |

Dev builds start **muted**. A build CI didn't make checks for updates only with `KOI_UPDATE=check`.

**Name your build.** Each checkout names its builds in `.env.worktree` in its root (`KOI_BUILD_NAME=Toolbar redesign`; `KEY=value` lines, `#` for comments). Every development build shows "Development build: <name> · <version>" in its bottom-left corner (`dev_tag.rs`), so builds from different branches can be told apart; unset, it says "unnamed". A dev build reads the file when it starts, from the first folder above its program that has one, not when it is compiled: every worktree shares the build script's last run, so a name read there would be another checkout's. The file is never committed; `.env.worktree.example` is. A Claude session's start-up hook (`.claude/hooks/worktree-env.sh`) copies the example in and asks for a name while it is empty. Official builds and tests never draw the tag.

## Driving the app

| I want to… | Command | Then read |
| --- | --- | --- |
| run every test, the headless UI ones included | `cargo test` | on a screenshot mismatch, `crates/app/tests/snapshots/<name>.new.png` and `.diff.png` |
| accept changed screenshots (after looking at them) | `cargo test -p koi accept_new_snapshots -- --ignored` | — |
| see and click the real app, no server needed | `cargo run -p koi -- --scenario smoke` | `target/scenario-runs/smoke/summary.txt`, then the PNGs |
| measure performance | `cargo run -p koi --profile perf -- --scenario perf-standard` | `target/scenario-runs/perf-standard/summary.txt` |
| try something of my own in the real app | write a scenario file, `cargo run -p koi -- --scenario path/to/it.toml` | `target/scenario-runs/<its name>/` |

Scenario runs **exit 0 when every check passed, 1 when a step or check failed, 2 when it couldn't run** (bad file, window closed by hand) **and 3 when the app hung** and its watchdog ended it. Writing headless tests is in [testing](testing.md).

**On a new machine:** `rustup show` (the pinned toolchain, host `x86_64-pc-windows-gnu`), `cargo check`, then the `smoke` scenario. If linking fails, check the default host, the linker pin and `vendor/mpv`.

### Scenarios

`koi --scenario <path, or a file name in crates/app/scenarios/>` starts the app, runs the scenario against its own window, writes the results and exits. A scenario is TOML: where the window goes, which data, the steps, and what must hold at the end:

```toml
description = "Open a card and look at it"
data = "preview"                  # placeholder items, no server; "session" = saved login + real server
window.position = [-2400, 100]    # the second monitor on the dev machine
window.size = [1280, 800]
expect.errors = 0                 # the default, like expect.ui_thread_violations = 0

steps = [
  { do = "wait_for", condition = "home_loaded" },
  { do = "segment", label = "open" },            # a named stretch in the frame profile
  { do = "open_card", title = "Glasswing 3" },   # a real click on the widget with that name
  { do = "wait_for", condition = "card_open" },  # wait for the thing itself, never sleep and hope
  { do = "screenshot", name = "card" },
]
```

**`crates/app/src/dev_scenario.rs`'s module doc is the reference** for every step, condition and `expect` key. Unknown keys are errors. `crates/app/scenarios/smoke.toml` is the shortest example.

**Results** (`target/scenario-runs/<name>/`, or `--out <dir>`), replaced each run:

| File | What it is |
| --- | --- |
| `summary.txt` | Read this first, usually only this. Verdict and exit code on line one; the build (line five), the window, whether anyone touched it; every step with result and timing (a failed one says why and what *was* on screen); the checks; the frame profile per segment; warnings and errors logged. |
| `perf.json` | The frame profiler's full report, starting with a `guide` block for every field. |
| `app.log` | This run's log lines. |
| `<name>.png` | Each `screenshot` step: the real rendered frame, glass and video included. `failure.png` when a step fails. |

**How it clicks.** Steps name widgets, never pixels. The runner finds the widget in egui's accessibility tree and feeds a real move, press and release into egui's input (`raw_input_hook`), so it goes through hit-testing like a person's click. That's why every interactive widget names itself (`response.widget_info(…)`); the headless tests find widgets the same way.

**It never takes focus from whoever is using the machine.** The window opens unactivated; the cursor never moves; resizing is asked of the app itself. The real mouse and keyboard are ignored while a scenario runs. The summary's `disturbed:` line says whether anyone touched the window; if so, the steps are valid but distrust the timings.

### Environment variables

| Variable | Effect |
| --- | --- |
| `KOI_MPV_LOG=<file>` | mpv's own verbose log, to see what mpv is doing or waiting for. |
| `KOI_DEV_REFRESH_HZ=<hz>` | Override the profiler's estimate of the display's rate. |
| `KOI_DEV_NO_ACTIVATE=1`, `KOI_DEV_WINDOW_POS=x,y` | Without a scenario: open unactivated, at a position. |
| `KOI_DEV_PREVIEW_SHELL=1` | Without a scenario: placeholder items instead of the saved session. |
| `KOI_DEV_PLAY=<item id>` | Plays that item once Home has loaded. |
| `KOI_MPV_DIR=<dir>` | At build time: where `libmpv-2.dll` and `libmpv.a` are. |
| `KOI_OFFICIAL` (compile time) | CI only: makes the build Koi rather than Koi Dev. |
| `KOI_UPDATE=off` / `check`, `KOI_UPDATE_API` | The update check off, or on for a dev build; another API to try the flow. |
| `KOI_MOTION=full\|reduced\|off\|system` | Motion policy for one run. **A test or scenario should always set it**: with `system`, a machine with Windows animations off runs with no motion. |
| `KOI_MOTION_SPEED=0.2` | Every animation at that fraction of its speed, to photograph one frame by frame. |
| `KOI_GLASS=0`…`1` | The user's glass setting for one run. |
| `KOI_GLASS_MODE=flat` | Glass drawn flat (no shader), the baseline for measuring the material. `KOI_GLASS_DISPERSION`, `KOI_GLASS_CORNERS` (`0`…`1`): colour fringes and corner smoothing. |
| `KOI_APPEARANCE=light\|dark` | The whole app in that mode, whatever the config says. |
| `KOI_DEV_VSYNC=off` | Draw unpaced, **for a benchmark's headroom only**: read `frames / seconds` and `gpu_ms`; "late" means nothing, so never judge smoothness with it. |
| `KOI_DEV_GALLERY=1` or `=<section>` | Start in the gallery, scrolled to a section (a component's file name, or `motion`, `transitions`, `neighbours`, `stress`, `typography`). |
| `KOI_GALLERY_POPUP=1\|menu`, `KOI_GALLERY_DIALOG=1`, `KOI_GALLERY_SIDEBAR=1\|cycle\|held`, `KOI_GALLERY_BACKDROP=<name>` | Start the gallery with a list, menu, alert or sidebar open, or on a backdrop (`moving` keeps it drawing, for steady-animation benchmarks). |
| `KOI_CONTROL_FONT=Geist:medium`, `KOI_TEXT=hinting=0,subpixel=0` | Button font and glyph fitting, as on the gallery's Typography page. Candidate typefaces come from `font-candidates/` in the cache folder, never the repo. |
| `KOI_SPLASH=off\|hold` | Skip the splash, or hold it (with sliders for `tokens::splash` speeds). A scenario starts without it unless this is set. |
| `KOI_ART=hold,noblur,slow=<s>` | The dev menu's *Art loading* switches for one run. |

## Measuring performance

### Frame pacing

The app draws **on demand, paced to the display**: a frame happens when something asks for one (an animation, a video frame, input), and vsync aligns it, like `requestAnimationFrame`. While anything moves it runs at the display's rate; when nothing does, it sleeps.

- An idle app draws nothing, so plain FPS reads near zero. That is sleep, not slowness.
- "Is it smooth" is **`active_fps`** (rate over the time it was trying to draw) with **late frames** (an active frame whose gap exceeded 1.5 refresh intervals).
- **A late frame is the app's fault only if the app was working.** A late frame with more than 4 ms of UI-thread work (`work_ms`) counts as **ours**; the others were spent in the compositor or on a busy GPU. Scenario limits apply to **ours**; many other late frames mean the machine was busy, so rerun.
- **Sometimes the display doesn't pace the app at all** (seen at ~1,400 fps one launch, 144 the next). The profiler detects a sustained rate above 400 Hz, the summary says `NOT PACED BY THE DISPLAY`, and late-frame limits report "cannot be judged". Rerun.
- **Measure on a quiet graphics card.** A game or video beside the run takes frames from it, and nothing in the app names the other program.

### The frame profiler (`dev_perf`)

It records each frame's gap, its time in `App::ui`, its total work, whether it was active or late, and named slices of UI-thread time (`mpv_render`, `mpv_update`, `mpv_init`, `ui_screen`, `egui_pre_paint`, and the tooling's own `scenario`, `screenshot`, `perf_dump`), plus texture bytes uploaded. Its module doc is the reference.

- **On screen** (F3; hidden in a scenario unless `dev_overlays = true`): rate or "idle", late frames and the worst gap in the last 5 s, video rate and render cost, a strip chart.
- **In `koi.log`**: a `jank: late frame` warning naming the slices (rate-limited); with `RUST_LOG=koi::dev_perf=debug`, an `fps` line every half second. Each run starts a fresh `koi.log`; the run before is `koi.previous.log`. Every failed request is a `request failed` line with path, status and the start of the answer.
- **As a report**: every scenario writes `perf.json` and the per-segment table in `summary.txt`.
- **The `glass` slice is only the time to issue the GL calls.** The driver does the work later on its own thread, so judge glass by UI-thread time and late frames during steady animation, not during resizing.

To attribute time in uncovered code: `let _s = crate::dev_perf::scope("name");` in the app (behind `#[cfg(debug_assertions)]` outside dev modules), `let _s = koi_perf::scope("name");` in `koi-ui` or `koi-player`.

### The standard performance scenario

```
cargo run -p koi --profile perf -- --scenario perf-standard
```

It walks startup, the idle grid, resizing, opening a card, the zoom into full-screen playback, steady playback, resizing while playing and paused, and closing and reopening the player three times, each as its own segment (about 70 s). It needs the saved login and its title in the server's Recently Added.

It **fails** on any UI-thread violation, any error log line, a step that can't be carried out, or more late frames of our own in a segment than that segment's limit. The limits in `crates/app/scenarios/perf-standard.toml` are today's behaviour plus headroom, not targets. When you fix a hitch, lower its limit in the same change.

### Working a lag report

1. **Reproduce it in numbers first**, on unchanged code: the standard scenario, or a copy with the situation as its own `segment`. No reproduction, no fix.
2. Find the segment with late frames of our own; read its `worst frames`. The slices say where the UI thread was. If nothing covers the work, add a `scope` and rerun.
3. Before building around a slow call, **read that library's documentation for it.** mpv's `render()` once looked slow and was in fact waiting, as its docs say.
4. Change one thing; rerun; compare segment by segment. Say beforehand what fixed looks like (`active_fps` at the display's rate, `ours` at 0), not "better".
5. Use the `perf` build, and mind the tool's own footprint: a screenshot's readback costs a few ms (`screenshot` slice, listed under `tool`, never counted).
6. **Check the run was fair**: `disturbed: no`, no `NOT PACED`, few late frames outside `ours`. Two runs that agree beat one that is explained.

## Worktrees and the shared build directory

Several agents work at once, each in its own git worktree under `.claude/worktrees/`. A fresh worktree needs no setup:

- **`.cargo/config.toml` is inherited.** Cargo reads it from every parent folder, so a worktree under `.claude/worktrees/` uses the main checkout's: the linker pin, the libmpv path and the shared build directory. A worktree elsewhere on disk doesn't get this.
- **One shared build directory.** `build-dir` holds intermediate artifacts (compiled dependencies, incremental data); each checkout's own `target/` holds only its final programs, so two sessions never overwrite each other's `koi.exe`. The ~400 dependency crates compile once per profile for the whole machine, and a new worktree compiles only our own crates. `libmpv-2.dll` is hard-linked into each build folder. A worktree's `target/` can be deleted any time. The `dev` profile builds dependencies without debug info, which was most of every build (a clean `koi` build with tests: 3.4 → 2.1 GB); our own crates keep it, for the debugger.
- **libmpv comes along.** `vendor/mpv/` is gitignored, so worktrees have none: `crates/player/build.rs` finds the main checkout's through the worktree's `.git` file, and `crates/app/build.rs` copies the DLL next to the worktree's exe and onto cargo's library path for `cargo run` and tests.
- **Build scripts in a shared build directory.** Cargo shares one compiled build script and one record of its last run across worktrees. So a build script reads the checkout's path from `CARGO_MANIFEST_DIR` at run time, never `env!("CARGO_MANIFEST_DIR")` (that names the worktree that compiled it). It watches (`rerun-if-changed`) what it puts in a worktree, and never a path that may be missing: a missing path counts as changed on every build.
- **If a worktree's build fails on items its own source plainly has**, another checkout's crate was linked from the shared folder: set `CARGO_BUILD_BUILD_DIR` and `CARGO_TARGET_DIR` to the worktree's own `target/` for the session.
- **Cargo doesn't document sharing a build directory between checkouts**, and the layout is internal. If a toolchain update breaks it, delete the `build-dir` line, and everything falls back to per-checkout builds. Two builds at the same moment queue on the directory's lock. `cargo clean` anywhere may empty it for all.
- **Files shared between worktrees but not in git** (plans, ideas, notes) go in `koi-local` beside the repo ([AGENTS.md](../AGENTS.md#5-koi-local-everything-else)).

## Changing the glass

The glass is `koi-glass`, its own repository (`koi-player/koi-glass`), which Koi pins to a commit in `[workspace.dependencies]`. To work on both at once, clone it beside Koi and point the checkout at it in a `.cargo/config.toml` of the checkout's own (a worktree's adds to the main checkout's):

```toml
[patch."https://github.com/koi-player/koi-glass"]
koi-glass = { path = "C:/Users/<you>/Projects/koi-glass" }
```

Cargo still fetches the pinned commit once to resolve it. When the change is done: commit and push it in `koi-glass`, move Koi's `rev` to it, and drop the patch.

## Changing the logo

The logo is `koi-brand`, in `koi-player/koi-logos`, pinned the same way (patch it with `[patch."https://github.com/koi-player/koi-logos"]`). It pins the same `koi-glass` commit as Koi. The pictures in `crates/app/assets/brand` are a copy of one koi-logos version's Koi pictures, so a change to the logo is: change and publish koi-logos, move Koi's `rev` to that commit, and copy its `docs/vX.Y.Z/koi/` (served at `https://logos.koi-player.app/vX.Y.Z/koi/`) over `crates/app/assets/brand`.
