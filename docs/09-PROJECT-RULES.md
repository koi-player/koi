# 09 — Project Rules

How we *work* on Koi: the process rules, as distinct from the code style rules in [doc 06](06-RUST-GUIDELINES.md) and the file conventions in [doc 11](11-CODE-ORGANIZATION.md). They keep the project coherent and the history clean, for the maintainers and for every agent session that picks it up.

## 9.1 Repository conventions

- **One repository, a Cargo workspace of five crates** ([doc 02 §2.1](02-ARCHITECTURE.md)).
- **Published on GitHub as `koi-player/koi`** (an organisation, not a personal account). Commits, the remote and anything published carry the project's own identity — **never a maintainer's personal name or personal account**, in commits, docs, code comments or release notes. The local folder is `C:\Users\Gebruiker\Projects\koi`.
- **Commit `Cargo.lock`** — this is an application, not a library.
- **`.gitignore`** covers `target/`, editor and OS files, and native libraries: `vendor/` (the dev copy of libmpv) and any `libmpv*` binary are never committed. CI and the installer fetch libmpv themselves (`.github/actions/libmpv`).
- **Licence: GPL-3.0-or-later** ([ADR-0013](decisions/0013-license.md)), in `LICENSE` and every crate's manifest. Contributions come in under the same licence.
- The docs in `docs/` are **living documents** — update them when reality changes, in the same change that changes it.

## 9.2 Branching

- **`main` is always green** — it builds, Clippy is clean, tests pass.
- **Work happens on short-lived branches**, merged into `main` when done. Agent sessions work in a git worktree on a `claude/<name>` branch ([doc 14 §14.8](14-DEV-ENVIRONMENT.md)); other branches use a type prefix (`feature/…`, `fix/…`, `docs/…`, `spike/…`).
- **Spikes are throwaway** — what they teach lands as an ADR, a lessons-learned entry or real code on a proper branch, not as the spike itself.
- Prefer a readable history over keeping every work-in-progress commit; a `wip(…)` commit is fine on a branch, but say what state it leaves.

## 9.3 Commits

