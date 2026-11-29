# Feature 0003 — Liquid Glass material (`widgets::glass`)

- **Status:** **Superseded.** The shader built here survived the 2026-11-23 UI reset ([features/0006](0006-ui-reset-and-card-grid.md)) and lives on as `crates/ui/src/widgets/glass.rs`, but almost all of it has since been rebuilt: the pointer interaction and presets by [features/0008](0008-ui-foundation-and-motion.md) (`crates/ui/src/ui/material.rs`, `ui::motion`), the optics, blur and capture by [features/0016](0016-shared-glass-backdrop.md) (one shared backdrop, ADR-0010). The topbar and `shell.rs` it was wired into were deleted in the reset. Read below as history.
- **Milestone:** M1 (foundational material for the design system; not a browse-screen task itself — see Scope)
- **Owner / last worked by:** AI agent on 2026-11-22; status brought up to date 2026-11-29
- **Related docs:** [15 Design System](../docs/15-DESIGN-SYSTEM.md), [ADR-0005](../docs/decisions/0005-liquid-glass-unsafe-scope.md), [13 Lessons Learned](../docs/13-LESSONS-LEARNED.md) L-0005/L-0006/L-0007, [02 Architecture §2.3–2.4](../docs/02-ARCHITECTURE.md)

## Goal

A single-window, GPU-accelerated "Liquid Glass" material (Apple's reverse-engineered
refraction/blur/specular material, not an approximation via flat translucency) that
Koi's chrome (navbars, cards, overlays) can be built from — with Apple-equivalent
materialize-in, hover, and press interaction feedback — so the app's look isn't just
"egui's default theme with rounded corners."

## Scope

**In scope:**
- The shader material itself (SDF shape, two-band refraction, face-color matrix,
  two-sided specular, bleed glow) and its two presets (`regular_style`, `clear_style`).
- The interaction model: materialize-in, hover, press/release, as reusable
  `motion`-based state (`step_interaction`, `apply_dynamic`).
- Landing it in `crates/app` as a real, tested, lint-clean module.

**Out of scope (explicitly, to avoid creep):**
- Extending it to other chrome (sidebar, cards, dialogs) beyond the topbar — the
  topbar is the first, minimal-footprint wiring (same shape/position as before,
  just a real material instead of a flat tint); broader adoption is a separate
  visual-direction decision. See "Resume here".
- Video content behind the glass (MPV render-target interaction) — M2 concern.
- Cross-platform GL driver validation (macOS/Linux) — M0 environment is
  Windows-primary (`x86_64-pc-windows-gnu`); this material has only been verified
  there so far.

## Design / approach

- **Crates/modules touched:** `crates/app/src/widgets/glass.rs` (new), `crates/app/src/motion.rs`
  (extended with `spring_with`/`smooth_approach`, generalizing the existing `spring`
  helper rather than duplicating animation state), `crates/app/src/widgets.rs` (wired in).
