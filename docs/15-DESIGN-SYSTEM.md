# 15 — Design System (Liquid Glass / Apple-native direction)

> **Stale — rewrite proposed (2026-11-23).** This document still describes the
> shell, tab bar and theme that were deleted in the 2026-11-23 reset
> ([features/0006](../features/0006-ui-reset-and-card-grid.md)), and files
> (`shell.rs`, `home.rs`, `theme.rs`) that no longer exist. Its replacement is
> outlined in [features/0008, Appendix B](../features/0008-ui-foundation-and-motion.md#appendix-b--outline-of-the-rewritten-docs15-design-systemmd)
> and will be written once that proposal is approved. Until then, trust the
> code and features/0006 over anything below; §15.5 (the glass material) is
> the only section that still matches the code.

**This replaces the "jelly" design system this doc previously described**
(grape-violet brand, Sora/Plus Jakarta Sans, the vendored `design/` HTML/CSS
spec as canonical source of truth). That system was dropped on 2026-11-23 —
explicit owner feedback: *"Let's throw away the entire shell we have right
now. It sucks, look ugly and lets drop that design language. ... I want a
clean new UI style with liquid glass and no sidebar by default like iPadOS
apps."*

**The new source of truth is [`.claude/skills/liquid-glass-ui`](../.claude/skills/liquid-glass-ui/SKILL.md)**,
not `design/`. That skill holds five researched reference files (navigation/
chrome, typography, iconography, color/materials, spacing/layout) plus the
Liquid Glass material's own shader math and interaction model — each claim
tagged as Apple-sourced or this project's own inference, never blurred
together. **Read that skill before touching `shell.rs`, `home.rs`, `theme.rs`,
`motion.rs`, or `widgets/glass.rs`.** This doc is a short orientation on top of
it, not a duplicate of its content.

`design/` (the vendored Astra-based kit) is **no longer the design source for
this app** — it predates the Liquid Glass direction and isn't kept in sync
with it. Don't treat anything under it as current guidance for JellyRS's own
UI; features/0002 (the feature that built the dropped system) is marked
superseded in `features/STATUS.md`.

## 15.1 Identity in one breath

**A genuinely Apple-native-feeling app, recreated (not copied) for a
Windows-native Rust/egui client with no Apple assets available** — see the
skill's "Why recreate, not copy" for the licensing constraints (no SF Pro, no
SF Symbols) this shapes everything around. Real Liquid Glass chrome (actual
GPU refraction/blur/specular, not a flat tint), an iPadOS-style shell (no
permanent sidebar — a glass top bar doubling as the window's own titlebar,
plus a floating glass tab bar for primary navigation), **Inter** as the single
UI typeface (OFL-licensed, the common SF Pro substitute), Lucide icons, a
neutral system palette with one accent color used sparingly, and continuous
("squircle") corners on large/prominent shapes. Dark by default, matching the
content type (posters/backdrops) the same way Apple's own media apps do.

## 15.2 Where things live

| What | Where | Authority |
| --- | --- | --- |
| Shader math, Apple-sourced vs. feel-tuned constants, interaction model | `.claude/skills/liquid-glass-ui/references/liquid-glass-material.md` | **Canonical** for `widgets/glass.rs` |
| Navigation/window-chrome research (sidebar-vs-tab-bar, undecorated-window rationale) | `.../references/navigation-chrome.md` | Structural reference for `shell.rs` |
| Type scale + Inter licensing | `.../references/typography.md` | Canonical for `theme.rs`'s `TEXT_*` constants |
| Icon sizing/weight guidance | `.../references/iconography.md` | Reference for `widgets/icon.rs` usage |
| Semantic color/materials system | `.../references/color-materials.md` | Canonical for `theme.rs`'s palette |
| Spacing/sizing/corner-radius conventions | `.../references/spacing-layout.md` | Canonical for layout constants |
| The actual Rust implementation | `crates/app/src/theme.rs`, `motion.rs`, `shell.rs`, `home.rs`, `widgets/glass.rs`, `widgets/shapes.rs` | **Runtime truth** — read the code for exact current values; this doc won't stay byte-for-byte in sync forever |
| Feature tracking / decision log | `features/0003-liquid-glass-material.md`, `features/0004-apple-native-shell.md` | What's done, what's open, why |

