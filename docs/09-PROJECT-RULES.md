# 09 — Project Rules

How we *work* on JellyRS: the process rules, as distinct from the code style rules in [doc 06](06-RUST-GUIDELINES.md). These keep the project coherent and the history clean even as a solo or small effort.

> The working directory is **not yet a git repository.** These rules apply from the moment it is initialised (an early M0 step). Nothing here has been set up yet.

## 9.1 Repository conventions

- **One repository, Cargo workspace** (layout in [doc 02 §2.2](02-ARCHITECTURE.md)).
- **Commit `Cargo.lock`** — this is an application, not a library.
- **`.gitignore`** covers `/target`, OS cruft, local env files, and any bundled `libmpv` binaries (those are fetched/produced by the build/packaging step, not committed).
- **License file** at root (decision pending — see [doc 10 §10.6](10-CONSIDERATIONS-AND-DECISIONS.md); the LGPL libmpv linkage informs it).
- The planning docs in `docs/` are **living documents** — update them when reality diverges from the plan, in the same PR that causes the divergence.

## 9.2 Branching

- **`main` is always green** — it builds, clippy is clean, tests pass. `main` is protected; no direct pushes once CI exists.
- **Work on short-lived feature branches**: `feature/m2-playback`, `fix/resume-ticks`, `docs/api-notes`, `chore/ci`, `spike/mpv-render`.
- **Spikes are branches prefixed `spike/`** and are throwaway — their learnings land as an ADR and/or real code on a proper branch, not the spike itself ([doc 05 §5.8](05-MPV-INTEGRATION.md)).
- Rebase or merge to keep history readable; prefer a tidy history over preserving every WIP commit.

## 9.3 Commits

