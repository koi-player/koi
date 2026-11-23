# Semantic color & materials — beyond Liquid Glass

Liquid Glass itself (the refractive shader material) is covered in
`liquid-glass-material.md` and is already implemented
(`crates/app/src/widgets/glass.rs`, ADR-0005, features/0003). **This file does
not repeat that.** It covers the other half of Apple's visual system: semantic
color naming, the older/simpler *vibrancy* and *standard materials* system
Liquid Glass sits alongside (not inside), accent-color conventions, and the
dark/light default question — aimed at a future `theme.rs` rewrite.

Primary sources (fetched directly, current as of the Dec 16, 2025 HIG
revision):

- Apple HIG — [Color](https://developer.apple.com/design/human-interface-guidelines/color)
- Apple HIG — [Materials](https://developer.apple.com/design/human-interface-guidelines/materials)
- Apple HIG — [Dark Mode](https://developer.apple.com/design/human-interface-guidelines/dark-mode)
- Apple dev docs — [UIColor](https://developer.apple.com/documentation/uikit/uicolor), [NSColor](https://developer.apple.com/documentation/appkit/nscolor), [NSVisualEffectView.Material](https://developer.apple.com/documentation/appkit/nsvisualeffectview/material-swift.enum), [SwiftUI.Material](https://developer.apple.com/documentation/swiftui/material)
- WWDC 2025 session 219/356, cited by the HIG Color/Materials change logs

Anything not traceable to one of these is marked **(inference)**.

---

## 1. The semantic color system

HIG: *"Avoid hard-coding system color values in your app... Each dynamic
color is semantically defined by its purpose, rather than its appearance or
color values."* Names describe *what a color is for*, so they can shift per
platform/appearance/contrast without call sites changing. `theme.rs` should
copy this discipline even without egui having native support — name tokens
`label_secondary`, not `gray_400`.

### 1.1 Foreground (label) colors — iOS/iPadOS

| Semantic name | HIG purpose | Notes |
|---|---|---|
| `label` | primary content | headlines, body |
| `secondaryLabel` | secondary content | subheadings, metadata |
| `tertiaryLabel` | tertiary content | de-emphasized text |
| `quaternaryLabel` | quaternary content | lowest emphasis; macOS docs: watermark text |
| `placeholderText` | placeholder text in controls | empty field hints |
| `separator` | lets underlying content show through | translucent hairline, used over materials |
| `opaqueSeparator` | no underlying content visible | solid hairline, flat background |
| `link` | text functioning as a link | — |

HIG warns explicitly: *"Avoid redefining the semantic meanings of dynamic
system colors... don't use the separator color as a text color, or secondary
text label color as a background color."* Worth guarding in `theme.rs` review.

### 1.2 Background colors — iOS/iPadOS

Two parallel hierarchies, each primary/secondary/tertiary:

- **System set** — `systemBackground`/`secondarySystemBackground`/
  `tertiarySystemBackground` — general view backgrounds.
- **Grouped set** — `systemGroupedBackground`/etc. — for grouped/table layouts.

Rule: *"use the grouped background colors... when you have a grouped table
view; otherwise, use the system set."* Levels mean hierarchy depth, not
brightness: primary = "the overall view," secondary = "grouping content...
within the overall view," tertiary = "grouping content... within secondary
elements." Maps naturally onto JellyRS's sidebar → content pane → detail
panel structure.

### 1.3 macOS (AppKit) naming — the focus-dependent selection detail

macOS uses a larger, control-specific set rather than the three-level ladder:
`labelColor`/`secondaryLabelColor`/`tertiaryLabelColor`/`quaternaryLabelColor`,
`textColor` (document body) vs. `labelColor` (UI labels), `controlBackgroundColor`
("background of a large interface element, such as a browser or table"),
`windowBackgroundColor`, `separatorColor`, `gridColor`. One detail worth
porting even though JellyRS is a single egui surface, not multi-`NSView`:
macOS distinguishes `selectedContentBackgroundColor` from
`unemphasizedSelectedContentBackgroundColor` — **selection color depends on
window/pane focus**. A selected row in a background/unfocused pane should
desaturate, not stay the vivid accent.

### 1.4 Values — what's real vs. approximated

Apple does **not** publish stable hex for label/background semantics —
*"Documented color values are for your reference during the app design
process. The actual color values may fluctuate from release to release."*
The HIG's Specifications table only gives hex for the **named accent
palette** and the iOS **systemGray** ladder. Real, cited values
(light / dark):

| Color | Light | Dark |
|---|---|---|
| systemGray | `142,142,147` | `142,142,147` |
| systemGray2 | `174,174,178` | `99,99,102` |
| systemGray3 | `199,199,204` | `72,72,74` |
| systemGray4 | `209,209,214` | `58,58,60` |
| systemGray5 | `229,229,234` | `44,44,46` |
| systemGray6 | `242,242,247` | `28,28,30` |
| Blue (accent) | `0,136,255` | `0,145,255` |
| Indigo (accent) | `97,85,245` | `109,124,255` |
| Purple (accent) | `203,48,224` | `219,52,242` |

For `label`/`systemBackground`/etc. there is no published hex. The
commonly-repeated values ("label = white at 100/60/30/18% in dark mode,"
"systemBackground = `#000000` on iOS dark") are **(inference — community
reverse-engineering, not Apple-published)**. One forum thread (non-Apple
source) does state `systemBackground` is "typically black" and `label`
"white" in iOS dark mode — consistent with, not a substitute for, real
numbers.

**Guidance for `theme.rs`:** don't chase Apple's exact internals (deliberately
unstable). Replicate the *mechanism* instead: one base foreground color
(near-white on dark / near-black on light), with the label hierarchy as
**decreasing alpha** over whatever's behind it — roughly label=100%,
secondaryLabel=~60%, tertiaryLabel=~30%, quaternaryLabel=~18%
**(inference** on the percentages; the alpha-over-background *mechanism* is
real and is what makes vibrancy and dark/light adaptation fall out for free —
see §2).

---

## 2. Vibrancy — the older, simpler system

### 2.1 What it is

HIG: *"iOS and iPadOS also define vibrant colors for labels, fills, and
separators that are specifically designed to work with each [standard]
material... The name of a level indicates the relative amount of contrast
between an element and the background: the default level has the highest
contrast, quaternary (when it exists) the lowest."*

Mechanically **(partly inference**, grounded in the `UIVibrancyEffect`/
`NSVisualEffectView` docs and the above description): vibrant colors aren't
fixed RGB — they're composited via a blend mode against the already-blurred
material beneath, so the perceived color shifts with whatever's actually
behind that pixel, while staying legible. Simpler than Liquid Glass: no
simulated thickness, no edge-bending SDF, no dispersion — just "blur, then
blend foreground through it."

| | Vibrancy (over standard materials) | Liquid Glass refraction |
|---|---|---|
| Solves | Foreground legibility over unpredictable blur | Making the material look like physical glass |
| What moves | Text/fill/separator color via blend mode | The background sample's shape (SDF-driven UV offset), specular, bleed |
| Granularity | A few named levels (label/secondary/tertiary/quaternary; fill/secondaryFill/tertiaryFill; one separator level) | Continuous shader, no discrete levels |
| Used where | Plain blurred panels — sidebars, popovers, pre-Liquid-Glass surfaces | Floating controls/nav layer (tab bars, toolbars, sidebars in the new system, active sliders/toggles) |

Rule: *"Except for quaternary, you can use the following vibrancy values for
labels on any material... avoid using quaternary on top of thin and
ultraThin materials, because the contrast is too low."* And: *"regardless of
the material you choose, use vibrant colors on top of it"* — HIG shows a
non-vibrant `systemGray3` label as illegible vs. a vibrant label as clear,
over the identical material.

### 2.2 Should JellyRS build vibrancy separately, or just use the real glass shader?

**Recommendation: no separate vibrancy system. Use the existing glass shader
for anything that sits over translucent content, and flat opacity-ladder
colors (§1.4) for anything that doesn't.**

- The two Apple systems split mostly for historical/layering reasons
  (vibrancy predates Liquid Glass and remains for the standard materials
  Liquid Glass didn't absorb — see §3), not because vibrancy serves some
  surface better in principle. Liquid Glass's *own* regular variant already
  "blurs and adjusts the luminosity of background content to maintain
  legibility" — it subsumes vibrancy's job, plus refraction/specular/
  dispersion on top.
- `widgets/glass.rs` already captures the framebuffer and mip-blurs it — the
  exact prerequisite vibrancy needs. A second "fake blur + blend" system for
  non-glass surfaces would duplicate that worse, and produce a visibly
  two-tier look (some surfaces genuinely refractive, others a flat scrim).
- The one legitimate lighter-weight case: surfaces with **no background to
  sample at all** — a solid modal backdrop, or anything drawn opaque for
  performance (`design/SKILL.md` already notes blur is expensive in
  immediate-mode egui). There, just use flat §1.4 label colors directly —
  vibrancy only exists to solve legibility *against a material*; with no
  material, there's nothing for it to do.

So: **glass shader for genuine translucent surfaces; flat semantic label
colors for everything else.** No middle system.

---

## 3. Standard material levels vs. Liquid Glass Regular/Clear

### 3.1 Same system or separate?

**Separate, and the HIG says so directly:** *"Apple platforms feature two
types of materials: Liquid Glass, and standard materials... standard
materials help with visual differentiation within the content layer."*

- **Liquid Glass** = *"a distinct functional layer for controls and
  navigation elements... that floats above the content layer."* Explicitly
  restricted: *"Don't use Liquid Glass in the content layer... use standard
  materials for elements in the content layer, such as app backgrounds."*
- **Standard materials** (ultraThin/thin/regular/thick, plus macOS's
  purpose-built set and tvOS's four levels) are for **within** the content
  layer — distinguishing a sidebar from a list from a modal, not separating
  controls from content as a whole layer.

Current HIG text (Dec 16, 2025) explicitly keeps both as permanent,
differently-scoped systems — *"iOS and iPadOS **continue** to provide four
standard materials"* — not "Liquid Glass replaces them." Correct framing:
Liquid Glass is a new, additional layer concept alongside the pre-existing
standard materials, each scoped to a different part of the hierarchy
(chrome/controls vs. content).

### 3.2 The levels, per platform

- **iOS/iPadOS**: ultraThin, thin, regular (default), thick.
- **macOS**: "several standard materials with designated purposes" via
  `NSVisualEffectView.Material` — HIG doesn't enumerate them in prose (points
  to the AppKit reference instead), and **does not use the word "chrome"
  anywhere in the current HIG text fetched for this research**. A
  `titlebar`/`menu`/`selection`/`sidebar`/`headerView`-style naming lives in
  the API reference itself, a longer purpose-specific list than the 4-level
  iOS ladder. **(inference:** "chrome" may be (or have been) a specific
  `NSVisualEffectView.Material` case rather than a fifth cross-platform
  thickness tier — treat it as unverified.)
- **tvOS**: ultraThin → full-screen views needing a light scheme; thin →
  overlays partially obscuring content, light scheme; regular → same, no
  scheme requirement; thick → same, dark scheme required.
- **visionOS**: thin → draws attention to interactive elements/selected
  items; regular → separates sections (sidebar, grouped table); thick →
  dark element staying distinct over a regular-material area.

Platform-agnostic rule: *"Thicker materials, which are more opaque, can
provide better contrast for text and other elements with fine features.
Thinner materials... can help people retain their context by providing a
visible reminder of the content that's in the background."* That's the real
design lever: thickness trades contrast for context-retention. A dense
text-heavy popover wants thick/regular; a poster-browsing overlay wants
thin/ultraThin so artwork still reads through.

### 3.3 What this means for JellyRS

JellyRS already has the hard part (a real refractive shader). What's missing
is the **lighter** standard-material tier for content-layer surfaces that
don't need full refraction — a details-panel background, a toast, a
context-menu backing. These need no shader pass: a flat tint at a
thickness-appropriate alpha (ultraThin = most transparent … thick = most
opaque) plus the §1.4 label ladder on top is the correct analog. Good
candidate for 3–4 named `theme.rs` constants (`material_ultra_thin` /
`_thin` / `_regular` / `_thick`, each just a base-ink alpha), kept separate
from and much simpler than the glass shader's uniforms.

---

## 4. Accent color conventions

### 4.1 What Apple says

HIG Color, "Liquid Glass color" (generalizes to accent usage broadly, echoed
in macOS's "App accent colors"):

> *"Apply color sparingly to the Liquid Glass material, and to symbols or
> text on the material. If you apply color, reserve it for elements that
> truly benefit from emphasis, such as status indicators or primary
> actions... Refrain from adding color to the background of multiple
> controls."*

HIG shows a direct correct/incorrect pair: incorrect = every toolbar button
tinted blue; correct = only the primary "Done" button tinted, everything
else neutral. Also: *"By default, symbols and text on these elements follow
a monochromatic color scheme"* — the default state is **uncolored**, color
is an opt-in emphasis signal, not ambient branding.

On macOS, accent color is formally overridable: *"If people set their accent
color setting to a value other than multicolor, the system applies their
chosen color... replacing your accent color."* Apple treats an app's accent
as a suggestion the platform/user can override, not a baked-in brand hue.

HIG also ties accent breadth to content type: *"If your app features
colorful backgrounds or visually rich content, prefer a monochromatic
appearance for toolbars and tab bars... By contrast, in apps with primarily
monochromatic content, choosing your brand color as the app accent color can
be effective."* Directly relevant: JellyRS's content (posters, backdrops) is
exactly the "colorful background" case HIG says should push chrome *more*
neutral, not less.

### 4.2 Concretely, what changes from JellyRS's old approach

Current state (`design/readme.md`, `docs/15-DESIGN-SYSTEM.md`,
`crates/app/src/theme.rs`/`shell.rs`): `--violet-500 #7c5cff` is used broadly
— primary action, active-nav indicator, toggles, sliders, focus rings, the
sidebar wordmark, active-nav text (`violet-200`), plus a dedicated ambient
"violet bloom" glow (`glow-brand`) on any focus/active/now-playing state.
That's a structural, everywhere use of one hue — the HIG's "incorrect"
toolbar example, applied at app-chrome scale.

Changes for an Apple-native rebuild:

1. **One accent color, emphasis-only** — the single primary CTA per screen
   (Play, Save), one active-state indicator (pick *one* cue, not
   text-color + fill + glow stacked), and focus rings. Not toggles by
   default, not every nav item carrying a gradient pill + colored text +
   bloom simultaneously.
2. **Drop the ambient glow/bloom as a default state.** Apple's own focus
   indication is a **ring** (macOS `keyboardFocusIndicatorColor`: "the ring
   that appears around the currently focused control"), not a saturated
   bloom — a glow reads as skeuomorphic brand flourish, counter to current
   minimal-chrome direction.
3. **Default state is monochrome** — built from neutral/label tokens.
   Sidebar nav items, inactive tabs, secondary buttons carry zero accent hue
   until they're the one emphasized thing on screen.
4. Given JellyRS's content is exactly the "colorful background" case HIG
   names, **lean monochrome harder than a typical app** — reserve accent for
   arguably just the primary play/resume action and the single active-nav
   indicator.
5. Keep the accent as **one token**, not a `violet-50…violet-900` ramp plus
   gradient plus soft-rgba plus glow-shadow color all hand-tuned
   independently. Fewer derived constants makes "sparingly" the path of
   least resistance in code, rather than reuse being tempting because the
   tokens already exist.

---

## 5. Dark mode as JellyRS's default

### 5.1 Precedent

**(inference** — the fetched HIG pages make no per-app claim about Music/TV;
this reflects observed Apple product behavior, not an HIG citation): Apple's
media apps (Music, TV, earlier iTunes dark views) favor dark chrome around
artwork/video because it doesn't compete with saturated poster/album art and
HDR video the way bright surrounding UI does. HIG's generic principle
supports the *mechanism* without naming these apps: *"Consider how artwork
and translucency affect nearby colors... Maps... displays a light color
scheme in map mode but switches to a dark color scheme in satellite mode."*
Content-driven appearance switching is explicitly sanctioned.

### 5.2 Is defaulting to dark (regardless of system setting) reasonable?

**Yes, with one caveat.** HIG's actual rule is about *supporting* both:
*"iOS, iPadOS, macOS, and tvOS offer both light and dark appearance
settings... Even if your app ships in a single appearance mode, provide both
light and dark colors to support Liquid Glass adaptivity in these
contexts."*

That sentence is Apple's own acknowledgment that **shipping a single
appearance mode is an accepted case** — the requirement is "still define
both color variants," not "must follow the system setting," because Liquid
Glass needs both variants defined to do its own background adaptation
correctly.

- **Reasonable deviation:** defaulting dark given JellyRS's content type
  (posters/backdrops/video — exactly the saturated-content case HIG's own
  principle addresses) has precedent and breaks no explicit rule. It departs
  from "always follow the system," but that's a departure Apple's own apps
  make for the same content reason.
- **Caveat:** still define both light and dark token sets in `theme.rs` (per
  the quote above) even if only dark ships at launch — cheap now if the
  semantic structure (§1) is already in place, and literally what Apple
  tells single-appearance apps to do anyway.
- Frame "dark by default" as a **product decision** (e.g., in an ADR: "dark
  by default, matching content type, per HIG's content-driven appearance
  guidance") rather than an HIG mandate — HIG doesn't say "media apps
  default dark," it says appearance may reasonably respond to dominant
  content; that's the supporting principle, not a direct instruction.

---

## 6. Summary for `theme.rs`

1. Name tokens **semantically** (`label_primary/secondary/tertiary`,
   `background_primary/secondary/tertiary`, `separator`), not by hue — §1.
2. Label hierarchy = **one base color, four alpha steps**
   (~100/60/30/18%, approximated, not Apple-published) over the active
   background, not four independently-tuned flat RGBs — §1.4.
3. No separate vibrancy engine — reuse the glass shader for real translucent
   surfaces, flat alpha-ladder colors for flat surfaces. No middle system —
   §2.2.
4. Add a **separate, simpler** standard-materials tier (ultraThin/thin/
   regular/thick as flat tint alphas) for content-layer surfaces that don't
   need the full shader — coexists with Liquid Glass, doesn't replace it —
   §3.
5. One accent token, applied to the primary action + one active-state cue +
   focus rings only; drop ambient glow; default chrome fully neutral —
   especially given JellyRS's saturated content — §4.
6. Default to dark, but define a light token set in the same semantic
   structure so a future "Match System" toggle is a palette swap, not a
   redesign — §5.
