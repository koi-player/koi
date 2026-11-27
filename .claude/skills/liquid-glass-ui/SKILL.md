---
name: liquid-glass-ui
description: How to build JellyRS's UI as a genuinely Apple-native-feeling app — real Liquid Glass material (refraction/blur/specular, not a flat tint), Apple's navigation/window-chrome patterns, typography, iconography, color/materials, and spacing — adapted for a Windows-native egui app with no Apple assets available. Load this before touching crates/app/src/shell.rs, home.rs, theme.rs, motion.rs, or widgets/glass.rs, before designing any new screen/chrome, and whenever the user asks for something to "look like Apple/macOS/iPadOS/Liquid Glass" or asks why the UI looks "ugly" or "wrong" for this direction. Supersedes the old "jelly"/grape-violet design system (docs/15, design/) — do not default back to it.
---

# Liquid Glass UI — building JellyRS as a genuinely Apple-native app

JellyRS dropped its original "jelly" (grape/violet, custom motion) design language.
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

Set on 2026-11-27 (features/0016, ADR-0010). `crates/app/src/ui/material.rs`'s module doc is the reference; AGENTS.md §4 has the same list; tests in `ui/material.rs` fail if the first three are broken.

1. **Only the material draws glass.** Use `ui::material::Liquid`, normally through a component. Never call `widgets::glass` yourself, never build a `GlassStyle`, never write a blur.
2. **Choose glass by role, not by look.** `Glass::Standard` is a control. `Glass::Panel` floats with words on it (list, popover, dialog, sidebar). `Glass::Bar` is the app's chrome, or a control whose label must read over artwork. Screens never name `Glass::Frosted` or `Glass::Clear`.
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
   Apple-platform-only under Apple's license — JellyRS is a Windows-native Rust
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
   vibrancy). JellyRS recreates the *material itself* for real (see
   `references/liquid-glass-material.md` — this is not an approximation, it's the
   actual reverse-engineered shader math, running via `egui_glow`'s raw-GL access
   inside egui's own render pass). But window-chrome specifics that depend on the
   OS (traffic-light buttons, a literal titlebar) don't have a Windows equivalent
   to copy verbatim — `references/navigation-chrome.md` says what to adapt vs. drop.

## What already exists in the codebase

- **`crates/app/src/widgets/glass.rs`** — the real Liquid Glass material: SDF
  shape, two-band refraction, face-color matrix, two-sided specular, bleed glow,
  `Regular`/`Clear` style presets, and the materialize-in/hover/press interaction
  model (`step_interaction`, `apply_dynamic`). This is the foundation — build new
  chrome *with* it, don't reinvent it. See `references/liquid-glass-material.md`
  for the full math, Apple-sourced constants (and which constants are *not*
  Apple-sourced — stated honestly there, don't round that up to "confirmed").
- **`crates/app/src/motion.rs`** — `spring`/`spring_with`/`smooth_approach`:
  reusable, egui-memory-backed animation primitives. Use `spring_with` when a
  specific documented curve applies (e.g. SwiftUI's `interactiveSpring()`), and
  `spring`/`smooth_approach` for everything else — don't build a parallel
  animation system per screen.
- **Everything else under `crates/app/src/` as of this skill's creation** (`shell.rs`,
  `home.rs`, `theme.rs`'s palette, `widgets/button.rs`/`icon.rs`/`input.rs`) was
  built for the **old, dropped** "jelly" design language and is being replaced —
  see features/STATUS.md and docs/15 for what superseded what, and don't treat
  their current look/structure as a baseline to preserve. Their *mechanics* (how
  `egui::Panel`/`Frame`/`ScrollArea` are used, how `motion::spring` drives a
  collapsible sidebar) are still reasonable Rust/egui patterns — reuse the
  technique, not the visual result.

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