- **[Conventional Commits](https://www.conventionalcommits.org/)**: `type(scope): summary`.
  - Types: `feat`, `fix`, `docs`, `refactor`, `test`, `chore`, `build`, `ci`, `perf`, `spike`.
  - Scopes mirror crates/areas: `api`, `player`, `core`, `ui`, `build`, `docs`.
  - Examples: `feat(player): direct-play loadfile via PlaybackInfo`, `fix(api): use Authorization header not X-Emby-Authorization`, `docs(roadmap): mark M1 exit criteria`.
- **Imperative mood**, concise summary; body explains *why* when non-obvious.
- **Small, focused commits.** One logical change each. No "misc fixes" dumping grounds.
- Don't commit commented-out code or `dbg!`/`println!` debug noise.

## 9.4 Pull requests / changes

Even solo, route non-trivial work through a PR for the CI gate and a written rationale.

- **PR description states:** what, why, and how it was verified (which exit criteria / manual test). Link the milestone ([doc 07](07-ROADMAP.md)) or feature ([doc 08](08-FEATURES.md)).
- **PR is green before merge** (CI below). 
- **Keep PRs reviewable** — split large work. A milestone is many PRs, not one.
- Update the relevant `docs/` file in the same PR when behaviour or plan changes.

## 9.5 Continuous Integration (the gate)

CI runs on every PR and on `main`. A PR cannot merge unless all pass:

```
1. cargo fmt --all --check
2. cargo clippy --all-targets --all-features -- -D warnings
3. cargo test --all
4. cargo deny check            # advisories + licenses (the LGPL libmpv linkage matters)
5. cargo build --release       # at least the primary OS; ideally a matrix
```

- **Build matrix** grows over time: primary OS from M0; add macOS + Windows by M4 (they need libmpv available in CI — a setup cost budgeted in M4).
- **No merging on red.** No disabling a check to get a merge through; fix the cause.
- Caching (`Swatinem/rust-cache` or similar) to keep CI fast.

## 9.6 Definition of Done

A change/feature is **Done** when *all* hold:

- [ ] Code compiles on the primary OS in release mode.
- [ ] `cargo fmt`, `cargo clippy -D warnings`, `cargo test` all green locally and in CI.
- [ ] No `unwrap`/`expect`/`panic!` in non-test code (except justified, commented `expect`).
- [ ] New public library items have doc comments ([doc 06 §6.9](06-RUST-GUIDELINES.md)).
- [ ] Pure logic added/changed has unit tests.
- [ ] No secrets logged; errors are user-presentable at the UI boundary.
- [ ] **Nothing new waits on the UI thread** ([ADR-0006](decisions/0006-ui-thread-never-waits.md)): anything that can block starts with `ui_thread::must_not_block`, and for a change that touches the UI, images or playback, the standard scenario (`cargo run -p jellyrs --profile perf -- --scenario perf-standard`, [doc 14 §14.7](14-DEV-ENVIRONMENT.md)) passes: 0 rule violations, no error lines, late frames within its per-segment limits.
- [ ] **UI changes are tested through the harness** ([doc 12 §12.10](12-TESTING.md)): new interactive widgets name themselves (`widget_info`), behaviour has a headless test, and a changed screenshot was looked at before being accepted.
- [ ] The **feature file** in [`features/`](../features/) is updated (status, decision log, **Resume here** note), and `features/STATUS.md` reflects it.
- [ ] Relevant `docs/` updated (roadmap checkbox, API notes, or an ADR).
- [ ] If this change revealed or fixed a **mistake/anti-pattern**: it's logged in [docs/13 Lessons Learned](13-LESSONS-LEARNED.md), **fixed retroactively** across the codebase, and a guard (lint/test/rule) added where possible.
- [ ] The milestone **exit criterion** it claims to satisfy actually demonstrably works (manually verified for UI/playback).

"It compiles" is not Done. "I watched a movie and the server shows the right resume point" is Done for that feature.

## 9.7 Versioning & releases

- **SemVer-ish for the app:** `0.x` through v1; `0.MINOR` roughly tracks milestones (e.g. `0.2` ≈ M2 playback works), patch for fixes. Reaching the [doc 01 §1.8](01-VISION-AND-SCOPE.md) v1 success bar → `1.0`.
- **Tag releases**; `cargo-dist` builds artifacts from tags (M4+).
- **Changelog** maintained (`CHANGELOG.md`, Keep-a-Changelog style) from the first release.
- Record the **supported Jellyfin server version** in the release notes (v1 targets 10.11.x).

## 9.8 Issue / work tracking & the `features/` workflow

- **Every feature gets a Markdown file in [`features/`](../features/)** (copy [`_TEMPLATE.md`](../features/_TEMPLATE.md)), kept current as work proceeds, with a **Resume here** note whenever you stop. This is the cross-session handoff mechanism — see [AGENTS.md §3](../AGENTS.md). `features/STATUS.md` is the board.
- Optionally also track work as issues grouped by milestone (GitHub milestones M0–M5); the `features/` file is the source of truth for *where work stands*.
- Label by `area:` (core/api/player/ui/build) and `type:` (feat/bug/chore).
- A feature isn't "started" until its dependencies (earlier milestone exit criteria) are met — respect the roadmap ordering.

## 9.9 Decision records (ADRs)

- **Architecturally significant decisions get an ADR** in [`docs/decisions/`](decisions/) — see the [template](decisions/0000-template.md) and [ADR-0001](decisions/0001-record-architecture-decisions.md).
- "Significant" = hard to reverse, adds a subsystem/major dependency, or settles a contested choice. **The live queue of decisions owing an ADR is the table in [doc 10 — Decisions queued for ADRs](10-CONSIDERATIONS-AND-DECISIONS.md) (canonical — don't maintain a second list here).**
- ADRs are append-only: supersede, don't delete. The reasoning we had *at the time* is the point.

## 9.10 Dependency & supply-chain hygiene

- New dependency = a line in the PR description justifying it (role, maintenance status, license).
- `cargo deny` / `cargo audit` in CI; address advisories promptly.
- Watch licenses given the LGPL libmpv linkage ([doc 10 §10.6](10-CONSIDERATIONS-AND-DECISIONS.md)).
- Prefer maintained crates for load-bearing roles; **new deps must respect the [dependency budget](03-TECH-STACK.md#38-dependency-budget--what-each-major-choice-costs)** — feature-trim heavy crates (`tokio`/`reqwest` with `default-features = false`) and justify each addition.
- **Stay current (standing goal, not one-time):** bump the toolchain and run `cargo update` regularly; track new releases of the load-bearing crates (`egui`/`eframe`, `libmpv2`, `reqwest`, `tokio`) and upgrade promptly; adopt new editions and newly-stabilized language features as they land ([doc 06 §6.1](06-RUST-GUIDELINES.md)). When a newer idiom supersedes an old one, **refactor existing code to it** (§9.12).

## 9.11 Documentation upkeep

- These `docs/` files are part of the product; stale docs are a bug.
- When the plan changes, change the doc in the same PR and note it (don't silently drift).
- The `README.md` index, [AGENTS.md](../AGENTS.md) §7 (project status), and `features/STATUS.md` stay accurate as things change — they're how the next session orients.

## 9.12 Retroactive fixes & learning from mistakes

We hold a high quality bar even though this is a non-production experiment, and we get there over time by **not repeating mistakes**:

- **Fix retroactively.** When we learn that a pattern, assumption, API usage, or dependency choice was wrong, we sweep the **whole codebase** and fix every occurrence — same change or a fast follow-up — not just new code. This includes modernizing to newer Rust idioms as the toolchain advances (§9.10, [doc 06 §6.1](06-RUST-GUIDELINES.md)).
- **Document every lesson** in [docs/13 — Lessons Learned](13-LESSONS-LEARNED.md): what happened, the root cause, the fix (and whether applied retroactively), and the guard added. This is how a future session learns *why* and avoids the repeat.
- **Prefer a mechanical guard over a doc note.** Where a lesson can be enforced by a Clippy lint, a test, or a CI check, add it — a failing build beats a forgotten paragraph.
- **Read the log at session start** (also in [AGENTS.md §1](../AGENTS.md)) so past lessons are inherited.

---

*See next: [10 — Considerations & Decisions](10-CONSIDERATIONS-AND-DECISIONS.md).*
