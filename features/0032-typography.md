# Feature 0032 — Type and glass: one scale, three text colours, two glasses

- **Status:** In progress — built (2026-12-03): the roles and scale, mode-aware text colours, Regular and Clear glass with the adaptive dim, a text size setting, the guard test and docs/19. Left: checking it on screen at every text size
- **Milestone:** design system (no roadmap milestone)
- **Last worked on:** 2026-12-03
- **Related docs:** [docs/19](../docs/19-TYPE-AND-GLASS.md) (the rules), [docs/15](../docs/15-DESIGN-SYSTEM.md), [features/0033](0033-light-mode.md) (light mode)

## Goal

Text that looks the same everywhere: one scale, a few named roles, and text colours that read on the page, on glass and over pictures alike. Glass used as Apple uses it: only for what floats above the content, two kinds, and a glass setting that means what it says. The rules are in [docs/19](../docs/19-TYPE-AND-GLASS.md).

## Why

Before this, ten text sizes were in use (some half a point apart), five text colours (opaque greys, with patches for glass), four styles of group label, and five kinds of glass whose "clear" setting barely changed a menu; white on a menu over a bright picture reached only 3.3–3.7:1.

## Task checklist

- [x] `tokens::text`: the scale and eleven roles; component sizes name a step of it
- [x] `tokens::color`: `primary()`, `secondary()`, `tertiary()` following the appearance; `on_picture::*`, `KNOB`
- [x] Every screen and component on the roles and colours
- [x] Glass: Regular and Clear replace the five kinds; the adaptive dim in the shader
- [x] The player: controls on Clear with white symbols, menus and panels on Regular
- [x] A text size setting, after Dynamic Type; icons beside words grow with it
- [x] A guard test (`crates/app/src/type_guard.rs`)
- [x] docs/19; docs/15, AGENTS.md and the `liquid-glass-ui` skill point at it; L-0047 in docs/13
- [ ] egui's own text styles set to the scale (egui's widgets are not used on Koi's screens)
- [ ] Checked on screen: every screen at Default and Largest text size, glass at Clear and Tinted over bright and dark pictures

## Decision log

- 2026-12-02 — Contrast was measured on rendered pixels with the real material and fonts, not estimated: the colour under words on glass depends on the frost, the tint and the picture.
- 2026-12-02 — Text colours are one colour at three strengths, not greys: text let through by glass stays lighter (in light mode, darker) than whatever it is on.
- 2026-12-03 — Glass is for the layer above the content (WWDC25 219); content sits on the page with plain fills.
- 2026-12-03 — The glass setting follows iPadOS 26's Clear ↔ Tinted slider, measured from screenshots, rather than a frost floor. Holding the glass near Apple's kit grey (30) made words read but turned clear glass gloomy.
- 2026-12-03 — Body stays 14.5, not 13: Inter at 13 reads smaller than SF at 13, and Koi is read from across a room.
- 2026-12-03 — Text colours are functions that read the appearance, so light mode changes nothing at the call sites; text on a picture is a separate set, white in both modes.
- 2026-12-03 — The adaptive dim is computed in the shader from the backdrop (the brightest of five reads, so a few bright shapes on a dark ground still dim), with no readback.
- 2026-12-03 — Heights that hold words grow with the text size (`text::grow`); icon-only controls and chrome keep theirs, as Apple's bars do.

## Open

- The default glass setting: Clear (Apple's default; white about 4:1 over bright pictures) or the middle step (5.7:1).

## Resume here 👈

Built, guard test passing. Next: the app at the Largest text size (Home, a film's page, the player's cards, the switcher, menus), and the glass at Clear and Tinted over a bright poster and the player.
