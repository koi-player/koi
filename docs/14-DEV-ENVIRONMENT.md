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
cargo test                                   # unit + integration tests
cargo clippy --all-targets --all-features -- -D warnings
cargo fmt --all
```
Use `cargo build --release` for any performance impression — debug builds of egui/video are misleadingly slow ([doc 06 §6.11](06-RUST-GUIDELINES.md)).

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

## 14.7 Driving the app and finding lag (debug builds)

Everything in this section exists only in builds with debug assertions on (`cfg(debug_assertions)`). There are two such builds, and which one you measure with matters:

| Build | Command | Use it for |
| --- | --- | --- |
| `dev` | `cargo build` / `cargo run` | Everyday work. Our crates unoptimized, **dependencies optimized** (`[profile.dev.package."*"] opt-level = 3`), so the UI behaves close to a release build. |
| `perf` | `cargo build --profile perf` | **Any performance question.** A release build with the dev tools kept (`target/perf/jellyrs.exe`). |

A build with unoptimized dependencies is 10–25× slower at exactly the things a UI does every frame (measured: 45–75ms to fill the grid with placeholder art and ~85ms to open a card, against 3ms and 7ms). That is why dependencies are optimized even in `dev`, and why a number from anything but `perf` is not evidence ([docs/13 L-0011](13-LESSONS-LEARNED.md)).

**The rule that shapes all of it: never take keyboard/mouse focus from whoever is using the machine.** So the app is launched inactive, driven through a command file instead of synthetic input, and resized with `SetWindowPos(… SWP_NOACTIVATE)`. `tools/dev/jellyrs-dev.ps1` wraps that (`Start-Jelly`, `Send-Jelly`, `Invoke-JellyResizeStress`, `Stop-Jelly`); dot-source it rather than re-inventing it.

| Environment variable | Effect |
| --- | --- |
| `JELLYRS_DEV_NO_ACTIVATE=1` | Create the window without activating it. Must happen at creation — winit force-activates new windows itself, so handing focus back afterwards is too late. |
| `JELLYRS_DEV_WINDOW_POS=x,y` | Initial window position (e.g. `-2400,100` for a monitor left of the primary). |
| `JELLYRS_MPV_LOG=<file>` | mpv writes its own verbose log there — the way to see what mpv is doing or waiting for. |
| `JELLYRS_DEV_REFRESH_HZ=<hz>` | Override the profiler's estimate of the display's refresh rate. |

**Commands** go one JSON object per line into `<cache dir>/automation/commands.jsonl` (`dev_automation.rs` has the full list): `open_card`, `press_play`, `close_player`, `toggle_pause`, `mute`, `screenshot`, and the profiler's `perf_mark` / `perf_dump` / `perf_reset`. Append with a writer that shares the file (`Send-Jelly` does) — the app re-reads it every frame.

### The component and motion gallery (`dev_gallery`)

One page showing every shared component in every state and every motion preset (features/0008 §1). Dev builds only.

- **F2** toggles it from any screen; it needs no server and no login. F3 (the profiler) works on top of it.
- `JELLYRS_DEV_GALLERY=1` starts the app in it; `JELLYRS_DEV_GALLERY=slider` (a component's file name, or `motion`, `transitions`, `neighbours`, `stress`) also scrolls to that section — which is how to screenshot one section without a pointer.
- `JELLYRS_MOTION=full|reduced|off|system` sets the motion policy for one run (it otherwise comes from `motion` in the config file, default `system`). **A test or a scenario should always set it**: with `system`, a machine with Windows animations switched off runs with motion off.
- `JELLYRS_GLASS=0`…`1` sets how frosted the standard glass is for one run (it otherwise comes from `glass_intensity` in the config file, default `0`, clear). The gallery bar has the same control as a slider.
- `JELLYRS_CONTROL_FONT=Geist:medium` (typeface, then weight) sets the font of button labels for one run, and `JELLYRS_TEXT=hinting=0,subpixel=0` how glyphs are fitted to pixels — the same switches the gallery's Typography page has, for screenshots and scenarios. Section names for `JELLYRS_DEV_GALLERY` now include `typography`.
- Candidate typefaces for the Typography page are read from the app's cache folder, never from the repository: `font-candidates/` (`Family-Weight.ttf`).
- `JELLYRS_GALLERY_BACKDROP=moving` (or any backdrop's name) starts the gallery on that backdrop. The moving one keeps the app drawing, which is what a benchmark of steady animation needs.
- **The splash screen** plays when the app starts and covers the window for about two seconds. `tools/dev/jellyrs-dev.ps1`'s `Start-Jelly` sets `JELLYRS_SPLASH=off` unless you pass the variable yourself in `-Env`, so screenshots and measurements do not begin under it. `JELLYRS_SPLASH=hold` keeps it loading for ever, for looking at it; **F4** in a dev build shows it, to stay, and sends it away again. A splash held that way has two sliders, bottom-left — how fast the drop turns and changes, and how fast the droplets go round; the numbers go in `tokens::splash::DROP_SPEED` and `DROPLETS_SPEED`.
- `JELLYRS_MOTION_SPEED=0.2` runs every animation at a fifth of its speed for one run (any positive number). With screenshots taking about half a second each, that is how a two-second animation is photographed frame by frame.
- **Measure on a quiet graphics card.** A game, a video or a second copy of the app running beside a measurement takes frames from it (docs/13 L-0016). `tools/dev/perf-run.ps1` warns, naming the program, when another one is using a tenth or more of the card before or after the run; in your own scripts call `Test-JellyGpuQuiet` (from `tools/dev/jellyrs-dev.ps1`), which returns whether it is quiet, or `Get-JellyGpuRivals` for the list.
- **Reading the profiler for glass.** The `perf` profile builds the renderer (egui_glow) without debug assertions, as a release build does; with them it would call `glGetError` after every draw and pace the app quite differently from what ships (docs/13 L-0015). The consequence: the `glass` slice is only the time to *issue* the GL calls — the driver carries them out afterwards, on its own thread — so judge glass by UI-thread time per frame and by late frames. Judge pace with steady animation, not with the resize benchmark: resizing misses frames for its own reasons.
- `JELLYRS_GALLERY_POPUP=1` opens the sample Select's list on the first frame, so a screenshot can show an open list. Section names for `JELLYRS_DEV_GALLERY` now also include `checkbox`, `radio`, `select`, `menu`, `progress` and `badge`. `JELLYRS_GALLERY_POPUP=menu` opens the sample Menu instead. Either waits until its control has scrolled into view — a list whose control is out of sight closes at once.
- `JELLYRS_GALLERY_DIALOG=1` starts with the sample alert open, for the same reason. More section names: `search_field`, `tooltip`, `popover`, `dialog`. And `list_row`, `sidebar`, `toolbar`, `tab_bar`.
- `JELLYRS_GALLERY_SIDEBAR=1` starts with the sample tab bar open as a sidebar; `JELLYRS_GALLERY_SIDEBAR=cycle` makes it open and close on its own, for catching the change in a screenshot or measuring it; `JELLYRS_GALLERY_SIDEBAR=held` draws the bar as if it were being held, its pill lifted into a lens.
- The bar at the top of the gallery acts on the whole app — motion policy, slow motion, pause and step, which spring the card zoom uses — so set it there, press F2, and the real screens run that way.

### Frame pacing — the model

The app draws **on demand, paced to the display**: a frame is produced when something asks for one (an animation step, a video frame, input), and vsync aligns it to the display's refresh. That is the same model as `requestAnimationFrame` in a browser — while anything is moving the app runs at the display's rate (measured: 143.9–144.0fps on a 144Hz display through playback and resizing), and when nothing is, it sleeps. There is deliberately no always-on render loop.

Two consequences for reading numbers:
- An idle app draws nothing at all, so a plain frames-per-second figure reads near zero and no `fps` line is logged. That is the app asleep, not slow. (Older logs show ≈12fps idle: a 100ms polling timer the dev tools used to run on the UI thread, since moved to a thread of its own.)
- The number that means "is it smooth" is **`active_fps`** (frame rate over the time the app was trying to draw) together with **late frames** (an "active" frame — one the previous frame asked for immediately — whose gap exceeded 1.5 refresh intervals).

### The frame profiler (`dev_perf`)

Records every frame: the gap to the next one, time inside `App::ui`, whether it was active/late, and named slices of UI-thread time (`mpv_render`, `mpv_update`, `mpv_init`, `ui_screen`, `egui_pre_paint` — egui's own tessellation and texture/glyph uploads — plus `screenshot`, `perf_dump`), and how many bytes of new texture were handed to egui that frame. Its module doc is the reference; in short:

- **On screen** (top right; **F3** cycles graph → text → off): frame rate while drawing or "idle", late frames and the worst gap in the last 5s, video frame rate and render cost, and a strip chart of recent frames (green on time, red late, grey idle; the faint line is one refresh interval).
- **In `jellyrs.log`**: an `fps` line every half second (`app_fps`, `active_fps`, `mpv_fps`, `late_frames`, `frame_ms_max`, `render_*`), and a `jank: late frame` warning for a hitch, naming the slices that frame spent its time in.
- **As a report**: `{"type":"perf_dump","path":"C:/…/perf.json"}` writes overall and per-segment statistics (segments are started with `perf_mark`) and the 40 worst frames with their slices. The file starts with a `guide` block explaining every field; add `"full":true` for every frame.

To attribute time in code that isn't covered yet, wrap it: `let _s = crate::dev_perf::scope("name");` (behind `#[cfg(debug_assertions)]` outside the dev modules).

