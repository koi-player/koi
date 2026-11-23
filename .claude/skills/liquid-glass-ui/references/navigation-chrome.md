> **2026-11-23 update:** the project owner subsequently rejected the
> sidebar entirely — "no sidebar by default like iPadOS apps." `shell.rs` was
> rebuilt again onto the pattern §2 below describes (floating glass tab bar,
> full-width content, no sidebar at all), not the sidebar+toolbar structure
> §1 recommends. §1 is kept as-is below because it's still accurate
> *macOS* guidance and may matter again later (e.g. a "Library" page dense
> enough to want a sidebar), but **don't assume the sidebar is currently
> wired up** — it isn't. See features/0004's decision log for the sequence.

# Navigation & window chrome — macOS/iPadOS patterns and what survives on Windows

Audience: a future JellyRS session redesigning `crates/app/src/shell.rs` (sidebar +
top bar + content) to feel like a real Apple app. This file is about *structure and
chrome conventions*, not the glass material itself (see
`references/liquid-glass-material.md` for that).

Everything below is checked against two kinds of evidence: (1) Apple's own
documentation (Human Interface Guidelines pages, WWDC sessions — cited by name),
and (2) direct, describable behavior of shipping Apple apps (System Settings,
Music, Photos, Finder, Notes) as of macOS Tahoe / recent iPadOS, which is public
knowledge about how those apps look and behave, not a quote from any document.
Where a claim is **my own synthesis** (an inference about *why* Apple does
something, or a number I'm estimating rather than citing), it's flagged
explicitly. Don't upgrade a flagged synthesis to "Apple's rule" in later work.

---

## 1. The macOS split-view pattern (sidebar + content, "NavigationSplitView")

### What it is

SwiftUI's `NavigationSplitView` (the modern way to build this; before it,
`NSSplitViewController`/`NSOutlineView` on AppKit) is the standard shape for
System Settings, Music, Photos, Notes, Mail, Finder (in "as columns" or
sidebar+list+preview mode), and most "has a bunch of sections" macOS apps. It is
documented in Apple's HIG under **"Split views"** (HIG → Patterns → Split views)
and demonstrated across multiple WWDC sessions, notably **"Build a great Mac
app" (WWDC)** and the SwiftUI NavigationSplitView framework docs/sessions
(e.g. **"What's new in SwiftUI"** series, various years, cover its macOS/iPadOS
adaptive behavior).

Shape:

```
┌──────────┬─────────────────────────────────────┐
│          │  toolbar (sits above content only)   │
│ sidebar  ├─────────────────────────────────────┤
│ (nav)    │                                       │
│          │          content area                 │
│          │                                       │
└──────────┴─────────────────────────────────────┘
```

### Sidebar width & collapse behavior

- **Documented**: HIG "Sidebars" section states sidebars should be resizable
  within a min/max range the app defines, and that a sidebar can collapse
  entirely (toggled via the sidebar button, traditionally in the toolbar, or
  Cmd+Ctrl+S in AppKit apps) to give content full width. HIG does not publish a
  single canonical pixel width — it explicitly leaves sizing to the app based on
  its label/icon content.
- **My own synthesis (not an Apple-published number)**: observationally, typical
  macOS sidebars (Finder, System Settings, Mail) default somewhere in the
  **~180–280px** range, with a practical minimum around **~150–180px** before
  labels truncate badly, and no fixed max (user-resizable, often up to ~400px+).
  JellyRS's existing **72px icon-only / 248px expanded** is consistent with this
  envelope — 248px sits centrally in that observed range, and 72px is a
  reasonable icon-rail width (comparable to the width Finder's sidebar icons +
  padding occupy). There's no single "Apple number" to cite here; treat the
  current JellyRS values as a reasonable, not scripture-backed, choice.
