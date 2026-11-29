<p align="center">
  <img src="crates/app/assets/brand/wordmark-1280.png" alt="Koi" width="520">
</p>

<p align="center">
  <strong>A fast, native desktop client for <a href="https://jellyfin.org/">Jellyfin</a>.</strong><br>
  Written in Rust, plays everything through <a href="https://mpv.io/">mpv</a>, dressed in Liquid Glass.
</p>

---

## What is Koi?

Koi is a desktop app for watching your Jellyfin library. It is not a web page
in a window: the interface is drawn by the app itself (Rust and
[egui](https://github.com/emilk/egui)), and video is decoded and shown by
**mpv**, the same engine behind many of the best media players. The aim is an
app that opens instantly, stays smooth, and direct-plays your files without
making the server transcode them.

The look is Apple's *Liquid Glass*, rebuilt from scratch: real refracting,
frosted glass for the bars, menus and panels, with springy, interruptible
motion throughout.

### What it can do today

- **Sign in** to a Jellyfin server with your username and password. Your
  session is kept in the system's credential store, so you stay signed in.
- **Home:** a featured row, *Continue watching*, and your libraries in a tab
  bar that opens into a sidebar.
- **Search** with a quick switcher, and filters for year, genre, watched,
  favourites and sort order.
- **Detail pages** for films, shows, seasons and episodes, with the trailer a
  click away.
- **Playback** in mpv, direct from the server:
  - the best audio and subtitle tracks are chosen for you, and you can switch them;
  - **Skip intro / Skip credits** when the server has media segments (for example from the Intro Skipper plugin);
  - an in-player **episode list** with seasons and how much of each you've watched;
  - **Next episode** at the end.
- A **Glass** setting, from clear to frosted. Windows' transparency and
  high-contrast settings are followed too.

### Status

Koi is **early and in active development**. It is built and tested on
**Windows 10/11 (x64)**. macOS and Linux are goals, but untested so far.
Expect rough edges and missing features.

> **An experiment in AI-built software.** Koi is mostly designed and written
> by an AI assistant, to see how far that can go on a real, non-trivial app.
> The bar is still high: real architecture, [coding guidelines](docs/06-RUST-GUIDELINES.md)
> and [tests](docs/12-TESTING.md). But it is a personal project, not a
> product. There is no support, no promise of fixes, and feature requests may
> never happen. For a battle-tested client, use the official
> [Jellyfin Desktop](https://github.com/jellyfin/jellyfin-desktop).

---

## Getting started

You'll need:

- a **Jellyfin 12.x** server (10.11 is kept working where it's cheap) and an account on it;
- **Windows 10 or 11, 64-bit**.

### Install

1. Download `Koi-Setup-<version>.exe` from the
   [latest release](https://github.com/koi-player/koi/releases/latest).
2. Run it. It installs Koi for your account only, with no admin prompt, and
   adds it to the Start menu (and to the desktop, if you tick that box).
   The installer isn't signed yet, so Windows SmartScreen may warn you:
   choose **More info → Run anyway**.
3. Start Koi, enter your server's address, for example
   `http://192.168.1.10:8096`, and sign in.

Koi checks for a new version each time it starts. When there is one, it asks
first; then it downloads the update, installs it and restarts. Uninstall it
from Windows Settings → Apps. Your settings and sign-in are kept, in case you
come back.

### Build it yourself

Building from source takes four steps, no Visual Studio, and about 2 GB of
disk space.

#### 1. Install Rust (the GNU toolchain)

Install Rust with [rustup](https://rustup.rs/). Then point it at the GNU
toolchain, which Koi uses instead of Microsoft's build tools:

```powershell
rustup set default-host x86_64-pc-windows-gnu
rustup default stable-x86_64-pc-windows-gnu
```

The exact Rust version is pinned in `rust-toolchain.toml`. rustup downloads
it on your first build.

#### 2. Install a C toolchain (WinLibs)

A few parts of the build need GCC: crypto, linking mpv, and the app icon.

1. Download **WinLibs**, GCC for Windows, from [winlibs.com](https://winlibs.com/).
   Choose the **UCRT, x86_64** release zip.
2. Unzip it, for example to `%LOCALAPPDATA%\Programs\winlibs`.
3. Add its `mingw64\bin` folder to your `PATH`.
4. Check that it's found in a new terminal:

```powershell
gcc --version
```

#### 3. Get libmpv

Koi plays video through **libmpv**, which isn't included in this repository.

1. Download a 64-bit **development** build of mpv for Windows, such as
   `mpv-dev-x86_64-….7z` from
   [shinchiro's mpv-winbuild](https://github.com/shinchiro/mpv-winbuild-cmake/releases).
2. Extract it with [7-Zip](https://www.7-zip.org/).
3. Put these files in a `vendor\mpv\` folder at the root of this repository:
   - `libmpv-2.dll`
   - `libmpv.dll.a`
   - a copy of `libmpv.dll.a` named `libmpv.a`

If you keep mpv somewhere else, set `KOI_MPV_DIR` to that folder instead. The
build copies `libmpv-2.dll` next to `koi.exe` by itself.

#### 4. Build and run

```powershell
git clone https://github.com/koi-player/koi.git koi
cd koi
cargo run --release -p koi
```

The first build takes a few minutes. When Koi opens, enter your server's
address (for example `http://192.168.1.10:8096`), your username and your
password.

To run it again later without building, start `target\release\koi.exe`. Keep
`libmpv-2.dll` next to it.

#### If something goes wrong

- **``linker `link.exe` not found``:** rustup is still using the Microsoft
  toolchain. Run both commands from step 1 again.
- **`cannot find -lmpv`:** the files from step 3 aren't in `vendor\mpv\`.
- **The app starts but video won't play:** `libmpv-2.dll` isn't next to
  `koi.exe`.
- **`cannot find -lshlwapi`, or other link errors from an IDE:** another GCC
  is being picked up first. Pin WinLibs in a `.cargo\config.toml` (see
  [docs/14 §14.1](docs/14-DEV-ENVIRONMENT.md#141-prerequisites)).

---

## For developers

| Task | Command |
| --- | --- |
| Run a development build | `cargo run -p koi` |
| Run the tests | `cargo test` |
| Format and lint | `cargo fmt --all` and `cargo clippy --all-targets -- -D warnings` |
| Drive the real app from a script file | `cargo run -p koi -- --scenario smoke` (no server needed) |
| Measure performance | `cargo run -p koi --profile perf -- --scenario perf-standard` |
| Release a version | Push a tag such as `v0.2.0`; [release.yml](.github/workflows/release.yml) builds the installer and publishes the release |

A development build has extra tools:

| Key | Tool |
| --- | --- |
| **F1** | Developer menu: glass, artwork loading, the frame readout |
| **F2** | Component and motion gallery |
| **F3** | Frame profiler |
| **F4** | Show the splash screen |

Set `KOI_SPLASH=off` to skip the splash. [docs/14](docs/14-DEV-ENVIRONMENT.md)
has the whole environment, and [AGENTS.md](AGENTS.md) is the starting point
for contributors and AI agents.

### How it's built

| Part | Choice |
| --- | --- |
| Language | Rust, 2024 edition |
| Interface | [egui](https://github.com/emilk/egui) / eframe on OpenGL (glow) |
| Video | mpv through [`libmpv2`](https://crates.io/crates/libmpv2) and its render API |
| Network | `reqwest` (rustls) on a small Tokio runtime; the interface thread never waits |
| Server API | Hand-written, typed models for Jellyfin 12.x (10.11 where cheap) |
| Glass | Our own shader: one shared backdrop, refraction, blur and colour fringes |

The code is five crates ([ADR-0012](docs/decisions/0012-crate-layout.md)):
`crates/api` is the Jellyfin client, `crates/ui` (`koi-ui`) the design system,
`crates/player` (`koi-player`) the video engine, `crates/perf` (`koi-perf`)
their timing hooks, and `crates/app` is Koi itself. Design decisions are
recorded as [ADRs](docs/decisions/).

### Documentation

| Doc | About |
| --- | --- |
| [01 Vision & Scope](docs/01-VISION-AND-SCOPE.md) | What Koi is, and what it isn't |
| [02 Architecture](docs/02-ARCHITECTURE.md) | Crates, threads and how data flows |
| [03 Tech Stack](docs/03-TECH-STACK.md) | Every dependency and why |
| [04 Jellyfin API](docs/04-JELLYFIN-API.md) | Sign-in, endpoints and playback reporting |
| [05 MPV Integration](docs/05-MPV-INTEGRATION.md) | How video gets on screen |
| [06 Rust Guidelines](docs/06-RUST-GUIDELINES.md) | Coding standards |
| [07 Roadmap](docs/07-ROADMAP.md) | Milestones |
| [08 Features](docs/08-FEATURES.md) | The full feature list |
| [09 Project Rules](docs/09-PROJECT-RULES.md) | Commits, CI, Definition of Done |
| [10 Considerations](docs/10-CONSIDERATIONS-AND-DECISIONS.md) | Open questions, and what was decided where |
| [11 Code Organization](docs/11-CODE-ORGANIZATION.md) | Modules, files, where code and tests go |
| [12 Testing](docs/12-TESTING.md) | Unit tests, headless UI tests and scenarios |
| [13 Lessons Learned](docs/13-LESSONS-LEARNED.md) | Mistakes made, and the guards against them |
| [14 Dev Environment](docs/14-DEV-ENVIRONMENT.md) | Setup, commands, profiling |
| [15 Design System](docs/15-DESIGN-SYSTEM.md) | Building a screen: tokens, motion, glass, components |
| [17 Liquid Glass research](docs/17-LIQUID-GLASS-RESEARCH-2026-11-26.md) | The glass material, measured |
| [`features/`](features/STATUS.md) | What's done, in progress and next |

---

## The logo

<img src="crates/app/assets/brand/icon-128.png" alt="Koi app icon" width="64" align="right">

**KOI** spells out a projector:

- the **K** throws the light;
- the **O** is a lens of Koi's own clear glass, with a play button on it;
- the **I** is the screen the beam lands on.

The app draws the logo itself, so even the lens bends what's behind it.
`crates/app/assets/brand/` has the icons (16–1024 px), `koi.ico`, the wordmark and the
[brand sheet](crates/app/assets/brand/brand-sheet.png), which lists the colours,
spacing and usage. The letters are set in Nunito.

## Credits

- [Jellyfin](https://jellyfin.org/), the free media server Koi talks to.
- [mpv](https://mpv.io/), which plays everything.
- [egui](https://github.com/emilk/egui), the interface toolkit.
- Fonts: [Inter](https://rsms.me/inter/) and [Nunito](https://fonts.google.com/specimen/Nunito)
  (SIL Open Font License), [JetBrains Mono](https://www.jetbrains.com/lp/mono/),
  and [Lucide](https://lucide.dev/) icons.

Koi isn't affiliated with the Jellyfin project.

## Licence

Koi is free software under the [GNU General Public License v3.0 or later](LICENSE)
([ADR-0013](docs/decisions/0013-license.md)). The Windows installer also ships
libmpv (GPL-2.0-or-later) and the fonts and icons above under their own
licences, listed in `packaging/windows/THIRD-PARTY-NOTICES.txt`.
