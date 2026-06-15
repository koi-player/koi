# AGENTS.md — Rules for AI agents & future sessions

This file tells any agent (or human) picking up JellyRS how to get oriented fast and work consistently with the plan. **Read this first, then [README.md](README.md).** If you change how the project works, update this file in the same change.

> JellyRS is a **native Rust desktop Jellyfin client** with **MPV** for video. Current phase: **planning → early implementation**. The plan lives in [`docs/`](docs/); per-feature working notes live in [`features/`](features/).

## 1. Start-of-session checklist

1. Read this file and [README.md](README.md) (the doc index).
2. Check **[features/](features/)** — open `features/STATUS.md` (or list the files) to see what's **in progress**, **done**, and **next**. Each feature has its own MD file; the one marked `In progress` is where work was left off.
3. **Skim [docs/13 — Lessons Learned](docs/13-LESSONS-LEARNED.md)** so you inherit past mistakes and don't repeat them.
4. Skim the docs relevant to your task:
   - Building UI/threading? → [02 Architecture](docs/02-ARCHITECTURE.md), [11 Code Organization](docs/11-CODE-ORGANIZATION.md).
   - Adding a dependency? → [03 Tech Stack](docs/03-TECH-STACK.md) (check required-vs-optional + the dependency budget first).
   - Touching the server API? → [04 Jellyfin API](docs/04-JELLYFIN-API.md).
   - Touching video? → [05 MPV Integration](docs/05-MPV-INTEGRATION.md).
   - Writing tests? → [12 Testing](docs/12-TESTING.md).
   - Setting up the machine / building / the editor? → [14 Dev Environment](docs/14-DEV-ENVIRONMENT.md).
   - Styling / building UI? → [15 Design System](docs/15-DESIGN-SYSTEM.md) (egui translation) + the source of truth in [`design/`](design/).
5. Confirm where we are in the [Roadmap](docs/07-ROADMAP.md). **Do not build ahead of the current milestone.**

## 2. The non-negotiable decisions (don't silently reverse these)

These are settled. If you think one is wrong, write an [ADR](docs/decisions/) proposing the change — don't just deviate.