- **Icon-only collapsed sidebar**: this is **not** the standard macOS sidebar
  collapse behavior. On macOS, "collapse" normally means the sidebar
  **disappears entirely** (content goes full-width, a toolbar button brings it
  back) — macOS sidebars are text+icon rows, not an icon rail. An icon-only rail
  that springs open to labels is closer to **iPadOS's compact-width sidebar
  behavior** (see §2) or to third-party utility apps (e.g. Xcode's left
  navigator icons aren't quite this either). Calling this out because it's a
  real divergence from the Apple-native pattern, not a mistake — but it's worth
  being honest that "springs between icon-only and labeled" is more of an
  iPad/hybrid affordance than a literal macOS one. Decide deliberately whether
  JellyRS wants the macOS behavior (full show/hide, toggled by a button, no
  partial-icon state) or keeps the current hybrid for its own reasons (e.g. it
  reads as more "alive"/animated, which fits the Liquid Glass motion language).

### Does the toolbar span full width, or start after the sidebar?

**Full width, spanning over both the sidebar and the content column.** This is
the single most important structural fact to get right, and it's well-documented:

- HIG "Toolbars" (macOS) states the toolbar sits at the top of the window,
  unified with the title bar, and spans the entire window width — it is not
  scoped to the content column.
- Visually in System Settings/Music/Photos/Finder: the sidebar's own top
  strip (above its list) typically holds just the sidebar-toggle button and
  blends into the same unified titlebar/toolbar strip — there is one continuous
  bar across the top of the window, not two separate bars (one for sidebar, one
  for content). The traffic-light buttons sit at the far left of this same
  unified strip, inset into the sidebar portion of it.
- **Implication for JellyRS's current layout** (a top "glass" bar that spans
  *the content region only*, not the sidebar): this is actually **not** the
  macOS pattern. A single glass toolbar strip that runs the *entire* window
  width (sidebar-left-edge to content-right-edge), with the sidebar's own list
  content starting below it, reads as much more native. Flagging this as a
  concrete, high-value fix: unify the top bar across the full window width
  rather than starting it after the sidebar.

### Where title/search sit

- HIG "Toolbars" + "Search fields": a window title (when present — many
  content-browsing apps like Music/Photos skip a literal text title and instead
  show the current section/playlist name) sits either centered in the unified
  titlebar/toolbar, or is implied by the sidebar selection; a search field is
  typically a toolbar item at the **trailing (right) edge**, often appearing as
  a magnifying-glass icon that expands into a field, or a persistent rounded
  search field at top-right of the content area (Finder, System Settings both
  do the latter: search lives at the top-right, roughly where content begins,
  not glued to the sidebar).
- **Synthesis**: JellyRS's current layout (search in the content-area top bar)
  is directionally right by Apple convention — search is a content-scoped
  toolbar item, not a sidebar item. Keep it on the content side of the unified
  bar, right-aligned or near-right, not centered (centered search bars are
  rarer in native macOS apps; centered is more of a "generic app" default to
  avoid).

### Standard toolbar height & content

- HIG doesn't publish one universal toolbar height (it varies slightly by
  content density — "regular" vs. "compact" size classes), but **observationally**
  macOS unified titlebar+toolbar strips run roughly **~52–64px** tall at default
  (non-compact) size when a toolbar row is present below the traffic lights —
  this is **my own estimate from observing shipping apps**, not an Apple-quoted
  constant. Toolbar items are icon-buttons (SF Symbols) with optional text
  labels (configurable per-app and per the user's "View → Toolbar" icon/text
  settings in AppKit apps — this is an actual macOS user preference, Appearance
  settings; not all apps expose it, but it is a real, user-facing system
  convention worth knowing about even if JellyRS doesn't replicate the
  preference pane).
