# 15 — Design System (and its egui translation)

JellyRS has a real, authored design system. The **visual source of truth is vendored in [`design/`](../design/)** (tokens, guidelines, component specs, and a full interactive desktop UI kit). It was authored as HTML/CSS/React, but **that is *spec*, not runtime** — this doc is the bridge that translates it into our **egui** stack.

> Read [`design/readme.md`](../design/readme.md) for the full visual guide and [`design/SKILL.md`](../design/SKILL.md) for the design→Rust rules. This doc distills both and pins the concrete egui mapping. Keep token **names** identical between `design/tokens/*.css` and our Rust theme so the two stay legible to each other.

## 15.1 Identity in one breath

**Dark-first and cinematic.** Cool blue-black neutrals, a grape-jelly **violet** brand gradient (`#7c5cff`), raspberry & gold accents (gold = ratings/HDR only). **Generously rounded** corners, soft cool shadows, translucent **glass** over artwork, and a signature **springy "jelly" overshoot** in motion. Type: **Sora** (display) + **Plus Jakarta Sans** (UI/body) + **JetBrains Mono** (technical readouts). **Lucide** outline icons. **No emoji.** Tagline: *Your library, beautifully in motion.*

The product is **always dark** so poster art and backdrops carry the color. Separation comes from **surface elevation, not lines**. Smoothness is a first-class requirement — see §15.6.

## 15.2 Where things live

| In `design/` | What | Authority |
| --- | --- | --- |
| `tokens/*.css` | colors, type, spacing, radii, elevation, motion | **Canonical** token values |
| `_ds_manifest.json` | every token, machine-readable | Canonical (mirror of tokens) |
| `guidelines/*.html` | specimen cards (color/type/motion/elevation/radii) | Visual reference |
| `components/**` (`.jsx` + `.prompt.md`) | component states/sizing/motion contracts | **Spec** for each egui widget |
| `ui_kits/jellyrs-desktop/` | full interactive client (Home/Library/Detail/Player) | Layout & pattern reference |
| `assets/logo-*.svg` | brand mark + wordmark | Brand assets |
| `readme.md`, `SKILL.md` | full guide + Rust translation rules | **Read first** |

`_ds_bundle.js`, `_adherence.oxlintrc.json`, `.thumbnail` are generated — ignore.

## 15.3 Tokens → Rust (the mapping)

Port `tokens/*.css` to a Rust theme: a small token module (consts) + an `egui::Style`/`Visuals` builder. **Don't ship CSS.** Mapping:

| CSS token kind | egui |
| --- | --- |
| color (`--ink-*`, `--violet-*`, …) | `egui::Color32` (`Color32::from_rgb`) / `from_rgba_unmultiplied` for the `rgba(...)` glass/scrim tokens |
| radius (`--r-*`) | `egui::CornerRadius` |
| spacing (`--space-*`, gutters, layout) | `f32` consts → `Spacing`/explicit margins |
| type role (`--text-*`) | `egui::FontId { size, family }` + weight via the registered face |
| shadow (`--shadow-*`, `--glow-*`) | `egui::epaint::Shadow` |
| motion (`--ease-*`, `--dur-*`) | easing fns + frame-time interpolation (§15.6) |

### Key palette (canonical values; full set in `design/tokens/colors.css`)

