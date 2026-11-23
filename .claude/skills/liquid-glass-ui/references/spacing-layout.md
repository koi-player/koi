# Apple HIG — Spacing, Sizing & Layout Reference

Research notes for implementing layout constants in JellyRS (`crates/app/src/shell.rs`,
`theme.rs`). Scope: macOS (Tahoe, i.e. macOS 26) and iPadOS conventions, translated for a
Windows-native egui/eframe app that wants to *feel* genuinely Apple-native rather than
pixel-clone any one app.

**Honesty note up front:** Apple's public HIG is almost entirely *prose guidance*
("use consistent spacing," "provide generous margins"), not a numeric design-token spec
like Material Design's 4/8dp grid. The numbers below fall into three buckets, labeled
throughout:

- **[Published]** — a number Apple states directly in HIG text, a WWDC session, or a
  Design Resources (Sketch/Figma/Xcode) template's documented default.
- **[Observed]** — a number that is consistent across Apple's own shipped apps / the
  Design Resources templates, measured or reported by designers, but not asserted in
  HIG prose as "the" number.
- **[Inference]** — my own reasonable default, extrapolated for JellyRS, with no direct
  source. Treat these as a starting point to tune, not gospel.

---

## 1. Spacing scale & window margins

**There is no published numeric spacing scale** in HIG the way Material Design publishes
an 8dp grid. The "Layout" page of HIG (developer.apple.com/design/human-interface-guidelines/layout)
talks in principles: use the **layout grid as a visual rhythm aid**, align content to
margins, group related items with tighter spacing and separate unrelated groups with
looser spacing, and prefer **standard spacing values that scale with Dynamic Type /
window size** rather than fixed pixels. [Published, but qualitative]

What *is* published:

- HIG's Layout page explicitly recommends **a consistent margin from the edge of the
  window/screen** and says to use the same margin value for a given platform/context
  rather than ad-hoc numbers per screen. It does not give the number. [Published, qualitative]
- Apple's Xcode/SwiftUI default "standard" spacing between stacked controls in a form
  (`VStack(spacing: nil)`, the default `.padding()` modifier with no argument) resolves
  to **20pt on macOS** and **16pt on iOS** in practice — this is a system constant
  (`NSLayoutConstraint` auto-layout "standard spacing," historically 8pt-based but
  resolved per-platform/per-control via system metrics, not a value you can rely on
  being literally 8). [Observed — SwiftUI/AutoLayout behavior, not HIG prose]
- Apple's **Design Resources** (the official Sketch/Figma macOS UI templates) use a
  **20pt window content margin** as the default inset from the window edge to content
  on macOS windows (sidebars, toolbars, and content areas), and **16pt** on iOS/iPadOS
  compact layouts. This is the closest thing to a "real number" and is what most
  native-feeling macOS apps converge on. [Observed, from Design Resources templates]

**Closest thing to a grid:** macOS historically has an implicit **4pt baseline unit**
(half of the old 8px icon-era grid), visible in things like icon grid guides (Apple's
app-icon templates are built on an 8px-multiple grid) and many system control paddings
landing on multiples of 4 (4, 8, 12, 16, 20, 24, 28, 32...). Apple does not call this
"the spacing scale" in HIG prose, but it is a very consistent **observed** pattern across
system chrome. [Observed / Inference hybrid]

### Recommendation for JellyRS

Adopt a **4pt-multiple spacing scale** as an implementation convenience (not claimed as
an Apple-published rule):

| Token | Value | Typical use |
|---|---|---|
| `SPACE_XXS` | 4px | icon-to-label gap, tight inline groups |
| `SPACE_XS` | 8px | gap between closely related controls |
| `SPACE_SM` | 12px | gap between a label and its control |
| `SPACE_MD` | 16px | default control-to-control gap (iOS margin) |
| `SPACE_LG` | 20px | **macOS window content margin** (Observed, Design Resources) |
| `SPACE_XL` | 24–28px | section gaps |
| `SPACE_XXL` | 32px+ | major region separation (e.g. sidebar-to-content gutter beyond the sidebar's own padding) |

Use **20px** as the default outer window/content margin, **16px** between a sidebar's
edge and its content, and **8px** as the default gap between a row's leading icon and
label. These are **[Inference]** defaults tuned to match observed Apple conventions, not
literal HIG numbers — document them as such in code comments.

---

## 2. Sidebar widths

HIG's "Sidebars" / "Split views" pages describe behavior (collapsible, resizable,
translucent material background, supports icon-only "symbol" mode) but **do not publish
a numeric min/max/default width**. Numbers below are **[Observed]** from shipping apps
and Apple's own `NSSplitViewController`/`NavigationSplitView` defaults:

- **SwiftUI `NavigationSplitView` / AppKit `NSSplitViewController` sidebar default
  behavior:** typical default initial width ≈ **220pt**, with a **minimum around
  180–220pt** and **maximum around 300–400pt** depending on content, resizable by
  dragging the divider. These are framework defaults, not hard HIG numbers, and apps
  override them freely. [Observed, AppKit/SwiftUI framework defaults]
- **Finder:** sidebar default ≈ **150–180pt** at window open, resizable roughly
  **100pt–~400pt**, no icon-only collapsed mode (collapses to fully hidden instead, via
  the toolbar sidebar toggle). [Observed]
- **Mail:** sidebar (mailbox list) default ≈ **180–220pt**, resizable, no icon-only mode;
  the "Mailboxes" column can be fully hidden. [Observed]
- **Music:** sidebar default ≈ **190–220pt**, resizable; no icon-only collapse (hides
  entirely via View menu). [Observed]
- **System Settings (macOS 13+/Tahoe):** sidebar default ≈ **215–240pt**, fairly narrow
  resize range (~190–300pt); this is the most "iOS-like" sidebar (icons + labels, no
  icon-only collapse — unlike iPadOS). [Observed]
- **Icon-only / collapsed width:** true icon-only collapse (showing only SF Symbols,
  no labels) is primarily an **iPadOS** `NavigationSplitView` behavior (the sidebar
  collapses to a slim icon rail ≈ **56–64pt** wide in compact/collapsed mode) rather than
  a standard macOS pattern — most macOS apps fully hide the sidebar instead of
  icon-collapsing it. Some third-party macOS apps (and a few first-party ones in split
  "inspector" contexts) use an icon rail around **48–56pt**. [Observed, mostly iPadOS;
  macOS icon-rail width is Inference extrapolated from iPadOS + third-party conventions]

### Recommendation for JellyRS

- Default sidebar width: **220px** [Inference, centered in the observed 190–240 range].
- Resizable range: **180px–320px** [Inference].
- Icon-only collapsed width: **56px** (enough for a 24–28px SF-Symbol-style icon + 16px
  horizontal padding on each side) [Inference, matches iPadOS rail convention].

---

## 3. Toolbar / title bar height

- **Standard macOS unified toolbar height:** **52pt** total when a toolbar is present
  with the title bar merged (the "unified toolbar" style introduced in Big Sur and
  standard since). This number is widely cited in Apple's AppKit/`NSToolbar` docs and
  design-resource templates: the unified title-bar-plus-toolbar region is **52pt** tall
  at standard (non-compact) density. [Observed — consistent across Big Sur→Tahoe HIG
  diagrams and Design Resources macOS templates]
- **Title-bar-only height (no toolbar, e.g. a plain document window):** **28pt**, which
  is the classic macOS title bar height that predates the unified toolbar and still
  applies to simple windows / dialogs. [Observed]
- **Compact toolbar density** (System Settings > Dock & Menu Bar allows "Compact" sizing
  for sidebar/toolbar icons, and some apps request a compact toolbar): reduces the
  **52pt** unified bar to roughly **44–48pt**. [Observed]
- Toolbar item hit targets within that bar are typically **~28–30pt square** for icon
  buttons, centered in the 52pt bar with ~11–12pt of vertical padding above/below.
  [Inference, from visually bisecting the 52pt bar around a ~28pt control]

### Recommendation for JellyRS

- Primary window chrome height: **52px** (unified title bar + toolbar look). [Observed-based]
- If a compact/dense layout option is added later: **44px**. [Observed-based]
- Toolbar icon buttons: ~**28px** square touch/click target within that bar.

---

## 4. List / row heights

Again, HIG does not publish exact row heights; these are **[Observed]** from
`NSTableView`/`NSOutlineView` system defaults and shipping apps:

- **Sidebar navigation row (icon + label, "source list" style):** system default
  `NSOutlineView` source-list row height is **~24pt** (compact) to **~28pt** (default),
  with **~34–36pt** sometimes seen for "large" sidebar text size preference in Finder /
  Mail (System Settings → general sidebar icon size: Small/Medium/Large maps roughly to
  **24 / 28 / 32pt** row heights). [Observed — and this Small/Medium/Large *setting*
  itself is Published as a user preference, even though the exact pt values per setting
  are not documented by Apple]