### One command: the standard scenario

```
cargo build --profile perf
.\tools\dev\perf-run.ps1 -Profile perf -Title "<a title in the library>" -BrowseTitles "<another>","<another>" -WindowPos "-2400,100"
```

Launches inactive, walks startup → idle grid → resize → (browsing the `-BrowseTitles` cards, for image loading) → open card → zoom to fullscreen → steady playback → resize while playing → resize while paused → close/reopen ×3, and prints one row per phase (active fps, late frames, on-time %, gap p95/max, texture megabytes uploaded, the slowest slice, and how quickly the app answered each resize step) plus the worst frames. Then it reads the app's log for the run and prints the **UI-thread rule violations (must be 0 — [ADR-0006](decisions/0006-ui-thread-never-waits.md))**, errors, GL errors and slow mpv calls, and warns if someone clicked in the window. The report lands in `target/perf-runs/<timestamp>/perf.json`. `-Profile debug` runs the everyday build instead.

### Working a lag report (for a person or an agent)

1. **Reproduce it in numbers first**, on unchanged code: run the scenario (or a variant of it with the reported situation as its own `perf_mark` segment). No reproduction, no fix.
2. Find the segment with late frames; read `worst_frames` for it. The slices say where the UI thread was. Nothing covering the gap ⇒ add a `scope` around the suspect and rerun.
3. Before building around a slow call, **read that library's documentation for it** ([docs/13 L-0009](13-LESSONS-LEARNED.md) is what happens otherwise).
4. Change one thing; rerun the same scenario; compare segment by segment. Say what "fixed" should look like beforehand — `active_fps` at the display rate and `late_frames` 0 in the affected segment — not "better".
5. Measure with the `perf` build, and mind the tool's own footprint: a screenshot's GL readback is a few milliseconds on the UI thread (the `screenshot` slice; encoding happens on another thread).

