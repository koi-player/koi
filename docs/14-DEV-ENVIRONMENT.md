# 14 — Development Environment

How to set up a machine to build Koi, how to build and run it, and how to drive, test and measure it with `cargo` alone. The dev machine is Windows; the checkout is `C:\Users\Gebruiker\Projects\koi` (it used to be called `JellyRS`), and the repository is `koi-player/koi` on GitHub.

## 14.1 Prerequisites — one command

Install **Rust** (`rustup`, from [rustup.rs](https://rustup.rs)) and **Git**, then, in the checkout:

```
cargo run -p xtask -- setup
```

It gets and checks the rest for this machine, and says how to install whatever is missing (`xtask/src/main.rs`):

| | What it does |
| --- | --- |
| **Windows** | Downloads the pinned libmpv build (the one releases ship) into `vendor/mpv/<arch>/`, checked against its SHA-256. Checks for the MinGW C compiler (`gcc`, for the TLS library's C code) and `windres` (the app's icon); if missing: `winget install --id BrechtSanders.WinLibs.POSIX.UCRT -e`. Checks that Rust's default host is the GNU toolchain (below). |
| **Linux** | Checks for libmpv through `pkg-config` and a C compiler; if missing: `sudo apt install libmpv-dev pkg-config build-essential` (Fedora: `mpv-libs-devel pkgconf`). |
| **macOS** | The same; if missing: `brew install mpv pkg-config`, `xcode-select --install`. |

After that, `cargo run -p koi` builds and starts Koi. CI runs the same command, so a developer and the release builds use the same libmpv. Linux and macOS are checked in CI but not shipped yet (they compile there with the system's libmpv; packaging is [doc 05 §5.7](05-MPV-INTEGRATION.md)).

- **After changing dependencies**, run `cargo run -p xtask -- licenses`. It rewrites the list of crates shipped inside Koi, with their licences, in `crates/app/assets/third-party.tsv` (Settings → About → Acknowledgements) and `packaging/windows/THIRD-PARTY-NOTICES.txt` (features/0039).
- **The toolchain** is pinned to an exact release in `rust-toolchain.toml` (currently **1.100.0**, with `clippy` and `rustfmt`); `rustup` installs it on the first build. It is moved on purpose, fixing what the new lints find in the same change ([doc 06 §6.1](06-RUST-GUIDELINES.md)).
- **A Jellyfin server** to develop against: the one in use is **v12**; 10.11 is kept working where it is cheap. Most UI work needs none: the preview data (`KOI_DEV_PREVIEW_SHELL=1`, or a scenario with `data = "preview"`) stands in for it.
- **Where libmpv is found** — `crates/player/build.rs`: on Windows `KOI_MPV_DIR`, else `vendor/mpv/<arch>/` (or `vendor/mpv/` for x86_64), else the main checkout's from a worktree; on Linux/macOS `pkg-config`. The app's build (`crates/app/build.rs`) copies the DLL next to the program on Windows, and cargo finds it for tests — nothing goes on `PATH`.
- **TLS** is rustls with the **`ring`** provider, so no cmake or NASM ([doc 03 §3.5](03-TECH-STACK.md)).

### Windows — GNU toolchain, no Visual Studio
Koi builds with **`x86_64-pc-windows-gnu`** (MinGW) — no Visual Studio or MSVC build tools ([ADR-0003](decisions/0003-windows-toolchain.md)). Make it the default **host** (`setup` checks it):

```
rustup set default-host x86_64-pc-windows-gnu
```

> **Set the default *host*, not just the default toolchain.** `rust-toolchain.toml` names only a version, and a bare version resolves against rustup's **default host triple** — which stays `…-msvc` even after `rustup default …-gnu`. Left at MSVC, every build fails with ``linker `link.exe` not found`` ([docs/13 L-0002](13-LESSONS-LEARNED.md)).

- **CRT note:** WinLibs is UCRT; the Rust target is classic `windows-gnu` (MSVCRT). That is safe because libmpv is loaded as a DLL through its C API. The one risk is statically linking C compiled against UCRT; if that ever bites, move the target to `x86_64-pc-windows-gnullvm` ([ADR-0003](decisions/0003-windows-toolchain.md)).

### Optional: `.cargo/config.toml` (gitignored, per machine)
Nothing in it is needed any more. Two settings are still useful on the main dev machine:

```toml
[target.x86_64-pc-windows-gnu]
# Pin the linker to WinLibs if an IDE starts builds with a PATH that holds an
# incomplete MinGW ("cannot find -lshlwapi", docs/13 L-0004).
linker = "C:/Users/<you>/AppData/Local/Programs/winlibs/mingw64/bin/x86_64-w64-mingw32-gcc.exe"

[build]
# One build directory for this checkout and all its worktrees (§14.8).
build-dir = "C:/<checkout>/target/shared-build"
```

A shared build directory grows, because cargo never deletes a build it no longer needs and every worktree leaves its own copy of our crates (~100 GB in five days). `cargo run -p xtask -- clean` keeps the 8 newest builds of each crate and deletes the `target/` of any worktree not built in 7 days (§14.8). The hook in `.claude/settings.json` runs it in the background whenever a Claude Code session starts. `cargo clean` still empties the whole folder.

### Where Koi keeps its data
Installed: the system's folders (`directories`): settings and the accounts list in `%APPDATA%\Koi\config\` (macOS `~/Library/Application Support/Koi/`, Linux `~/.config/koi/`), logs and the splash's posters in `%LOCALAPPDATA%\Koi\cache\` (`~/Library/Caches/Koi/`, `~/.cache/koi/`); a second window's in `windows\N\` below each. Koi used to keep them in a doubled `Koi\Koi` (macOS `rs.Koi.Koi`); a release moves that folder the first time it starts. **Portable** (a file named `portable` beside `koi.exe`, as in the portable zip): `data\config\` and `data\cache\` beside the program. Sign-in tokens are in the system's credential store either way, under the service `Koi`: Windows Credential Manager, the macOS Keychain, or the Secret Service on Linux (GNOME Keyring, KWallet); `keyring` picks the store for the system it runs on. Pictures are cached in memory only.

**Dev builds are kept apart.** A build CI made (a release or a beta) is compiled with `KOI_OFFICIAL` set (`build-windows.yml`); any other build — `cargo run`, a local `--release` — is **Koi Dev**: its folders are `Koi Dev` (`%APPDATA%\Koi Dev\`, macOS `Koi-Dev`, Linux `koidev`), its sign-ins are under the service `Koi Dev`, its window says "Koi Dev", and it does not check for updates. So trying something out never changes the installed Koi's settings or signs it out. (`config::OFFICIAL`, `config::APP_NAME`.)

**A dev build runs on a copy of the installed Koi's settings.** At every start it empties `%APPDATA%\Koi Dev\<build name>\` (beside Koi Dev's own `config` folder), copies the installed Koi's `config.toml` and `accounts.toml` into it (not the copies Koi keeps beside them, `.bak` and `.v<N>.toml`) and runs on that: real accounts, choices and file format, migrations included, while the installed Koi's files are only read. The build name is `KOI_BUILD_NAME`, from the checkout's `.env.worktree` (§14.7; `unnamed` without one), so builds of different branches each have their own copy. What a dev build changes is gone at its next start. The copies sign in as one device of their own (`Koi Dev\device-id`), never the installed Koi's: Jellyfin ends a device's other sign-ins when it signs in again. Their sign-ins are under `Koi Dev`, so each account signs in once, the first time a dev build sees it. A scenario, a portable build, and a dev build on a machine with no installed Koi use `Koi Dev`'s own folders as before (`AppPaths::discover_live_copy`, `paths/live_copy.rs`).

## 14.2 The editor — RustRover

RustRover is the preferred IDE (first-class Rust analysis, a debugger, and an MCP server the assistant can drive); VS Code + rust-analyzer is a fine fallback.

## 14.3 MCP integration — RustRover

The assistant drives the running RustRover through JetBrains' built-in MCP server, to open files at a line, read diagnostics and run actions.

**Server:** `rustrover`, in **`.mcp.json`** at the repo root (gitignored — the port is per machine). Claude Code connects straight to the SSE endpoint:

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

- RustRover must be **running with this project open**, with Settings → Tools → **MCP Server** enabled, and the port there must match the URL. Check with `curl http://127.0.0.1:64342/sse` — it should stream `event: endpoint`.
- Claude Code loads MCP servers at **session start**; a changed `.mcp.json` takes effect in the next session.
- **Do not use the `McpStdioRunnerKt` stdio bridge** (bundled JBR `java` against `mcpserver-frontend`): on this machine it dies with `Unable to establish loopback connection` and hangs "connecting" for ever. The SSE URL avoids the JVM entirely ([docs/13 L-0003](13-LESSONS-LEARNED.md)).

## 14.4 Building and running

Five crates under `crates/` ([doc 02 §2.1](02-ARCHITECTURE.md), [ADR-0012](decisions/0012-crate-layout.md)):

| Folder | Package | What it is |
| --- | --- | --- |
| `crates/api` | `api` | the Jellyfin client: auth, items, socket, SyncPlay, playback reports, releases |
| `crates/ui` | `koi-ui` | the design system: tokens, motion, the Liquid Glass material and shader, fonts, icons, components |
| `crates/player` | `koi-player` | the libmpv engine and its control and events threads |
| `crates/perf` | `koi-perf` | timing hooks the frame profiler listens to |
| `crates/app` | `koi` | the app: screens, shell, player screen, watch together, accounts, Discord, config, dev tools |

### Commands

From the workspace root:

```
cargo check                                  # while iterating — usually all you need
cargo run -p koi                             # run the app (dev build, dev tools included)
cargo build --profile perf                   # optimized, dev tools kept: target/perf/koi.exe
cargo build --release -p koi                 # what ships: no dev tools
```

Before a merge (not after every edit — [doc 12 §12.1](12-TESTING.md), [doc 09 §9.6](09-PROJECT-RULES.md)):

```
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
```

CI (`.github/workflows/ci.yml`) runs the same three on Windows after fetching libmpv.

There are three builds, and which one a number comes from matters:

| Build | Command | Use it for |
| --- | --- | --- |
| `dev` | `cargo build` / `cargo run` | Everyday work. Our crates unoptimized, **dependencies optimized** (`[profile.dev.package."*"] opt-level = 3`), so the UI behaves close to a release build. Dev tools included. |
| `perf` | `cargo build --profile perf` | **Any performance question.** A release build with debug assertions on, so the dev tools stay. |
| `release` | `cargo build --release` | What ships. No dev tools, no scenarios. |

In `dev` and `perf`, `egui_glow` is built without debug assertions, as in a release build: with them it calls `glGetError` after every draw, which makes the driver catch up each time and paces the app differently from what ships (docs/13 L-0015, L-0020).

A build with unoptimized dependencies is 10–25× slower at exactly what a UI does every frame, which is why dependencies are optimized even in `dev` and why a number from anything but `perf` is not evidence ([docs/13 L-0011](13-LESSONS-LEARNED.md)).

### Dev tools in a running dev build

Everything behind `cfg(debug_assertions)` — in `dev` and `perf`, never in `release`.

| Key | What it does | Code |
| --- | --- | --- |
| **F1** | **The dev menu**: every dev setting, remembered between runs in `dev-tools.toml` in the cache folder (a scenario starts from the defaults and saves nothing). *Glass* — glass off (drawn flat, to see what the shader costs), the edge's colour fringes and corner smoothing as sliders; *Art loading* — hold art (placeholders only), placeholders on/off, slow fetch, reload art, with counts of pictures loading, shown and failed; *Frame readout* — what it shows, and it can be dragged anywhere. | `dev_menu.rs` |
| **F2** | **The gallery**: every shared component in every state and every motion preset; needs no server and no login. Its bar acts on the whole app (motion policy, slow motion, pause and step, glass or flat, glassiness), so set it there, press F2, and the real screens run that way. | `dev_gallery.rs` |
| **F3** | **The frame readout** (the profiler's overlay): cycles graph → text → off. | `dev_perf.rs` |
| **F4** | Shows the splash screen, to stay, and sends it away again. | `app.rs`, `splash.rs` |

How frosted glass is for real users is **Settings → Glass** (config `glass_intensity`), not a dev setting.

Dev builds start **muted** (§14.7). Any build CI did not make (§14.1, *Dev builds are kept apart*) does not check for updates unless `KOI_UPDATE=check`.

## 14.5 Working with the editor

- Open the file and line under discussion in RustRover so the discussion can be followed.
- Report the compiler's and Clippy's actual output; never say "it compiles" without checking. While iterating, `cargo check` is the check; the full set is for before a merge (§14.4).
- Keep the active [`features/`](../features/) file current; log a mistake in [docs/13](13-LESSONS-LEARNED.md) ([AGENTS.md](../AGENTS.md)).

## 14.6 Checking a new machine

```
rustup show                  # the pinned toolchain, host x86_64-pc-windows-gnu
cargo check                  # links ring's C with WinLibs; finds libmpv
cargo run -p koi -- --scenario smoke
```

`smoke` needs no server: it opens the app's window (unactivated), clicks a card, takes a screenshot and exits 0 if all is well (`target/scenario-runs/smoke/summary.txt`). If linking fails, check the default host (§14.1), the linker pin in `.cargo/config.toml`, and `vendor/mpv`.

## 14.7 Testing, driving and measuring the app — with `cargo` alone

**An agent needs nothing but `cargo` and its own file and image tools** to build Koi, test it, look at it and click it. There are no scripts — no shell, PowerShell or Python — and none should be added: if something is missing, it belongs in the app's dev tools or in a test, where the next agent gets it with the checkout ([ADR-0007](decisions/0007-headless-ui-tests.md), [features/0007](../features/0007-agent-test-harness.md)).

| I want to… | Command | Then read |
| --- | --- | --- |
| run every test, the headless UI ones included | `cargo test` | the test output; on a screenshot mismatch, `crates/app/tests/snapshots/<name>.new.png` and `.diff.png` |
| accept changed screenshots (after looking at them) | `cargo test -p koi accept_new_snapshots -- --ignored` | — |
| see and click the real app, no server needed | `cargo run -p koi -- --scenario smoke` | `target/scenario-runs/smoke/summary.txt`, then the PNGs beside it |
| measure performance | `cargo run -p koi --profile perf -- --scenario perf-standard` | `target/scenario-runs/perf-standard/summary.txt` |
| try something of my own in the real app | write a scenario file (below), `cargo run -p koi -- --scenario path/to/it.toml` | `target/scenario-runs/<its name>/` |

The scenario commands **exit 0 when every check passed, 1 when a step or check failed, 2 when the scenario could not be run** (bad file; window closed by hand) **and 3 when the app hung** and its watchdog ended it. `cargo run` passes that code on. Writing headless tests is [doc 12 §12.4](12-TESTING.md).

### Which build

Scenarios and the profiler exist only in `dev` and `perf` builds (§14.4). A performance number comes from `perf` and nothing else; every scenario summary names the build it ran on, on its fifth line.

### Scenarios — the real app, driven from a file

`koi --scenario <path, or the name of a file in crates/app/scenarios/>` starts the app, runs the scenario against its own window, writes the results and exits. A scenario is **data** — TOML: where the window goes, which data to show, a list of steps, and what must hold at the end:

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

**How it clicks.** Steps name widgets, never pixels: the runner finds the widget in egui's accessibility tree and feeds a real move–press–release into egui's input (`eframe::App::raw_input_hook`), so a click goes through hit-testing like a person's. A widget is findable when it says what it is — stock egui widgets do; a custom-painted one calls `response.widget_info(…)` ([doc 12 §12.4](12-TESTING.md)). The headless tests find widgets the same way, so one name serves both.

**The rule that shapes all of it: never take keyboard/mouse focus from whoever is using the machine.** A scenario's window is created without being activated and never given focus; the cursor never moves; resizing is asked of the app itself (an egui viewport command), not done to it from outside. And while a scenario runs, the *real* mouse and keyboard are ignored by the app — so a person clicking in the test window cannot change what the scenario does. The summary's `disturbed:` line says whether anyone did; if so the steps are still valid, but treat the timings with suspicion.

| Environment variable | Effect |
| --- | --- |
| `KOI_MPV_LOG=<file>` | mpv writes its own verbose log there — the way to see what mpv is doing or waiting for. |
| `KOI_DEV_REFRESH_HZ=<hz>` | Override the profiler's estimate of the display's refresh rate. |
| `KOI_DEV_PREVIEW_SHELL=1` | For a run without a scenario: placeholder items instead of the saved session (a scenario says `data = "preview"`). |
| `KOI_DEV_PLAY=<item id>` | Plays that item once Home has loaded — for reaching one item on the real server from a scenario. |
| `KOI_MPV_DIR=<dir>` | At build time: where `libmpv-2.dll` and `libmpv.a` are, in place of `vendor/mpv` (§14.1). |
| `KOI_OFFICIAL` (when compiling) | Set by CI only: makes the build Koi rather than Koi Dev (§14.1). |
| `KOI_UPDATE=off` / `check` | Turns the update check off; a build CI did not make checks only with `check`. `KOI_UPDATE_API` points it at another API, to try the flow locally. |

Dev builds start **muted** and stay so unless a scenario's `mute` step says otherwise.

### Switches for the gallery, glass, motion and the splash

The gallery (**F2**, `dev_gallery.rs`, features/0008 §1) shows every shared component in every state and every motion preset; F3 works on top of it. These environment variables set things for one run, mostly so a screenshot or a scenario can start in a known state:

- `KOI_DEV_GALLERY=1` starts the app in it; `KOI_DEV_GALLERY=slider` (a component's file name, or `motion`, `transitions`, `neighbours`, `stress`) also scrolls to that section — which is how to screenshot one section without a pointer.
- `KOI_MOTION=full|reduced|off|system` sets the motion policy for one run (it otherwise comes from `motion` in the config file, default `system`). **A test or a scenario should always set it**: with `system`, a machine with Windows animations switched off runs with motion off.
- `KOI_GLASS=0`…`1` sets the user's glass setting for one run (it otherwise comes from `glass_intensity` in the config, Settings → Glass; default `0`). The gallery bar has the same control as a slider.
- `KOI_GLASS_MODE=flat` draws glass flat (no shader) for one run — the baseline a measurement of the material is set against; the dev menu's glass off is the same switch. `KOI_GLASS_DISPERSION=0`…`1` sets how far colours part at the edge of glass for one run (otherwise `tokens::liquid::DISPERSION`; the dev menu has a slider). `KOI_GLASS_CORNERS=0`…`1` sets how much glass's corners are smoothed for one run (`0` is plain circular corners; otherwise `tokens::liquid::CORNER_SMOOTHING`), also a slider in the dev menu.
- `KOI_DEV_VSYNC=off` (dev-tools builds only) draws as fast as the app can instead of at the display's rate — **for a benchmark's headroom only**: "how many frames a second with this on screen" shows differences that a rate held at 144 cannot. Frames tear, the summary says `NOT PACED BY THE DISPLAY`, and "late" means nothing; read `frames / seconds` and `gpu_ms` from `perf.json`. Never judge smoothness with it. The stress benchmark and its numbers are in [docs/17 §17.10](17-LIQUID-GLASS-RESEARCH-2026-11-26.md).
- `KOI_APPEARANCE=light` (or `dark`; dev-tools builds only) draws the whole app in that mode whatever the config says, so a scenario or the stress benchmark can look at light mode without changing saved settings ([docs/19 §19.5](19-TYPE-AND-GLASS.md)).
- `KOI_BUILD_NAME="Toolbar redesign"`: every development build shows a small tag in the window's bottom-left corner, "Development build: <name> · <version>" (`dev_tag.rs`), so builds of different branches running side by side can be told apart. Unset, it says "unnamed". A checkout sets it once in `.env.worktree` in its root (`KOI_BUILD_NAME=Toolbar redesign`, `KEY=value` lines, `#` for comments), which a development build reads when it starts, from the first folder above its program that has one (`dev_tag.rs`), so a build needs no `$env:` first. Not when it's compiled: every worktree shares the build script's last run, so a name read there would be another checkout's ([L-0048](13-LESSONS-LEARNED.md)). The file is never committed (`.env.*` is ignored); `.env.worktree.example` is, and says what it holds. A Claude session's start-up hook (`.claude/settings.json`, `.claude/hooks/worktree-env.sh`) copies the example in if the file is missing and, while `KOI_BUILD_NAME` is empty, tells the agent to set it. A build makes it from the example too, and the variable set when compiling wins over it. It takes no clicks and fades while the pointer is near; official builds (`KOI_OFFICIAL`) and tests never draw it.
- `KOI_CONTROL_FONT=Geist:medium` (typeface, then weight) sets the font of button labels for one run, and `KOI_TEXT=hinting=0,subpixel=0` how glyphs are fitted to pixels — the same switches the gallery's Typography page has, for screenshots and scenarios. Section names for `KOI_DEV_GALLERY` include `typography`.
- Candidate typefaces for the Typography page are read from the app's cache folder, never from the repository: `font-candidates/` (`Family-Weight.ttf`).
- `KOI_GALLERY_BACKDROP=moving` (or any backdrop's name) starts the gallery on that backdrop. The moving one keeps the app drawing, which is what a benchmark of steady animation needs.
- **The splash screen** plays when the app starts and covers the window for about two seconds. A scenario run (`--scenario`) starts without it unless `KOI_SPLASH` is set, so screenshots and measurements do not begin under it; for a run by hand, `KOI_SPLASH=off` skips it. `KOI_SPLASH=hold` keeps it loading for ever, for looking at it; **F4** shows it, to stay, and sends it away again. A splash held that way has two sliders, bottom-left — how fast the drop turns and changes, and how fast the droplets go round; the numbers go in `tokens::splash::DROP_SPEED` and `DROPLETS_SPEED`.
- **The dev menu (F1)** is described in §14.4. Its *Art loading* switches in detail: *Hold art* shows only the placeholders (each picture's `BlurHash`, blurred) and never the pictures; *Placeholders* off shows the plain grey instead, to compare; *Slow fetch* waits up to 5s before each picture is fetched; *Reload art* forgets every picture and loads them all again, to watch them arrive and fade in. `KOI_ART` sets the same for one run, a comma list: `hold`, `noblur`, `slow=<seconds>` (`KOI_ART=hold`, `KOI_ART=slow=2`). The preview data (`KOI_DEV_PREVIEW_SHELL`) carries `BlurHash`'s sample hashes, so with `hold` the placeholders show without a server. Code: `dev_menu.rs`, `dev_loading.rs`.
- `KOI_MOTION_SPEED=0.2` runs every animation at a fifth of its speed for one run (any positive number). With screenshots taking about half a second each, that is how a two-second animation is photographed frame by frame.
- **Measure on a quiet graphics card.** A game, a video or a second copy of the app running beside a measurement takes frames from it (docs/13 L-0016). **Nothing names the other program for you any more:** the PowerShell check that did (`Test-JellyGpuQuiet`) went with `tools/dev/` when the scenario runner replaced the scripts (features/0007), and has not been rebuilt inside the app. What a scenario's `summary.txt` does say: its late frames are split into `ours` and the rest, and many late frames that are not `ours` mean the machine was busy, not the app (see "Frame pacing" below, docs/13 L-0017). Close the game first, and rerun before believing a regression.
- **Reading the profiler for glass.** The `perf` profile builds the renderer (egui_glow) without debug assertions, as a release build does; with them it would call `glGetError` after every draw and pace the app quite differently from what ships (docs/13 L-0015). The consequence: the `glass` slice is only the time to *issue* the GL calls — the driver carries them out afterwards, on its own thread — so judge glass by UI-thread time per frame and by late frames. Judge pace with steady animation, not with the resize benchmark: resizing misses frames for its own reasons.
- `KOI_GALLERY_POPUP=1` opens the sample Select's list on the first frame, so a screenshot can show an open list. Section names for `KOI_DEV_GALLERY` also include `checkbox`, `radio`, `select`, `menu`, `progress` and `badge`. `KOI_GALLERY_POPUP=menu` opens the sample Menu instead. Either waits until its control has scrolled into view — a list whose control is out of sight closes at once.
- `KOI_GALLERY_DIALOG=1` starts with the sample alert open, for the same reason. More section names: `search_field`, `tooltip`, `popover`, `dialog`. And `list_row`, `sidebar`, `toolbar`, `tab_bar`.
- `KOI_GALLERY_SIDEBAR=1` starts with the sample tab bar open as a sidebar; `KOI_GALLERY_SIDEBAR=cycle` makes it open and close on its own, for catching the change in a screenshot or measuring it; `KOI_GALLERY_SIDEBAR=held` draws the bar as if it were being held, its pill lifted into a lens.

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
- **In `koi.log`**: a `jank: late frame` warning for a hitch, naming the slices that frame spent its time in (at most 6 per half second and 12 a minute; the rest are counted in `late_frames`); with `RUST_LOG=koi::dev_perf=debug`, an `fps` line every half second while drawing. The player adds one line a minute while video plays if many frames were slow to draw (`player: many video frames were slow to draw`). Each run starts a fresh `koi.log`; the run before is `koi.previous.log`. Every failed request to the server or GitHub is a `request failed` line with its path, status and the start of the answer (`debug` for an expected 401 or 404).
- **As a report**: every scenario ends by writing `perf.json` (overall and per-segment statistics — segments are the scenario's `segment` steps — and the 40 worst frames with their slices) and printing the per-segment table in `summary.txt`.

To attribute time in code that isn't covered yet, wrap it: in the app, `let _s = crate::dev_perf::scope("name");` (behind `#[cfg(debug_assertions)]` outside the dev modules); in `koi-ui` or `koi-player`, `let _s = koi_perf::scope("name");` — the hook costs a clock read and goes nowhere until the app plugs the profiler in.

### One command: the standard performance scenario

```
cargo run -p koi --profile perf -- --scenario perf-standard
```

Walks startup → idle grid → resizing the grid → opening a card (its art) → the zoom into fullscreen playback → steady playback → resizing while playing → resizing while paused → closing and reopening the player three times, each as its own segment (`crates/app/scenarios/perf-standard.toml`; about 70 seconds). It needs the saved login and its title in the server's "Recently Added".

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
- **Opening a card is measured without video in it.** These runs were made while the card still played a trailer preview through `yt-dlp`, which rarely resolved; that preview has since been removed (features/0013 — Trailer now opens the browser), so "open-card" is the cost of opening a card, art only.

Steady playback itself: 144.0fps, and no late frame of the app's own in 10 seconds, in all four runs (0, 0, 0 and 3 late in all).

Fixed earlier, and still fixed: the 210–235ms freezes on close/reopen ([docs/13 L-0010](13-LESSONS-LEARNED.md)); worst frame there now 25–45ms, and never of the app's own doing beyond the first-frame render above. Found to be debug-build artifacts, not real: "image uploads stall for 45–75ms" and "opening a card takes 85ms" ([L-0011](13-LESSONS-LEARNED.md)).

## 14.8 Worktrees and the shared build directory

**Disk use.** The compiled dependencies and intermediate files are shared: every worktree builds into the main checkout's `build-dir` (`.cargo/config.toml`, found by walking up from the worktree). Each worktree's own `target/` holds only its final programs, so two sessions on different branches never overwrite each other's `koi.exe`. `libmpv-2.dll` is hard-linked into each build folder rather than copied (~120 MB once, not per folder). A worktree's `target/` can be deleted any time; `cargo clean` in the main checkout empties the shared folder. **Clean-up is automatic:** `cargo run -p xtask -- clean` (`xtask/src/clean.rs`) runs from a SessionStart hook in `.claude/settings.json`. In every `build/<crate>/<hash>/` and `incremental/<crate>-<hash>/` it keeps the 8 most recently changed builds per crate, and it removes a worktree's `target/` after 7 idle days. A folder that is in use is skipped until next time. Whatever it removes, the next build that needs it compiles again. Run it by hand if the disk fills between sessions. **Debug info:** the `dev` profile builds dependencies without debug info (`Cargo.toml`), and debug info was most of every build. On a clean `koi` build with its tests, that took the build folder from 3.4 to 2.1 GB and the debug `koi.exe` from 555 to 232 MB. Our own crates keep full debug info, for the debugger. If a worktree's build fails on items its own source plainly has (another checkout's crate was linked from the shared folder, [L-0048](13-LESSONS-LEARNED.md)), build it apart: set `CARGO_BUILD_BUILD_DIR` and `CARGO_TARGET_DIR` to that worktree's own `target/` for the session.

Several agents work on this repo at once, each in its own git worktree (under `.claude/worktrees/`). Two things make a fresh worktree usable with no setup and without rebuilding the world:

**1. `.cargo/config.toml` is inherited.** Cargo reads `.cargo/config.toml` from the current folder *and every parent folder*, so a worktree under `.claude/worktrees/` picks up the main checkout's (gitignored, machine-specific) file by itself: the linker pin, the libmpv link path, and the setting below. Nothing needs copying. A worktree created somewhere else on disk does not get this.

**2. One shared build directory.** That file sets

```toml
[build]
build-dir = "C:/Users/Gebruiker/Projects/koi/target/shared-build"
```

Cargo's `build-dir` holds *intermediate* artifacts — compiled dependencies, incremental data — separately from the *final* ones (the exe), which still go to each checkout's own `target/`. With every checkout pointing at the same build directory, the ~400 dependency crates are compiled once per profile for the whole machine, and a fresh worktree compiles only our own five crates. Measured when there were two of them (cargo 1.96, `dev` profile): a full build 2m50s; the first build in a new worktree 33s, compiling only `api` and `koi`; rebuilding in either checkout afterwards compiles nothing — they do not invalidate each other.

**libmpv comes along too.** `vendor/mpv/` is gitignored, so worktrees have none. `crates/player/build.rs` finds the main checkout's through the worktree's `.git` file (or `KOI_MPV_DIR`) and adds it to the link path; `crates/app/build.rs` copies `libmpv-2.dll` next to the worktree's own exe and onto cargo's library path for `cargo run` and `koi`'s own tests.

**Build scripts in a shared build directory.** Cargo hashes our crates by their place in the workspace, so every worktree shares one compiled build script and one record of its last run ([L-0048](13-LESSONS-LEARNED.md)). So a build script here:
- reads the checkout's path from `CARGO_MANIFEST_DIR` when it runs, never `env!("CARGO_MANIFEST_DIR")`, which names the worktree that compiled it;
- watches (`rerun-if-changed`) what it puts in a worktree, such as the DLL next to the exe: cargo keeps a watched path inside the workspace relative to it, so each worktree checks its own;
- never watches a path that may be missing: a missing path counts as changed on every build, and everything above it is rebuilt each time.

**Running the tests in a worktree:** nothing to do. `crates/player/build.rs` finds the main checkout's libmpv and copies the DLL where cargo looks when it runs tests (it used to need `vendor/mpv` on `PATH`; no longer).

Things to know:
- **Cargo does not document sharing a build directory between checkouts**; the layout is described as internal and subject to change. It works on 1.96 as measured above, and on 1.100. If a toolchain update breaks it, delete the `build-dir` line — everything falls back to per-checkout builds. (Cargo's documented tool for this is `sccache`; not installed here, and it would not share proc-macro crates.)
- Two builds running at the same moment from different worktrees are expected to queue on the directory's lock rather than run in parallel. Not measured.
- `cargo clean` in any checkout may empty the shared directory for all of them; the next build anywhere is a full one.
- On a new machine: create `.cargo/config.toml` in the main checkout as in [§14.1](#141-prerequisites), with that machine's own absolute paths.

---
*See also: [03 Tech Stack](03-TECH-STACK.md) (dependencies, TLS), [05 §5.7](05-MPV-INTEGRATION.md) (libmpv per OS), [12 Testing](12-TESTING.md), [AGENTS.md](../AGENTS.md) (workflow).*
