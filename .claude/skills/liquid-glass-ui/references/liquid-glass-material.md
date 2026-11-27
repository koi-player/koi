# Liquid Glass material — shader math, constants, interaction model

Implemented in `crates/app/src/widgets/glass.rs` (ADR-0005, features/0003). This
file is the "why" and "what's sourced vs. not" behind that code — read the code
itself for the actual current implementation; this won't be kept byte-for-byte in
sync with it forever.

> **Corrected 2026-11-27 — read [docs/17](../../../../docs/17-LIQUID-GLASS-RESEARCH-2026-11-26.md) first.** Parts of this file are out of date:
> - **The numbers are ours, not Apple's.** The structure (distance field, bend along the edge, face colour adjustment, two highlights, bleed) follows what was read out of Apple's system; the constants below called "reverse-engineered" (`MaxLuma`, the highlight clamp, the min-side/200pt scaling, the face values, the Clear column) appear in no source (docs/17 §17.5).
> - **Steps 2, 3, 4 and 6 of the pipeline were replaced** (docs/17 §17.10): the edge's exact direction is used for both the bend and the highlight (no smoothed gradient, no separate radial one); there is one refraction band (the outer one never ran); colours part at the edge on every pane, blue bent furthest (`tokens::liquid::DISPERSION`); frost is nine weighted reads, not one mip read.
> - The exact direction is safe only because the band is never wider than the corner radius. Keep that limit if you touch the profile (docs/13 L-0005).
> - **"What it actually is" below describes per-panel capture, which is gone** (ADR-0010, docs/17 §17.11): all glass reads one window-sized picture of the frame (`widgets/glass/backdrop.rs`), copied into once per group of panels that have nothing drawn under them in between (`widgets/glass/plan.rs`), with blur levels drawn by a dual-filter downsample rather than `glGenerateMipmap`. The chrome's darkening and the edge hairline are in the shader. Never read that picture outside the area copied for the panel.

## What it actually is

A real-time GPU material rendered via `egui_glow::CallbackFn` — a raw-OpenGL
callback that runs *inside* egui's own glow render pass, on the same swapchain as
the rest of the UI (no second window, no forked toolkit). By the time a glass
panel's callback runs, egui has already rasterized everything drawn before it into
the default framebuffer, so it's captured with `glCopyTexSubImage2D`, mip-mapped
for blur (`glGenerateMipmap` + `textureLod`), and run through a fragment shader
reproducing Apple's reverse-engineered Liquid Glass material. This is a genuine
reimplementation of the technique (refraction, blur-via-mip, specular, bleed), not
a flat translucent tint with a blur filter slapped on.

## Shader pipeline (in order)

1. **Shape SDF**: `sdRoundedBox(p, halfSize, cornerRadius)` — signed distance to a
   rounded rectangle.
2. **Smoothed gradient**: NOT the exact analytic SDF gradient. Apple's own
   documented parameter is "smoothness: 8" — a finite-difference step scaled to
   the shape's own size. The *exact* gradient has a genuine discontinuity along a
   rounded box's medial axis (both diagonals for a square, the exact center for a
   circle); a finite-difference step averages over that transition instead of
   reporting it exactly. This is the real technique, not a workaround — see "Bugs
   found" below for what happens if you use the exact gradient instead.