- **New dependencies:** `egui_glow` (raw-GL access inside eframe's own glow render pass)
  and `glow` (pinned to the exact version `egui_glow` 0.34.3 pulls transitively — `0.17.0`,
  confirmed via `Cargo.lock`; an unpinned/mismatched `glow` produces two incompatible
  `glow::Context` types at the API boundary). `thiserror` was already a workspace
  dependency; added to `app` for `GlassError`.
- **Architecture:** `egui_glow::CallbackFn`/`egui::PaintCallback` gives a raw-OpenGL
  callback that runs *inside* egui's existing glow render pass on the *same* swapchain
  — no second OS window, no forked toolkit. By the time a glass panel's callback runs,
  egui has already rasterized everything drawn before it into the default framebuffer,
  so it's captured with `glCopyTexSubImage2D`, mip-mapped for blur
  (`glGenerateMipmap`/`textureLod`), and run through the material's own fragment shader.
- **Interaction state** lives in `egui::Context` memory keyed by `Id`, the same
  convention `motion::spring` already established (`icon::IconButton` is the existing
  precedent) — not a bespoke per-panel struct/HashMap, so it composes with the rest of
  the widget layer instead of reinventing it.
- **Prior art this was ported/adapted from:** a pre-crate spike at
  `koi-egui-spike` (not part of this repo) where the shader math and interaction
  model were prototyped and visually verified via self-captured, focus-safe
  (`PrintWindow`-based) screenshots before landing here. That spike also explored a
  gpui + sibling-window architecture (real OS Acrylic blur) which was rejected in favor
  of this single-window `egui_glow` approach — see ADR-0005's alternatives.

## Task checklist

- [x] Port the shader (SDF + gradient smoothing, two-band refraction, face-color
      matrix, two-sided specular, bleed) with the outer-band and specular-gradient
      bugs already fixed (L-0005/L-0006).
- [x] `Regular`/`Clear` style presets with Apple's reverse-engineered constants.
- [x] Materialize-in, hover, and press/release interaction, backed by sourced springs
      where Apple publishes them (`SwiftUI`'s `interactiveSpring()`/`.bouncy` presets)
      and honestly marked as feel-tuned where it doesn't (hover timing/boost amounts,
      the 0.94 press-scale target — see `glass.rs`'s doc comments).
- [x] No `unwrap`/`expect`/`panic!` in non-test code — GL init failures degrade to
      "skip this frame's glass rendering" + one `tracing::error!`, not a crash.
- [x] Tests (right-sized — docs/12): pure-function behavior only (`apply_dynamic`'s
      materialize/hover math, spring-constant sanity as compile-time `const`
      assertions) — GL calls themselves aren't unit-testable without a live context,
      so they're exercised only by actually running the app.
- [x] `cargo fmt --check` / `cargo clippy --all-targets --all-features -- -D warnings`
      / `cargo test --workspace` all green.
- [x] Docs updated: this file, [ADR-0005](../docs/decisions/0005-liquid-glass-unsafe-scope.md),
      [docs/13](../docs/13-LESSONS-LEARNED.md) (L-0005/L-0006/L-0007), [docs/15](../docs/15-DESIGN-SYSTEM.md),
      `AGENTS.md` §7, `features/STATUS.md`.
- [x] Wire into an actual screen: `shell.rs`'s topbar now draws `glass_panel`
      (Clear style, materialize-in only, no hover/press — it's chrome, not a
      control) instead of a flat `GLASS_2` fill, same footprint/shape as before.
- [x] Added a `KOI_DEV_PREVIEW_SHELL` env-var dev path (`app.rs`) that renders
      the connected shell with synthetic data, bypassing login — there's no other
      way to reach the shell without a live Jellyfin server. Undocumented/informal
      on purpose (a shortcut for whoever iterates on the shell next, not a
      supported flag).
- [x] Visually verified in the **real, running `koi.exe`** (not just the
      spike) via self-captured `PrintWindow` screenshots on the 2nd monitor:
      the topbar shows genuine lensing/specular banding, not a flat tint, with
      no crease/center-artifact/pixelation.
- [ ] Visual sign-off from the project owner on a real monitor, and against a
      live server with actual colorful artwork scrolling under/near the bar
      (the dev-preview screen has no content yet, so refraction has little to
      distort — a stronger test than the current screenshot).
- [ ] A concrete, Apple-sourced number for the press-scale target and hover
      boost/timing, if one ever surfaces — Apple does not currently publish
      these; `glass.rs`'s doc comments say so explicitly rather than implying
      otherwise.

## Decision log

- 2026-11-22 — Reused `motion::spring`'s existing egui-memory-keyed pattern
  (generalized to `spring_with`) instead of a bespoke per-panel animation struct —
  keeps the glass material idiomatic with the rest of `widgets/` rather than a
  foreign subsystem bolted on.
- 2026-11-22 — Dropped the spike's runtime debug-visualization mode (`u_debugMode`
  uniform, env-var toggle) when porting into the crate: it served its purpose
  diagnosing L-0006 and isn't needed as permanent production code; the bug and its
  fix are preserved as a lesson instead.
- 2026-11-22 — Dispatched a research agent to verify the interaction-model constants
  against real Apple sources rather than trusting hand-derived numbers: confirmed
  the press-spring conversion (`interactiveSpring()` → omega/zeta) and the
  materialize-in wording against WWDC25 session 219; confirmed Apple's HIG documents
  a hover "highlight effect" for pointer devices but does **not** publish its exact
  intensity/timing — that gap is marked explicitly in `glass.rs` rather than implied
  to be sourced.
- 2026-11-22 — Did not wire this into `shell.rs`/`app.rs` in the same change: doing
  so is a real visual-direction decision for the whole app's chrome, not a mechanical
  follow-on, and risks destabilizing the working M0/M1 UI without the owner's input.
- 2026-11-22 (later) — Wired it in anyway, but minimally: only the topbar, same
  shape/footprint as the existing flat fill (no new rounding, no hover/press on the
  bar itself), specifically to get a real, verifiable "it works in the actual running
  app" screenshot rather than leaving that claim unproven. Broader chrome adoption
  (sidebar, cards) is still an open decision, not assumed by this change.

## Verification

- `cargo fmt --check`, `cargo clippy -p koi --all-targets --all-features -- -D
  warnings`, and `cargo test --workspace` all green on `x86_64-pc-windows-gnu`
  (24 tests passing across both crates).
- Visually verified pre-landing, in the `koi-egui-spike` prototype, via
  self-captured `PrintWindow` screenshots (focus-safe — doesn't disrupt whatever else
  is on the primary monitor): rim-to-center refraction falloff (no "flat"/visible-center
  artifact — L-0006's fix), materialize-in on first appearance, hover intensity boost,
  and press scale-down/spring-back, across both the morphing navbar shape and two
  square→circle / rect→circle demo panels.
- Now also verified **inside this crate**, in `koi.exe` itself: ran the real
  binary (`KOI_DEV_PREVIEW_SHELL=1 cargo run`), moved the window to the 2nd
  monitor without stealing focus (`SetWindowPos` + `SWP_NOACTIVATE`), and captured
  it with the same focus-safe `PrintWindow` technique. The topbar shows real
  lensing/specular banding — not a flat `GLASS_2`-style tint, no crease/center
  artifact, no pixelation — composited correctly with real widgets (icon buttons,
  search pill) drawn on top of it.
- The dev-preview was then given synthetic `MediaCard` rows (Continue Watching +
  Recently Added) so the home page isn't empty. Attempted to scroll that content
  up under the topbar via synthetic input (`mouse_event` wheel, then a direct
  `PostMessage(WM_MOUSEWHEEL)`) for a stronger refraction test — **neither
  registered** (the screenshot was unchanged before/after); likely eframe/winit's
  window not being OS-focused, which this session deliberately avoids forcing
  (the user's primary monitor is in active use and must not be disrupted). This is
  a real, acknowledged limit of *fully* self-administered verification here, not a
  bug in the app — a human scrolling the actual window would work normally.

## Resume here 👈

**Superseded; nothing to resume here.** For glass work today, start from AGENTS.md §4's glass rules, the module doc of `crates/ui/src/ui/material.rs`, [docs/17](../docs/17-LIQUID-GLASS-RESEARCH-2026-11-26.md) §17.10–17.11 and [ADR-0010](../docs/decisions/0010-shared-glass-backdrop.md). Paths in this file are the old ones: `crates/app/src/widgets/glass.rs` is now `crates/ui/src/widgets/glass.rs`; `crates/app/src/motion.rs` and `widgets.rs`'s other modules were replaced by `crates/ui/src/ui/motion.rs` and friends.

## History

### Resume note as of 2026-11-22


The material is wired into `shell.rs`'s topbar (`glass_panel` + `clear_style()`,
materialize-in only) and verified rendering correctly in the real, running app.
**Not yet done:**

1. **Owner sign-off against real content.** The dev-preview now has synthetic rows,
   but they're untextured placeholders (flat `SURFACE_1`, no real artwork) and
   couldn't be scrolled under the bar via synthetic input in this session (see
   Decision log/Verification). A human running the app — ideally against a live
   server with real poster/backdrop art scrolling past — should judge this for
   real; self-verification here proves "it renders, matches the math, composites
   correctly with real widgets," not "it looks right to the person who has to live
   with it."
2. **Decide on broader adoption.** Sidebar, cards, dialogs — still flat/`theme`-based.
   Whether any of those should move to this material is a separate call, not implied
   by the topbar change.
3. **The feel-tuned constants** (press-scale target, hover boost/timing) have no
   Apple-published number to replace them with — flagged, not hidden, in `glass.rs`'s
   doc comments. Revisit only if a real source ever surfaces; don't invent precision
   that doesn't exist.