- **Neutrals "Cool Ink"** (blue-leaning charcoal): `ink-1000 #050509` · `ink-950 #0a0b12` · `ink-900 #0f111b` · `ink-850 #14161f` · `ink-800 #1a1d2a` · `ink-750 #20232f` · `ink-700 #282c3b` · `ink-600 #343a4d` · `ink-500 #475063` · `ink-400 #626c84` · `ink-300 #8a93ad` · `ink-200 #b6bdd2` · `ink-100 #d9deed` · `ink-50 #f3f5fc`.
- **Brand "Grape Jelly Violet"**: `violet-500 #7c5cff` (brand) · hover `violet-400 #9069ff` · press `violet-600 #6a45f0`. Ramp `violet-50 #f1ecff … violet-900 #2f1c6e`.
- **Accents** (sparingly): berry `#ff4d83` (live/likes/hot) · gold `#f5c518` (**ratings/HDR only**).
- **Semantic** (desaturated for dark): success `#2ed47f` · warning `#ffb020` · danger `#ff5a5f` · info `#38bdf8`.
- **Surfaces**: `bg-app = ink-950` · `bg-chrome = ink-900` (sidebar/topbar) · `bg-well = ink-850` · `surface-1 = ink-800` (cards) · `surface-2 = ink-750` · `surface-hover = ink-750`.
- **Glass / scrim** (`rgba`, keep the alpha): `glass-1 = rgba(20,22,31,.62)` · `glass-2 = rgba(26,29,42,.78)` · `glass-edge = rgba(255,255,255,.08)` · `scrim = rgba(5,5,9,.72)` · `scrim-soft = rgba(5,5,9,.38)`.
- **Text on dark**: strong `ink-50` · default `ink-100` · secondary `ink-200` · muted `ink-300` · faint `ink-400` · on-accent `#fff`.
- **Brand semantic**: `brand-soft = rgba(124,92,255,.16)` · `focus-ring = rgba(124,92,255,.55)`.
- **Borders**: `border = ink-600` (interactive) · `border-soft = ink-700` (hairlines) · `border-strong = ink-500` · `border-glass = rgba(255,255,255,.10)`.

### Spacing, radii, layout (from `tokens/spacing.css`)

- Spacing (4px base): `0,4,8,12,16,20,24,32,40,48,64,80,96` (`--space-0..12`). Page **gutter 24**, **row-gap 40** (between media rows), **card-gap 14**.
- Layout chrome: **sidebar 248**, **topbar 64**, **player-bar 84**.
- Radii (generous = the jelly softness): `xs 6 · sm 10 · md 14 · lg 18 · xl 24 · 2xl 32 · pill 999`. **Controls → r-md (14)**, **posters/cards → r-lg (18)**, **panels/dialogs → r-xl (24)**, pills fully round.
- Elevation (soft, cool-tinted — never hard black): `shadow-xs … shadow-xl`, `shadow-pop` (hovered posters), and **`glow-brand`** (violet bloom for focus/active/now-playing). Inner top highlight `inset-glass` on glass.

### Type roles (from `tokens/typography.css`)

| Role | Font | Size / weight |
| --- | --- | --- |
| display | Sora | 44px / 800, tight tracking |
| h1 | Sora | 32 / 700 |
| h2 | Sora | 24 / 700 |
| h3 | Plus Jakarta Sans | 19 / 600 |
| lead | Plus Jakarta Sans | 17 / 400 |
| body | Plus Jakarta Sans | 15 / 400 (UI default) |
| sm | Plus Jakarta Sans | 13.5 / 400 |
| label (eyebrow) | Plus Jakarta Sans | 12 / 600, ALL-CAPS, wide tracking |
| mono | JetBrains Mono | 12 / 500 (codec/bitrate/timecode) |

Never below 12px. Sora = display/headings; Plus Jakarta Sans = everything UI; JetBrains Mono = technical readouts only.

## 15.4 Fonts (self-hosted)

The DS loads fonts from a CDN; **we self-host** (no runtime CDN). **Installed** (OFL-1.1) in [`crates/app/assets/fonts/`](../crates/app/assets/fonts/) and `include_bytes!`'d by `theme::install_fonts`: **Sora ExtraBold** → `FontFamily::Name("display")` (headings), **Plus Jakarta Sans** Regular → `Proportional` (UI/body) + SemiBold → `Name("sans-semibold")` (buttons/labels), **JetBrains Mono** Medium → `Monospace`. egui's bundled face stays as a glyph fallback. Attribution: [`assets/fonts/README.md`](../crates/app/assets/fonts/README.md). *(Sourcing was fiddly — see [features/0002 decision log](../features/0002-design-system.md) if re-fetching.)*

## 15.5 Glass, elevation & icons in immediate mode