- Typical toolbar content, left to right: sidebar toggle (leading) → back/forward
  navigation chevrons (when the app supports history, e.g. Finder, System
  Settings "<" ">" after you've navigated panes) → flexible space → item-specific
  actions → search (trailing). JellyRS's existing nav-chevrons + settings icon
  + search in the top bar maps onto this convention reasonably well already —
  the main gap is the full-width unification noted above, not the item set.

---

## 2. iPadOS equivalent (secondary priority, noted for future form factors)

- iPadOS's `NavigationSplitView` equivalent: in regular width (landscape /
  larger iPads), it shows the same sidebar+content split; in compact width
  (portrait / smaller iPads, or Slide Over), the sidebar **overlays** or is
  replaced by a **tab bar** at the bottom (iPadOS 18+ default for many
  first-party apps) or a slide-over sidebar triggered by an edge-swipe/button —
  documented in HIG "Navigation and search" and the WWDC session **"Elevate
  your tab and sidebar adaptivity in iPadOS"** (covers exactly this sidebar↔tab
  bar adaptive pattern).
- iPadOS sidebars commonly default to **icon+label rows at a fixed width when
  expanded**, and can collapse to an icon-only rail in regular width via a
  toolbar toggle — this is closer to what JellyRS's current icon-rail/expanded
  toggle resembles than the macOS pattern is. So: if JellyRS's collapse-to-icons
  behavior is kept deliberately (rather than switched to full macOS
  show/hide), frame it honestly in code comments/docs as "iPadOS-style
  adaptive sidebar, used because it suits a single-window desktop app with no
  multi-window/Slide-Over needs" rather than "macOS sidebar convention" — it
  isn't, quite.
- Given JellyRS's stated target is desktop (Windows) first, iPadOS patterns are
  lower priority — don't chase tab-bar-at-bottom or Slide-Over behavior unless
  a tablet/touch form factor is actually planned.

---

## 3. Window chrome: titlebar, traffic lights, vibrancy

### Full-size content view / titlebar blending with content

- **Documented**: this is a real, named AppKit concept —
  `NSWindow.titlebarAppearsTransparent` / "full size content view"
  (`NSWindowStyleMask.fullSizeContentView`), covered in Apple's AppKit docs and
  referenced in HIG's "Window" / "Toolbars" guidance as the technique behind
  the "unified toolbar" look: the content view extends up underneath the
  titlebar, the titlebar's background becomes transparent/matches the
  content's own material, and only the traffic lights + title text float on
  top. This is exactly the look System Settings, Music, Notes, Finder all use.
- **(a) Windows native equivalent**: Windows does have a real analog —
  **Mica/Acrylic backdrop materials + "extend content into title bar"**, used
  by UWP/WinUI3 apps and increasingly by first-party Windows 11 apps (Settings,
  File Explorer in recent builds) via `ExtendsContentIntoTitleBar` /
  `DesktopAcrylicController`/`MicaController`. So conceptually, "titlebar
  blends with content, isn't a flat solid strip" is achievable with first-class
  OS support on Windows 11 — but egui/eframe (via `winit`) does **not** expose
  these composition APIs; eframe's window chrome is either the standard OS
  titlebar or fully custom-drawn (`with_decorations(false)`), with no
  hook into DWM's Mica/Acrylic backdrop compositor from safe eframe APIs.
- **(b) Can it be approximated in egui without OS chrome access?**: **Yes, and
  this is the right move.** eframe supports fully undecorated windows
  (`ViewportBuilder::with_decorations(false)`) plus custom titlebar drag regions
  (`ctx.send_viewport_cmd(ViewportCommand::StartDrag)` on a draggable area).
  Combined with the project's own real Liquid Glass shader already rendering
  the top bar, you can draw a custom titlebar strip *using the same glass
  material* as the toolbar below it — which actually gets closer to the real
  "titlebar as part of the content's own material" effect than relying on
  Windows' flat native titlebar ever would. This is the approach to take:
  undecorated window + custom-drawn unified titlebar/toolbar strip in glass,
  not an attempt to coax DWM into doing it.

### Traffic-light buttons: inset/spacing conventions

