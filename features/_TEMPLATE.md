# Feature NNNN — <short title>

- **Status:** Planned | In progress | Blocked | Parked | Done | Dropped — plus one line on what is true today
- **Milestone:** M? (see [docs/07-ROADMAP.md](../docs/07-ROADMAP.md))
- **Owner / last worked by:** <agent or person> on YYYY-MM-DD
- **Related docs:** <links to the docs/ sections that govern this>

## Goal

One or two sentences: what this feature delivers and why. The user-visible outcome.

## Scope

**In scope:**
- …

**Out of scope (explicitly, to avoid creep):**
- …

## Design / approach

How we intend to build it. Which crates/modules it touches, the data flow, the key types. Reference the relevant `docs/` rather than restating them. Note any new dependency (and its justification — see [docs/03](../docs/03-TECH-STACK.md)).

- Crates/modules touched: …
- Endpoints / APIs used: … (link [docs/04](../docs/04-JELLYFIN-API.md) where relevant)
- New dependencies: … (justify each)

## Task checklist

- [ ] …
- [ ] …
- [ ] Tests (right-sized — see [docs/12](../docs/12-TESTING.md)): …
- [ ] Docs updated (which `docs/` files, ADR if needed)

## Decision log

Short, dated notes on non-obvious choices made while building. Promote anything architecturally significant to an [ADR](../docs/decisions/).

- YYYY-MM-DD — …

## Verification

How we proved it works (which [roadmap exit criterion](../docs/07-ROADMAP.md), what manual test, what automated test).

## Resume here 👈

**The most important section when stopping mid-task.** What's done, what's next, where you left off, any landmine the next session should know about. Delete/replace each time you stop.

> (e.g. "Login works; token persists. Next: handle the 401 re-auth path in `api::client`. The header builder is in `crates/api/src/auth.rs`; the failing case is a wrong-password 401 not being mapped to `Error::Unauthorized` yet.")

When this file is finished, this section says "Done; nothing open" or lists what is left, and [STATUS.md](STATUS.md) agrees.

## History

(Optional.) When the file grows long, move the round-by-round notes here, below Resume here, so the top stays a true picture of today.
