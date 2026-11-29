# AGENTS.md — Rules for AI agents & future sessions

This file tells any agent (or human) picking up Koi how to get oriented fast and work consistently with the plan. **Read this first, then [README.md](README.md).** If you change how the project works, update this file in the same change.

> Koi is a **native Rust desktop Jellyfin client** with **MPV** for video. Current phase: **daily-driver features built; robustness, playback negotiation and packaging next** (§7). The plan lives in [`docs/`](docs/); per-feature working notes live in [`features/`](features/).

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
   - Styling / building UI? → [15 Design System](docs/15-DESIGN-SYSTEM.md) (what to use for what), the design system's code in `crates/ui`, and the [`liquid-glass-ui` skill](.claude/skills/liquid-glass-ui/SKILL.md). The glass rules are in §4 below.
   - New machine? → `cargo run -p xtask -- setup`, then `cargo run -p koi` ([14 Dev Environment §14.1](docs/14-DEV-ENVIRONMENT.md)).
   - Working in a git worktree? → [14 Dev Environment §14.8](docs/14-DEV-ENVIRONMENT.md): no setup needed, dependencies are not rebuilt (shared build directory), libmpv is found in the main checkout.
   - Chasing lag, or need to run/drive the app yourself? → [14 Dev Environment §14.7](docs/14-DEV-ENVIRONMENT.md) (never take focus; the frame profiler; the standard scenario).
   - Need to **see, click or test the UI**? → [12 Testing §12.4](docs/12-TESTING.md) and [14 Dev Environment §14.7](docs/14-DEV-ENVIRONMENT.md). Everything is a `cargo` command whose results you read with your own file and image tools — headless tests under `cargo test`, and `cargo run -p koi -- --scenario <name>` for the real app. **There are no scripts, and none should be added** ([ADR-0007](docs/decisions/0007-headless-ui-tests.md)).
5. Confirm where we are in the [Roadmap](docs/07-ROADMAP.md). **Do not build ahead of the current milestone.**

## 2. The non-negotiable decisions (don't silently reverse these)

These are settled. If you think one is wrong, write an [ADR](docs/decisions/) proposing the change — don't just deviate.