3. **Two-band refraction profile**: `quarterCircleProfile(t) = 1 - sqrt(t*(2-t))`
   — Apple's actual curve (not an arbitrary ease). An **inner band** bends inward
   near the rim, fading to ~0 toward the shape's center; an **outer band**, with
   the *opposite* sign, is active just outside the rim (this is what produces the
   bright "corner hook" highlight real Liquid Glass has — a single inner-only band
   can't reproduce it). **Both bands must be explicitly gated to their actual
   valid side of the edge** — see Bug L-0006 below; this is the single highest-value
   lesson here.
4. **Chromatic dispersion**: `uvR/uvG/uvB` sampled with slightly different offset
   scales. Apple's plain glass **panels** ship with dispersion effectively off —
   it's exclusive to a separate "foreground lens" filter used for controls like
   sliders, never a plain panel. Keep panel dispersion at 0; only turn it on if
   you're specifically building a lens-style control, and expect that to look
   different from a panel on purpose.
5. **Face-color matrix**: a white/black remap + saturation adjustment + a hard
   `MaxLuma` cap (Regular caps much harder than Clear) — this is what makes
   Regular read as "frosted" (darkens/desaturates what's behind it) vs. Clear
   reading as "near-transparent."
6. **Two-sided specular**: key + fill highlight from two opposite light
   directions, using a **separate, purely radial gradient** — not the box-SDF
   gradient used for refraction. See Bug L-0005 below for why they must be
   decoupled.
7. **Bleed glow**: a heavily blurred (high mip LOD), very low-intensity sample of
   the whole captured region, added back in — Apple's own description: "light
   from colorful content nearby... bleeds into the shadow as well."
8. **Highlight clamp** (~1.2–1.3): keeps blown-out specular/bleed from clipping to
   flat white.

## Regular vs. Clear (Apple's two real material variants)

Paired constants (from the reverse-engineered system values — not independently
re-derived here, taken as given):

| | Regular | Clear |
|---|---|---|
| blur LOD | 3.2 (strong) | 0.2 (near-sharp) |
| face white/black/sat | 1.125 / 0.125 / 1.3 | 1.08 / 0.125 / 1.06 |
| max luma cap | 0.45 (hard) | 1.0 (effectively none) |
| bleed amount | 0.04 | 0.0 |
| highlight clamp | 1.3 | 1.192 |

Regular is blur-dominant and darkens/desaturates strongly — reads as "frosted."
Clear is near-sharp with almost no color shift — reads as "a sheet of glass," and
is what this project defaulted to after Regular read as "frosted/horrible" on the
UI's actual (small, text-heavy) surfaces. **Don't assume Regular is the "default"
material just because Apple lists it first** — pick per-surface based on how it
actually looks on *this* app's content, the same way this decision was made.

## Interaction model

- **Materialize-in**: when a panel first appears, its lensing strength
  (refraction/specular/bleed) springs from 0 to 1 — not an opacity fade. Apple's
  own wording (WWDC25 session 219, "Meet Liquid Glass"): objects "materialize in
  and out by gradually modulating the light bending and lensing." Implemented as
  the *same* spring used for shape morphs (SwiftUI's `.bouncy` preset — see below),
  reused because Apple describes both as the same underlying motion.
- **Hover**: a smoothed (not instant, no overshoot) 0→1 value that boosts
  refraction depth and specular intensity slightly — the glass "wakes up," it
  doesn't recolor. Apple's HIG documents that Liquid Glass has a pointer
  "highlight effect" on macOS/iPadOS, but **does not publish its exact intensity
  or timing** (confirmed via two separate research passes, including a direct
  search of the reverse-engineering projects below — neither documents
  interaction, only rendering). The boost amounts and the 0.12s smoothing time
  constant in this codebase are tuned by feel, not sourced — say so if you touch
  them, don't imply otherwise.
- **Press/release**: a spring scales the shape down slightly on press and springs
  back on release. The *spring curve* is real and sourced: SwiftUI's documented
  `Animation.interactiveSpring()` defaults are `response: 0.15, dampingFraction:
  0.86` (Apple's own SwiftUI API reference) — converted to angular-frequency/
  damping-ratio form (`omega = 2π/response`, `zeta = dampingFraction`) for this
  project's spring stepper. The *scale target itself* (`0.94` in this codebase)
  has **no published Apple number** — the closest found corroboration is a
  third-party Flutter reimplementation (`liquid_glass_widgets`) defaulting its
  icon-button press scale to `0.95`, which is not a source, just a sanity check
  that `0.94` is in a plausible range.
- **Shape morph** (e.g. a bar morphing into a circle): SwiftUI's `.bouncy` preset
  — `duration: 0.5, extraBounce: 0.3` per Apple's `Spring` documentation — converted
  via Apple's own formulas (`omega = 2π/duration`, `zeta = 1 - extraBounce`).

## Bugs found building this (read before debugging a similar symptom)

- **L-0005 — a crease/triangle artifact at the shape's medial axis.** Two
  compounding causes: (1) the *exact* analytic SDF gradient has a genuine
  discontinuity there — blending it with a second field that's *also* singular at
  the same point (e.g. a naive radial gradient) does not fix this, since both
  vanish/flip together. Fixed by replacing the exact gradient with the
  size-scaled finite-difference version (see step 2 above). (2) Separately, the
  specular term's `pow(dot(normal, light), specPower)` amplified tiny residual
  direction jitter in that gradient far more than the linear refraction offset
  did — confirmed by disabling specular entirely and seeing clean rendering.
  Fixed by decoupling specular's normal to use a separate, purely radial gradient
  (step 6 above). **Lesson: when two fields each have their own singularity,
  suspect that blending them won't fix either — isolate each shader term
  independently (toggle it off) before concluding "the gradient" generically is
  wrong.**
- **L-0006 — the material looking "flat," the center clearly visible (not a subtle
  bug — looks structurally wrong).** The outer refraction band's weight was
  computed from `outsideDist = max(sdEdge, 0.0)`, which is `0.0` for **every**
  point *inside* the shape, not just points "near" the boundary. Since
  `quarterCircleProfile(0) == 1.0` (the profile's value *at* the rim, not "no
  effect"), the outer band was evaluating to full strength across the *entire*
  interior, dominating `max(innerProf, outerProf)` everywhere including dead
  center. Fixed by explicitly gating: `outerProf = sdEdge > 0.0 ?
  quarterCircleProfile(outerT) : 0.0`. **Lesson: a distance clamped to one side of
  a boundary reading as exactly `0` does not mean "at the boundary" — it means
  "anywhere on the clamped side," a much larger set than intended. Any future
  SDF-derived profile term needs the same scrutiny.**
- **L-0007 — a stray color seam right at a window's true edge.** New GL texture
  memory was left uninitialized (`PixelUnpackData::Slice(None)`); wherever a
  panel's capture region didn't *exactly* cover the allocated size (viewport/
  framebuffer rounding at a window's true edge from DPI scaling), that garbage
  memory showed through. Fixed by always allocating capture textures with a
  defined fill (opaque black), never `Slice(None)`.

(Full lesson entries with dates: `docs/13-LESSONS-LEARNED.md` L-0005/L-0006/L-0007
in the JellyRS repo.)

## Sources

- Apple's own reverse-engineered algorithm (the shader math itself): the
  `ShatteredGlass` (AlexStrNik) and `GlassExplorer` (ktiays) reverse-engineering
  projects — they document the rendering/compositing side (`CABackdropLayer`,
  `CASDFLayer`, the `glassBackground` CAFilter) in detail. **They do not document
  interaction** (press/hover) — confirmed by direct search.
- `liquid-glass-studio` (iyinchao, MIT) — a from-scratch shader reimplementation;
  source of the Snell's-law-style refraction framing and LCH-space tinting ideas
  (not all of which made it into this codebase's final approach).
- Apple's SwiftUI API reference — `Animation.interactiveSpring()`,
  `Animation.spring(response:dampingFraction:)`, the `Spring` type's documented
  conversion formulas, and the `.bouncy`/`.smooth`/`.snappy` presets' exact
  parameters. These ARE real, officially documented numbers — distinct from the
  feel-tuned constants above.
- WWDC25 session 219, "Meet Liquid Glass" — the "gradually modulating the light
  bending and lensing" materialize-in description, and that elements can "lift up
  into Liquid Glass temporarily" during interaction.
- Apple's Human Interface Guidelines, "Materials"/pointer-interaction pages — the
  existence of a hover "highlight effect," without exact constants.
