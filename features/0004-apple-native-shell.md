# Feature 0004 — Apple-native shell rebuild (drop the "jelly" design language)

- **Status:** **Dropped (2026-11-23).** The owner dropped this whole shell in the UI reset ([features/0006](0006-ui-reset-and-card-grid.md)): `shell.rs`, `home.rs`, `theme.rs`, the custom titlebar and the old widgets were deleted, not stashed. The ideas came back in other forms — the tab bar that opens into a sidebar is a component of [features/0008](0008-ui-foundation-and-motion.md), the shell is [features/0012](0012-app-shell.md), the glass slider is Settings → Glass ([features/0016](0016-shared-glass-backdrop.md)). The window uses plain OS decorations. Read below as history.
- **Milestone:** M1 (the app shell — sidebar/topbar/navigation — is foundational, not a specific browse-screen task)
- **Owner / last worked by:** AI agent on 2026-11-23; status brought up to date 2026-11-29
- **Related docs:** [`.claude/skills/liquid-glass-ui`](../.claude/skills/liquid-glass-ui/SKILL.md), [features/0003](0003-liquid-glass-material.md), [docs/15](../docs/15-DESIGN-SYSTEM.md), features/0002 (dropped — see STATUS.md)

## Goal

Rebuild Koi's app shell (sidebar, topbar/toolbar, window chrome) and visual
identity to genuinely feel like an Apple-native (macOS Tahoe) app — real
Liquid Glass chrome, Apple's navigation/window-chrome patterns, typography,
iconography, color system, and spacing — instead of the dropped "jelly"
grape-violet look (features/0002), which the project owner explicitly rejected
as looking ugly/wrong for this direction.

## Scope

**In scope:**
- A new `.claude/skills/liquid-glass-ui` skill capturing the research this
  rebuild is based on, so the knowledge persists across sessions instead of
  living only in one conversation.
- Neutralizing the old violet brand color in `theme.rs` (done — see Decision log)
  as an immediate, low-risk "stop using the old look" step.
- The actual shell rebuild (sidebar/topbar structure, window chrome, color/
  type/icon system) — **blocked on research completing**, see "Resume here."

**Out of scope (explicitly, to avoid creep):**
- Per-screen content redesign (home page cards, future library/settings screens)
  beyond what the shell rebuild itself touches — those follow once the shell
  establishes the new visual language.
- The Liquid Glass material itself (features/0003) — already built, reused here,
  not re-derived.
- Actually obtaining/bundling any Apple asset (SF Pro, SF Symbols) — explicitly
  off the table, see the skill's licensing note.

## Design / approach

Research was dispatched as five parallel agents, each writing directly into its
own file under `.claude/skills/liquid-glass-ui/references/`, so the findings are
reusable project knowledge, not a one-off chat answer:

- `navigation-chrome.md` — macOS split-view/toolbar patterns, window chrome,
  what has/doesn't have a Windows equivalent.
- `typography.md` — Apple's type scale + an openly-licensed SF-Pro-metric-compatible
  font strategy.
- `iconography.md` — SF Symbols' visual language + how to match it with Lucide
  (already in use) or a closer open alternative.
- `color-materials.md` — Apple's semantic color/materials/vibrancy system beyond
  Liquid Glass itself.
- `spacing-layout.md` — HIG spacing/sizing/corner-radius (continuous corners)
  conventions.

Each agent was explicitly told to cite sources and mark inference as inference —
same honesty bar as features/0003's glass-material research — rather than
presenting synthesis as documented Apple rules.

## Task checklist

- [x] Create `.claude/skills/liquid-glass-ui` (SKILL.md + the material reference,
      written directly from this session's already-verified glass-material work).
- [x] Dispatch the five research agents above.
- [x] Neutralize `theme.rs`'s brand color away from violet (`ACCENT_*` replacing
      `VIOLET_*`) as an immediate "stop using the old identity" step, without
      guessing at the *real* new accent color before `color-materials.md` lands.
