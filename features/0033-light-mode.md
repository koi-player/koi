# Feature 0033 — Light mode

- **Status:** Alpha — built (2026-12-03) and marked alpha in Settings, because not every screen has been seen in it: Settings → Appearance → Dark or light (Dark by default, Light, Auto), the mode-aware palette, light Regular glass, knobs with a shadow; swept in the real app in both modes
- **Milestone:** design system (no roadmap milestone)
- **Last worked on:** 2026-12-03
- **Related docs:** [docs/19 §19.3–§19.5](../docs/19-TYPE-AND-GLASS.md), [docs/15 §15.3](../docs/15-DESIGN-SYSTEM.md), [features/0032](0032-typography.md)

## Goal

A light appearance, chosen in Settings: a light page, white groups, black text and light glass, while everything on a picture stays as it is. The rules are in docs/19 §19.5.

## Task checklist

- [x] The setting, saved in the config (`appearance`), applied at the start of every frame; Auto follows Windows live
- [x] The palette as functions (`wash`, `page`, `group`, `separator`, `track`, …)
- [x] Light Regular glass in the shader; window clear colour and egui's visuals
- [x] Knobs and pills readable on white
- [x] A test that the mode is dark unless chosen (`appearance::tests`)
- [x] Swept in the real app in both modes on preview data (`KOI_APPEARANCE`): Home, the hero, the zoomed card and page, a series, a library, the player and its panels, the top bar, menus, every Settings section, Accounts, first-run setup
- [x] The stress page after the shader change: no cost over the shader before the dim
- [ ] Not yet seen (need a server or typing): skip intro, the credits, the watch-together bar, notices, search results and filters, a library's filled grid

## Decision log

- 2026-12-03 — Dark is the default and Windows is followed only as "Auto": Koi is for watching films, and a dark page keeps the posters and the picture in front.
- 2026-12-03 — Light glass is lifted toward white by its darkest read, the mirror of the dark dim by its brightest: dark words need a light ground everywhere under them.
- 2026-12-03 — `wash` halves its strength in light mode instead of each call site choosing two values: black on white shows about twice as strongly as white on black.
- 2026-12-03 — Controls on a picture are drawn inside `color::drawn_as(Dark, …)`, after Apple's `overrideUserInterfaceStyle`, rather than every component taking an "on a picture" option.
- 2026-12-03 — The dim and the lift are computed per vertex (one answer per piece of glass), so the cost does not grow with a panel's size.

## Resume here 👈

Built and swept. Left: the screens in the list above, seen live with Light on. Known, not colour: in the player's preview the Quality, Extras and subtitle cards overlap the seek bar (the same in dark).
