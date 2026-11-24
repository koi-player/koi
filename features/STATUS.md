# Feature status board

At-a-glance state of all features. Update this whenever a feature's status changes. Newest/active work near the top of each section.

_Last updated: 2026-11-23_

## 🔧 In progress — UI foundation

| # | Feature | Milestone | File | State |
| --- | --- | --- | --- | --- |
| 0008 | UI foundation: dev gallery, shared components, motion system | M1 (foundational) | [0008-ui-foundation-and-motion.md](0008-ui-foundation-and-motion.md) | **Approved 2026-11-23; first version built the same day.** egui upgraded 0.34.3 → 0.37 (text now kerned). New `crates/app/src/ui/`: motion core (closed-form springs, eight presets, one full / reduced / off policy following the Windows animation setting), design tokens, interaction state, the liquid material's pointer behaviour (press, hold, hover, lean, light reaching neighbours), layout helpers, and seven components — Button, IconButton, TextField, Toggle, Slider, Segmented, Surface. New dev gallery: **F2**, or `JELLYRS_DEV_GALLERY=1`. The owner tried it once and gave feedback, acted on the same day (its §8.4): hovering no longer moves a control, the focus ring follows the control's border, text has no outline, the slider is a glass bauble with optional steps, a Typography page compares six candidate fonts, and glass draws about a quarter faster. A second round followed Apple's adoption-guide videos: controls stay pressed and keep answering while the button is held, and the slider thumb and the segmented pill swell into glass lenses when pressed. `fmt` / `clippy -D warnings` / `test` green (87 tests). A third round made glass clear by default with one app-wide clear-to-frosted setting, made every control work from the keyboard and answer a drag, gave the lenses magnification and a shadow, bundled Inter 4.1 in four weights, and fixed text to one line-height rule. A fourth round (2026-11-24): knobs move along their track only, the text field keeps its light while a selection is dragged, disabled controls are disabled and show the not-allowed cursor, button labels have a font of their own that the Typography page can switch (and the page's font switch, which had never worked, now does — docs/13 L-0013), and an Icons page compares Lucide with Phosphor. A fifth round: buttons in Segoe UI (the system's, read at start-up), Inter for text, Lucide kept; a flatter toggle; six new components (checkbox, radio, select, menu, progress, badge) with a shared drop-down list; glass that hangs off the window's edge is drawn in place (docs/13 L-0014). A sixth round: regular-weight control labels; floating panels follow the glass setting; the segmented control has a glass track, chooses on release and can show icons; tooltip, popover, dialog and search field added (seventeen components); menus follow Apple's documented behaviour where there is any (features/0008 Appendix G). A seventh round: floating panels restyled as their own part-frosted glass, lists placed once and carried with their control when the page scrolls, menu rows with icons, shortcuts, separators, switched-off and destructive rows. An eighth round: pop-ups arrive in a quarter of a second and leave in 0.15 s (a tenth motion preset, `pop`), glass fades with the container it is in, and list row, sidebar and toolbar are added (twenty components). Then a clean-up before the merge: unused code deleted and checked for in dev builds, the two largest new files split, glass about 14% cheaper for the UI thread per frame with pace unchanged, a GPU texture leak closed, and the `perf` profile corrected (docs/13 L-0015). `fmt` / `clippy -D warnings` / `test` green (143 tests). **The changes have been seen in screenshots and exercised by simulated pointer and key events, not yet with a real mouse or keyboard.** The existing screens are not migrated. Read its §8 for exactly what is and is not done, and "Resume here". |

## 🔧 In progress

| # | Feature | Milestone | File | State |
| --- | --- | --- | --- | --- |
| 0006 | UI reset + card grid's expand-to-detail interaction | M1 (foundational) | [0006-ui-reset-and-card-grid.md](0006-ui-reset-and-card-grid.md) | Card grid, detail overlay, preview and zoom-to-fullscreen implemented and verified live with the `dev_automation` tool. **Playback lag: fixed in Round 7 (2026-11-23) — the Round 6 "fix" (background render thread) did not work and has been removed.** Real cause: mpv blocks inside `render()` until each frame's display time unless `video-timing-offset=0`; with that set, rendering is back on the UI thread at ~1ms a frame. Measured on the final code: 144fps steady fullscreen and 143.6fps average while continuously resizing during playback (was ~41 and ~25), no black frames, no GL errors. Known leftovers: the odd dropped frame the first time a new size is rendered (resize sweep, preview→fullscreen zoom ~126fps); **first trailer load after launch fails with HTTP 403 (open bug)**. Round 8 added a debug frame profiler (`dev_perf`) and `tools/dev/perf-run.ps1`; Round 9 used it to remove the ~0.2s freezes on close/reopen (mpv client calls moved off the UI thread; worst frame there 237ms → 51–63ms) and the 250ms on first card open. Still open: 28–59ms on the first frame of each new stream, 74–93ms on the first card open of a session. Round 10 made "the UI thread never waits" a rule with guards (ADR-0006), moved the last blocking work off it (config/credential writes, dev-tool file I/O, logging), and showed the felt image lag was mostly the debug build — dependencies are now compiled optimized in everyday builds (browsing cards 71 → 143.8fps). Not run live yet: the logging change. `fmt`/`clippy -D warnings`/`test` green (46 tests). See "Round 7"–"Round 10". |
| 0005 | Minimal playback MVP (libmpv render API) | M2 (pulled forward) | [0005-player-mvp.md](0005-player-mvp.md) | **Implemented and visually confirmed working** against the real server — fullscreen playback, embedded trailer preview (not on the first open after launch — open bug, see 0006 "Round 7"), and clean close, all checked via the automation tool. The app no longer drops to the video's frame rate during playback (0006 "Round 7"; the earlier "Round 6" claim was wrong). `fmt`/`clippy -D warnings`/`test` green. |

| # | Feature | Milestone | File | State |
| --- | --- | --- | --- | --- |
| 0001 | Server connection & username/password login | M0 | [0001-server-connection-and-login.md](0001-server-connection-and-login.md) | **Code-complete; awaiting live sign-off.** Both crates built; fmt/clippy/test green. Remaining: owner runs the app against a real 10.11 server (login → restart-restore → distinct errors) + first CI run. |
| 0002 | Design system — egui theme, motion, widgets | M1 | [0002-design-system.md](0002-design-system.md) | **Dropped (2026-11-23).** Superseded by the Apple-native shell (0003/0004), which was itself dropped the same day in favor of 0006's reset. |
| 0003 | Liquid Glass material (`widgets::glass`) | M1 (foundational) | [0003-liquid-glass-material.md](0003-liquid-glass-material.md) | **Kept through the 2026-11-23 reset** (explicit owner direction) but currently unwired from any screen — `#[allow(dead_code)]` pending the new chrome design. Its `Clear` preset was fixed this session (0006). |
| 0004 | Apple-native shell rebuild (iPadOS tab-bar, no sidebar) | M1 (foundational) | [0004-apple-native-shell.md](0004-apple-native-shell.md) | **Dropped (2026-11-23)** along with the rest of the pre-reset UI — see 0006. The window is undecorated-chrome idea may return once new chrome is designed, but not this implementation. |

## 📋 Planned (next up)

- Real-server verification of the card grid + playback (0005/0006).
- **UI foundation (0008), continued** — owner feedback on the feel, merge with the 0007 harness branch, paper cleanup (step 0), then the existing screens moved onto the shared components one at a time (steps 2–9). Home and chrome come after it, built from those components.
- A new design pass (owner wants to explore concepts before more UI is built) → Home screen rebuild (hero/resume/next-up/libraries) on top of the card grid → chrome/navigation → `docs/15-DESIGN-SYSTEM.md` rewrite.

## ✅ Done

- _(none yet)_

## 🅿️ Parked / Blocked

- Multi-account switching UI (`SwitchAccount`/`AddAccount`/`CancelAdd`) — backend kept, UI dropped with `shell.rs`; no replacement designed yet.

---

**Legend:** Planned → In progress → Done. See [AGENTS.md §3](../AGENTS.md) for the workflow and [README.md](README.md) for conventions.