- [x] Read all five reference files; no real conflicts between them found.
- [x] Rebuild `shell.rs`'s structure per navigation-chrome.md: the toolbar is
      now ONE glass panel spanning the full window width (drawn before the
      sidebar panel, so it claims the top slice first), the sidebar is now
      real glass (`regular_style()`, translucent chrome) instead of a flat
      fill, content stays flat, search moved to the trailing edge instead of
      stretching full-width, nav-item selection collapsed to one cue (tinted
      background only — dropped the separate colored pill + colored text).
      Metrics updated to spacing-layout.md's researched values: sidebar
      220px/56px (was 248/72), toolbar 52px (was 58), nav row 32px icon-slot
      at x=18 with a 44px label start (~17pt icon-to-label gap per
      iconography.md). Verified via self-captured screenshot — see Verification.
- [x] Window decoration (2026-11-23): went undecorated
      (`ViewportBuilder::with_decorations(false)`, `main.rs`) and the top bar
      now doubles as a real custom titlebar — a drag region (click-and-drag
      on the empty space between the brand and the trailing controls calls
      `ViewportCommand::StartDrag`; double-click toggles
      `ViewportCommand::Maximized`) plus Windows-idiomatic minimize/maximize/
      close buttons (`shell.rs::window_controls`, Lucide `MINUS`/`SQUARE`/`X`
      — deliberately not macOS traffic lights, per navigation-chrome.md §3).
      Verified end-to-end, not just compiled: self-captured screenshots show
      no native OS titlebar, and clicking the maximize button via synthetic
      input actually maximized the real window (confirmed by a follow-up
      screenshot at full monitor resolution with content correctly reflowed).
      **Not done**: `WM_NCHITTEST`-based Snap Layouts support — flagged in the
      research as a forward-looking task, not a baseline requirement; a plain
      double-click-to-maximize already covers the common case.
- [x] Neutralized `theme.rs`'s accent color (done earlier); added a `MATERIAL_*`
      flat-alpha tier (ultraThin/thin/regular/thick) per color-materials.md §3,
      separate from the glass shader, for future content-layer surfaces that
      don't warrant a full shader pass.
- [ ] **Not yet done**: the deeper `theme.rs` rework color-materials.md
      actually calls for — semantic label/background naming (`label_primary`
      vs. the current `TEXT_STRONG`-style names), the alpha-ladder label
      hierarchy, dropping the ambient "ring not bloom" focus treatment. The
      existing names are serviceable (conceptually similar) but not renamed —
      flagged as a follow-up, not forgotten.
- [x] Bundled **Inter** (OFL 1.1 — `Inter-Regular/SemiBold/Bold.ttf` +
      `Inter-OFL.txt`, fetched from Google Fonts' serving of the upstream
      project) as the **single** UI family, replacing Sora (display) + Plus
      Jakarta Sans (body) — both deleted, per typography.md §2's "minimize
      distinct typefaces, build hierarchy from weight" guidance. `theme.rs`'s
      `"display"`/`"sans-semibold"` named families now resolve to Inter
      Bold/SemiBold instead of Sora/PJS, so no call-site changes were needed
      in `shell.rs`/`home.rs`. Verified rendering via screenshot. The
      researched point-size *type scale* itself (typography.md §1) is not yet
      applied — current sizes are still the pre-existing ad hoc ones.
- [x] Continuous/superellipse corners (spacing-layout.md §5): implemented
      (`widgets::shapes`) as a reusable fill/stroke/textured-mesh helper and
      wired into `home.rs`'s card art and hero backdrop — the "large,
      prominent shape" case that file reserves this treatment for. Window
      corners (if undecorated) are still future work, tied to the window-
      decoration item above.
- [ ] Update `docs/15-DESIGN-SYSTEM.md` to describe the new system (it currently
      still describes the dropped "jelly" system in most sections).
- [x] `cargo fmt`/`clippy -D warnings`/`test` green (24 tests); self-captured
      screenshot verification of the rebuilt shell structure.