- **Glass = tinted scrim, not blur.** True `backdrop-filter` gaussian blur is expensive/unavailable in immediate mode. Over video/artwork, draw a **semi-opaque panel at the `glass-2` color and its real alpha** (`rgba(26,29,42,.78)`) with a 1px `border-glass` top edge (`inset-glass` highlight) and `r-*` rounding. Only do real blur if a GL render pass is already available. The intent — "controls float over darkened artwork" — is achieved by the scrim. **Use glass only over imagery/video, never over flat backgrounds.**
- **Backdrops** get bottom-up + left-to-right gradient scrims (`grad-poster`, `grad-backdrop`) for text legibility — never a flat black box.
- **Elevation**: map `shadow-*` to `egui::epaint::Shadow` (cool-tinted, soft, large blur). Focus/active/now-playing use the **violet bloom** (`glow-brand`): a soft violet shadow + a `brand-soft` ring.
- **Icons: Lucide outline** (~1.75–2px stroke, rounded caps). Rasterize Lucide SVGs to egui textures (via `egui_extras`/`image`/`resvg`) at 16 / 18–20 / 20–26px; icons inherit `currentColor`. The only non-Lucide glyph is **★** for ratings. Common glyphs listed in `design/readme.md` §Iconography.

## 15.6 Motion — the signature (your "smoothness")

egui has no CSS transitions; we **interpolate against frame time** and `request_repaint()` while animating (continuous repaint is fine — video already drives frames). Respect a **reduced-motion** setting by snapping to the target.

**Curves & durations** (from `design/guidelines/motion.html`):
- **`ease_jelly`** — `cubic-bezier(0.34, 1.56, 0.64, 1)`: the springy **overshoot**. Use on every "appearing/grabbing" interaction: hover lifts, poster focus scale, dialog/toggle entrances, switch thumb (squishes wider on press), slider/scrubber thumbs blooming on grab.
- **`ease_out`** — `cubic-bezier(0.16, 1, 0.30, 1)`: smooth glides (scroll, fades, color).
- Durations: **fast 150ms · base 240ms · slow 400ms**. (The manifest lists `--dur-*` as `0ms` — an export artifact; these are the real values.)
- **Hover = lift** (`translateY` −1 to −6px) + brighten/tint. **Press = shrink** (`scale 0.90–0.97`). **Never change layout on hover.**
- **Overlays must not base-fade from `opacity:0`** — the player must be visible even when the animation clock is frozen. Animate *toward* the visible end-state; the base style is the visible one.

**Rust easing helpers** (pure, API-agnostic — drop into the `motion` module):

```rust
/// Smooth glide — cubic-bezier(0.16, 1, 0.30, 1) approximated by ease-out-quint.
pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(5)
}

/// Jelly overshoot — back-ease-out; peaks ~1.07 then settles to 1.0.
/// Matches the feel of cubic-bezier(0.34, 1.56, 0.64, 1).
pub fn ease_jelly(t: f32) -> f32 {
    const C1: f32 = 1.70158;
    const C3: f32 = C1 + 1.0;
    let t = t.clamp(0.0, 1.0);
    1.0 + C3 * (t - 1.0).powi(3) + C1 * (t - 1.0).powi(2)
}

pub const DUR_FAST: f32 = 0.15;
pub const DUR_BASE: f32 = 0.24;
pub const DUR_SLOW: f32 = 0.40;
```

**Integration pattern:** drive a 0→1 progress with egui's `ctx.animate_bool_with_time(id, hovered, DUR_BASE)` (linear), then shape it with `ease_jelly`/`ease_out`, and apply to scale/offset/color. For continuous springs (scrubber thumb), step a critically-damped spring by `ctx.input(|i| i.stable_dt)`. Gate all of it behind a `reduced_motion` flag that snaps progress to the target.

*(The cubic-bezier→closed-form approximations above are deliberately cheap; swap for a real spring if a specific interaction needs exact feel. Verify any egui-API calls against egui 0.34 when implementing.)*

## 15.7 Layout language (from the desktop UI kit)

The app shell and screens (see `design/ui_kits/jellyrs-desktop/` + `kit.css`):