- **Tokio + `reqwest` (async), feature-trimmed.** Run the runtime on background threads; marshal results to the synchronous egui UI via channel + `egui::Context::request_repaint()`. **Confine `async` to the I/O layer** — the UI stays synchronous and only polls; pure logic stays pure. Cancellation via `CancellationToken`/`JoinSet`. The no-runtime/threads model is a documented fallback only. ([doc 03 Decision C](docs/03-TECH-STACK.md), [ADR-0002](docs/decisions/0002-async-runtime.md), [doc 02 §2.3–2.4](docs/02-ARCHITECTURE.md))
- **GUI = egui/eframe (glow backend); Video = libmpv2 (render API).** egui is the chosen toolkit; the M2 render spike *confirms* it (the gtk4/relm4 fallback is live only if that spike fails). The open question is the render *strategy*, not the toolkit. ([doc 03](docs/03-TECH-STACK.md), [doc 05 §5.8](docs/05-MPV-INTEGRATION.md))
- **Auth = username + password** (`POST /Users/AuthenticateByName`). The resulting **user access token** is what we put in the `Authorization` header — that is normal client behavior, **not** "API-consumer" auth. We do **not** use admin-created API keys. ([doc 04 §4.1](docs/04-JELLYFIN-API.md))
- **Use the `Authorization` header**, never `X-Emby-Authorization` (breaks on 10.11.x).
- **The UI thread never waits on anything** — network, disk, the OS, a subprocess, mpv's client API, or a lock a background thread holds while it works. Async I/O goes to a Tokio task, blocking/CPU one-shots to `spawn_blocking`, ordered stateful work to one owner thread + a channel; GL and mpv's `render()` stay on the UI thread but must be work, not waiting. Every function that can block starts with `ui_thread::must_not_block`, Clippy flags the std calls that wait, and the standard scenario (`cargo run -p koi --profile perf -- --scenario perf-standard`) must report 0 violations. "Put it on a thread" is *not* the rule — understand the wait first. ([ADR-0006](docs/decisions/0006-ui-thread-never-waits.md), [doc 06 §6.4](docs/06-RUST-GUIDELINES.md))
- **Minimize dependencies.** Every new crate needs a one-line justification in the PR and must respect the [dependency budget](docs/03-TECH-STACK.md#38-dependency-budget--what-each-major-choice-costs).
- **Five crates, arrows point down:** `app` → `api`, `koi-ui`, `koi-player` → `koi-perf`. The design system (`koi-ui`) knows nothing of Jellyfin, the player or the screens; the engine (`koi-player`) knows nothing of the UI. No `core` crate or port traits until a second implementation needs one. ([doc 02](docs/02-ARCHITECTURE.md), [ADR-0012](docs/decisions/0012-crate-layout.md))

## 3. The per-feature workflow (IMPORTANT — how we hand off)

**When you start a feature, create/claim a file in [`features/`](features/).** This is how the next agent picks up cleanly.

1. **Starting a feature:** copy [`features/_TEMPLATE.md`](features/_TEMPLATE.md) to `features/NNNN-short-name.md` (next number). Fill in goal, scope, the design/approach, and the task checklist. Set status to **In progress**. Add a line to `features/STATUS.md`.
2. **While working:** keep the feature file's **task checklist** and **decision log** current. If you make a non-obvious choice, write it down there (or as an ADR if architecturally significant). Leave a **"Resume here"** note at the bottom whenever you stop mid-task — this is the single most useful thing for the next session.
3. **Finishing:** tick the remaining tasks, set status to **Done**, note how it was verified (which [roadmap exit criterion](docs/07-ROADMAP.md) / manual test), and update `features/STATUS.md`. Update any affected `docs/` in the same change.

A feature is not "done" because it compiles — see the Definition of Done below.

## 4. Coding conventions (the short version; full detail in docs 06/11/12)

- Files stay small: `module.rs` + `module/` dirs, **never `mod.rs`**; group by cohesion; ~300–500 lines is a split *smell*. ([doc 11](docs/11-CODE-ORGANIZATION.md))
- Errors: `thiserror` in libs, `anyhow` only in `app`. **No `unwrap`/`expect`/`panic!`** in non-test code (justified `expect` with a reason is the rare exception). ([doc 06](docs/06-RUST-GUIDELINES.md))
- `unsafe` only where a C or OS interface needs it — the mpv FFI (`koi-player`), the glass shader and two system queries (`koi-ui`, ADR-0005), the dev tools' GPU timers — each block with a `// SAFETY:` comment.
- The UI thread never waits (ADR-0006 — see §2); never log secrets; redact tokens in `Debug`.
- Performance claims come from the `perf` build (`cargo build --profile perf`), never a debug build ([doc 14 §14.7](docs/14-DEV-ENVIRONMENT.md), [docs/13 L-0011](docs/13-LESSONS-LEARNED.md)).
- Tests are **useful, not bloated** — test behavior/logic, not the type system; a behavior gets a *small* set of tests, not 20. Mock HTTP with **`wiremock`** (async; gold standard for reqwest). ([doc 12](docs/12-TESTING.md))
- **Ride the newest Rust.** Latest edition/toolchain, adopt newly-stabilized features, nightly OK; keep deps current. Quality stays high — newest ≠ sloppy. ([doc 06 §6.1](docs/06-RUST-GUIDELINES.md))
- **Every interactive widget names itself.** Stock egui widgets do; a custom-painted one calls `response.widget_info(|| egui::WidgetInfo::labeled(…))`. That name is how the headless tests and the scenarios find it — and what a screen reader reads. Test UI with the harness ([doc 12 §12.4](docs/12-TESTING.md)), never by launching the app and looking.
- **Glass follows one set of rules** (features/0016, [ADR-0010](docs/decisions/0010-shared-glass-backdrop.md); `ui/material.rs`'s module doc is the reference, and tests in it enforce the first three):
  1. **Only the material draws glass.** A surface is `ui::material::Liquid` (usually through a component). Nothing else calls `widgets::glass`, builds a `GlassStyle` or writes a blur. The splash's drops (`widgets::glass::drops`) are the one other glass, for the splash, the loader and the logo's lens (`brand.rs`, features/0018) only.
  2. **Choose glass by what the surface is for, never by how you want it to look:** `Glass::Standard` — a control; `Glass::Panel` — what floats with words on it (a list, a popover, a dialog, a sidebar); `Glass::Bar` — the app's chrome, or a control whose label has to read over artwork. A screen never names `Glass::Frosted` or `Glass::Clear`.
  3. **How frosted a surface is, is one formula:** `frost = floor + (1 − floor) × the user's setting`. The floors are `tokens::liquid::{CONTROL,PANEL,BAR}_FROST` (0, 0.8, 0.8). Blur, tint, colour adjustment and bleed all follow from the frost. Never set any of them for one surface; if something is hard to read, it has the wrong role or its floor is wrong for every surface of that role.
  4. **The user's setting is theirs:** Settings → Glass (config `glass_intensity`, `material::set_glassiness`). The system's settings come on top (`ui/material/system.rs`): transparency effects off → frosted, a contrast theme → flat. Do not branch a layout on any of them.
  5. **No glass on glass.** What sits on a bar or a panel is plain (`IconButton::plain()`, `ButtonKind::Plain`). The one exception is a held knob lifting into a lens.
  6. **What outlines a piece of glass follows its edge:** draw a focus ring, an error line or any other line along a glass body with `material::edge_line` (`focus_ring` uses it), never `rect_stroke` — glass panels have continuous corners (`tokens::liquid::CORNER_SMOOTHING`) and a circular stroke leaves the edge at the corners. Nothing is laid over glass in its own shape: darkening is `Liquid::dim`, the hairline is `Liquid::rim`.
  7. **Every surface has to work flat** (`Mode::Flat`: the fallback when the shader cannot run, and the contrast-theme look). Glass is never the only thing that tells two things apart.
  8. **Order of drawing is the cost.** Glass panels share one picture of the frame as long as nothing is drawn under them in between. Where there is a choice, draw a page's content first and its glass after — not content, glass, content under the next glass.
  9. **Every number is a token** (`tokens::liquid`), and a number described as Apple's needs a source: most of the glass's are ours ([docs/17 §17.5](docs/17-LIQUID-GLASS-RESEARCH-2026-11-26.md)).
  10. **Changing the shader:** measure before and after on the stress page (`KOI_DEV_GALLERY=stress`, `KOI_DEV_VSYNC=off`; [docs/17 Appendix A](docs/17-LIQUID-GLASS-RESEARCH-2026-11-26.md)) and look at enlarged screenshots of a button, a panel, the bar and the held lens. Never read the backdrop texture outside the area copied for the panel.
- **When you fix or find a mistake, fix it everywhere** (retroactively) and **log it** in [docs/13](docs/13-LESSONS-LEARNED.md) with a guard. ([doc 09 §9.12](docs/09-PROJECT-RULES.md))

## 5. Definition of Done

**The canonical checklist is [doc 09 §9.6](docs/09-PROJECT-RULES.md) — it wins if anything here differs.**

**When to run it (the owner, 2026-11-26):** the full checks below — fmt, clippy, the test suite, accepting screenshots — are for when a change is **about to be merged**, not after every edit. While iterating, `cargo check` and launching the build is enough; running everything each time "massively slows down development". Tests should test real behaviour and the bugs that were found — a few that matter, not one per tweak.

The essentials, as a quick reminder:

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

Short on purpose: the state of each feature is in [`features/STATUS.md`](features/STATUS.md), the history in the feature files and `git log`.

- **Where we are (2026-11-29):** the roadmap's milestones were not done in order ([doc 07](docs/07-ROADMAP.md) shows what is done per milestone). Built and merged: sign-in (password, Quick Connect, session restore), several accounts and a window per account, the shell (tab bar ↔ sidebar, search, filters, back/forward), Home, the detail card and page, the player (mpv render API, controls on glass, chapters, trickplay, tracks, intro skip, episodes), playback reports to the server, watch together (SyncPlay), Discord presence, Settings in sections and a first-run welcome tour (features/0023), dashboard messages, the Windows installer and update check. The design system (`koi-ui`) is complete enough to build every screen from.
- **Crates:** `app` on top of `api`, `koi-ui`, `koi-player`, which share `koi-perf` ([doc 02](docs/02-ARCHITECTURE.md), [ADR-0012](docs/decisions/0012-crate-layout.md)). A dev build after a one-file change takes ~14 s.
- **Not built yet:** PlaybackInfo with a device profile and the transcoding fallback; marking watched past ~90 %; track indices in playback reports; remote control from the server beyond messages; media keys / OS now-playing; offline; music. The Koi Enhanced server plugin (who in a watch-together group is ready or still watching, ADR-0011) is scaffolded in a separate repo, `../koi-enhanced-plugin`.
- **Rules that came out of the work so far** (details in [docs/13](docs/13-LESSONS-LEARNED.md)):
  - Content inside something that grows or shrinks is laid out once at its final size and clipped — never laid out in the changing rectangle.
  - Nothing that takes the egui context is called from inside a `ctx.data`/`data_mut`/`input`/`memory` closure (L-0031: it froze the app).
  - mpv's `render()` must not wait for the frame's display time (`video-timing-offset=0`, L-0009); the UI thread never calls mpv's client API (L-0010).
  - Performance is judged on the `perf` build, never a debug build (L-0011).
- **Tests:** core only — the API client, pure logic, a few key screens; throwaway tests are deleted before finishing ([doc 12](docs/12-TESTING.md)). Full checks (fmt, clippy `-D warnings`, tests, the `smoke`/`home`/`player` scenarios) run before a merge, not after every edit.
- **Repo:** `koi-player/koi` on GitHub, folder `C:\Users\Gebruiker\Projects\koi`. Commits are made with the repo's own git identity and signing key (already configured); never put a personal name, account, email or domain in the repo.
- **Environment:** Rust 1.100 (`rust-toolchain.toml`), host `x86_64-pc-windows-gnu` with WinLibs GCC, no Visual Studio ([ADR-0003](docs/decisions/0003-windows-toolchain.md)); TLS is rustls + ring; `cargo run -p xtask -- setup` gets libmpv and checks the rest (doc 14 §14.1) — nothing goes on `PATH`. Editor: RustRover ([doc 14](docs/14-DEV-ENVIRONMENT.md)).

*Update §7 and `features/STATUS.md` at the end of every working session so the next agent knows the true state.*
