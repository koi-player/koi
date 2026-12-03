# Feature 0035 — What's new

- **Status:** In progress. The card is built (2026-12-03); it has no notes yet. The first draft (five highlights from the Settings redesign) was deleted before 0.0.3 was finished, so the notes are written when that release is. Checked headless; not yet seen live.
- **Milestone:** M3 (polish; see [docs/07-ROADMAP.md](../docs/07-ROADMAP.md))
- **Last worked by:** agent on 2026-12-03
- **Related docs:**
  - [docs/15 — Design system](../docs/15-DESIGN-SYSTEM.md) (`tokens::whats_new`, `StepDots`)
  - the [`whats-new` skill](../.claude/skills/whats-new/SKILL.md), which says how to write a release's notes
  - [0023](0023-settings-and-welcome.md) (About, the welcome tour)

## Goal

A new version shows what changed, briefly and in Koi's own style: a card of up to five highlights. Each highlight comes with a small example the user can try. Writing one for a release is a matter of data, so every release looks the same.

## Scope

**In scope:**
- A stepped Liquid Glass card over the dimmed app, one step per highlight:
  - an example on top;
  - an accent icon with a title, and one line;
  - the setup's step dots, plus Close (first step) or Back, and Next or Done.
  - Escape closes it; the arrow keys step through it.
- It shows once per set of notes, after the welcome tour and the setup have been seen. Someone new gets the tour, which marks the newest notes as seen.
- Settings → About → What's new → Show opens it again. The row is left out while there are no notes.
- Examples are interactive mock-ups built from the design system's components. A generated screenshot is the fallback, described in the skill.
- A skill that says how to write the notes and their examples.

**Out of scope:**
- Notes fetched from GitHub at run time (the card is offline and hand-written).
- A history of past releases' notes in the app.

## Design / approach

- `crates/app/src/whats_new.rs`:
  - `WhatsNew` has `open`, `is_open` and `show(ctx) -> closed`;
  - one Foreground `Area` holds both the dim and the card. With two areas the dim rose over the card and took its clicks.
- `whats_new/releases.rs`:
  - `RELEASES`, newest first: an `id`, then highlights, each with `icon`, `title`, `line` and `demo`. Empty for now; with no notes the card never opens.
  - The id is what `config.whats_new_seen` remembers. It is not the version, because dev builds are all `0.0.1`.
- `whats_new/demos.rs`:
  - one `fn` per example, with state in `demos::State` (reset at each open);
  - empty for now: the `Demo` enum has no variants until a release's notes add theirs.
- `tokens::whats_new` sets the width, padding, corner, the example's height and corner, the dim, and `MOST = 5`.
- In `App::whats_new` (`app.rs`), the card opens only when every one of these holds:
  - not a scenario run;
  - the tour and the setup have been seen and neither is open;
  - nothing is being asked;
  - Home has loaded;
  - the splash is done;
  - not during playback.
- No new dependencies.

## Task checklist

- [x] The card, its steps and keys
- [x] Releases data, with a test: 1–5 highlights each, unique ids
- [x] Opens once per id, from About, and is skipped for someone new
- [x] The skill `.claude/skills/whats-new/SKILL.md`
- [ ] 0.0.3's notes and examples, once that release is done
- [ ] Headless flow test and a snapshot of one step, with those notes
- [ ] Seen live: it opens by itself after an update, and the examples respond

## Decision log

- 2026-12-03 — Keyed on a hand-set release id, not the version number: CI sets real versions only on releases, so a dev build couldn't tell one set of notes from the next.
- 2026-12-03 — Examples are mock-ups from the real components rather than screenshots. They stay sharp at any scale, follow the appearance and can be tried; a screenshot is the fallback for something too large to mock.
- 2026-12-03 — The setup's `StepDots` serve as the stepper, so the two stepped flows look alike.
- 2026-12-03 — The first draft of notes, its five mock-ups, its flow test and the `whats_new_subtitles` snapshot were deleted: 0.0.3 isn't finished, so notes written now would describe a release that is still changing. The card, the skill and the notes test stay. The flow test steps through real notes, so it comes back with them.

## Verification

- `cargo test -p koi whats_new`: the notes test (1–5 highlights each, unique ids; it holds for an empty list).
- The flow test and its snapshot were checked with the first draft of notes, then removed with them. About without the What's new row was looked at in the dev build.

## Resume here 👈

The card and the skill are done; there are no notes. **Next:** when 0.0.3 is done, write its notes and examples following the skill, and add the flow test back. Then see it live:
- clear `whats_new_seen` in the config, or use Settings → About → What's new → Show;
- try each example;
- check it doesn't open over a film or the tour.
