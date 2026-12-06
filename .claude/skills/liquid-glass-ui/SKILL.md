---
name: liquid-glass-ui
description: How to build Koi's UI as a genuinely Apple-native-feeling app — real Liquid Glass material (refraction/blur/specular, not a flat tint), Apple's navigation/window-chrome patterns, typography, iconography, color/materials, and spacing — adapted for a Windows-native egui app with no Apple assets available. Load this before touching crates/app/src/shell.rs or home.rs, crates/ui/src/ui/ (motion, material, components), or the glass itself (the koi-glass repository), before designing any new screen/chrome, and whenever the user asks for something to "look like Apple/macOS/iPadOS/Liquid Glass" or asks why the UI looks "ugly" or "wrong" for this direction. The design system as built is described in docs/design-system.md.
---

# Liquid Glass UI — building Koi as a genuinely Apple-native app

Koi dropped its original "jelly" (grape/violet, custom motion) design language.
The direction now is: **this should look and feel like a real Apple app** — macOS
Tahoe / iPadOS style navigation and chrome, Liquid Glass material, Apple's
typography/iconography/spacing conventions — *recreated* for a Windows-native
egui/eframe app, since we have none of Apple's actual assets (fonts, SF Symbols,
real OS compositor) to borrow.

**Read this skill fully before writing or redesigning any UI code.** It exists so
every future session (and every research agent dispatched from one) builds toward
the *same* target instead of re-deriving it from scratch or drifting back toward
the old look by default.

## The glass rules (read these before anything else here)

`crates/ui/src/ui/material.rs`'s module doc is the reference; `docs/design-system.md` ("Liquid Glass") has the same list; tests in `ui/material.rs` fail if the first three are broken.

