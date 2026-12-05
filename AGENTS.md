# AGENTS.md — how to work on Koi

Koi is a native Rust desktop Jellyfin client: egui for the UI, libmpv for video. The plan is in [`docs/`](docs/) (index: [README.md](README.md)). The state of each feature is in [`features/STATUS.md`](features/STATUS.md). If you change how the project works, update this file in the same change.

## 1. Start of a session

1. Open [`features/STATUS.md`](features/STATUS.md) and the feature file you will work on. Its **Resume here** note is where work stopped.
2. Skim [docs/13 — Lessons Learned](docs/13-LESSONS-LEARNED.md).
3. Read only the doc for your task:

| Task | Read |
| --- | --- |
| Threads, the UI loop, where code goes | [02](docs/02-ARCHITECTURE.md), [11](docs/11-CODE-ORGANIZATION.md) |
| A new dependency | [03](docs/03-TECH-STACK.md), its dependency budget first |
| The server API | [04](docs/04-JELLYFIN-API.md) |
| Video | [05](docs/05-MPV-INTEGRATION.md) |
| UI and styling | [15](docs/15-DESIGN-SYSTEM.md), including its glass rules, [19](docs/19-TYPE-AND-GLASS.md) (text roles, text colours, which glass), and the [`liquid-glass-ui` skill](.claude/skills/liquid-glass-ui/SKILL.md) |
| A release's What's new | the [`whats-new` skill](.claude/skills/whats-new/SKILL.md) |
| Tests, driving the app | [12](docs/12-TESTING.md), [14 §14.7](docs/14-DEV-ENVIRONMENT.md) |
| Setup, building, worktrees | [14](docs/14-DEV-ENVIRONMENT.md) (`cargo run -p xtask -- setup`, then `cargo run -p koi`; `-- clean` trims old builds, run by a session-start hook) |
| The Koi Enhanced server plugin | its own repo, `../koi-enhanced-plugin`: `docs/SPEC.md` is the one place that describes it |

## 2. Settled decisions

If you think one is wrong, write an [ADR](docs/decisions/). Never just deviate.