## 15.3 Color

`theme.rs` follows Apple's real mechanism (color-materials.md §1/§1.4), not a
flat hand-picked palette:

- **Labels** (`TEXT_STRONG`/`DEFAULT`/`SECONDARY`/`MUTED`/`FAINT`) are one base
  near-white color at decreasing **alpha** (~100/85/60/38/25%) over whatever's
  behind them — not five independently-tuned RGBs. This is also what makes
  vibrant text over the real glass material legible "for free."
- **Surfaces** follow Apple's depth-of-nesting model: `BG_APP` (window) →
  `SURFACE_1` (a card) → `SURFACE_2` (nested within a card) —
  `systemBackground`/`secondarySystemBackground`/`tertiarySystemBackground`-
  equivalent.
- **Accent**: one token (`BRAND`/`ACCENT_*`, currently a neutral placeholder
  blue — not yet a deliberate final choice), used sparingly: a primary action,
  one active-state indicator (sidebar-style single cue; a tab bar's selected
  icon+label is the one place Apple's own apps *do* color routinely), and
  focus rings. No ambient "glow/bloom" — a focus cue is a ring, not a
  saturated shadow.
- **Standard materials** (`MATERIAL_ULTRA_THIN`/`THIN`/`REGULAR`/`THICK`) are
  flat alpha tints for content-layer surfaces that don't warrant the full
  glass shader — defined in `theme.rs`, **not yet wired into any real
  surface** (features/0004).

## 15.4 Typography

**Inter** (OFL 1.1, self-hosted in `crates/app/assets/fonts/`) is the single
UI family — body, buttons/labels, and display/headings, at different weights
(`Inter`/`InterSemiBold`/`InterBold`), not a second "display" font. This
replaces Sora + Plus Jakarta Sans (both deleted 2026-11-23). `JetBrains Mono`
remains for any technical/monospace readout.

`theme.rs` defines Apple's macOS-column point-size scale as named constants
(`TEXT_LARGE_TITLE`, `TEXT_TITLE_2`/`_3`, `TEXT_HEADLINE`, `TEXT_BODY`,
`TEXT_SUBHEADLINE`, `TEXT_FOOTNOTE`, plus `TEXT_HERO` — an explicit, documented
oversized exception for the home hero) — see typography.md §1 for the full
table and usage guidance, and §2 for why hierarchy should come from *weight*
as much as size.

## 15.5 The Liquid Glass material

`widgets::glass` is a real GPU material — `egui_glow::CallbackFn` running
*inside* egui's own render pass, capturing already-drawn content
(`glCopyTexSubImage2D`), mip-blurring it, and running a fragment shader that
reproduces Apple's reverse-engineered Liquid Glass (SDF shape, two-band
refraction, face-color matrix, two-sided specular, bleed glow) — not a flat
translucent tint. Two presets, `regular_style()` (blur-dominant, "frosted")
and `clear_style()` (near-sharp), plus `style_from_intensity(t)` which
interpolates between them for the Settings page's glass-intensity slider.