- **Shell**: `bg-app`; a **fixed 248px sidebar** (`bg-chrome`, `border-soft` right edge) + a flexible main column. **Frameless window** — JellyRS draws its own min/maximize/close controls (close hovers `danger`). Slim scrollbars that recede into the dark.
- **Sidebar**: brand wordmark (Sora 800, "Jelly**RS**" with a violet accent), nav items (`r-md`, hover `surface-1`, **active = `brand-soft` fill + `violet-200` text + a gradient pill indicator** on the left), profile row pinned at the bottom.
- **Top bar**: sticky **64px glass** (`glass-1` + scrim), back/forward, a centered **search** (max 460px), tools, then window controls.
- **Home**: a tall **hero** (backdrop art + scrims, display title, terse meta row, lead overview, Play/More-Info actions), then **rows** (`row-gap 40`, h2 titles, horizontally-scrolling poster tracks with `card-gap 14` and scroll-snap): Continue Watching, Next Up, Recently Added.
- **Detail**: full-width **backdrop** (~520px) + scrim, a `240px` **poster** (`2/3`, `r-xl`, `shadow-xl` + `inset-glass`), display title, meta, `★` rating, tags, lead overview, actions, then a **cast** grid and "more like this".
- **Library**: filter chips + a responsive **poster grid** (auto-fill ~168px columns, `gap 26×18`), title + count, and a plain, reassuring empty state.
- **Player**: full-bleed video surface (MPV behind egui) with **glass transport controls that auto-hide**; top crumbs bar + bottom controls cluster (transport left/center, scrubber, volume/quality right), both on gradient scrims.

## 15.8 Component contracts

Each `design/components/**` item is the spec (states, sizing, motion) for an egui widget — read the matching `.prompt.md`. Core: **Button** (primary = `grad-brand`, secondary, ghost; hover-lift, press-shrink, focus ring), **IconButton**, **Badge**, **Tag**, **Avatar**, **Spinner**. Forms: **Input** (search), **Switch** (thumb squish on press), **Slider** (thumb blooms on grab). Media: **PosterCard** (hover lift + `shadow-pop`, play overlay, `PlayProgress` bar), **RatingStars** (fractional `★` fills), **PlayProgress**. Build each as a reusable egui widget in the `jellyrs-ui` theme/widgets layer.

## 15.9 Voice & content (so UI copy matches the brand)

Warm, confident, quietly cinematic; address the user as **"you"**. **Title Case** for nav/sections/buttons (*Continue Watching*, *More Info*), **sentence case** for body/hints, **ALL-CAPS** only for tiny wide-tracked eyebrows (*NOW PLAYING*). Action-first verbs (*Play*, *Resume*, *Mark Watched*), no hedging, no exclamation points. Technical detail in **mono** (`2024 · 2h 46m · 4K · HDR10 · TrueHD 7.1`). Ratings as `★ 8.7`. Errors plain and reassuring, never blame the user (*"Can't reach media.home — check your server is awake."*). **No emoji anywhere.**

## 15.10 How this gets built (milestones)

The full UI is **M1+** work (Home/Library/Detail per [roadmap](07-ROADMAP.md)). The design system is introduced bottom-up so M0 isn't disturbed:

1. **Theme foundation — done (2026-06-15).** `crates/app/src/theme.rs` (token palette + `Style`/`Visuals` builder) + `crates/app/src/motion.rs` (easing above), applied globally via `theme::apply` (fonts + `ctx.set_global_style(...)`) in `JellyrsApp::new()`. Restyles even the M0 login screen (dark cool-ink, violet, rounded, brand fonts) with no layout rewrite. Build/clippy/test/fmt green. *(egui 0.34: it's `set_global_style`, not `set_style`.)*
2. **Reusable widgets** — Button, PosterCard, etc. (§15.8) as the `jellyrs-ui` widget layer (the trigger to split the `ui` crate per [doc 02 §2.2](02-ARCHITECTURE.md)).
3. **Screens** — sidebar/topbar shell, Home, Library, Detail at M1; the Player at M2.

Tracked in **[features/0002-design-system.md](../features/0002-design-system.md)**.

---
*Source of truth: [`design/`](../design/). See also [03 Tech Stack](03-TECH-STACK.md) (egui/eframe), [05 MPV Integration](05-MPV-INTEGRATION.md) (video behind egui), [02 Architecture](02-ARCHITECTURE.md).*
