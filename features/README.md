# features/ — per-feature working docs

This folder is the **handoff layer** between work sessions. The `docs/` folder is the stable *plan*; this folder is the *living state of work in progress*. Each feature being built gets its own Markdown file so the next agent (or you, next week) can pick up exactly where the last one stopped.

See [AGENTS.md](../AGENTS.md) §3 for the workflow. In short:

- **One file per feature**, named `NNNN-short-kebab-name.md` (zero-padded sequence number).
- Copy [`_TEMPLATE.md`](_TEMPLATE.md) to start a new one.
- [`STATUS.md`](STATUS.md) is the at-a-glance board: which features are Done / In progress / Planned.
- Keep the **task checklist**, **decision log**, and especially the **"Resume here"** note current — leaving a good resume note is the most valuable thing you can do for the next session.

## Conventions

- **Status values:** `Planned` → `In progress` → `Done` (or `Blocked`, `Parked`).
- **Numbering** roughly follows discovery order, not strictly the roadmap; a feature notes which **milestone** ([docs/07-ROADMAP.md](../docs/07-ROADMAP.md)) it belongs to.
- A feature file is **work-tracking**, not a spec. Stable design belongs in `docs/`; if a decision here turns out to be architecturally significant, promote it to an [ADR](../docs/decisions/).
- When a feature is `Done`, the file stays (it's a useful record) — just flip the status and make sure `STATUS.md` reflects it.

## Files

- [`_TEMPLATE.md`](_TEMPLATE.md) — copy this to start a feature.
- [`STATUS.md`](STATUS.md) — the board.
- `0001-server-connection-and-login.md` — the first feature (M0). Seeded as a worked example.