Interaction (materialize-in, hover, press) is built on `motion::spring_with`/
`motion::smooth_approach`. The press-spring *curve* is Apple-sourced
(SwiftUI's documented `interactiveSpring()`); the press-scale *target* and the
hover boost/timing are **not** — Apple has never published those numbers
(confirmed by checking both Apple's own docs and the actual reverse-
engineering projects this shader's math came from), so they're feel-tuned and
documented as such in `widgets/glass.rs` rather than implied to be sourced.

Full math, every constant's provenance, and the real bugs found building it:
`.claude/skills/liquid-glass-ui/references/liquid-glass-material.md`.

## 15.6 Motion

`motion.rs` provides three primitives, all egui-memory-backed (state lives
under an `Id`, like egui's own `animate_bool_with_time`):

- **`spring`** — the house "jelly" feel (`omega=30, zeta=0.82`, a small
  controlled overshoot), for hover-lift/press-shrink on ordinary widgets.
- **`spring_with(omega, zeta)`** — the same stepper with explicit parameters,
  for when a *specific* documented curve applies (e.g. SwiftUI's
  `interactiveSpring()` for the glass material's press feedback, or
  `.bouncy` for its shape-morph/materialize-in).
- **`smooth_approach`** — exponential, no-overshoot approach (e.g. hover
  intensity), for state that should glide but never bounce.
- **`ease_out`/`ease_jelly`** — closed-form easing curves for driving a
  0→1 progress value (shape unchanged from the original design system; still
  useful, not specific to the old "jelly" branding despite the name).

## 15.7 Layout: no sidebar, iPadOS-style

The shell (`shell.rs`) has **no permanent sidebar** — per explicit owner
direction. Structure:

- **A glass top bar**, full window width, that is now also the app's real
  **window chrome**: the app runs undecorated
  (`ViewportBuilder::with_decorations(false)`), and this bar provides
  drag-to-move, double-click-to-maximize, and Windows-idiomatic minimize/
  maximize/close buttons (deliberately not macOS traffic lights — see
  navigation-chrome.md §3 for why). Carries the brand mark, search, and the
  account avatar/menu.
- **Content**, full width, comparatively flat (glass is for chrome, not
  content — color-materials.md §2.2/§4.1: this app's content, posters and
  backdrops, is exactly the "colorful background" case HIG says to keep
  chrome neutral against).
- **A floating glass capsule tab bar**, docked near the bottom
  (`egui::Area`, not a `Panel` — it floats over scrolled content rather than
  reserving layout space), iPadOS 18+-style, with the active tab's icon+label
  colored by the accent.

Card art and the home hero use continuous ("squircle") corners
(`widgets::shapes`) rather than egui's plain circular `CornerRadius` — the
"large, prominent shape" case Apple reserves that treatment for
(spacing-layout.md §5); small chips/buttons stay on plain `CornerRadius`,
where the visual difference is imperceptible.

## 15.8 Icons

**Lucide** (already in use, `widgets/icon.rs`) stands in for SF Symbols —
monochrome, single-stroke, no weight axis. Per iconography.md: this already
matches SF Symbols' *default* chrome treatment (monochrome is Apple's own
default rendering mode too), so no rendering-mode emulation is needed;
weight-matching to adjacent text is a real SF Symbols feature Lucide
structurally can't do and is a deliberately dropped constraint, not an
oversight. The existing size ladder (16/18–20/20–26px) already tracks Apple's
Small/Medium/Large sidebar-icon scale closely enough.

## 15.9 Voice & content

Unchanged from the prior system and still reasonable: warm, confident,
address the user as "you," action-first verbs (*Play*, *Resume*), no
exclamation points, errors plain and non-blaming, no emoji.

## 15.10 Status / how this gets built

Tracked in **[features/0003](../features/0003-liquid-glass-material.md)**
(the material itself) and **[features/0004](../features/0004-apple-native-shell.md)**
(the shell rebuild, its decision log, and what's genuinely still open — read
its "Resume here" rather than assuming this doc is exhaustive). As of
2026-11-23: the material, the shell restructure, window decoration, the font/
type-scale/color rework, and continuous corners are done and verified by
self-captured screenshot; Snap Layouts (`WM_NCHITTEST`), the standard-
materials tier's real usage, and per-screen content beyond Home remain open.

---
*Source of truth: [`.claude/skills/liquid-glass-ui`](../.claude/skills/liquid-glass-ui/SKILL.md). See also [03 Tech Stack](03-TECH-STACK.md) (egui/eframe), [05 MPV Integration](05-MPV-INTEGRATION.md) (video behind egui), [02 Architecture](02-ARCHITECTURE.md).*