- **Async only for I/O.** Tokio and `reqwest` run on background threads. The egui UI is synchronous: it polls channels and is woken with `request_repaint()`. Pure logic stays pure. ([ADR-0002](docs/decisions/0002-async-runtime.md))
- **The UI thread never waits** on the network, disk, the OS, a subprocess, mpv's client API or a lock. Anything that can block starts with `ui_thread::must_not_block`. The standard scenario (`cargo run -p koi --profile perf -- --scenario perf-standard`) reports 0 violations. Understand the wait before moving it to a thread. ([ADR-0006](docs/decisions/0006-ui-thread-never-waits.md))
- **egui/eframe (glow) and libmpv2's render API.** ([03](docs/03-TECH-STACK.md), [05](docs/05-MPV-INTEGRATION.md))
- **Sign-in is username and password** (`POST /Users/AuthenticateByName`). The user's access token goes in the `Authorization` header, never `X-Emby-Authorization`, because that breaks on 10.11. No admin API keys.
- **Six crates, arrows point down:** `app` uses `api`, `koi-config`, `koi-ui` and `koi-player`; the last two share `koi-perf`. `koi-ui` knows nothing of Jellyfin or the screens; `koi-player` knows nothing of the UI; `koi-config` owns what is kept in Koi's files and knows nothing of the rest. ([doc 02 §2.1](docs/02-ARCHITECTURE.md))
- **Few dependencies.** Each new crate needs a one-line reason and has to fit the [budget](docs/03-TECH-STACK.md#38-dependency-budget--what-each-major-choice-costs).

## 3. Writing code

- **Small files:** `module.rs` plus a `module/` folder, never `mod.rs`. Past ~300–500 lines, split.
- **Errors:** `thiserror` in libraries, `anyhow` only in `app`. No `unwrap`, `expect` or `panic!` outside tests, except a rare `expect` with its reason.
- **`unsafe`** only at a C or OS boundary (mpv, the glass shader, system queries, GPU timers), each block with a `// SAFETY:` comment.
- **Never log secrets.** Tokens are redacted in `Debug`.
- **Settings files have versions.** A new setting is a field in a section of `crates/config` (`schema/sections.rs`, never at the top level) with a default, and needs nothing else. Every setting is written to the file, defaults included: no `skip_serializing_if` on a setting. Names are `snake_case` and never start with a group's name: settings that would share a prefix are a table of their own (`[playback.autoplay] countdown`, not `autoplay_countdown`). An account's own choices go under `[account."<id>"]`. Renaming or removing a field, or changing what its values mean, needs a new migration: the next `crates/config/src/migrations/NNNN.rs`, whose `operations()` lists every change (`Rename`, `Remove`, or `Run` for code), added to `ALL`. One migration per change to `main`, holding as many operations as it needs. A migration on `main` is never edited, because betas ship `main` nightly; a later change is a later migration. If two branches both add the same number, the one merged second renumbers. The rules are in `migrations.rs`.
- **Every interactive widget names itself** (`response.widget_info(…)`). Tests, scenarios and screen readers find it by that name.
- **Glass follows the rules in [docs/15 §15.5](docs/15-DESIGN-SYSTEM.md).**
- **Newest Rust**, current dependencies.
- **Performance** is measured on the `perf` build, never a debug build.
- **A mistake found is fixed everywhere it occurs** and logged in [docs/13](docs/13-LESSONS-LEARNED.md) with a guard.

## 4. Tests

- **Test the core only:** the API client, pure logic, and core components such as the design system's widgets or the player's state.
- **Don't test every UI element or page.** One headless test for a key flow is fine; one per screen or per tweak is not.
- A behaviour gets a few tests, including one for each bug found, never twenty. Mock HTTP with `wiremock`.
- Delete throwaway tests before finishing.

## 5. How agents work here

- **Edit files with the Edit and Write tools.** Never write a script (Python, sed, awk, PowerShell) to change a file.
- **Read only what you need.** Search first, then read the lines that matter, not whole files or docs.
- **Write down the reason, not who asked.** Say why something is the way it is ("Jellyfin only accepts this header from 10.11 on"), never "the owner asked" or a person's name. This applies to code comments, docs, feature files and commit messages.
- **A new feature gets a file:** copy [`features/_TEMPLATE.md`](features/_TEMPLATE.md) to `features/NNNN-short-name.md` (the next number) and add its line to `features/STATUS.md`.
- **Keep your own docs current.** The feature file you work on (checklist, decision log, **Resume here**), its line in `features/STATUS.md`, and any `docs/` page your change makes wrong, all in the same change. Update only your own feature's file and line. Stale docs are a bug.
- **Several sessions may share the checkout.** Touch only the files your task needs. Never revert, commit or reformat changes you didn't make.
- **While iterating, `cargo check` is enough.** Run the full checks only before a merge (§6).
- **After a finished change, start the build for the user, named after your work:** put `KOI_BUILD_NAME=Toolbar redesign` in `.env.worktree` in the checkout's root (never committed; a session-start hook makes it from `.env.worktree.example` and asks for the name while it is empty; [14 §14.7](docs/14-DEV-ENVIRONMENT.md)), then `cargo run --release -p koi` in the background. The name shows in the window's corner as "Development build: Toolbar redesign · <version>" (`crates/app/src/dev_tag.rs`), so builds from different sessions can be told apart. A few words, what the change is, not the branch. Official builds never show it. If `koi.exe` is locked, a Koi is still running. Ask the user to close it, and don't kill it yourself.
- **Commit only when asked**, with the repo's own git identity (already configured). Never put a personal name, account, email or domain in the repo.

## 6. Done

The full checklist is [doc 09 §9.6](docs/09-PROJECT-RULES.md). Before a merge:

- `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings` and `cargo test` all pass.
- The feature file and `features/STATUS.md` say what was built and how it was verified.
- What the feature claims works in the real app. "It compiles" is not done.

## 7. Environment

Rust 1.100 (`rust-toolchain.toml`) on `x86_64-pc-windows-gnu` with WinLibs GCC, no Visual Studio ([ADR-0003](docs/decisions/0003-windows-toolchain.md)). TLS is rustls with ring. `cargo run -p xtask -- setup` gets libmpv; nothing goes on `PATH`. GitHub: `koi-player/koi`.
