---
name: whats-new
description: How to write Koi's "What's new" card for a release — the stepped overlay a new version opens with, one highlight per step (at most five), each with a small interactive mock-up or a generated screenshot, in one standard style. Load this when preparing a release, when asked to write or update What's new, release highlights or "what changed" for users, or before touching crates/app/src/whats_new.rs or crates/app/src/whats_new/.
---

# What's new — writing a release's highlights

Koi opens a **What's new** card once for each new set of notes: a Liquid Glass
card over the dimmed app, frosted as every dialog is, one step per highlight.
It opens with its own heading (the sparkles on an accent tile, "What's new in
Koi", and "2 of 5"). Each step has an example at the top, then a heading (the
icon in the accent on a faint accent disc, and a title), then one line. Under
them are the setup's step dots and Skip / Back / Next (Done on the last step);
Skip and Done both mark the notes as seen. It can be opened again from
Settings → About → What's new.

You write the notes. The card's look is fixed, so every release looks the same.
Don't restyle the card for one release.

## Where things live

| What | Where |
| --- | --- |
| The notes (data) | `crates/app/src/whats_new/releases.rs`, the `RELEASES` list, newest first |
| The examples (mock-ups) | `crates/app/src/whats_new/demos.rs`, the `Demo` enum and one `fn` per example |
| The card | `crates/app/src/whats_new.rs` (don't change it for a release) |
| Its sizes | `crates/ui/src/ui/tokens.rs`, `pub mod whats_new` (`MOST` = 5) |
| When it opens | `App::whats_new` in `crates/app/src/app.rs` |

## Writing a release's notes

1. **Add a new `Release` at the top of `RELEASES`.** Its `id` must be new and
   unique, such as `"2027-02-music"`. Settings remembers the last id shown
   (`config.whats_new_seen`), so a new id is what makes the card show. Don't
   use the version number as the id: dev builds are all `0.0.1`.
2. **Pick at most five highlights,** the biggest first. A user reads three. If
   you have more, keep the ones a user would notice and leave the rest to the
   release notes on GitHub. A release with nothing a user would notice gets no
   new `Release`.
3. **Each highlight has:**
   - `icon`: a `lucide::` glyph. Use the one the feature already uses in the app
     (Settings' tile, the toolbar).
   - `title`: a few words, sentence case, no full stop, said as something the
     user does or Koi does: "See every rating", "Let Koi skip intros", not
     "Ratings are shown".
   - `line`: one sentence of about fifteen words or fewer. Say what the user can
     now do or where to find it, not how it was built. Active voice, the user
     or Koi doing it ("Koi skips them for you"), and plain words, as in the
     rest of Koi: "Open the account menu and point at Switch account."
   - `demo`: the example shown above it (see below).
4. **Write the reason, never who asked** (AGENTS.md), here as everywhere.

## The example for each step

Each step must have an example, of one of two kinds.

**An interactive mock-up (preferred).**
- A small, live piece of the changed UI, built from the design system's own
  components (`Sidebar`, `ListRow`, `Toggle`, `Segmented`, `face`, `label::draw`),
  so it looks like the real thing.
- Draw only the part that changed, not a whole screen.
- It should invite one action: choose a section, point at a row, flip a switch,
  pick a colour.
- Keep its state in `demos::State` (reset each time the card opens).
- Name every control in it ("Example colour"), as AGENTS.md requires.
- Use example data only: names like "alex", "Sam", "Home server",
  `https://jellyfin.example`. Never a real server, person or token.
- A looping animation (`ui.input(|i| i.time)` plus `request_repaint`) is fine
  for something that moves in the real app, such as a countdown or a check
  popping in.

**A generated screenshot (when a mock-up would be too much).**
- A picture of the real screen, made by the app's own headless rendering (a
  snapshot test in `crates/app/src/shell/tests.rs` or similar, with example
  data). Never a capture of someone's real library.
- Crop it to the part that changed, save it under
  `crates/app/assets/whats_new/<id>-<n>.png`, include it with
  `include_bytes!`, and draw it in a `Demo` variant at the stage's size,
  `tokens::whats_new::DEMO` high, with `DEMO_RADIUS` corners.

The stage is the card's width minus its padding, and `DEMO` (230 px) high.
Lay the example out from the `rect` it is given, never from fixed screen
positions.

## Adding an example

1. Add a variant to `demos::Demo`.
2. Add a `fn` that draws it from `(ui, rect, &mut State)`, plus any state it
   needs in `State` (with a default).
3. Add its arm in `demos::show`.
4. Once a release no longer uses an example, delete it: no old variants kept
   around.

## Checking it

- **The notes test** (`releases.rs`): every release has 1–5 highlights and
  its own id. `cargo test -p koi whats_new` runs it.
- **The flow test**, which you add with the notes (`whats_new/tests.rs`, and
  `#[cfg(test)] mod tests;` in `whats_new.rs`): with `ui_test::harness`, open
  the card, press Next through every step and check that Done closes it.
  Take one snapshot of a step whose example is live (`ui_test::snapshot`),
  and find one of its named controls. It isn't kept while `RELEASES` is
  empty, because it would test nothing.
- Regenerate snapshots with `$env:UPDATE_SNAPSHOTS="1"; cargo test -p koi`,
  then look at the picture. Adding the first notes also brings back the
  What's new row in Settings → About; look at it in the dev build.
- In the real app: Settings → About → What's new → Show steps through it. To
  see it open by itself, clear `whats_new_seen` in the config file.
- Someone new never sees it: finishing the welcome tour marks the newest notes
  as seen.
