# AGENTS.md — how to work on Koi

Koi is a native Rust desktop Jellyfin client: egui for the UI, libmpv for video. Rust 1.100 on `x86_64-pc-windows-gnu`; GitHub `koi-player/koi`. If you change how the project works, change this file in the same change.

## 1. Start

1. Look in `koi-local/plans/` (§5) for a plan covering your task. Its **Resume here** is where work stopped.
2. Read only the doc for your task, and only the part you need:

| Task | Read |
| --- | --- |
| The crates, threads, where code goes | [architecture](docs/architecture.md) |
| Writing Rust here: errors, `unsafe`, settings files, dependencies, pitfalls | [code-guidelines](docs/code-guidelines.md) |
| The server API | [jellyfin-api](docs/jellyfin-api.md) |
| Video | [mpv](docs/mpv.md) |
| UI and styling | [design-system](docs/design-system.md), [type-and-glass](docs/type-and-glass.md), the [`liquid-glass-ui` skill](.claude/skills/liquid-glass-ui/SKILL.md) |
| A release's What's new | the [`whats-new` skill](.claude/skills/whats-new/SKILL.md) |
| Tests | [testing](docs/testing.md) |
| Setup, building, scenarios, measuring performance, worktrees | [dev-environment](docs/dev-environment.md) |
| The Koi Enhanced server plugin | its own repo, `../koi-enhanced-plugin`: `docs/api.md`; unbuilt features in `koi-local/ideas/koi-enhanced-features.md` |

## 2. Settled decisions

Change one only on purpose, and change this list with it.

- **Async only for I/O.** Tokio and `reqwest` run on background threads; the egui UI is synchronous, polls channels and is woken with `request_repaint()`. Pure logic stays pure, so it tests without a runtime.
- **The UI thread never waits** on the network, disk, the OS, a subprocess, mpv's client API or a lock: a wait there is a frozen window. Anything that can block starts with `ui_thread::must_not_block`, and the standard scenario (`cargo run -p koi --profile perf -- --scenario perf-standard`) reports 0 violations. Understand a wait before moving it to a thread.
- **egui/eframe (glow) with libmpv's render API**, so glass and controls sit over the video in one window.
- **Sign-in is username and password** (`POST /Users/AuthenticateByName`). The token goes in `Authorization`, never `X-Emby-Authorization`, which breaks on 10.11. No admin API keys.
- **Six crates, arrows point down:** `app` uses `api`, `koi-config`, `koi-ui` and `koi-player`; `koi-player` and `app` time their work through `koi-perf`. `koi-ui` knows nothing of Jellyfin or screens, `koi-player` nothing of the UI, `koi-config` nothing but Koi's files. Each tests alone and the build stays parallel.
- **The glass is its own repository**, `koi-player/koi-glass`, pinned by commit: its shaders are the one copy that Koi, its logos and its website draw from. A glass change is made there, then the pin moves ([dev-environment](docs/dev-environment.md#changing-the-glass)).
- **The logo is its own repository too**, `koi-player/koi-logos`: its `koi-brand` crate draws the logo in the app, and `koi-brand-icons` holds the app icon for the `.exe`, the window and the installer. Koi keeps no picture of the logo; its pictures are at logos.koi-player.app. Never draw the logo here; change koi-logos, release it, then move both pins to that commit.
- **Windows builds with GNU and WinLibs GCC, no Visual Studio.** So no crate may need cmake, NASM or OpenSSL; TLS is rustls on `ring`.
- **Few dependencies.** Each new crate gets a one-line reason in `[workspace.dependencies]` and fits the [budget](docs/code-guidelines.md#dependencies).
- **GPL-3.0-or-later**, because libmpv ships with it.

## 3. Code

- **Small files:** `module.rs` plus `module/`, never `mod.rs`. Split past ~300–500 lines.
- **Errors:** `thiserror` in libraries, `anyhow` only in `app`. No `unwrap`, `expect` or `panic!` outside tests, but a rare `expect` with its reason.
- **`unsafe`** only at a C or OS boundary, each block with a `// SAFETY:` comment.
- **Never log secrets.** Tokens are redacted in `Debug`.
- **Settings files have versions.** A new setting is a field with a default in `crates/config`; renaming, removing or changing the meaning of one needs a new migration. The rules are in [code-guidelines](docs/code-guidelines.md#settings-files).
- **Every interactive widget names itself** (`response.widget_info(…)`): tests, scenarios and screen readers find it by that name.
- **Glass follows [the rules](docs/design-system.md#liquid-glass).**
- **Comments say why, in their own words.** Never point at a plan, an issue or a doc section: those move or vanish.
- **A mistake found is fixed everywhere it occurs** and gets a guard: a test, a lint, or a comment where it would recur. Only a major mistake that will recur anywhere gets a line in [Pitfalls](docs/code-guidelines.md#pitfalls); one-off bugs and minor issues never do.
- **Tests cover the core only:** the API client (`wiremock`), pure logic, core components. Not every screen or tweak; a few tests per behaviour, one per bug. Delete throwaway tests before finishing.

## 4. What goes in git

Only what someone reads before changing something: this file, the README, `docs/`, the skills, and comments in the code. No feature files, status boards, decision records, roadmaps, research or session logs: they go stale.

**Docs describe how things are now.** No dates, history, "planned" or status. A change that makes a doc wrong fixes it in the same change. A doc nobody reads before working is deleted.

## 5. `koi-local`: everything else

`koi-local` sits beside the repo (`../koi-local` from the main checkout; from a worktree, the main checkout is the parent of `git rev-parse --path-format=absolute --git-common-dir`). It is not in git, and every session and worktree sees the same one.

- `plans/<name>.md`: **one per piece of work** that spans more than one sitting: goal, checklist, decisions, and a **Resume here** at the bottom, kept current. **Delete it when the work is done**, after moving what lasts to where it is read: a reason into a comment, a behaviour into its doc, a rule into this file.
- `ideas/`: what Koi might do later. Make one a plan to start it.
- `notes/`: measurements, research, a server quirk still being worked out.
- `archive/`: old docs, for looking things up. Nothing there is current.

## 6. Working here

- **Edit with the Edit and Write tools**, never a script (Python, sed, PowerShell).
- **Search first, then read the lines that matter**, not whole files or docs.
- **Write the reason, not who asked:** "Jellyfin only accepts this header from 10.11 on", never "the owner asked" or a name. In comments, docs and commits alike.
- **Sessions share the checkout.** Touch only your task's files. Never revert, commit or reformat changes you didn't make.
- **While iterating, `cargo check` is enough.** Full checks only before a merge (§7).
- **After a finished change, start the build for the user.** Name it first: `KOI_BUILD_NAME=<a few words on what changed>` in `.env.worktree` in the checkout's root (a start-up hook creates the file). Then `cargo run --release -p koi` in the background. If `koi.exe` is locked, a Koi is still running: ask the user to close it, don't kill it.
- **Commit only when asked**, as the repo's configured identity, in Conventional Commits (`feat(player): …`). Never put a personal name, account, email or domain in the repo.

## 7. Done

Before a merge:

- `cargo fmt --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` (`--workspace`, or xtask is left out) and `cargo test` pass.
- UI, image or playback work: the standard scenario reports 0 violations.
- The change works in the real app; "it compiles" is not done.
- The docs it made wrong are fixed, and its plan is deleted (or its **Resume here** says what is left).
