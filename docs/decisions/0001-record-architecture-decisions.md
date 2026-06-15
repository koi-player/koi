# ADR-0001 — Record architecture decisions as ADRs

- **Status:** Accepted
- **Date:** 2026-06-15
- **Deciders:** Project author
- **Related:** [Project Rules §9.9](../09-PROJECT-RULES.md), [Considerations §Decisions queued](../10-CONSIDERATIONS-AND-DECISIONS.md)

## Context

JellyRS has several significant choices that are either contested, hard to reverse, or will be made once and forgotten (then re-litigated months later because nobody wrote down *why*). The planning docs capture the *current* plan, but they get edited in place — they don't preserve the reasoning at the moment of a decision, or the alternatives that were rejected.

We want a lightweight, durable way to record "we chose X over Y because Z, knowing the trade-offs."

## Decision

We will keep **Architecture Decision Records** in `docs/decisions/`, one Markdown file per decision, numbered sequentially (`0001-…`, `0002-…`), using the [template](0000-template.md). An ADR is written for any **architecturally significant** decision: one that is hard to reverse, adds a subsystem or major dependency, or settles a contested choice.

ADRs are **append-only**. To change a past decision, we write a new ADR that supersedes it; we do not edit or delete the old one.

## Alternatives considered

- **Just edit the planning docs** — loses the rejected alternatives and the dated reasoning; what felt obvious later looks arbitrary.
- **A single DECISIONS.md log** — fine at small scale, but grows unwieldy and merges poorly; per-file ADRs are the established convention (Michael Nygard's ADR pattern).
- **No formal records** — the default failure mode; decisions get silently reversed and re-argued.

## Consequences

- **Positive:** future-us (and contributors) can see why egui, why `libmpv2`, why the license, etc., with the context we actually had. Cheap to write (a few minutes).
- **Negative / costs:** a small discipline tax — remembering to write one. Mitigated by [doc 10](../10-CONSIDERATIONS-AND-DECISIONS.md) already listing the decisions that owe an ADR.
- **Follow-ups:** the live queue of decisions owing an ADR is the table in [doc 10 — Decisions queued for ADRs](../10-CONSIDERATIONS-AND-DECISIONS.md) (canonical). Likely first to land: the **video render strategy** (and whether the M2 spike forces the gtk4 fallback) and the **project license**. ADR-0002 (async runtime) is already written.
