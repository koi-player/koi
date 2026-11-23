# Iconography — SF Symbols' visual language, and matching it with Lucide

JellyRS cannot bundle or render SF Symbols (Apple-platform-licensed; see the
skill's "Why recreate, not copy"). This file is about recreating the *visual
language* — default rendering behavior, size/weight proportions, sidebar
metrics — with the openly-licensed set already in the codebase (Lucide, via
`crates/app/src/widgets/icon.rs` / `icon/lucide.rs`), and flags where Lucide's
single-weight model genuinely cannot match SF Symbols so the constraint should
be dropped rather than faked.

Every claim below cites its source. Where I couldn't find a primary HIG/WWDC
source, it's marked **(inference)** — treat those as judgment calls, not facts.

## 1. Rendering modes — what Apple actually defaults to

SF Symbols (3+) has four rendering modes: **monochrome, hierarchical, palette,
multicolor**. Monochrome is the system default — if you don't explicitly pick a
mode, you get monochrome, where the symbol has no intrinsic color and is simply
filled with the current tint color. [Apple HIG — SF Symbols](https://developer.apple.com/design/human-interface-guidelines/sf-symbols),
[SwiftUI `SymbolRenderingMode` docs](https://developer.apple.com/documentation/swiftui/symbolrenderingmode),
[WWDC21 "SF Symbols 3" session 10349](https://developer.apple.com/videos/play/wwdc2021/10349).

- **Hierarchical**: one color, varying opacity per layer (depth/emphasis cues
  within a single symbol, e.g. a filled circle behind a thinner glyph).
- **Palette**: two-or-more explicit colors, one per layer (used for things like
  `person.crop.circle.badge` where the badge needs a distinct color).
- **Multicolor**: the symbol's own native/intrinsic colors (flags, weather
  symbols, `trash.fill` with a red lid) — rare, used when a symbol is
  semantically tied to specific colors.
- If a symbol doesn't support the chosen mode, the system silently falls back to
  monochrome.

**What this means for JellyRS:** sidebar items, tab bars, and toolbar buttons in
real Apple apps are overwhelmingly **monochrome** — a single glyph tinted to the
current foreground/accent/tertiary color depending on state (selected, hover,
disabled). Hierarchical/palette/multicolor show up for *specific* semantic icons
(status badges, settings categories with colored tiles à la System Settings),
not as the default chrome treatment. **Lucide is already a monochrome-only,
single-color-per-glyph format (`currentColor` stroke)** — so the common case
(nav sidebar, topbar, inline buttons) needs no extra work, it already *is*
monochrome rendering. Don't build hierarchical/palette emulation for ordinary
chrome icons; it would be solving a problem Apple itself doesn't apply there.
If a specific icon later wants a "badge" look (e.g. a colored dot overlay for
unread/notification), that's compositing two separate glyphs/shapes, not a
rendering-mode feature to replicate generally.

## 2. Weight system — and why it's a dropped constraint for Lucide

SF Symbols ship in **nine weights matching San Francisco's own type weights**
(ultralight, thin, light, regular, medium, semibold, bold, heavy, black), so a
symbol can be weight-matched to whatever text sits next to it at any size.
[Apple HIG — SF Symbols](https://developer.apple.com/design/human-interface-guidelines/sf-symbols),
[HIG — Typography](https://developer.apple.com/design/human-interface-guidelines/typography).
Apple's rule of thumb: **match the symbol's weight to the weight of the
adjacent text** — UIKit even exposes `UIFont.Weight.symbolWeight()` specifically
"to match the weight of the text" when placing a symbol next to a label.
[`UIFont.Weight.symbolWeight()` docs](https://developer.apple.com/documentation/uikit/uifont/weight/symbolweight()).
Symbol **scale** (§3) is a separate axis from weight — changing scale shifts
*emphasis relative to the text* without breaking the weight match at a given
point size.

**Can Lucide approximate this?** No, and it shouldn't try. Lucide is a single
stroke weight (~2px at its native 24×24 grid) with no weight axis — unlike
Phosphor's hand-drawn Thin/Light/Regular/Bold/Fill variants (§5), there's no
"Lucide Bold" to switch to next to bold text. Stroke-width scaling (rendering
the same glyph at a numerically thicker stroke) is not equivalent to Apple's
per-weight hand-tuned SF Symbol masters, and doing it naively tends to look like
a broken icon rather than a heavier one (strokes overlapping at joints, lost
corner tightness) — this is a judgment call, not benchmarked **(inference)**.

**Recommendation: drop weight-matching as a constraint for Lucide icons.**
JellyRS's type scale (per `references/typography.md`) is mostly regular/medium
weight for UI chrome anyway, so the mismatch is small in practice. If a future
session wants real weight-matching for a specific heavy-text context (e.g. a
large semibold section header with an inline icon), that's the one concrete
case where pulling in Phosphor's Bold weight for *that one glyph* (§5) might be
worth the extra dependency — not a blanket switch.

## 3. Scale/size — SF Symbols' three sizes, and target px for Lucide

SF Symbols has **three scales: Small, Medium (default), Large**, defined
relative to the San Francisco cap-height — changing scale changes a symbol's
*emphasis relative to adjacent text*, not its weight-matching. Small runs
roughly 20% smaller than Medium; Large roughly 30% larger; at a fixed weight,
Small reads lighter and Large reads bolder due to the stroke-to-glyph-size
ratio. [WWDC20 "What's new in SF Symbols" session 10207](https://developer.apple.com/videos/play/wwdc2020/10207),
[Apple HIG — SF Symbols](https://developer.apple.com/design/human-interface-guidelines/sf-symbols).

**macOS sidebar default metrics** (HIG sidebar page), all using **Medium**
symbol scale by default:

| Sidebar size | Row height | Icon size | Label text |
|---|---|---|---|
| Small | 24 pt | 16×16 pt | 11 pt |
| Medium | 28 pt | 20×20 pt | 13 pt |
| Large | 32 pt | 24×24 pt | 15 pt |

[Apple HIG — Sidebars](https://developer.apple.com/design/human-interface-guidelines/sidebars)
(mirrored copy cross-checked at developer-mdn.apple.com; verify against the live
page if exact numbers matter for a pixel-perfect claim). Toolbars generally use
the **outline/regular** symbol variant where a symbol has filled vs. outline
variants (vs. e.g. an iOS tab bar, which prefers the filled variant for the
selected tab) — same HIG page, no separate point-size table found for toolbars
specifically **(inference: toolbar icon size is not separately tabulated in the
pages checked — treat as "close to the Medium sidebar row's 20pt," not a
confirmed number)**.

**Mapping to JellyRS's existing Lucide sizes:** the codebase already uses
16 / 18–20 / 20–26 px today (`widgets/icon.rs` defaults to **18px** for inline
buttons; `shell.rs`'s `NAV_ICON_CX = 26.0` is a *center-x inset*, not the glyph
size itself — check the actual glyph draw call before assuming 26px is the icon
size). Against Apple's 16/20/24pt sidebar table, JellyRS's existing ladder lines
up well enough as-is:

- **16px** → matches Apple's *Small* sidebar icon (16×16pt) — fine for dense
  lists, compact rows, inline-with-caption contexts.
- **18–20px** → matches Apple's *Medium* sidebar icon (20×20pt), which is also
  Apple's default scale — this should be the default for JellyRS's primary
  sidebar nav row icons, matching what's already the `Icon` widget default (18px
  is close enough to 20px that no change is needed; if anything, nudging the
  sidebar's nav icons specifically to 20px would track Apple's number exactly).
- **20–26px** → in Apple's world this overshoots *Large* sidebar (24×24pt) only
  slightly — reasonable for a prominent topbar/toolbar icon or a standalone
  icon-button (no adjacent caption shrinking it optically), but shouldn't be
  used for routine inline-with-text icons, where it would read oversized next
  to body text the way an oversized SF Symbol scale would.

No change to the existing size ladder is required; it already approximates
Apple's Small/Medium/Large progression closely enough that the mapping above is
informative, not a mandate to re-tune pixel values.

## 4. Sidebar icon-to-label spacing and alignment

From the same HIG sidebar metrics table: **horizontal spacing between sidebar
cells (icon-to-label gap) is 17pt, vertical spacing between rows is 0pt** (rows
are sized purely by the row-height value in §3's table, not by added vertical
gutters). [Apple HIG — Sidebars](https://developer.apple.com/design/human-interface-guidelines/sidebars).
SwiftUI exposes this directly as the `labelIconToTitleSpacing(_:)` view
modifier for label-style icon/title layouts.
[`labelIconToTitleSpacing(_:)` docs](https://developer.apple.com/documentation/swiftui/view/labelicontotitlespacing\(_:\)).

**Alignment:** Apple's icon guidance notes that asymmetric glyphs can look
unbalanced when centered *geometrically* rather than *optically* — e.g. a
play-triangle or chevron needs a few px of visual nudge/padding to look centered
to the eye, not just by bounding-box math. [Apple HIG — Icons](https://developer.apple.com/design/human-interface-guidelines/icons).
For a sidebar row specifically, icons are **vertically centered within the row
height** (24/28/32pt per size), with a **leading inset** before the icon that
keeps the icon's left edge aligned across all rows regardless of individual
glyph width (so a narrow glyph like a dot and a wide glyph like a gear both
start from the same x) — this "fixed leading inset, optically-centered glyph"
pattern is the thing to replicate in egui, more than the literal 17pt number
(JellyRS's layout grid in `references/spacing-layout.md` may already define its
own spacing scale — reconcile against that rather than hardcoding Apple's 17pt
verbatim) **(inference: the "fixed leading inset regardless of glyph width"
behavior is observed Apple app behavior, not a line I found explicitly spelled
out in the HIG text itself — the HIG only gives the aggregate 17pt cell
spacing)**.

Practical egui takeaway: when laying out a sidebar row, treat the icon slot as
a **fixed-width box** (not glyph-width-dependent), vertically center the glyph
within the row height, and keep label text starting at a constant x regardless
of which icon is in that row — this is exactly the "optical alignment" problem
HIG is gesturing at, and it's a layout decision independent of which icon font
is used.

## 5. A closer open alternative to SF Symbols: Phosphor Icons

Lucide is a reasonable default (ISC license, `currentColor` single-stroke,
already integrated), but it has no weight axis at all. If a future session
needs **per-weight matching for a specific icon** (§2's one concrete exception)
or finds a specific glyph Lucide draws awkwardly, **Phosphor Icons** is the
strongest open alternative to consider adding *for that icon only*, not as a
wholesale replacement:

- **Weights**: Thin / Light / Regular / Bold / Fill / Duotone — six **hand-drawn**
  weight variants per glyph (not a programmatically thickened stroke), which is
  structurally closer to how SF Symbols' nine weights are each hand-tuned
  masters rather than a single path stroked at different widths.
  [Phosphor Icons homepage/repo](https://github.com/phosphor-icons/core)
- **Grid**: 256×256 canvas, filled-path construction (not stroke-based like
  Lucide/Tabler) — a different construction method than Lucide, so mixing the
  two in the same row can look subtly inconsistent (corner treatment, optical
  weight) if not sized/tuned carefully; use Phosphor surgically, not as a blind
  drop-in replacement for Lucide glyphs that already exist.
  (comparison via [dev.to: Lucide vs Tabler vs Phosphor](https://dev.to/svgicons/lucide-vs-tabler-vs-phosphor-which-free-icon-set-fits-your-ui-4ocl))
- **License**: **MIT**, confirmed directly against the repo's `LICENSE` file
  (copyright Phosphor Icons, 2023) — some third-party comparison blogs
  mis-list it as Apache 2.0; the primary source (the repo itself) says MIT.
  [phosphor-icons/core LICENSE](https://github.com/phosphor-icons/core/blob/main/LICENSE)

Other sets surfaced in the same comparison sweep, for completeness:
- **Tabler Icons** — MIT, 24×24 grid, 2px stroke (same construction family as
  Lucide, no weight variants) — not meaningfully closer to SF Symbols than
  Lucide already is; no reason to add it alongside Lucide.
- Neither Lucide, Tabler, nor Phosphor replicate SF Symbols' **rendering-mode**
  system (hierarchical/palette/multicolor as a first-class per-glyph feature) —
  that's a renderer behavior (per §1, mostly irrelevant for default chrome
  anyway), not something an icon *set*'s files provide.

**Recommendation:** keep Lucide as the default/only set for now (minimizes
dependency count per `docs/03-TECH-STACK.md`'s dependency budget — a second
icon font is a real asset+parsing cost, not just a design nicety). Only pull in
Phosphor glyph-by-glyph if a specific icon is needed that Lucide lacks, or if a
specific heavy-weight-matching case (§2) becomes a real design requirement —
don't add it preemptively.

## 6. Summary for implementation

- Default chrome icons (sidebar, topbar, toolbar buttons) → **monochrome**,
  single `currentColor`-style tint. Lucide already does this natively; no
  rendering-mode emulation needed (§1).
- Weight-matching to adjacent text → **not achievable with Lucide, drop the
  constraint**; it's a real SF Symbols feature Lucide structurally can't do
  (§2). Only reach for Phosphor's weight variants if a specific case demands it.
  Sizing ladder already in use (16 / 18–20 / 20–26px) **maps onto** Apple's
  Small/Medium/Large (16 / 20 / 24pt) closely enough as-is — no resizing needed,
  just know which rung corresponds to which Apple context (§3).
- Sidebar icon-to-label layout: fixed-width leading icon slot, vertically
  centered glyph, constant label start-x regardless of glyph width — the
  "optical, not geometric, alignment" pattern (§4) matters more than copying
  Apple's literal 17pt number verbatim.
- Phosphor Icons (MIT) is the one open set genuinely worth keeping in reserve
  for specific per-glyph weight needs; nothing else surveyed is meaningfully
  closer to SF Symbols' actual construction method (§5).
