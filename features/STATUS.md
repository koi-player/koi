# Feature status board

At-a-glance state of all features. Update this whenever a feature's status changes. Newest/active work near the top of each section.

_Last updated: 2026-06-15_

## 🔧 In progress

| # | Feature | Milestone | File | State |
| --- | --- | --- | --- | --- |
| 0001 | Server connection & username/password login | M0 | [0001-server-connection-and-login.md](0001-server-connection-and-login.md) | **Code-complete; awaiting live sign-off.** Both crates built; fmt/clippy/test green (20 tests). Remaining: owner runs the app against a real 10.11 server (login → restart-restore → distinct errors) + first CI run. |
| 0002 | Design system — egui theme, motion, widgets | M1 | [0002-design-system.md](0002-design-system.md) | **Theme foundation done + green** (build/clippy/test/fmt). `design/` vendored; [docs/15](../docs/15-DESIGN-SYSTEM.md) maps it to egui; `theme`+`motion` modules + self-hosted brand fonts applied at startup. Next (M1): widget layer (`jellyrs-ui`) + screens. |

## 📋 Planned (next up)

- _(none — M1 widgets/screens tracked under 0002 until the `jellyrs-ui` split)_

## ✅ Done

- _(none yet)_

## 🅿️ Parked / Blocked

- _(none)_

---

**Legend:** Planned → In progress → Done. See [AGENTS.md §3](../AGENTS.md) for the workflow and [README.md](README.md) for conventions.
