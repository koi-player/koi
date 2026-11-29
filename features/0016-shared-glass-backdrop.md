# Feature 0016 — Glass: accuracy fixes and the shared backdrop

- **Status:** Done (merged into `main` 2026-11-27). The files named below are in the `koi-ui` crate since 2026-11-29: `crates/ui/src/widgets/glass.rs` (+ `glass/backdrop.rs`, `glass/plan.rs`) and `crates/ui/src/ui/material.rs` (+ `material/system.rs`).
- **Milestone:** UI foundation (alongside [features/0008](0008-ui-foundation-and-motion.md))
- **Owner / last worked by:** Claude on 2026-11-27
- **Related docs:** [docs/17 — Liquid Glass research](../docs/17-LIQUID-GLASS-RESEARCH-2026-11-26.md) (the findings, §17.10–17.11 what was done), [ADR-0010](../docs/decisions/0010-shared-glass-backdrop.md), [docs/13 L-0030](../docs/13-LESSONS-LEARNED.md)

## Goal

The glass is drawn more accurately and costs a fraction of what it did: a screen can carry as much glass as it likes, frosted or clear, without missing frames.

## Scope

**In scope:** the findings of docs/17 — the shader's accuracy (A1–A8), one shared picture of the frame for all glass, a proper blur in place of mip levels, colour fringes, following the system's transparency and contrast settings, an uncapped benchmark switch.

**Out of scope, and why** (docs/17 §17.11 "Left"): glass that flips light or dark with what is behind it, an adaptive shadow, drawing a group's panels in one call.

## Design / approach

- `widgets/glass.rs` — the shader and `glass_panel`. `widgets/glass/backdrop.rs` — the window-sized texture and its blur levels. `widgets/glass/plan.rs` — which panels share a picture. `ui/material.rs` — unchanged for components (`Liquid::paint` as before; `room()` is gone, `rim()` is new). `ui/material/system.rs` — the system's settings.
- New dependencies: none. Two more `windows-sys` features (`Win32_UI_Accessibility`, `Win32_System_Registry`) for the two system queries.

## Task checklist

- [x] Exact edge direction; highlight by which way the edge faces (A1, A4)
- [x] Dead outer band removed (A3); frost scaled by display scaling (A2); Rec. 709 (A6)
- [x] Colour fringes on panes and lenses, blue bent furthest; the splash drops' order corrected (A7)
- [x] The chrome's darkening and the edge line in the shader, under the highlights (A5)
- [x] Shared picture, decided per pass from what was drawn (ADR-0010)
- [x] Blur levels drawn with the dual-filter downsample; nine weighted reads to composite (A8)
- [x] System transparency → frosted; contrast theme → flat
- [x] One rule for frost — `floor + (1 − floor) × setting`, every role built by `style_from_intensity` alone; the glass rules in AGENTS.md §4 and the skill; two tests that enforce them
- [x] Settings → Glass: a slider, followed live, saved when let go
- [x] Continuous corners on glass (A9): `shapes::corner`, `CORNER_SMOOTHING`; the focus ring, the error line and flat mode follow the same curve (`material::edge_line`); a clear panel's darkening moved into the shader (`Liquid::dim`)
- [x] Lists (menus, selects): the button opens into its list and the list closes back into it (`popup::morph`, Apple's `.snappy`); a second click in the same place closes it and presses nothing; frostier panels (`PANEL_FROST` 0.8) and a soft row highlight
- [x] The Home card's words and buttons are laid out at the open card's size and carried with the card as one piece, clipped at its edges
- [x] Every glass component checked in enlarged screenshots, the tab bar's change into a sidebar frame by frame (docs/17 §17.11)
- [x] Dev switches: `KOI_DEV_VSYNC=off`, `KOI_GLASS_MODE=flat`, `KOI_GLASS_DISPERSION`; the fringe slider in the dev menu
- [x] Tests: the grouping (`plan`), areas and levels (`backdrop`), what a panel reads, the shader's numbers, frost at any scaling
- [x] Docs: docs/17 §17.10–17.11, ADR-0010, docs/13 L-0030, docs/14 §14.7, the skill reference

## Decision log

- 2026-11-27 — Sharing is worked out from the shapes drawn, not declared by screens (ADR-0010).
- 2026-11-27 — Only the glass's own area decides whether it needs a new picture, not its blur's reach: with the reach, 79 frosted buttons made 64 groups (L-0030).
- 2026-11-27 — Averaging the blur as light (the physically right way) was built and taken out again: text behind a frosted panel showed through more, which is the opposite of what a panel is for.
- 2026-11-27 — The chrome's darkening stays constant. Making it follow the brightness behind it darkened least exactly where bright text sat on a dark page.

## Verification

- `cargo fmt`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test`: green (241 tests). The stored screenshots with glass in them were re-accepted after looking at about half: same layout, smoother frost, slightly lighter and cooler chrome, and the Settings page's new row.
- Scenarios on the `perf` build: `smoke` and `home` pass; the gallery's surfaces, buttons, the held lens on the tab bar and an open list checked in enlarged screenshots.
- Numbers: docs/17 §17.11.

## Resume here 👈

**Done; nothing open in this feature.** Left on purpose (docs/17 §17.11): glass that flips light or dark with what is behind it, an adaptive shadow, a group's panels in one draw call. Not measured: integrated graphics, 4K, 200 % scaling. If something looks wrong live, first try `tokens::liquid::DISPERSION` (the fringe; a slider in the F1 dev menu), then the gallery's Material → Flat to tell a glass problem from a layout one. Later glass work (grouped controls answering as one piece, `GlassGroup` in `crates/ui/src/ui/components/toolbar.rs`) came with features/0010's merge.

## History

### Resume note as of 2026-11-27


Done, green and **merged into `main` on 2026-11-27**. The owner tried it in a preview build; most of it was judged from screenshots.

**`main` was merged into this branch on 2026-11-27** (the player, features/0015). What had to be reconciled: the player's lists open *beside* their button (`popup::show_beside`), this branch's open *out of* it — `popup/list.rs` now has one `How` (`FromButton`, `Beside`, `AtPointer`) that both go through, and a list beside its button unrolls from the edge next to it and never takes the button's place; `List` gained `lead`, which the player's lists leave `None`; this file was 0015 and is now 0016; this branch's two lessons are L-0030 and L-0031 (main's L-0028 and L-0029 keep their numbers). After the merge: 280 tests, clippy clean, the `player`, `home` and `smoke` scenarios pass, and the player's bars, chapter strip and subtitles list were looked at in screenshots with the shared backdrop — drawn right. If something looks wrong live, the first things to try are `tokens::liquid::DISPERSION` (the fringe; the dev menu has a slider), and the gallery's Material → Flat to tell a glass problem from a layout one. Not measured: integrated graphics, 4K, 200% scaling. The scenario runner's intermittent "stopped producing frames" (docs/17 §17.6) did not recur in the last thirty-odd runs; the owner was starting a game at the time, which is the likely cause (a game taking the graphics card stops a background window's frames), though that was not tested.
