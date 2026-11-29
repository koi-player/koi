# features/ — per-feature working docs

This folder is the **handoff layer** between work sessions. The `docs/` folder describes the project as it is and the plan; this folder is the *state of each piece of work*. Each feature gets its own Markdown file so the next agent (or the owner, next week) can pick up exactly where the last one stopped.

See [AGENTS.md](../AGENTS.md) §3 for the workflow. In short:

1. **Starting a feature:** copy [`_TEMPLATE.md`](_TEMPLATE.md) to `NNNN-short-kebab-name.md` (the next free number), fill in goal, scope, approach and the task checklist, set the status to **In progress**, and add a row to [`STATUS.md`](STATUS.md).
2. **While working:** keep the task checklist and the decision log current, and leave a **Resume here** note at the foot whenever you stop.
3. **Finishing:** tick the remaining tasks, set the status to **Done**, write how it was verified, update `STATUS.md` and any affected `docs/` in the same change.

## Conventions

- **Status values:** `Planned` → `In progress` → `Done`, or `Blocked`, `Parked`, `Dropped` / `Superseded` (say by what).
- **The status line at the top and the Resume here at the foot must be true today.** If a later feature changes this one's code, add a one-line note to this one's status or Resume here pointing at the later feature. A stale feature file is a bug.
- **Long files:** when the round-by-round log grows long, move it under a `## History` heading at the end, below Resume here. Keep the facts; the top of the file says what is true now.
- **Numbering** follows the order features were started, not the roadmap; each file names its **milestone** ([docs/07-ROADMAP.md](../docs/07-ROADMAP.md)).
- A feature file is **work tracking**, not a spec. Stable design belongs in `docs/`; an architecturally significant decision becomes an [ADR](../docs/decisions/).
- A `Done` or `Dropped` file stays as a record: flip its status and make sure `STATUS.md` says so.
- Paths are written from the repository root (`crates/ui/src/ui/motion.rs`). Since 2026-11-29 the design system is in `crates/ui`, the mpv engine in `crates/player`, timing hooks in `crates/perf`, and the screens in `crates/app` ([ADR-0012](../docs/decisions/0012-crate-layout.md)). Older entries in History sections may still use the earlier `crates/app/src/…` paths.

## Files

- [`_TEMPLATE.md`](_TEMPLATE.md) — copy this to start a feature.
- [`STATUS.md`](STATUS.md) — the board: every feature, grouped In progress / Planned / Done / Dropped.
- `NNNN-*.md` — one per feature, 0001 to 0021 so far.