6. Check the run wasn't disturbed. The owner may be watching the test window and can click in it: a `trailer: card opened` log line with no `automation: opened card` beside it, or playback pausing with no command sent, means a person did that — rerun rather than explain it.

**Known hitches as of 2026-11-23** (after features/0006 "Round 10", `perf` build; none fixed): ~20–60ms `mpv_render` on the first frame of each newly loaded stream; ~130ms `mpv_init` once, during startup; a frame or two late while resizing during playback (96–98% on time); a single image bigger than the 1MB per-frame upload share (a 960-wide detail poster) can cost one frame. Fixed in Round 9: the 210–235ms freezes on close/reopen ([docs/13 L-0010](13-LESSONS-LEARNED.md)). Found to be debug-build artifacts in Round 10, not real: "image uploads stall for 45–75ms" and "opening a card takes 85ms" ([L-0011](13-LESSONS-LEARNED.md)).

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
- **Cargo does not document sharing a build directory between checkouts**; the layout is described as internal and subject to change. It works on 1.96 as measured above. If a toolchain update breaks it, delete the `build-dir` line — everything falls back to per-checkout builds. (Cargo's documented tool for this is `sccache`; not installed here, and it would not share proc-macro crates.)
- Two builds running at the same moment from different worktrees are expected to queue on the directory's lock rather than run in parallel. Not measured.
- `cargo clean` in any checkout may empty the shared directory for all of them; the next build anywhere is a full one.
- On a new machine: create `.cargo/config.toml` in the main checkout with the linker pin ([§14.1](#141-prerequisites)), the `-L` to `vendor/mpv`, and this `[build]` section with that machine's own absolute path.