1. **Only the material draws glass.** Use `ui::material::Liquid`, normally through a component. Never call `widgets::glass` yourself, never build a `GlassStyle`, never write a blur.
2. **Choose glass by role, not by look.** `Glass::Regular` carries words (bars, menus, popovers, dialogs, the sidebar, fields, buttons, the player's panels). `Glass::Clear` is only for symbols over a picture or video (the player's controls, a poster's play badge). Glass only floats above the content. Text is set by role, in `color::primary()` / `secondary()` / `tertiary()`, or `color::on_picture::*` on a picture: [type-and-glass](../../../docs/type-and-glass.md).
3. **One formula for frost:** `frost = floor + (1 − floor) × the user's setting`, floors 0 / 0.8 / 0.8 for control / panel / bar (`tokens::liquid::*_FROST`). Everything else about the glass follows from the frost. This is how Apple's own Clear/Tinted setting behaves: one dial, but a bar or a menu never gets as clear as a small button, because each kind of surface keeps what it needs to stay legible.
4. **The setting is the user's** (Settings → Glass). The system's transparency and contrast settings come on top. Never branch a layout on them.
5. **No glass on glass**, except a held knob's lens.
6. **What outlines glass follows its edge:** use `material::edge_line` (or `focus_ring`), never `rect_stroke` — panels have continuous corners. Nothing is laid over glass in its own shape: darkening is `Liquid::dim`, the hairline `Liquid::rim`.
7. **Everything must work flat** — the fallback, and the contrast-theme look.
8. **Draw content first, glass after**, where there is a choice: glass panels share one picture of the frame until something is drawn under them.
9. **Numbers are tokens, and "Apple's" needs a source.** Most of the glass's numbers are ours.
10. **Shader changes are measured and looked at:** the stress page uncapped, and enlarged screenshots of a button, a panel, the bar and the held lens.

## Why "recreate", not "copy"

Two hard constraints shape everything here, and ignoring them is the most likely
way to waste a session:

1. **No Apple assets are available or licensable.** SF Pro and SF Symbols are
   Apple-platform-only under Apple's license — Koi is a Windows-native Rust
   app, not built with Apple's SDKs, so it cannot bundle or render the literal
   fonts/symbol font Apple ships. Every typography/iconography reference below is
   about matching the *system* (scale, weights, metrics, visual language) with
   **openly licensed substitutes** (e.g. this project already uses Lucide for
   icons), not about obtaining Apple's actual files. If a research pass or a
   session ever suggests "just bundle SF Pro/SF Symbols," that's a licensing
   mistake — stop and use the substitute approach instead.
2. **No real compositor.** Apple's actual Liquid Glass is a system-level material
   with access to window-manager-level backdrop content, real multi-pass GPU
   compositing, and OS-level window chrome (traffic lights, titlebar transparency,
   vibrancy). Koi recreates the *material itself* for real (see
   `references/liquid-glass-material.md` — this is not an approximation, it's the
   actual reverse-engineered shader math, running via `egui_glow`'s raw-GL access
   inside egui's own render pass). But window-chrome specifics that depend on the
   OS (traffic-light buttons, a literal titlebar) don't have a Windows equivalent
   to copy verbatim — `references/navigation-chrome.md` says what to adapt vs. drop.

## What already exists in the codebase

The design system is its own crate, `koi-ui` (`crates/ui`), and **[design-system](../../../docs/design-system.md) is the guide to it**: what to use for what, with the glass rules. In short:

- **`crates/ui/src/ui/material.rs`** — `Liquid`, the one way to draw glass: choose a glass (`Glass::Regular` for anything with words, `Glass::Clear` for symbols over a picture); its frost follows the user's setting and its dim follows the picture under it. The shader underneath is the **`koi-glass`** crate, its own repository (`koi-player/koi-glass`, beside Koi as `../koi-glass`): `shaders/` holds the GLSL (SDF shape, refraction, rim, colour fringes), `src/lib.rs` the panel and its one shared picture of the frame. Change it there, then move Koi's pin. See `references/liquid-glass-material.md` for the math and which constants are Apple-sourced and which are ours.
- **`crates/ui/src/ui/motion.rs`** — every animation goes through `animate`, `presence` or `release` with a named preset; don't build a parallel animation system per screen.
- **`crates/ui/src/ui/components/`** — the components (buttons, fields, tab bar ↔ sidebar, toolbar, popovers, menus, dialogs…), each with a gallery entry (F2). Build screens from these.
- **`crates/ui/src/ui/tokens.rs`** — every number and colour.

## How to research or extend this

When a task needs more than what's already captured, dispatch research the same
way this skill was built: parallel agents, each on one narrow domain, each
**writing directly into its own `references/*.md` file** in this skill (not just
reporting back in chat) so the knowledge persists for the next session instead of
evaporating at the end of a conversation. Keep domains narrow and non-overlapping
(navigation vs. typography vs. iconography vs. color vs. spacing are a reasonable
split — see `references/` for the current set). Every finding must say where it
came from (a specific HIG page, WWDC session + topic, a named reverse-engineering
project, or "no public source — tuned by feel") — never round an estimate up to
"this is Apple's real number." That honesty is what made the glass material's own
research trustworthy; keep the same bar here.

## Reference files

- `references/liquid-glass-material.md` — the material itself: shader math, Apple's
  reverse-engineered Regular/Clear constants, the interaction model (materialize-in/
  hover/press), sourced vs. feel-tuned constants, and the real bugs found building it
  (useful if a future session hits the same symptoms again).
- `references/navigation-chrome.md` — macOS/iPadOS navigation patterns (sidebar +
  toolbar, split views), window-chrome conventions, and what has/doesn't have a
  Windows-native equivalent.
- `references/typography.md` — Apple's type scale and usage rules, and the
  openly-licensed font strategy for matching it without SF Pro.
- `references/iconography.md` — SF Symbols' visual language (weights, rendering
  modes, sizing) and how to match it with an open icon set.
- `references/color-materials.md` — Apple's semantic color/materials system
  (adaptive light/dark, vibrancy, system materials) beyond Liquid Glass itself.
- `references/spacing-layout.md` — HIG spacing/sizing/corner-radius conventions for
  a macOS/iPadOS-feeling layout grid.