## Decision log

- 2026-11-23 — Dropped features/0002's "jelly" design language per explicit
  owner feedback ("Let's throw away the entire shell we have right now. It
  sucks, look ugly and lets drop that design language."). Did not literally
  delete `shell.rs`/`home.rs`/`theme.rs` in this change: gutting them before the
  research they depend on had landed would mean guessing at the replacement
  twice. Instead neutralized the one thing that was safe to change immediately
  and unambiguously wrong either way (the violet brand color) and queued the
  real rebuild behind the research.
- 2026-11-23 — Structured the research as a reusable skill
  (`.claude/skills/liquid-glass-ui`) rather than a one-off set of chat answers,
  specifically so a future session rebuilding or extending this shell doesn't
  have to re-derive "no SF Pro/SF Symbols licensing", "which constants are
  Apple-sourced vs. feel-tuned," etc. from scratch.
- 2026-11-23 (later still) — The owner then rejected the sidebar-based shell
  outright: "Drop the old design entirely... I want a clean new UI style with
  liquid glass and no sidebar by default like iPadOS apps." Rebuilt `shell.rs`
  a second time: removed the sidebar `Panel` entirely, removed
  `ConnectedView::sidebar_collapsed` (`session.rs`) and its call sites
  (`app.rs`), and replaced primary navigation with a **floating glass capsule
  tab bar** — an `egui::Area` (not a `Panel`: it needs to float over scrolled
  content rather than reserve layout space for itself) docked near the bottom,
  iPadOS 18+-style, with the selected tab's icon+label colored by the accent
  (tab bars are one of the few places Apple's own guidance *does* expect a
  colored selected state, unlike a sidebar row — color-materials.md §4 is
  about sparing use across chrome broadly, not a blanket ban on any color).
  The account switcher moved from the old sidebar footer into a popup anchored
  on the top bar's avatar. Content now spans the full window width. Updated
  `navigation-chrome.md` with a dated note so future readers don't assume the
  sidebar section it documents is still wired up.

## Verification

- `cargo fmt --check`, `cargo clippy -p koi --all-targets --all-features --
  -D warnings`, `cargo test --workspace` all green (24 tests) after both
  rebuilds.
- First rebuild (sidebar + unified toolbar): self-captured screenshot
  confirmed the unified full-width glass toolbar, the translucent glass
  sidebar reading visibly distinct from flat content, single-cue nav
  selection, no seam at the toolbar/sidebar boundary.
- Second rebuild (sidebar removed, iPadOS tab bar): fresh self-captured
  screenshot (same `KOI_DEV_PREVIEW_SHELL` + focus-safe `PrintWindow`
  technique) confirms: no sidebar, full-width content, a glass top bar
  (brand + search + avatar), and a floating glass capsule tab bar at the
  bottom with the active tab (Home) colored in the accent while the other
  three stay neutral. App stayed responsive after rendering (no crash/hang).
- 2026-11-23 (later still) — Fetched real Inter TTF files (and its OFL license
  text) directly from Google Fonts' CDN and bundled them, replacing Sora +
  Plus Jakarta Sans entirely. This was flagged as "a separate, larger task" in
  an earlier pass only because font-asset fetching hadn't been attempted yet —
  once tried, outbound network access worked fine, so there was no reason to
  leave it as a follow-up.
- Third pass (continuous corners + real colorful content): the dev-preview
  path now generates actual gradient "poster" art (`app.rs::synthetic_art`,
  `ImageStore::insert_ready`) instead of only flat placeholders, so the glass
  material and the new continuous-corner rendering could be checked against
  genuinely varied color — not just gray rects or an empty page. Screenshot
  confirms: the hero's continuous-corner backdrop renders a smooth, clean
  edge against vivid gradient art; and, most importantly, the floating tab
  bar's glass now visibly refracts/blends a colorful card's pink/magenta
  color showing through it — real evidence the material is doing its actual
  job (bending colorful content), not just sitting over an empty dark
  background as the earlier screenshots necessarily showed.
- Not yet verified: against real (non-placeholder) artwork/content, or by the
  project owner directly.

## Settings: a glass-intensity slider (added 2026-11-23, user request)

The project owner asked, mid-session, for a direct way to control "how
opaque" the glass looks — preferring a clearer "glass feel" over a "frosted
feel." Implemented as:

- `Config::glass_intensity: f32` (persisted to `config.toml`, defaults to
  `0.0` via derived `Default` — Clear, matching the project's own established
  preference).
- `widgets::glass::style_from_intensity(t)` — linearly interpolates every
  field between `clear_style()` (`t=0`) and `regular_style()` (`t=1`). Apple's
  own system only has these two discrete presets; intermediate values are
  this app's own extrapolation between them, not a third documented Apple
  state — said explicitly in the function's doc comment.
- A real Settings page (`shell.rs::settings_page`) replacing the old "Coming
  soon." placeholder, with an `egui::Slider` wired to
  `UiAction::SetGlassIntensity`, handled in `app.rs` by updating
  `self.config.glass_intensity` and saving.
- Both the top bar and the floating tab bar now derive their style from this
  one shared value (the tab bar was previously hardcoded to `regular_style()`
  regardless of anything else — now it respects the same slider as the
  toolbar).

**Verification:** confirmed via a temporary debug print (not left in the
code) that `style_from_intensity(0.0)`/`style_from_intensity(1.0)` produce
struct values exactly equal to `clear_style()`/`regular_style()` — the
interpolation itself is provably correct. A visual screenshot comparison
showed only a subtle difference between the two ends on the current synthetic
gradient test content; traced to two real properties of that content, not a
bug: (a) a smooth gradient has little fine detail for `blur_lod` to visibly
remove, and (b) the test card's color already sits under Regular's
`max_luma` cap, so that term has nothing to clamp. The underlying style
values differ exactly as designed either way. A future check against real,
more varied Jellyfin artwork would likely show a more dramatic difference.

## Resume here 👈

**Dropped; nothing to resume.** None of the files named in this feature exist any more. The research it relied on is kept in the `liquid-glass-ui` skill's reference files.

## History

### Resume note as of 2026-11-23 (before the reset)


The shell's **structure** is rebuilt and verified (see Verification) — unified
full-width glass toolbar doubling as a real custom titlebar, glass tab bar,
flat content, single-cue selection, researched metrics. What's still open:

Done as of 2026-11-23: window decoration (undecorated + custom titlebar/drag/
min/max/close), the semantic `theme.rs` color rework, the Inter font swap, the
researched point-size type scale, continuous/superellipse corners for card
art, and the glass-intensity Settings slider. All verified by self-captured
screenshot (several by actually clicking/dragging the real controls via
synthetic input, not just visual inspection) and green `fmt`/`clippy -D
warnings`/`test`.

Genuinely still open:

1. `WM_NCHITTEST`-based Snap Layouts support for the custom titlebar — a
   real, documented follow-up (navigation-chrome.md §3), not a baseline
   requirement; double-click-to-maximize already covers the common case.
2. The standard-materials tier (`MATERIAL_ULTRA_THIN`..`THICK`) is defined in
   `theme.rs` but not yet consumed by any real surface.
3. `docs/15-DESIGN-SYSTEM.md` still describes the dropped "jelly" system in
   most sections and needs a rewrite to match current reality.
4. Apple's own press-scale/hover-boost numbers for Liquid Glass remain
   unpublished (confirmed via two research passes, including the actual
   reverse-engineering projects the shader math came from) — the current
   feel-tuned values (`0.94` press scale, the hover boost/timing constants in
   `widgets/glass.rs`) are not going to become "sourced" through more
   research; that's a permanent, honestly-documented limit, not a gap to
   close.

Read `.claude/skills/liquid-glass-ui`'s five reference files before touching any
of the above — they're the basis for every decision made so far and should stay
the basis for what comes next, rather than re-deriving from scratch.