- **[Conventional Commits](https://www.conventionalcommits.org/)**: `type(scope): summary`.
  - Types: `feat`, `fix`, `docs`, `refactor`, `test`, `chore`, `build`, `ci`, `perf`, `spike`, `wip`.
  - Scopes name the crate or area touched: `api`, `ui`, `player`, `shell`, `home`, `splash`, `accounts`, `playback`, `watch-together`, `discord`, `crates`, `docs`, … — whatever a reader of the log would look for.
  - Examples from the log: `feat(playback): report what plays to the server — …`, `fix(accounts): …`, `docs: docs/02 rewritten for the code as it is; …`.
- **Say what changed for the user or the code, in plain words.** The body explains *why* when it isn't obvious.
- **One logical change per commit.** No "misc fixes".
- No commented-out code or `dbg!`/`println!` noise.

## 9.4 Merging into `main`

- A change merged into `main` says **what, why, and how it was verified** (which test, scenario or manual check), and links its feature file ([`features/`](../features/)) or milestone ([doc 07](07-ROADMAP.md)).
- **It passes the full checks first** (§9.5–9.6). Large work is merged in pieces where it can be.
- The relevant `docs/` are updated in the same change.

## 9.5 Checks and CI

**When to run them (2026-11-26):** the full checks — fmt, Clippy, the test suite, accepting screenshots — are for **when a change is about to be merged**, not after every edit. While iterating, `cargo check` and launching the build is enough; running everything each time "massively slows down development".

The full checks:

```
1. cargo fmt --all --check
2. cargo clippy --all-targets --all-features -- -D warnings
3. cargo test --all
4. the scenarios the change touches (smoke, home, player, …;
   perf-standard for UI, image or playback work)  — doc 14 §14.7
```

**CI** (`.github/workflows/ci.yml`) runs 1–3 on every pull request and every push to `main`, on Windows with the GNU toolchain (ADR-0003), with libmpv from `.github/actions/libmpv`. Scenarios need a GPU and, for some, the real server, so they are run locally, not in CI. **Neither workflow has been run on GitHub yet** — the first run is still owed.

**Releases** (`.github/workflows/release.yml`, [features/0019](../features/0019-releases-installer-updates.md)): pushing a version tag builds the Windows installer with libmpv inside and publishes a GitHub release; run by hand, it builds the installer without releasing.

**Not set up yet:** `cargo deny` (advisories and licenses — wanted before a public release, with an allow-list of GPL-3.0-compatible licences); macOS and Linux builds (M4).

- **No merging on red.** Never disable a check to get a merge through; fix the cause.

## 9.6 Definition of Done

**This list is canonical** — [AGENTS.md §6](../AGENTS.md) is a short reminder of it. It is checked **when the change is about to be merged** (§9.5), not after every edit.

A change/feature is **Done** when *all* hold:

- [ ] Code compiles on the primary OS (Windows) in release mode.
- [ ] `cargo fmt`, `cargo clippy --all-targets --all-features -D warnings`, `cargo test` all green locally (and in CI once it runs).
- [ ] No `unwrap`/`expect`/`panic!` in non-test code (except justified, commented `expect`).
- [ ] New public library items have doc comments ([doc 06 §6.9](06-RUST-GUIDELINES.md)).
- [ ] Logic added or changed has tests that test real behaviour and the bugs that were found — a few that matter, not one per tweak ([doc 12](12-TESTING.md)).
- [ ] No secrets logged; errors are user-presentable at the UI boundary.
- [ ] **Nothing new waits on the UI thread** ([ADR-0006](decisions/0006-ui-thread-never-waits.md)): anything that can block starts with `ui_thread::must_not_block`, and for a change that touches the UI, images or playback, the standard scenario (`cargo run -p koi --profile perf -- --scenario perf-standard`, [doc 14 §14.7](14-DEV-ENVIRONMENT.md)) passes: 0 rule violations, no error lines, late frames within its per-segment limits.
- [ ] **UI changes:** new interactive widgets name themselves (`widget_info`), a new component is in the gallery, and a changed screenshot was looked at before being accepted. Headless tests ([doc 12 §12.4](12-TESTING.md)) only for core components and key flows, not for every screen or element.
- [ ] The **feature file** in [`features/`](../features/) is updated (status, decision log, **Resume here** note), and `features/STATUS.md` reflects it.
- [ ] Relevant `docs/` updated (roadmap checkbox, API notes, or an ADR), and `features/STATUS.md` if the project's status changed.
- [ ] If this change revealed or fixed a **mistake/anti-pattern**: it's logged in [docs/13 Lessons Learned](13-LESSONS-LEARNED.md), **fixed retroactively** across the codebase, and a guard (lint/test/rule) added where possible.
- [ ] The milestone **exit criterion** it claims to satisfy actually demonstrably works (manually verified for UI/playback).

"It compiles" is not Done. "I watched a film and the server shows the right resume point" is Done for that feature.

## 9.7 Versioning & releases

- **`0.x` until v1**; `0.MINOR` roughly tracks milestones, patch for fixes. Reaching the [doc 01 §1.8](01-VISION-AND-SCOPE.md) v1 bar → `1.0`.
- **Semantic versioning, starting at 0.0.1:** `X.Y.Z` — X major, Y minor, Z patch.
- **Stable releases are tags `vX.Y.Z` on `main`** (only that form), built by `release.yml` into `Koi-Setup-<version>.exe` and published as the latest release.
- **Before tagging, keep the release's settings files:** add `crates/config/fixtures/<X.Y.Z>/` with a `config.toml` and an `accounts.toml` as that build writes them. A test runs every release's files through every migration, so a later migration can't break them ([features/0040](../features/0040-config-crate.md)).
- **Betas are built nightly** by `nightly.yml` from `main` — at 00:00 Amsterdam time when `main` changed, or by hand — as pre-releases `vX.Y.Z-<commit>`, where `X.Y.Z` is the next patch ([features/0022](../features/0022-release-channels.md)).
- Users pick **Stable** or **Beta** in Settings → Updates; the updater only installs something newer, so going back to Stable waits for its next release ([features/0019](../features/0019-releases-installer-updates.md)). No release has been published yet.
- **Release notes** say what changed and which Jellyfin server versions were tried. The server in use is **12.x**; 10.11 compatibility is kept where it is cheap.
- A `CHANGELOG.md` (Keep-a-Changelog style) starts with the first published release. It does not exist yet.

## 9.8 Work tracking & the `features/` workflow

- **Every feature gets a Markdown file in [`features/`](../features/)** (copy [`_TEMPLATE.md`](../features/_TEMPLATE.md)), kept current as work goes, with a **Resume here** note whenever work stops. This is how one session hands over to the next — see [AGENTS.md §5](../AGENTS.md). `features/STATUS.md` is the board.
- The feature file is the source of truth for *where work stands*. GitHub issues are optional; if used, label them by area (`api`, `ui`, `player`, `app`, `build`) and type (`feat`, `bug`, `chore`).
- Respect the roadmap's order: don't build ahead of the current milestone ([doc 07](07-ROADMAP.md)) unless it was explicitly requested.

## 9.9 Decision records (ADRs)

- **Architecturally significant decisions get an ADR** in [`docs/decisions/`](decisions/) — see the [template](decisions/0000-template.md) and [ADR-0001](decisions/0001-record-architecture-decisions.md).
- "Significant" = hard to reverse, adds a subsystem or major dependency, or settles a contested choice. Smaller choices go in the feature file's decision log.
- **The list of decisions still owing an ADR is the table in [doc 10](10-CONSIDERATIONS-AND-DECISIONS.md)** (canonical — don't keep a second list here).
- ADRs are append-only: supersede, don't delete. The reasoning we had *at the time* is the point.

## 9.10 Dependency & supply-chain hygiene

- A new dependency gets a one-line justification in the change (role, maintenance, license) and a comment in the workspace `Cargo.toml` where it is declared.
- **New deps must respect the [dependency budget](03-TECH-STACK.md#38-dependency-budget--what-each-major-choice-costs)** — feature-trim heavy crates (`tokio`/`reqwest` with `default-features = false`) and prefer what is already in the build.
- Watch licenses, given the GPL licence and the shipped GPL libmpv (ADR-0013) ([doc 10 §10.3](10-CONSIDERATIONS-AND-DECISIONS.md)); `cargo deny` is to be added before a public release (§9.5).
- **Stay current (a standing goal):** bump the toolchain (`rust-toolchain.toml`) and run `cargo update` regularly; upgrade the load-bearing crates (`egui`/`eframe`, `libmpv2`, `reqwest`, `tokio`) promptly; adopt new editions and newly-stabilised features ([doc 06 §6.1](06-RUST-GUIDELINES.md)). When a newer idiom replaces an old one, **refactor existing code to it** (§9.12).

## 9.11 Documentation upkeep

- The `docs/` files are part of the product; **stale docs are a bug**.
- When the plan or the code changes, change the doc in the same change.
- The `README.md` index, [AGENTS.md](../AGENTS.md) and `features/STATUS.md` stay accurate — they are how the next session gets its bearings.
- Docs describe what exists and mark plans as plans. A design that was dropped is deleted from the docs, not left beside the current one.

## 9.12 Retroactive fixes & learning from mistakes

We hold a high quality bar, and get there over time by **not repeating mistakes**:

- **Fix retroactively.** When a pattern, assumption, API use or dependency choice turns out wrong, sweep the **whole codebase** and fix every occurrence — in the same change or a quick follow-up — not just new code.
- **Log every lesson** in [docs/13 — Lessons Learned](13-LESSONS-LEARNED.md): what happened, the root cause, the fix (and whether it was applied everywhere), and the guard added.
- **Prefer a mechanical guard over a doc note.** Where a lesson can be enforced by a Clippy lint, a test or a CI check, add it — a failing build beats a forgotten paragraph.
- **Read the log at session start** ([AGENTS.md §1](../AGENTS.md)) so past lessons are inherited.

---

*See next: [10 — Considerations & Decisions](10-CONSIDERATIONS-AND-DECISIONS.md).*