- **Documented, approximately**: Apple's three traffic lights (close/minimize/
  zoom) are circular, roughly **12px diameter** each (HIG doesn't publish the
  exact pixel size as a hard rule for third-party apps to replicate — this is
  observational/common knowledge about the system-drawn control, not a
  HIG-quoted number), spaced with roughly **8px gaps**, inset from the window's
  top-left corner by a standardized margin (~13px left margin, vertically
  centered in the ~28px traffic-light "hit box" row) — this exact geometry is
  **not independently assignable by apps**; when `fullSizeContentView` is used,
  the system still draws the actual traffic lights at this fixed system
  position, apps only control what surrounds them.
- **(a) Windows native equivalent**: Windows has its own fixed system window
  controls (minimize/maximize-or-restore/close) at the **top-right**, not
  top-left, as three rectangular/glyph buttons, part of the standard Win32/
  WinUI titlebar, plus Windows 11's **Snap Layouts** flyout (hover the maximize
  button to pick a tiling layout) which has no macOS equivalent at all (macOS's
  green "zoom" button does something conceptually adjacent via a hold-menu in
  recent macOS versions, but it's a different, less central feature).
- **(b)/(c) Should fake traffic lights be drawn?** **Drop this one — don't fake
  macOS traffic lights on a Windows app.** Reasoning (synthesis, but a strong
  recommendation): traffic lights are a top-left, red/yellow/green,
  circular-glyph idiom that every Windows user will immediately read as "this
  app is pretending to be a Mac app" rather than "this is a well-crafted native
  app" — it's the single fastest way to undermine the stated goal ("feels like
  a well-crafted native app," not "pixel-identical to macOS"). Windows users
  expect window controls top-right, rectangular, and — critically — **Snap
  Layouts support**, which real traffic lights can't provide anyway. If JellyRS
  goes undecorated/custom-drawn for the sake of titlebar-glass-blending (which
  is worth doing, see above), draw **Windows-idiomatic** custom window
  controls instead: minimize/maximize/close glyphs at top-right, ideally still
  wired to Snap Layouts (eframe/winit expose this indirectly through standard
  `ViewportCommand::Minimize`/`Maximize`/`Close`, and Windows 11 Snap Layouts
  can still trigger on hover of a custom maximize button if the app sets the
  correct `WM_NCHITTEST` region — this is a real, documented Windows 11
  behavior for custom-titlebar apps, e.g. covered in Microsoft's own "Title bar
  customization" WinUI3/Win32 docs — worth doing if/when JellyRS goes fully
  undecorated, flagged here as a forward-looking task, not yet implemented).

### Sidebar vs. content background differ ("vibrancy")

- **Documented**: HIG "Materials" and "Vibrancy" pages, and the `NSVisualEffectView`
  API (material: `.sidebar`, `.headerView`, `.windowBackground`, etc.) are the
  real mechanism: macOS sidebars render as a distinct, usually slightly more
  translucent/vibrant material than the content area, which is typically a flat
  or less-translucent background so text/content stays legible. This is the
  *entire point* of macOS's layered-materials model — sidebar reads as "chrome,"
  content reads as "canvas."
- **(b) Approximable in egui**: yes, directly — this is exactly what the
  project's own Liquid Glass material is for. Render the sidebar panel with the
  glass material (a translucent/vibrant surface showing blurred content
  bleed-through), and keep the main content area as a comparatively flat,
  opaque-ish background (or a much subtler, less saturated glass treatment) so
  the content/chrome distinction reads clearly. This is squarely in scope for
  `widgets/glass.rs`'s existing `Regular`/`Clear` presets — `Regular` for
  sidebar/toolbar chrome, a flatter background for content, rather than glass
  everywhere (glass-everywhere reads as "overdone," not native — genuine Apple
  apps use vibrancy sparingly, confined to chrome layers).

---

## 4. Summary table — what to keep, adapt, or drop

| Convention | Apple source | Windows native equivalent? | Egui-approximable? | Verdict for JellyRS |
|---|---|---|---|---|
| Sidebar + content split view | HIG "Split views"; WWDC "Build a great Mac app" | No OS-level split-view chrome, but conceptually familiar (Explorer, VS Code, Settings all use it) | Yes — already built | **Keep**, it's genuinely cross-platform-legible |
| Toolbar spans full window width (over sidebar + content) | HIG "Toolbars" | Windows titlebars already span full width | Yes | **Fix** — current content-only-width top bar should become full-width |
| Sidebar collapses to icon rail that springs open | Not a standard macOS behavior (macOS sidebars show/hide fully); closer to iPadOS adaptive sidebar | No direct equivalent either way | Yes — already built | **Keep deliberately**, but document it as an iPad-inspired adaptation, not "the macOS way" |
| Search at top-right of content, not centered | HIG "Search fields" + observed apps | Standard Windows search placement varies; top-right-of-content reads fine | Yes — already built | **Keep** |
| Titlebar transparent / blended with content ("full-size content view") | AppKit `fullSizeContentView` / HIG "Toolbars" | Mica/Acrylic exist at OS level but not exposed through eframe | Yes, via undecorated window + custom glass-drawn titlebar strip | **Adapt** — draw it ourselves with the glass material; don't rely on DWM |
| Traffic-light buttons (red/yellow/green, top-left, circular) | System-drawn, fixed geometry, not app-assignable | No equivalent; Windows controls are top-right, rectangular, + Snap Layouts | Could be faked visually, but shouldn't be | **Drop** — draw Windows-idiomatic minimize/maximize/close at top-right instead, ideally Snap-Layouts-aware |
| Sidebar vibrancy vs. flatter content background | HIG "Materials"/"Vibrancy"; `NSVisualEffectView` | No OS vibrancy API exposed to egui | Yes — exactly what the glass material is for | **Keep/build** — glass for sidebar+toolbar chrome, flatter treatment for content |
| iPadOS sidebar↔tab-bar adaptivity | HIG "Navigation and search"; WWDC "Elevate your tab and sidebar adaptivity in iPadOS" | N/A (desktop target) | N/A | **Defer** — only relevant if/when a touch/tablet form factor is actually planned |

---

## 5. Concrete, actionable takeaways for the shell rebuild

1. **Unify the top bar across the full window width**, spanning over the
   sidebar's top edge too, rather than starting after it — this is the biggest
   structural fix versus genuine macOS toolbar behavior (§1).
2. **Go undecorated and custom-draw the titlebar+toolbar as one continuous glass
   surface** (`ViewportBuilder::with_decorations(false)` + a draggable region),
   rather than trying to get Windows' native titlebar to look "Apple-blended"
   — it can't, egui has no hook into Mica/Acrylic (§3).
3. **Do not draw fake traffic lights.** Draw Windows-idiomatic window controls
   (minimize/maximize/close, top-right), and if effort allows later, wire
   `WM_NCHITTEST` so Snap Layouts still works on hover — that's the genuinely
   "well-crafted native Windows app" move, not a cosmetic copy of macOS (§3).
4. **Keep the icon-rail/expand sidebar behavior**, but think of it as
   iPad-adaptive-sidebar-inspired rather than "the macOS pattern" in any future
   docs/comments, so nobody later "corrects" it toward full show/hide thinking
   that's more authentic — both are legitimate, just different lineages (§1, §2).
5. **Reserve the glass material for chrome layers** (sidebar, unified
   titlebar/toolbar) and keep the content area comparatively flat — vibrancy
   that's everywhere reads as "trying too hard," not native (§3).
6. Toolbar item order convention worth matching: sidebar-toggle (leading) →
   back/forward chevrons → flexible space → page-specific actions → search
   (trailing). JellyRS's existing chevrons+search+settings-icon already follow
   this shape reasonably well; just confirm left-to-right ordering matches once
   the bar goes full-width (§1).