- **Content list row (Mail message list, Music song list, Finder list view row):**
  typically taller than sidebar rows because they carry more text (subject + sender +
  preview, or title + artist + album): commonly **~40–44pt** for Mail's single-line
  compact message row, **~56–60pt** for Mail's default multi-line preview row, and
  **~24–28pt** for Music's single-line song-list row (Music rows are closer to Finder's
  list-view row height since they're single-line + a play button). Finder list-view
  rows default to **~22–24pt** at "small" icon size. [Observed, approximate — these vary
  by icon-size preference and Dynamic/system font size]

### Recommendation for JellyRS

| Row type | Height | Basis |
|---|---|---|
| Sidebar nav item | **28px** | [Observed] default source-list row |
| Sidebar nav item (large icon pref) | **32px** | [Observed] "Large" sidebar setting |
| Dense content list row (e.g. song/episode row, single line) | **28–32px** | [Observed], Music-like |
| Rich content list row (artwork thumbnail + 2 lines, e.g. Jellyfin episode/album row) | **56–64px** | [Inference], Mail-preview-row scale, sized to fit a ~40px thumbnail + padding |

---

## 5. Corner radius: continuous ("squircle") corners vs. simple circular arcs

This is the one place HIG is explicit and it matters visually a lot.

### What "continuous corner" means mathematically

A **simple rounded rectangle** (what egui's default `CornerRadius` / most 2D canvas
`rounded_rect` APIs draw) is a rectangle whose corners are replaced by **quarter-circle
arcs** of radius *r*. The curvature (1/radius) is **discontinuous** at the two points
where the straight edge meets the arc: curvature jumps instantly from `0` (straight edge)
to `1/r` (constant along the arc) and back to `0`. This discontinuity is subtle but
visible, especially at larger radii or on screen edges/bezels, as a faint "kink" or
uneven light falloff where the curve starts.

Apple's **continuous corners** (sometimes called "squircle" corners, formally a
**superellipse**-derived curve) blend the straight edge into the arc with a curve whose
**curvature changes smoothly (continuously) from 0 up to a peak and back to 0**, with no
instantaneous jump. The practical effect: the corner looks "softer"/rounder near the
flat edges and tighter near the corner apex than a circular arc of the same nominal
radius, producing a shape much closer to a true superellipse (the Lamé curve
`|x/a|^n + |y/b|^n = 1` with `n` around 4–5) than to a rectangle-with-circular-corners.
This is the same curve family used for iOS app icons since iOS 7 — app icons are **not**
rounded rectangles with circular corners, they're superellipses.

- **[Published]:** HIG's "Images" / app-icon guidance explicitly says app icons use a
  "continuous curve, not a circular one," and provides icon templates built on this
  curve. Apple's Developer docs for `SwiftUI`'s `RoundedRectangle(cornerRadius:style:)`
  publicly document two corner styles: **`.circular`** (quarter-circle arcs — the
  traditional rounded rect) and **`.continuous`** (the squircle-like continuous-curvature
  corner), and state the continuous style is used throughout the system (icons, sheets,
  popovers, some controls) "for a smoother appearance." This is a **Published** API-level
  confirmation that both the concept and the distinction are real and intentional, even
  though Apple does not publish the exact superellipse exponent/formula.
  (`developer.apple.com/documentation/swiftui/rectanglecornerstyle`)
