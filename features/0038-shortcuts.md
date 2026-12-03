# Feature 0038 — Keyboard shortcuts

- **Status:** Done (headless) — every shortcut Koi had, plus next episode and next subtitles, can be changed, removed or given a second in Settings → Shortcuts
- **Milestone:** M6 (see [docs/07-ROADMAP.md](../docs/07-ROADMAP.md))
- **Last worked by:** Claude on 2026-12-03
- **Related docs:** [docs/15](../docs/15-DESIGN-SYSTEM.md), [features/0023](0023-settings-and-welcome.md)

## Goal

Every keyboard shortcut is the user's to change. Settings → Shortcuts lists each command with its shortcut as key caps, as macOS's Keyboard Shortcuts pane does. A shortcut can be replaced, removed, or joined by a second.

## Scope

**In scope:** 18 commands in three groups, one default each.
- Playback:
  - Play or pause: Space
  - Skip back: ←
  - Skip forward: →
  - Previous and next chapter: Page Up, Page Down
  - Next episode (new): Shift+N
  - Skip intro or credits: S
  - Full screen: F
- Sound and subtitles:
  - Volume up and down: ↑, ↓
  - Mute: M
  - Next subtitles, through Off (new): C
  - Subtitles earlier and later: Z, X
- Anywhere:
  - Quick search: Ctrl+F
  - Search page: Ctrl+Shift+F
  - Back and forward: Alt+←, Alt+→
- A second shortcut a command, added with + (shown under the pointer).
- A shortcut two commands share is kept on both and shown in red on each, with "Also used by …", for the user to settle.

**Out of scope (explicitly, to avoid creep):**
- Keys that are not anyone's to bind (`keys::reserved`):
  - Escape (back, close, leave full screen);
  - Tab and Enter (moving between and pressing controls, which accessibility relies on);
  - Backspace and Delete (they clear a shortcut while one is being set);
  - the dev build's F1–F4.
- The arrows inside a focused list, menu, slider or segmented control, which belong to that control.
- Mouse buttons, and shortcuts that work while Koi is in the background (media keys).
- Two-step chords (a key, then another).

## Design / approach

- `crates/app/src/keys.rs`, which holds:
  - `Command` (with its name, icon, group, the id it is kept under, and its default);
  - `Shortcut` (a key, with Ctrl, Shift and Alt as bits of one byte);
  - `Keymap` (two slots a command, small enough to stay in `Prefs`, which is `Copy`; `sharing` finds a clash).
- The config keeps only the commands that differ from their defaults: `[keys] mute = ["M", "Ctrl+M"]`. A changed default then still reaches everyone who never touched it.
- `keys::pressed(ctx, command)` is the one check every handler makes:
  - it takes the press (consumed), with exactly those modifiers, so Ctrl+F is not Ctrl+Shift+F;
  - a symbol key ignores Shift, since many layouts need Shift to type "/" or "[" at all;
  - a plain key does nothing while a field is being typed into;
  - nothing fires while a shortcut is being set (`keys::capture`).
- The caps are a component, `ui::components::KeyCombo` (docs/15): one cap a key held, red for a clash, an accent ring while waiting.
- `shell/settings/shortcuts.rs` is the page: one group a `Group`, each row a command with its own icon, its caps, and + under the pointer; then Restore defaults.
  - Pressing the caps waits for keys ("Type shortcut"); × beside it removes the shortcut.
  - Escape or a click elsewhere gives up; Backspace or Delete removes it too; a reserved key is passed over.
- Handlers changed:
  - `player_screen::keys`;
  - `player_screen/skip.rs`;
  - `shell/switcher.rs`;
  - `Shell::history_keys`, and the search page's shortcut in `Shell::show`.
- Settings search finds every command by its name.
- New dependencies: none.

## Task checklist

- [x] Keymap, its config form, and the check the handlers make
- [x] Every existing shortcut through it; Escape stays fixed
- [x] New commands: next episode, next subtitles
- [x] Settings → Shortcuts: key caps, a second shortcut, remove, clashes shown, Restore defaults
- [x] `KeyCombo` component, with its gallery entry
- [x] Tests: `keys::tests` (kept and read back; a shared shortcut is a clash on both); the search check covers the rows
- [x] Docs: this file, STATUS, 0023, docs/15

## Decision log

- 2026-12-03 — Only the changed commands are written to the config, so a new default reaches everyone who never changed that command.
- 2026-12-03 — A symbol key ignores Shift. On many layouts (Dutch among them) "/" is Shift+7: with Shift counted, a "/" shortcut would never fire.
- 2026-12-03 — Reworked after the first try in the real app:
  - 25 commands with up to three shortcuts each read as a wall. Now 18 (the shortcuts Koi had, plus next episode and next subtitles), one default each, and at most a second.
  - Previous episode, next audio track, speed, Home, Settings and New window were dropped; the video-site extras (K, J, L, /) went too.
  - A shortcut given to a second command was silently taken from the first. Now both keep it, shown in red, so nothing changes behind the user's back. While shared, the first handler to look wins (the player's before the browsing ones).
  - Removing needed Backspace, which nothing told you. Now × sits beside the caps while they wait.
  - Caps were glass buttons with "Ctrl+F" on them. Now they are key caps, one a key.
  - Every row had its group's icon. Now each command has its own.
- 2026-12-03 — + shows only under the pointer (its room kept, so caps don't move), or on a row with no shortcut. Keyboard users can still change and remove a shortcut, but can't add a second.

## Verification

- `keys::tests` checks two things: a keymap kept in the config reads back the same, and a shared shortcut is a clash on both commands.
- The page was looked at headless: waiting for keys (with ×), and a clash (Play or pause given F, red on it and on Full screen).
- Not yet: pressing each shortcut in the real app, and setting one live.

## Resume here 👈

Reworked headless. Next: try it live. Check that:
- each player shortcut works, and Next subtitles cycles through Off;
- setting, removing (× or Backspace) and adding a second shortcut work;
- a clash shows on both rows;
- Escape gives up without going back a page.
