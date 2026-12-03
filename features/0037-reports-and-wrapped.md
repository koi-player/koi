# Feature 0037 — Reports and Wrapped

- **Status:** Planned. Nothing in the app yet: a placeholder Analytics section was tried and removed (see the decision log).
- **Milestone:** M4 (see [docs/07-ROADMAP.md](../docs/07-ROADMAP.md))
- **Last worked by:** agent on 2026-12-03
- **Related docs:** [features/0023](0023-settings-and-welcome.md), [features/0025](0025-watched-and-enhanced.md)

## Goal

Two things that depend on the same choice, whether Koi may record and send anything:
- **Reports:** opt in or out of usage and error reports, each on its own, so Koi's problems can be found without guessing.
- **Wrapped:** a yearly look at what you watched (time watched, films and episodes finished, the genre you watch most), with a switch to leave yourself out of it.

## Scope

**In scope (later):**
- A Settings section, likely "Privacy", with a switch for each kind of report and for Wrapped, each saying plainly what is kept and where it goes.
- Wrapped's figures, counted from what was played.

**Out of scope:**
- Anything sent without the switch being on.
- Other users' figures (that is the server's dashboard).

## Design / approach

- Jellyfin keeps "played" and a last-played date per item, not a history with durations, so time watched can't be counted from it. Either Koi keeps its own record (from the play reports it already sends, `playstate.rs`) or Koi Enhanced keeps it on the server, which would count every device, not only this one. Open: which.
- Open: where reports go, and what an error report holds (never tokens, server addresses or names).

## Task checklist

- [ ] Decide where reports go and what they hold
- [ ] Decide where the watch record is kept (Koi or Koi Enhanced)
- [ ] The Settings section with its switches, all off until chosen
- [ ] Wrapped's figures, with tests for the counting

## Decision log

- 2026-12-03 — An Analytics section with greyed figures was added under Watching, then removed. A section of "coming soon" rows promises something with nothing to set. The section comes back when there is a real choice to make: reports and Wrapped, opt-in.

## Verification

- Nothing to verify yet.

## Resume here 👈

Not started. Next: decide where reports go and where the watch record is kept, then build the section with its switches.