- The **exact mathematical formula** Apple's `UIBezierPath`/Core Graphics
  `CAShapeLayer` "continuous" corner implementation uses internally is **not published**
  — the commonly-cited reconstruction (by designers who reverse-engineered it, e.g. the
  widely-shared "Squircle"/"Superellipse" blog posts and Figma's own "corner smoothing"
  feature, which explicitly models itself on Apple's icon shape) approximates it as a
  smoothstep-blended quarter-superellipse with smoothing around **60%** between a
  circular corner and a full superellipse. Treat this 60% figure and any closed-form
  reconstruction as **[Inference / third-party reverse-engineering]**, not Apple-sourced.
- Figma's built-in "corner smoothing" slider (0–100%) is a direct, licensed-adjacent
  implementation of this idea and is a good practical reference for what "0% = circular
  arc" vs. "100% = Apple-style continuous" looks like, but Figma's blog is a third-party
  source, not Apple's. [Observed / third-party]

### Where Apple uses continuous corners

Observed throughout modern macOS/iOS: app icons, Control Center modules, Notification
Center cards, sheets/popovers, the Liquid Glass (macOS Tahoe/iOS 18+ "Liquid Glass"
design language) floating toolbar capsules and buttons, widgets. Observed as still using
simple **circular** corners: many smaller in-content controls at small radii (checkboxes,
small tags), where the difference between circular and continuous is visually
imperceptible — the continuous-vs-circular difference only becomes visible at **larger
radii** (roughly ≥10–12pt) or on large shapes (app icon, window, sheet), which is exactly
why Apple reserves it for those cases rather than applying it universally.
[Observed]

### Can egui approximate this?

**egui's built-in rounding (`egui::CornerRadius` / `epaint::RoundedRect`) draws true
circular-arc corners only** — there is no "continuous/squircle" mode in `epaint`'s
tessellator. To get an actual continuous-corner / squircle look in egui you need one of:

1. **Approximate with a slightly smaller circular radius + a subtle outer "halo" or
   shadow** that visually softens the discontinuity — cheapest, not a true squircle, but
   closes much of the perceptual gap at typical UI sizes (8–16px radii) where the
   difference is already small. [Inference — pragmatic workaround]
2. **Draw a custom path**: build the rounded-rect outline yourself as a `Vec<Pos2>` of
   points sampled along a superellipse (or a smoothstep-blended arc à la Figma's
   algorithm) and feed it to `egui::Painter::add(Shape::convex_polygon(...))` /
   `Shape::Path` with a fill and optional stroke, rather than using `CornerRadius`. This
   is the only way to get a *true* continuous corner in egui, and is worth doing for
   **large, prominent shapes** (the main window's own corners if borderless, large
   "glass" panel backgrounds, big action buttons/capsules) where the squircle look is
   most visible — not worth the complexity for small chips/tags/checkboxes at small radii.
3. A reasonable production approach: implement a small `continuous_rounded_rect(rect,
   radius, smoothing: f32) -> Vec<Pos2>` helper (sampling a superellipse of exponent
   ~4–5, or Figma's smoothstep blend) once in `widgets/glass.rs`, used for the
   window/panel-level "glass" shapes and primary buttons, and fall back to plain
   `CornerRadius` for everything else. [Inference — recommended implementation strategy
   for this codebase]

---

## 6. Standard control sizes

HIG's "Layout"/"Buttons"/"Touch targets" pages give some real numbers, mixed with
iOS/iPadOS-oriented touch guidance that's a useful reference point even for a mouse-driven
desktop app:

- **Minimum tappable/clickable target size:** HIG states **44×44pt minimum** for any
  interactive control on iOS/iPadOS/watchOS/visionOS ("Human Interface Guidelines >
  Layout" and "> Buttons", the long-standing "44pt" guidance going back to the original
  iOS HIG). This is a **touch** target minimum; macOS, being pointer-driven, does not
  carry the same published 44pt floor — macOS controls are routinely smaller (down to
  ~16–20pt for small toolbar icons) because a mouse pointer is far more precise than a
  finger. [Published for iOS/iPadOS/watchOS; macOS has no equivalent published minimum —
  macOS smaller sizes are Observed]
- **Standard macOS button height** (`NSButton` "Rounded"/push-button style, `.large`
  control size introduced in Big Sur's larger-control redesign): **~28–32pt** for a
  standard push button at normal control size (macOS Big Sur onward *increased* default
  control sizes from the older ~22pt Yosemite-era buttons to the current chunkier
  **~24–28pt regular / ~32pt large** range). AppKit's `NSControl.ControlSize` enum
  documents **mini / small / regular / large** sizes; `regular` buttons render at roughly
  **24–28pt** tall including the rounded capsule chrome, `large` at **~32pt**.
  [Published — the `ControlSize` enum and its tiered sizing is documented AppKit API;
  exact pt values per size are Observed, not individually published as numbers]
- **Button horizontal padding:** push buttons typically carry **~12–16pt** of horizontal
  padding inside the capsule on each side of the label. [Observed]
- **Search field height:** macOS `NSSearchField` at regular control size renders at
  **~22–24pt** tall (pill-shaped), consistent with other regular-size controls; in
  iOS/iPadOS the search bar (`UISearchBar`) is taller, around **36pt**, to meet touch
  sizing. [Observed]
- **Icon-only toolbar/button hit targets:** even though mouse-driven macOS has no
  published floor, Apple's own toolbar icon buttons are generally drawn at **~24–28pt**
  visual size within a larger **~32–36pt** click-target padding box, both to look
  balanced in a 52pt toolbar and to keep hit-testing forgiving. [Observed /Inference
  for the "visual vs. hit-target" padding split specifically]

### Recommendation for JellyRS

| Control | Size | Basis |
|---|---|---|
| Standard button height | **28px** | [Observed] AppKit `regular` control size |
| Prominent/large button height | **32px** | [Observed] AppKit `large` control size |
| Button horizontal padding | **14px** each side | [Inference, mid-point of observed 12–16pt] |
| Search field height | **24px** | [Observed] `NSSearchField` regular |
| Icon-only button click target | **32px** square | [Inference] balances a ~24px glyph against comfortable click padding; keep **44px** as an optional "touch-friendly" variant if JellyRS ever runs on a touch display, citing the Published iOS 44pt minimum |
| Minimum interactive hit target (reference floor, not enforced on desktop) | **44×44px** | [Published, iOS/iPadOS HIG] — cite as rationale if asked "why 44," but do not force every desktop control to this size |

---

## 7. Summary table for `theme.rs` / `shell.rs`

```text
// Spacing (Inference, 4px-multiple scale tuned to Apple's observed 20pt/16pt margins)
SPACE_XXS = 4.0
SPACE_XS  = 8.0
SPACE_SM  = 12.0
SPACE_MD  = 16.0
SPACE_LG  = 20.0   // macOS window content margin (Observed, Design Resources)
SPACE_XL  = 24.0
SPACE_XXL = 32.0

// Sidebar
SIDEBAR_DEFAULT_WIDTH = 220.0   // Observed range 190-240pt across Finder/Mail/Music/Settings
SIDEBAR_MIN_WIDTH     = 180.0   // Inference
SIDEBAR_MAX_WIDTH     = 320.0   // Inference
SIDEBAR_COLLAPSED_WIDTH = 56.0  // Inference, iPadOS icon-rail convention

// Chrome
TOOLBAR_HEIGHT         = 52.0   // Observed, unified macOS title bar + toolbar
TOOLBAR_HEIGHT_COMPACT = 44.0   // Observed, compact density preference
TITLEBAR_ONLY_HEIGHT   = 28.0   // Observed, classic title bar, no toolbar

// Rows
ROW_SIDEBAR_NAV   = 28.0   // Observed, default source-list row
ROW_SIDEBAR_LARGE = 32.0   // Observed, "Large" sidebar icon preference
ROW_LIST_DENSE    = 30.0   // Observed, Music-like single-line row
ROW_LIST_RICH     = 60.0   // Inference, Mail-preview-row scale w/ thumbnail

// Controls
BUTTON_HEIGHT           = 28.0   // Observed, AppKit regular control size
BUTTON_HEIGHT_LARGE     = 32.0   // Observed, AppKit large control size
BUTTON_PAD_H            = 14.0   // Inference
SEARCH_FIELD_HEIGHT     = 24.0   // Observed, NSSearchField regular
ICON_BUTTON_HIT_TARGET  = 32.0   // Inference
TOUCH_MIN_HIT_TARGET    = 44.0   // Published (iOS/iPadOS HIG), reference only

// Corner radius
// egui CornerRadius gives circular arcs only. For large/prominent "glass" shapes
// (window corners, big panels, capsule buttons), draw a custom continuous/superellipse
// path instead (see widgets/glass.rs). Small chips/tags/checkboxes: plain CornerRadius
// is visually indistinguishable from continuous at small radii — not worth the cost.
```

---

## Sources referenced

- Apple HIG — "Layout": https://developer.apple.com/design/human-interface-guidelines/layout
- Apple HIG — "Buttons": https://developer.apple.com/design/human-interface-guidelines/buttons
- Apple HIG — "Sidebars": https://developer.apple.com/design/human-interface-guidelines/sidebars (previously "Split views")
- Apple HIG — "Toolbars": https://developer.apple.com/design/human-interface-guidelines/toolbars
- Apple HIG — "App icons" / "Images": https://developer.apple.com/design/human-interface-guidelines/app-icons
- Apple Developer docs — `SwiftUI.RoundedRectangle` / `RoundedCornerStyle`:
  https://developer.apple.com/documentation/swiftui/rectanglecornerstyle
- Apple Developer docs — `NSControl.ControlSize` (AppKit):
  https://developer.apple.com/documentation/appkit/nscontrol/controlsize
- Apple Design Resources (Sketch/Figma macOS & iOS UI templates) — window/sidebar/toolbar
  margin defaults observed in the official templates:
  https://developer.apple.com/design/resources/
- Third-party (not Apple) reverse-engineering of the continuous-corner/superellipse math,
  cited only as supporting evidence for the shape's character, not as an Apple-sourced
  formula: Figma's "corner smoothing" feature documentation/blog, and various
  "squircle"/superellipse design-blog writeups. Treat any specific exponent/smoothing %
  from these as Inference-grade, not fact.

**Caveat for the next session:** none of the per-pixel numbers above are quoted from a
single authoritative Apple spec sheet — Apple simply doesn't publish one for macOS the
way it does the 44pt iOS touch-target minimum. Where exactness matters (e.g. matching a
specific Apple app pixel-for-pixel), prefer live-measuring the target app's window with
a screenshot + ruler over trusting any number in this document as gospel.
