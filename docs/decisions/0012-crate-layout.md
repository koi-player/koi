# ADR-0012 — The crate layout: split along the seams that exist

- **Status:** Accepted
- **Date:** 2026-11-29
- **Deciders:** the owner, Claude
- **Supersedes:** the five-crate destination of the original docs/02 §2.1–2.2 (`core`, `api`, `player`, `ui`, `app`, with port traits in `core`)

## Context

The original plan was a hexagonal workspace: a dependency-free `core` with port traits (`Server`, `Player`) that `api` and `player` would implement, and `ui` and `app` on top, reached from a two-crate start (`api` + `app`) "by refactoring".

That refactor never happened, and the code grew in `app` instead: 59 000 lines by 2026-11-29, against 3 000 in `api`. A one-line change anywhere rebuilt all of it (9 s to check, 44 s for a dev build). Measuring what the parts of `app` depend on showed two clean seams:

- the **design system** (`ui/` + `widgets/`, 20 000 lines) reached back into the app in three places only (a picture helper from the splash, two profiler hooks);
- the **video engine** (`player/`, 1 800 lines) in three profiler hooks only.

Everything else — the screens, the player's screen, watch together, the dev tools — is woven into the app's state.

The port traits never earned their place: each has one implementation, and the logic they were to make testable is tested as plain modules (the watch-together machine, the playback-report tracker, track picking).

## Decision

Five crates, split along those seams:

- **`api`** — unchanged.
- **`koi-ui`** (`crates/ui`) — the design system, moved as it was (`ui/`, `widgets/`, the fonts and rating logos).
- **`koi-player`** (`crates/player`) — the video engine (`player/`).
- **`koi-perf`** (`crates/perf`) — the timing hooks the two libraries report through; the app plugs its profiler in at start-up (`koi_perf::set_sink`).
- **`app`** — everything else.

The app imports the crates' modules at its root, so its code keeps the paths `crate::ui`, `crate::widgets`, `crate::player`. The libraries' items became `pub`; the lints meant for published APIs (`must_use_candidate`, error and panic docs, `Debug` on every type) are allowed in them, with that reason. Test helpers the app's tests use (`ui::testing`) are behind a `testing` feature of `koi-ui`.

No `core` crate and no port traits. The player's screen stays in the app.

## Consequences

- The compiler enforces that components know nothing of screens, and that the engine knows nothing of the UI.
- Editing a screen rebuilds only the app: a dev build after a one-file change went from 44 s to 14 s; checking a component change takes 2 s.
- `unsafe` is no longer "only in `player`": it is in `koi-player` (mpv), `koi-ui` (the glass shader, ADR-0005, and two system queries) and the app's dev tools. docs/02 §2.6 lists where.
- A further split needs a clean boundary and a reason (a part rebuilding too often for what it is, or something outside the app needing it), measured first.

## Alternatives considered

- **Rewrite the docs only, keep two crates.** Cheapest, but the 59 000-line crate kept rebuilding in full, and nothing stopped components from reaching into screens.
- **The original five crates with port traits.** A large refactor (≈60 files, new abstractions with one implementation each) for no change a user would see.
- **The player's screen in `koi-player`.** It depends on series, details, tracks, intro markers and watch together; moving it would make `koi-player` a second app crate.