- **Tokio + `reqwest` (async), feature-trimmed.** Run the runtime on background threads; marshal results to the synchronous egui UI via channel + `egui::Context::request_repaint()`. **Confine `async` to the I/O layer** — `ui` stays sync, `core` stays mostly pure. Cancellation via `CancellationToken`/`JoinSet`. The no-runtime/threads model is a documented fallback only. ([doc 03 Decision C](docs/03-TECH-STACK.md), [ADR-0002](docs/decisions/0002-async-runtime.md), [doc 02 §2.3–2.4](docs/02-ARCHITECTURE.md))
- **GUI = egui/eframe (glow backend); Video = libmpv2 (render API).** egui is the chosen toolkit; the M2 render spike *confirms* it (the gtk4/relm4 fallback is live only if that spike fails). The open question is the render *strategy*, not the toolkit. ([doc 03](docs/03-TECH-STACK.md), [doc 05 §5.8](docs/05-MPV-INTEGRATION.md))
- **Auth = username + password** (`POST /Users/AuthenticateByName`). The resulting **user access token** is what we put in the `Authorization` header — that is normal client behavior, **not** "API-consumer" auth. We do **not** use admin-created API keys. ([doc 04 §4.1](docs/04-JELLYFIN-API.md))
- **Use the `Authorization` header**, never `X-Emby-Authorization` (breaks on 10.11.x).
- **Minimize dependencies.** Every new crate needs a one-line justification in the PR and must respect the [dependency budget](docs/03-TECH-STACK.md#38-dependency-budget--what-each-major-choice-costs).
- **Layered crates, dependency arrows point inward to `core`** (which depends on nothing of ours). ([doc 02](docs/02-ARCHITECTURE.md), [doc 11](docs/11-CODE-ORGANIZATION.md))

## 3. The per-feature workflow (IMPORTANT — how we hand off)

**When you start a feature, create/claim a file in [`features/`](features/).** This is how the next agent picks up cleanly.

1. **Starting a feature:** copy [`features/_TEMPLATE.md`](features/_TEMPLATE.md) to `features/NNNN-short-name.md` (next number). Fill in goal, scope, the design/approach, and the task checklist. Set status to **In progress**. Add a line to `features/STATUS.md`.
2. **While working:** keep the feature file's **task checklist** and **decision log** current. If you make a non-obvious choice, write it down there (or as an ADR if architecturally significant). Leave a **"Resume here"** note at the bottom whenever you stop mid-task — this is the single most useful thing for the next session.
3. **Finishing:** tick the remaining tasks, set status to **Done**, note how it was verified (which [roadmap exit criterion](docs/07-ROADMAP.md) / manual test), and update `features/STATUS.md`. Update any affected `docs/` in the same change.

A feature is not "done" because it compiles — see the Definition of Done below.

## 4. Coding conventions (the short version; full detail in docs 06/11/12)

- Files stay small: `module.rs` + `module/` dirs, **never `mod.rs`**; group by cohesion; ~300–500 lines is a split *smell*. ([doc 11](docs/11-CODE-ORGANIZATION.md))
- Errors: `thiserror` in libs, `anyhow` only in `app`. **No `unwrap`/`expect`/`panic!`** in non-test code (justified `expect` with a reason is the rare exception). ([doc 06](docs/06-RUST-GUIDELINES.md))
- `unsafe` only in `player` (the MPV FFI), each block with a `// SAFETY:` comment.
- Never block the UI thread; never log secrets; redact tokens in `Debug`.
- Tests are **useful, not bloated** — test behavior/logic, not the type system; a behavior gets a *small* set of tests, not 20. Mock HTTP with **`wiremock`** (async; gold standard for reqwest). ([doc 12](docs/12-TESTING.md))
- **Ride the newest Rust.** Latest edition/toolchain, adopt newly-stabilized features, nightly OK; keep deps current. Quality stays high — newest ≠ sloppy. ([doc 06 §6.1](docs/06-RUST-GUIDELINES.md))
- **When you fix or find a mistake, fix it everywhere** (retroactively) and **log it** in [docs/13](docs/13-LESSONS-LEARNED.md) with a guard. ([doc 09 §9.12](docs/09-PROJECT-RULES.md))

## 5. Definition of Done

**The canonical checklist is [doc 09 §9.6](docs/09-PROJECT-RULES.md) — it wins if anything here differs.** The essentials, as a quick reminder:

- Green `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test`; no `unwrap`/`expect`/`panic!` in non-test code.
- The **feature file** + any affected `docs/` updated; any **mistake** found logged in [docs/13](docs/13-LESSONS-LEARNED.md) and fixed retroactively.
- The milestone **exit criterion** it claims **actually demonstrably works** (manually verified for UI/playback) — "it compiles" is not Done.

## 6. Before you finish a session

- Update the active `features/NNNN-*.md` (status + **Resume here** note) and `features/STATUS.md`.
- If you made an architectural decision, add an [ADR](docs/decisions/).
- If you discovered/fixed a mistake, add an entry to [docs/13 — Lessons Learned](docs/13-LESSONS-LEARNED.md) and apply the fix retroactively.
- If you changed the plan, update the relevant `docs/` file — **stale docs are a bug.**
- Leave the tree green (`fmt`/`clippy`/`test`) or clearly note in the feature file what's red and why.

## 7. Project status (keep this current)

- **Phase:** **M0 implementation — code-complete, awaiting live sign-off.** Both crates (`api` + `app`) are built; `cargo fmt`/`clippy -D warnings`/`test` all green (20 tests). The walking-skeleton UI (connect → connected → logout), persistence, and session restore are implemented. **Not yet done:** the owner's manual run against a real 10.11 server (the M0 exit criteria) + the first CI run. See [`features/0001`](features/0001-server-connection-and-login.md) ("Resume here").
- **Next up:** finish M0 sign-off (above), then [M1 — Browse](docs/07-ROADMAP.md#m1--browse-read-only-with-artwork). `core`/`player`/`ui` crates arrive at M2 (still the 2-crate MVP shortcut).
- **Repo:** git initialised on `main`. New ADR: [ADR-0004](docs/decisions/0004-keyring-crate.md) (keyring 3.x). New lesson: [docs/13 L-0002](docs/13-LESSONS-LEARNED.md) (toolchain default-host).
- **Environment (ready):** Rust **1.96**, default toolchain **and host** `x86_64-pc-windows-gnu` (MinGW, **no Visual Studio** — [ADR-0003](docs/decisions/0003-windows-toolchain.md); host aligned per L-0002). **WinLibs** GCC 16.1.0 (UCRT) on PATH (needed for `ring`'s C). TLS is rustls + **ring** (no aws-lc/cmake). `.gitignore` + `.mcp.json` (RustRover MCP, gitignored) exist; preferred editor is **RustRover via MCP** ([doc 14](docs/14-DEV-ENVIRONMENT.md)).

*Update §7 and `features/STATUS.md` at the end of every working session so the next agent knows the true state.*
