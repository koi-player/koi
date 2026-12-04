# 17 — Liquid Glass: accuracy and cost, 2026-11-26

> **A snapshot from 2026-11-26 (with §17.10–17.11 added on 2026-11-27), not a description of today.** The current state is in [docs/02 Architecture](02-ARCHITECTURE.md), [docs/15 Design System](15-DESIGN-SYSTEM.md) and [features/STATUS.md](../features/STATUS.md); the glass rules are in docs/15 §15.5. Since 2026-11-29 the files named here are in the `koi-ui` crate: `crates/ui/src/widgets/glass.rs` (+ `glass/backdrop.rs`, `glass/plan.rs`, `glass/drops.rs`) and `crates/ui/src/ui/material.rs`.

A research report, not a change: what Apple's Liquid Glass really does, how the optics work, how close our material (`crates/app/src/widgets/glass.rs` then, `crates/ui/src/widgets/glass.rs` now; `ui/material.rs`, `widgets/glass/drops.rs`) is to both, what it costs per frame, and how to make it cheaper. Sections 17.1–17.9 are the report as written, before any code changed. **§17.10 and §17.11 are what was done about it the next day** — the shader's maths, colour fringes, an uncapped benchmark, then the shared picture of the frame and the rest of the findings — so most of what 17.4–17.7 describe is fixed, the cost figures of 17.6 are the old ones, and line references into `glass.rs` are those of the code before any of it. §17.11 says what was left and why.

How to read the labels: **[Apple]** = Apple's own sessions or documentation. **[RE]** = read out of system binaries by someone else. **[Measured-3p]** = a third party's pixel measurements of one device. **[Ours]** = measured or derived in this session. Web sources were read through a summarising fetch tool, so treat quoted numbers from them as "very likely", not "verified by eye".

## 17.1 Summary

**Accuracy.** The material is a sound approximation and its structure matches Apple's: a shape as a distance field, refraction in a band along the edge, a face colour adjustment, a two-sided highlight, a soft bleed, materialising by lensing rather than fading. The refraction curve is the same one the best-known open implementation uses, and its strength is inside what real glass can do. Five things are wrong or weaker than they should be:

1. **The rim highlight is placed by angle from the centre, not by which way the edge faces.** On anything wide — the tab bar, the search field, a wide button — the top edge is bright on its left half and dark on its right half. A real edge that faces one way is evenly lit along its length. (§17.4, A1)
2. **Frost does not scale with display scaling.** The blur is a fixed number of *pixels*; at 200% scaling the glass is half as frosted as at 100%. (A2)
3. **The "outer refraction band" is dead code.** The shader leaves early for every pixel outside the shape, so the band only ever touches the one-pixel anti-aliased fringe. (A3)
4. **On large panels the bend direction is up to 31° off** near the corners, because the edge direction is taken with a very coarse step. (A4)
5. **Frost is a mip-level read**, which is a box filter: blocky, and it shimmers when the page scrolls under it. (A8, and §17.6)

**Provenance.** The skill reference says our constants are "the reverse-engineered system values". Most of them cannot be traced to any source: no `MaxLuma`, no highlight clamp, no "min-side / 200pt" scaling rule and no saturation above 1 appear in the projects it cites. They are tuned values and should be described as such. (§17.5)

**Cost.** Measured on the gallery's stress page (79 glass panels in one frame, 1440×900, RTX 3080, 144 Hz, `perf` build):

| What is drawn | GPU time per frame | Frame rate |
| --- | --- | --- |
| No glass (flat) | 0.2 ms | 144 |
| Clear glass | 3.2–4.8 ms | 144 |
| Frosted glass | 7.1–7.4 ms | **112–129** |

Frosted glass at that count does not fit in a 144 Hz frame (6.9 ms) even on this card. Splitting the cost: **capturing the backdrop ≈ 3–3.5 ms, building the blur levels ≈ 3.5 ms, the shader itself ≈ 0.3 ms, egui's per-callback overhead ≈ 0.2 ms.** The cost is per panel (about 45 µs for each capture and 45 µs for each blur chain, however small the panel), not per pixel. Processor time on the UI thread is negligible: 0.02–0.03 ms a frame for all 79.

Today's real screens are far from that: Home draws 6–8 panels and spends 0.5–0.9 ms of GPU time on the whole frame. So this is not a present emergency. It is the limit on how much glass a screen can carry, and on weaker graphics hardware, which was not measured.

**What to do, in order** (§17.7): fix the highlight and the DPI scaling (small, visible); then replace "one capture and one blur chain per panel" with **one shared capture and one shared blur pyramid per layer** — the pattern Apple, Flutter, KDE, Chromium and Firefox all use — which should take 79 panels from 4–7 ms to under 1 ms and fixes the blur quality at the same time. Moving to wgpu, compute shaders, or Windows' own Acrylic would not help.

## 17.2 What Apple's material is

**Official [Apple]** — WWDC25 sessions 219, 356, 323; HIG "Materials"; SwiftUI `Glass` docs.

- It is a *lensing* material: earlier materials "scattered light", this one "bends, shapes, and concentrates light in real time".
- It appears and disappears "by gradually modulating the light bending and lensing", not by fading.
- Highlights come from light sources and "respond to geometry".
- The shadow adapts: more opaque over text, lighter over a plain light background.
- Touch: it "illuminates from within", starting under the finger and spreading to nearby glass; interactive glass scales, bounces and shimmers.
- Larger glass simulates thicker material: deeper shadows, "more pronounced lensing and refraction", "a softer scattering of light".
- It samples "from an area larger than itself", and **"glass can not sample other glass"** — that is why `GlassEffectContainer` exists (it also "can improve performance by reducing the number of passes").
- **Regular** "blurs and adjusts the luminosity of background content to maintain legibility". Small elements (bars) flip between a light and a dark appearance depending on what is behind them; large ones (sidebars, menus) adapt but do not flip.
- **Clear** "does not have adaptive behaviors. It is permanently more transparent" and needs a dimming layer: "if the underlying content is bright, consider adding a dark dimming layer of 35% opacity". **This 35% is the only number Apple publishes.**
- Accessibility: Reduce Transparency makes it "frostier"; Increase Contrast makes elements "predominantly black or white" with a contrasting border; Reduce Motion lowers effect intensity and "disables any elastic properties". iOS 26.1 added a user choice of Clear or Tinted (more opaque).
- Shapes are capsules, fixed-radius or concentric rectangles; rectangles use continuous-curvature corners by default.

**Reverse-engineered [RE]** — the `ShatteredGlass` project (macOS, June 2025, self-described "partial"), `GlassExplorer`, and two write-ups.

- It is plain Core Animation: a `CABackdropLayer` with a `glassBackground` filter; the shape is a distance-field layer (`CASDFLayer`, "smoothness" 8) with highlight and displacement effects on top.
- **The backdrop is captured at quarter resolution** (`scale` 0.25) with luminance tracking on (`tracksLuma`).
- Values found, most likely those of a default 50×50 pt element: blur radius 1.5 (at quarter scale; roughly 6 pt at full size — an inference); refraction inner amount −40 over a height of 12.5, outer amount +10 over 6.25 (two bands, opposite signs); face colour matrix black 0.1, white 0.3, saturation 1; bleed opacity 0.01 with blur radius 35; shadow offset (0, 8), blur 40, opacity 0.4; two highlights at +45° and −135°.
- **Not found anywhere:** a `MaxLuma` parameter, a highlight clamp, aberration/dispersion keys, a rule scaling refraction by "min side / 200 pt", any values for the clear variant, any threshold for the light/dark flip.

**Measured by a third party [Measured-3p]** — one iPhone, dark mode, the tab bar: the bar's body over pure black reads 20–43 of 255 (video and screenshot disagree); white text behind the bar comes through at about 64%; there are 1-pixel hairlines on the top and bottom edges and none on the sides; the held lens is 1.135× the bar's height and splits red and blue strongly at its rim.

## 17.3 The physics, briefly

Seen from straight above, a pane of glass with a rounded edge shifts what is under it by

```
shift(x) = (h(x) + gap) · tan(θi − θt),   θi = atan(|h'(x)|),   sin θt = sin θi / n
```

where `h` is the height of the glass surface at distance `x` in from the rim, `gap` is any glass or air under the bevel, and `n` ≈ 1.5. The shift points inward for a convex edge.

- At a rounded rim the surface is vertical, the light bends by at most 48.2°, and the shift is at most **1.12 × the thickness under that point**. With no slab under the bevel the thickness there is zero, so the shift peaks a little *inside* the rim; with a slab under it, the shift is largest *at* the rim and falls away inward.
- Reflection off glass (Fresnel) is about 4% face-on and only passes 10% beyond a 65° tilt — a thin band at the steepest part of the edge.
- Colours part by about 1.4% between red and blue for ordinary glass (±0.7% around green), and **blue bends most**.
- Frosted glass blurs because a rough surface scatters each ray into a cone; a Gaussian blur is the accepted stand-in. Strictly it should be done in linear light: blurring gamma-encoded pixels darkens the result and leaves dark seams between saturated colours.
- For sRGB content the luminance weights are Rec. 709 (0.2126, 0.7152, 0.0722), not Rec. 601 (0.299, 0.587, 0.114).

No public implementation is fully physical. The closest in spirit to ours is Flutter's `liquid_glass_renderer`: no Snell's law, a quarter-circle curve for the bend, analytic edge normals, dispersion fitted at ±0.5%.

## 17.4 Our material, checked

### The refraction curve — sound

The shader bends by `1 − sqrt(t·(2−t))`, with `t` running from 0 at the rim to 1 at the inner end of the band. That is exactly the curve Flutter's renderer uses. Compared with Snell's law for a 9 pt bevel [Ours], normalised to each curve's peak:

| Depth into the band | Ours | Round bevel on a slab | "Squircle" bevel on a slab | Round bevel, no slab |
| --- | --- | --- | --- | --- |
| 0% (the rim) | 1.00 | 1.00 | 1.00 | 0.07 |
| 10% | 0.56 | 0.67 | 0.61 | 0.97 |
| 25% | 0.34 | 0.51 | 0.27 | 0.96 |
| 50% | 0.13 | 0.32 | 0.07 | 0.70 |
| 75% | 0.03 | 0.15 | 0.01 | 0.36 |

Ours sits between the two "bevel on a slab" curves: it is the shape real glass of that kind would give. The one article that compared profiles against Apple's look judged the squircle profile the best match; ours is close to it.

**Strength:** a control bends light by at most 0.8 × its band (7.2 pt for the 9 pt maximum band — `BEND_PER_BEVEL`, `BEVEL_MAX`). Glass can do up to 1.12 × its thickness, so this is a pane a little thinner than its bevel is wide. Plausible.

### What is wrong

**A1 — The rim highlight follows the angle from the centre, not the edge.** `glass.rs:295` takes the highlight's surface direction as `normalize(p)` — the direction from the middle of the shape. That was done to avoid a crease (docs/13 L-0005), and on a circle it is the same thing as the edge's direction. On a wide shape it is not. Along the top edge of a 400×44 bar [Ours]:

| Position along the top edge | Highlight now | With the edge's real direction |
| --- | --- | --- |
| far left (−180) | 0.042 | 0.077 |
| −20 | 0.146 | 0.077 |
| centre | 0.077 | 0.077 |
| +20 | 0.005 | 0.077 |
| far right (+180) | 0.010 | 0.077 |

The whole top edge faces the same way, so it should be evenly lit; instead there is a hot spot left of centre and almost nothing to the right, changing over about 40 px. The bottom edge is the mirror image. This is visible on every bar and field.

**A2 — Frost is in pixels, not points.** `shader_params` multiplies every length by pixels-per-point except `blur_lod` and `bleed_lod` (`glass.rs:865`, `877`). At 200% scaling the same glass has half the blur. The fix is to add `log2(pixels_per_point)` to both.

**A3 — The outer band never runs.** The shader returns (or discards) at `glass.rs:224` whenever the pixel is more than about one pixel outside the shape. The outer band (`glass.rs:249–251`) only acts outside the shape. So `outer_refraction_px`, `outer_bevel_width` and the size scaling in `glass_panel` affect nothing but the one-pixel anti-aliased fringe — where they *reverse* the bend for a half-transparent pixel. Apple's material does have an outer band, but it samples a larger area than the shape; ours does not draw there. Either remove the band or decide to draw outside the rim on purpose.

**A4 — The bend direction is coarse on large panels.** The edge direction is found by comparing the distance field at points `0.55 × the half-size` apart (`glass.rs:183`) — 88 px on a 320×400 panel. Measured one pixel inside the rim [Ours], the direction is wrong by up to:

| Shape | Step | Worst error |
| --- | --- | --- |
| Small capsule 120×36 | 10 px | 6° |
| Tab bar 620×44 | 12 px | 2° |
| Panel 320×400, radius 24 | 88 px | **31°** |
| Dialog 520×320, radius 28 | 88 px | **30°** |

On a panel, the straight edge within about 90 px of a corner bends light sideways as if the corner had already begun. The exact direction has a closed form (no extra distance evaluations — today's code makes five), and its only discontinuities lie at least one corner radius in from the edge. The band is already limited to the corner radius (`glass.rs:237`), and the curve reaches zero with zero slope there, so the exact direction should be safe now — **by analysis; it needs a look on screen**, since this is the area L-0005 came from. The same exact direction fixes A1.

**A5 — The dimming and the edge line are painted on top of the glass.** `material.rs:434–455` draws the bar's 32% black and the white hairline as ordinary egui shapes over the finished glass. The black therefore also dims the glass's own highlights, and the hairline is the same brightness all the way round. Light on a real edge depends on which way the edge faces (the one device measurement found hairlines on the top and bottom only). Both belong in the shader: dim what is seen *through* the glass, then add the highlights.

**A6 — Luminance weights.** `glass.rs:197`, `200`, `309` use the Rec. 601 weights. For sRGB content they should be Rec. 709. Small effect: saturation (1.3 on frosted) and the luminance cap weigh blue and red slightly wrongly.

**A7 — Dispersion is the wrong way round, and on the splash far stronger than glass.** Both shaders displace red most (`glass.rs:264–266`, `drops.rs:254–256`); in glass, blue bends most. On panels dispersion is zero so it does not show. On the splash drops it is ±8% (`tokens::splash::DISPERSION`) against a physical ±0.7%. That is a deliberate look, and Apple's held lens also splits colours strongly — but the order of the colours is reversed.

**A8 — Blur is done on gamma-encoded pixels, with a box filter.** Everything egui draws is gamma-encoded, and the mip levels are built from that. Expect slight darkening and dark seams where saturated colours meet under frosted glass. Every open implementation surveyed does the same, and Core Animation very likely does too, so this is a low priority. The box filter is the bigger defect: see §17.6.

**A9 — Corners.** The glass shape is a rectangle with circular corners (`sdRoundedBox`). Apple's rectangles use continuous-curvature corners, and so does our own `widgets::shapes`. Capsules — most of our controls — are unaffected. Panels and cards differ slightly from anything drawn with `shapes`. No closed form exists for a continuous corner's distance; the known options are a few bisection or Newton steps per pixel.

### The three looks

**Default — clear, see-through** (`clear_style`, `Glass::Standard` at glassiness 0). No blur, no tint, full contrast, bend only at the edge. This matches Apple's description of clear. Differences: Apple pairs clear with a 35% *dimming* layer over bright content; ours adds a 3.5% *lightening* (`REST_LIFT`) and a hairline so it can be seen on a dark page — the right call for a dark app, but it is ours, not Apple's. With no blur levels available, the strongly compressed picture at the very rim is read unfiltered and can sparkle as content moves under it.

**Frosted** (`regular_style`, glassiness 1). Blur level 3.2 is worth a Gaussian of about σ 4.6 px, or roughly a 9 px radius [Ours] — the same order as the reverse-engineered Apple value (about 6 pt, itself an inference). The face adjustment lifts black by 0.125 and caps brightness at 0.45, which is what makes it read as dark frosted glass. Apple's regular glass *adapts* to what is behind it and flips light or dark; ours is one fixed, dark look. For a dark-only app that is defensible; it is the largest behavioural difference from the real thing.

**Dark — the chrome** (`Glass::Bar`: frost 0.8 plus 32% black). Worked through for the tab bar [Ours], against the one device measurement:

| Behind the bar | Ours comes out at | Measured on an iPhone, dark mode |
| --- | --- | --- |
| Pure black | about 31 of 255 | 20–43 of 255 |
| Pure white | about 42% | about 64% |

Black matches. Bright content comes through noticeably darker than the measurement — which is what the bar was tuned for (legible labels over bright artwork). The 32% is close to Apple's published 35%, but Apple applies it only over bright content and ours is always on. The blurred average colour of the backdrop is already read for the bleed; the dimming could follow it at no cost.

### What is not there at all

- Adapting to the backdrop: light/dark flip, shadow strength, tint tones.
- Any tie to the operating system's settings: Windows' "Transparency effects" and contrast themes do not change the glass. The app has its own slider and a dev-only flat mode.
- A wider sampling area than the panel: the capture is the control plus 12 pt, and a blur read past its edge repeats the edge pixel.

## 17.5 Where our numbers come from

`.claude/skills/liquid-glass-ui/references/liquid-glass-material.md` and the comments in `glass.rs` present the constants as Apple's reverse-engineered values. Checked against the cited projects:

| Our constant | Claimed | Found |
| --- | --- | --- |
| Two refraction bands, opposite signs | Apple's | **Yes** — inner −40 / outer +10 |
| Distance-field "smoothness: 8" | Apple's | **Yes**, the name and the 8; what it does is undocumented, and our 0.55 × half-size step is our own reading of it |
| Two highlights at opposite angles | Apple's | **Yes** — +45° and −135° |
| Face white 1.125 / black 0.125 / saturation 1.3 | Apple's | **No** — found: black 0.1, white 0.3, saturation 1 (a different parameterisation; cannot be mapped one to one). Saturation is 1.0 since 2026-11-30: 1.3 turned vivid content neon behind frosted panels ([docs/13 L-0036](13-LESSONS-LEARNED.md)). The frosted blur went from level 3.2 to 5.0 (32 points) the same day: the ~6-point blur found above is a 50-point control's, too little for a panel |
| `MaxLuma` 0.45 / 1.0 | Apple's | **No** such parameter in any source |
| Highlight clamp 1.3 / 1.192 | Apple's | **No** |
| Outer refraction and bleed scale with min side / 200 pt | Apple's | **No** |
| Dispersion "nil on panels, only on the foreground lens" | Apple's | Not documented either way; seen only in pixels |
| The quarter-circle curve "Apple's actual curve" | Apple's | **No** source; it is the curve Flutter's renderer uses |
| Clear variant values | Apple's | **No** clear values exist in any source |

The reference file's table for Clear (blur 0.2, face 1.08 / 0.125 / 1.06) also no longer matches the code (0.0, 1.02 / 0.0 / 1.0). The honest description: the *structure* is Apple's, the *numbers* are ours, tuned by eye.

## 17.6 What it costs

Method: the gallery's stress section over the moving backdrop — 79 glass panels every frame (60 small buttons plus the gallery's own controls), window 1440×900 at 100% scaling, `perf` build, RTX 3080, 144 Hz display. GPU time is from the frame profiler's timestamp queries. A temporary switch in `glass.rs` turned parts of the work off; it was reverted afterwards.

| Run | GPU ms per frame (median) | Frame rate |
| --- | --- | --- |
| Flat — no glass at all | 0.21 | 144 |
| 79 callbacks that do nothing | 0.42 | 144 |
| Shader only (capture frozen, no blur levels) | 0.54–0.71 | 144 |
| Clear: capture + shader | 3.2, 3.9, 4.6, 4.8 | 144 |
| Clear: capture only, nothing drawn | 3.9 | 144 |
| Frosted without blur levels: capture + shader | 2.7, 3.6 | 144 |
| Frosted without capture: blur levels + shader | 4.3 | 144 |
| Frosted, nothing drawn: capture + blur levels | 7.0 | 131 |
| **Frosted: capture + blur levels + shader** | **7.1, 7.4** (a third run returned no GPU readings) | **112, 126, 129** |

Read off that:

- **The capture** (`glCopyTexSubImage2D` out of the frame being drawn, once per panel): about 3–3.5 ms for 79, **≈ 45 µs each**.
- **The blur levels** (`glGenerateMipmap`, once per panel): about 3.5 ms for 79, **≈ 45 µs each**.
- **The shader:** about 0.3 ms for all 79. Tuning it buys almost nothing.
- **egui's work around each callback:** about 0.2 ms for all 79.
- **Processor, UI thread:** 0.02–0.03 ms a frame for all 79 (the driver does the work on its own thread afterwards).
- These captures are tiny (about 100×60 px), so the cost is per call — the graphics card being made to stop and hand over what it has drawn so far, 79 times a frame — not per pixel.

On the real Home screen (`home` scenario, same build): 6–8 panels a frame, whole-frame GPU time 0.5–0.65 ms clear and 0.5–0.94 ms frosted. Fine.

Limits of these numbers: one machine, a strong graphics card, 100% scaling; the machine was in use during some runs (the summaries say so), and GPU time includes anything else that cut in. Repeats agreed to within about ±0.8 ms. An integrated GPU, a 4K display and 200% scaling were not measured; per-call stalls are usually worse on integrated graphics. **Three of twenty runs stopped producing frames and were ended by the scenario watchdog; all three passed when rerun. The cause was not found** — it may be the window being covered or minimised by whoever was using the machine, or the intermittent hang noted in features/0006 "Session 5". Worth knowing; not explained here.

## 17.7 Making it cheaper

### What everyone else does

Every compositor that draws many blurred or glass surfaces ended up at the same design:

- **One capture shared by many surfaces.** Apple's glass container; Flutter's `BackdropGroup` ("a 60-item list does only one backdrop blur"); Unity's named grab pass (once a frame, shared, against "once for each batch"); Firefox removed its per-filter copies in 2026.
- **Blur at reduced resolution.** Apple captures the backdrop at quarter scale. Chromium, Flutter and GNOME all downscale before blurring. Intel's measurements: a large Gaussian at half resolution costs a sixth of full resolution, at quarter resolution an eighteenth.
- **Dual Kawase ("dual filter") blur** — KDE since 2018, Android since 2024. Each level is one pass of 5 reads going down and 8 going up. ARM's original comparison found it the fastest of the tested blurs at near-Gaussian quality, with 7% of the memory traffic of an optimised Gaussian. The same comparison tested "blur by mip level" — what we do — and found it **blocky, unstable under movement and badly aliased**; every other method was stable.
- **Reuse when nothing under the glass changed.** KDE and Chromium track damage. egui cannot: it has no partial repaint, every frame redraws the whole window.

### Ranked for us

1. **One shared capture per layer, not one per panel.** A screen has a small number of real layers: the page, then the chrome over it, then anything floating over that. Capture once after the page is drawn, once more before a popup layer, and let every glass surface in a layer read the same texture with its own offset. 79 captures become 2 or 3. *Expected:* clear glass at 79 panels from about 4 ms to under 1 ms. *Consequence:* glass in one layer no longer sees other glass in that layer — which is Apple's own rule ("glass can not sample other glass") and already this project's ("no glass on glass"). *Shape of the change:* an explicit capture point the shell places (like Apple's container), and `Liquid::paint` reading the latest one. It also removes the per-panel texture map, the 10-second sweep, the 16 pt size stepping and `room()`, all of which exist only because each panel owns a texture.
2. **One shared blur pyramid per capture, in place of `glGenerateMipmap` per panel.** Two to four dual-Kawase levels (half, quarter, eighth), built once per capture over the union of the glass rectangles plus the blur's reach. *Expected:* the 3.5 ms disappears into a few tenths of a millisecond, and frost stops being blocky and stops shimmering under scrolling. Frost strength becomes a blend between pyramid levels. Clear glass gets a filtered rim for free (it can read level 1 where the picture is compressed). This needs a few framebuffer objects — still inside ADR-0005's scope.
3. **Fix the shader's accuracy while it is open** (A1–A6): the exact edge direction replaces five distance evaluations with none, the dead outer band goes, dimming and the edge light move inside. No measurable speed change; it is 0.3 ms today.
4. **Draw a layer's glass in one callback** (one instanced draw, parameters in a buffer). Only worth doing after 1 and 2, and only if counts grow: the whole per-callback overhead measured 0.2 ms for 79.
5. **Skip the capture when the page under the glass did not change** (a hover or press animating on still content). There is no cheap, reliable way to know that in egui. Not recommended now; an idle app already draws nothing.

### What would not help

- **wgpu instead of glow.** A wgpu pass cannot read the target it is drawing into, so glass there needs the same shared-capture design plus rendering the page to an intermediate texture first; stock eframe does not do that. No measured idle-power gain was found. If the project moves to wgpu for other reasons, design 1+2 ports cleanly; the current per-panel design does not port at all. (Existing crates on that path, unassessed: `egui_glass`, `backdrop-blur-egui`, `backdrop-blur-wgpu`.)
- **Compute shaders.** Only pay off for very large blur kernels, and need OpenGL 4.3.
- **Windows' own Acrylic / Mica / DWM blur.** They blur what is *behind the window*, not our own content inside it. In-window blur exists only for apps built from composition visuals, and has no refraction or highlights.
- **Skia or Vello.** Skia's backdrop filter has no refraction and is a very heavy dependency; Vello's GPU image filters are not implemented.
- **Precomputed displacement maps** for the bend (the CSS/SVG technique). The shader is not where the time goes.
- **Rust-level tuning** of the callback (the mutexes, the hash map, the per-panel `Arc`). All 79 panels cost 0.02–0.03 ms of UI-thread time.

## 17.8 Suggested order

1. **A1 + A2 + A3** — highlight by edge direction, frost scaled by display scaling, dead band removed. Small, visible, no architecture. Check A4's exact direction on screen at the same time.
2. **Correct the provenance text** in the skill reference and the `glass.rs` comments (§17.5).
3. **Shared capture per layer** (ranked 1). Needs a short design note first — where the capture points go in the shell, and how popups get theirs — and probably an ADR, since it changes how every glass surface is drawn.
4. **Shared dual-Kawase pyramid** (ranked 2), with A5 (dimming and edge light in the shader, dimming following the backdrop's brightness).
5. Later, if wanted: adaptive light/dark, following Windows' transparency and contrast settings, continuous corners, linear-light blur.

Keep the stress measurement as the yardstick: flat 0.2 ms, clear about 4 ms, frosted about 7 ms today.

## 17.9 Not checked

- Any graphics hardware other than one RTX 3080; any scaling other than 100%; large panels' capture cost separately from small ones.
- Processor time inside the graphics driver's own thread.
- Whether the exact edge direction (A4) really is crease-free on screen.
- Whether capturing into an sRGB-typed texture would give linear-light blur for free; that depends on details of OpenGL's copy rules that were not verified.
- The three scenario runs that stopped producing frames.
- Apple's material on a real device: everything about it here is from Apple's text, others' reverse engineering and one third-party measurement. The reverse-engineered values date from the first beta.

## 17.10 Follow-up, 2026-11-27: the shader reworked, colour fringes, smooth frost, an uncapped benchmark

Questions after reading the above: can the maths be optimised further, can there be more chromatic aberration as in the demos online, how many frames can it push with the limit off — and, while that was being done, that frosted glass makes what is behind it look pixelated.

### What changed

- **The edge's exact direction** (`sdgRoundedBox`): the distance and the direction come from one evaluation, in place of five. The bend follows the real edge on large panels (A4), and the rim highlight is lit by which way the edge faces — even along a straight side (A1). Checked in enlarged screenshots of buttons, panels and the held lens: no crease.
- **The dead outer band is gone** (A3), with `outer_refraction_px` and `outer_bevel_width`; `inner_refraction_px` is now `refraction_px`.
- **Frost scales with the display** (A2): `lod_on_display` adds `log2(pixels per point)` to the blur and bleed levels. A test pins it.
- **Frost is no longer pixelated** (A8, the box-filter half). It was one read of a coarse mip level, which shows the square blocks the level is made of. It is now nine reads of the level above, spread over the same distance and weighted 1-2-1 each way (`seenThrough`) — close to a true Gaussian of the same width. Before and after, enlarged, over the gallery's busy backdrop: hard-edged squares before, a soft blur after. The mip levels are still built per panel and still from gamma-encoded pixels; the shared pyramid of §17.7 remains the real answer, for cost and for the last of the crawl under a moving page.
- **Brightness uses the Rec. 709 weights** (A6).
- **The result is blended over the picture** instead of being mixed with a second read of the capture. A pixel of clear glass now costs one texture read, not two; a pixel outside the shape costs none.
- **Colour fringes (chromatic aberration)** on every pane and lens, in the physical order — blue bent further than red. `tokens::liquid::DISPERSION` (0.5) and `LENS_DISPERSION` (0.8) say how far they part at the rim, as a part of the bend; the parting then fades across the edge band as `(1 − depth)²`. That fade is deliberately gentler than the bend's own, which is nearly gone a quarter of the way in — with a strictly proportional split the fringe was one pixel wide and could not be seen at any strength. It costs two more reads (of the blur, on frosted glass), only in the band, and only where the colours part by a quarter of a pixel or more. **The numbers are a look, set by eye, and have been seen only in screenshots.** The dev menu (F1) has a slider for it, and `KOI_GLASS_DISPERSION=<0…1>` sets it for one run.
- **Two dev switches** (docs/14 §14.7): `KOI_DEV_VSYNC=off` draws without waiting for the display; `KOI_GLASS_MODE=flat` draws glass flat for a baseline.

Not changed: the splash drops (A7's other half), the bar's dimming and the edge line (A5), linear-light blur (A8's other half), corners (A9).

### Why the fringes are still subtle

Three things decide how much colour shows, and only the first was changed:

1. **How far the colours part** — now adjustable, and strong.
2. **How far the glass bends light at all.** A control bends by at most 7 points, in a band at most 9 points wide (`BEND_PER_BEVEL`, `BEVEL_MAX`). The demos online use bevels of 20–40 pixels and bend by as much. A fringe is a part of the bend, so ours is a part of something small. Widening the band would make every control more "liquid" and its fringes with it — and would undo the flat, readable middle those limits were set for.
3. **What is behind the rim.** Colours part only where there is an edge to part: text, a poster's border, a line. Over a smooth gradient — most of Home's artwork — there is nothing to see whatever the setting.

### The limit off: how far it goes

Gallery stress page, 79 glass panels, 1440×900, `perf` build, `KOI_DEV_VSYNC=off`, frames per second:

| | Old shader (two runs) | New shader (three runs) | New shader, capture reused |
| --- | --- | --- | --- |
| No glass (flat) | 326, 348 | 326, 341, 374 | — |
| Clear | 242, 248 | 221, 238, 277 | 327, 359 |
| Frosted | 118, 118 | 102, 131, 154 | 321 |

Those frosted figures are with the one-read blur. With the nine-read blur that replaced it: **139 (one run; a second stopped producing frames) — no slower, within the noise**.

- **The maths was not the limit.** Five distance evaluations down to one and two texture reads down to one moved nothing beyond the run-to-run noise — as the 0.3 ms measured for the whole shader in §17.6 said it would.
- **The page itself tops out at about 330–370 frames a second without any glass**: 2 ms of every frame is the gallery's own layout on the processor.
- **With the capture reused instead of taken again for every panel, glass is free**: clear and frosted both run at the flat page's rate. ("Reused" was a temporary switch that froze each panel's capture and its blur levels after the first frame — what a shared capture would cost, not something that can ship: the backdrop no longer updates.)
- So the whole distance between today and the ceiling — 240 → 340 clear, 120 → 320 frosted — is the per-panel capture and blur chain. §17.7's first two items are the only work that moves these numbers.

Read these with care: the machine was in use, a second copy of the app (another worktree's) was running for part of the time, and one more run in this batch stopped producing frames and was ended by the watchdog (four of about forty in all; still unexplained).

### Verified, and not

`cargo test` for `widgets::glass` and `ui::material` passes (11 tests). **Not run:** the full suite, clippy, and the stored screenshots — every snapshot with glass in it will differ (the highlight has moved, frost is smooth, edges carry colour) and has to be looked at and accepted before this is merged.

## 17.11 All of it implemented, 2026-11-27

The decision was to implement all findings. This is what was built, what was tried and taken out, and what was left, with reasons. The design is [ADR-0010](decisions/0010-shared-glass-backdrop.md); the work is [features/0016](../features/0016-shared-glass-backdrop.md).

### What changed

- **One picture of the frame, shared** (§17.7 item 1). A texture the size of the window (`widgets/glass/backdrop.rs`); panels in a layer share one copy into it as long as nothing was drawn under them in between (`widgets/glass/plan.rs`). Which panels share is worked out at the end of each pass from the shapes egui will draw, so no screen or component declares anything, and glass on glass, a thumb over its track and a bar over a scrolled page come out as before. On the stress page the 79 panels are 4 groups; Home's 6–8 are one.
- **The blur is drawn, not generated** (§17.7 item 2, A8). The texture's own mip levels are each drawn from the one before with the dual-filter downsample, over just the area copied. The shader's nine weighted reads sit on top. No blocks; and the per-panel `glGenerateMipmap` is gone.
- **The chrome's darkening and the edge line are in the shader** (A5): what is seen through a bar is darkened, the light on it is not, and the hairline along the edge is a little brighter where the edge faces the light. Two egui shapes fewer for every control.
- **The splash drops bend blue furthest** (A7).
- **The glass follows the system** ("what is not there at all"): Windows' transparency effects off → the standard glass is frosted; a contrast theme → glass is flat. Read once at start (`ui/material/system.rs`); `ignores_system = true` under `[appearance.glass]` in the config switches it off.
- **Reading wider than the panel**: the picture is the whole frame, so a blur reads what is really beside the glass instead of repeating its own edge.

### The numbers

Gallery stress page, 79 glass panels, 1440×900, `perf` build, RTX 3080.

Uncapped (`KOI_DEV_VSYNC=off`), frames per second:

| | Before (§17.10) | Shared picture (three runs) |
| --- | --- | --- |
| No glass (flat) | 326–374 | 264, 274, 276 |
| Clear | 221–277 | 281, 289, 302 |
| Frosted | 102–154 | 293, 301, 309 |

GPU time per frame (median): clear 3.5–4.9 ms → **1.0 ms**; frosted 7.1–7.5 ms → **1.1–1.2 ms**. At the display's rate, frosted now holds 144 (143.6 measured, GPU 1.6 ms) where it ran at 112–129. UI-thread time for all 79 panels: 0.03 ms a frame, as before. The first frame's one-off cost is 3 ms (it was 5–8).

Glass is now quicker than the same page drawn flat — flat mode draws each control as two egui shapes that have to be tessellated on the processor, and the glass no longer has any. (The flat figures are lower than the day before; the machine was busier. Compare columns within a day, not across.)

Home: one group, GPU 0.4–0.8 ms for the whole frame.

### Tried and taken out

- **Averaging the blur as light** (the rest of A8): squaring before averaging and taking the root after, in the levels and in the nine reads. It is the physically right blur and it was built. The effect on the app: white text on a dark page, behind a frosted panel, stayed visibly brighter — the panel hid less of what it is there to hide. Core Animation and every other implementation surveyed average the encoded numbers. Taken out; the reason is in the shader (`readAt`).
- **Darkening that follows the brightness behind the chrome** (part of A5): less over a dark page, full over a bright one. A dark page with bright text on it reads as dark on average, so it darkened least exactly where it was needed. The darkening is constant again (32%, Apple's own figure is 35%).

### Left, and why

- ~~Continuous corners on glass (A9)~~ — done afterwards; see below.
- **Glass that flips light or dark with what is behind it.** The app is dark throughout; there is no light appearance to flip to.
- **A shadow that strengthens over text.** Only lenses and the tab bar have a shadow; not worth the read it needs.
- **One draw call for a group's panels** (§17.7 item 4). The work around each callback measured 0.2 ms for 79 panels. Not worth the complexity at today's counts.
- **The scenario runner's "stopped producing frames".** Five of the first forty-six runs; none of the last thirty-odd, including all of those on the shared picture. Not reproduced on demand. **Most likely not the app:** a game was being started on the same machine at the time, and a game taking over the graphics card stops a background window's frames (docs/13 L-0016, L-0025) — which is all the watchdog saw. Not confirmed by a test.

### Later the same day: one rule for frost, and the setting in Settings

The question was how Apple can have one glass setting and still keep some buttons frosted enough to be seen; the answer was for all glass in the app to follow the same rules, with a slider in Settings.

**How Apple does it.** The setting is one dial, but it does not set each surface's glass directly. Each kind of surface has its own least amount of frost: Apple's regular glass "blurs and adjusts the luminosity of background content to maintain legibility", larger surfaces are thicker glass with "a softer scattering of light", and bars and menus carry more of it than a small control. The user's setting (Clear or Tinted since iOS 26.1; Reduce Transparency before it) then pushes every surface the same way from where it stands. So a bar never gets as clear as a button, whatever the dial says. Apple does not publish the amounts.

**What the app does now** (`ui/material.rs`): the same thing, as one formula.

```
frost = floor + (1 − floor) × the setting
```

| Role | Floor | Used for |
| --- | --- | --- |
| `Glass::Standard` | 0 | Controls |
| `Glass::Panel` | 0.8 (was 0.5 until the lists were reworked, below) | Lists, popovers, dialogs, the sidebar |
| `Glass::Bar` | 0.8 | The tab bar, the search field and its results, controls over artwork |

It was nearly this already — panels and bars had their floors — but the three roles each built their glass a little differently (the standard glass took on its tint as it frosted; panels and bars had a fixed, lighter one). Now every role is `style_from_intensity(frost)` and nothing else, so two surfaces at the same frost are the same glass. The visible change: panels and bars are a shade cooler in colour than before.

**Checked across the app:** every piece of glass goes through `Liquid`, with a role. There are about thirty uses: controls are `Standard`; the sidebar and everything built on `popup` are `Panel`; the tab bar, the switcher and seven controls that sit over artwork are `Bar`. Nothing draws glass by hand. Two tests keep it that way: one checks the formula for every role, one reads the sources and fails if anything outside the material calls the shader or a screen names a fixed glass.

**The setting:** Settings → Glass, a slider from clear to frosted. The glass follows as it moves; the amount is saved when the slider is let go (`glass_intensity` in the config, where it already was).

**The rules, for agents and people:** docs/15 §15.5 and the top of the `liquid-glass-ui` skill.

### After that: continuous corners, who decides on Apple's side, and a check of every component

**Continuous corners (A9) — done.** Glass panels now have corners that ease into their sides instead of turning all at once (`widgets::shapes::corner`, `tokens::liquid::CORNER_SMOOTHING` = 0.6, Figma's measurement of Apple's). The curve takes up 1.6 radii of each edge and is a superellipse whose power is chosen so that it passes through the circle's own point on the diagonal: the corner is as round as before, only softer where it meets the edge. It never takes more edge than there is, so a capsule stays the circle it is and the tab bar growing into the sidebar changes shape without a jump. What made this more than a shader change is that other things trace a panel's outline: the focus ring, a text field's red error line and the flat stand-in are now drawn along the same curve (`material::edge_line`), and the darkening of a clear floating panel, which used to be a rectangle laid over the glass, moved into the shader (`Liquid::dim`). The dev menu (F1) has a slider to compare (0 = plain circular corners); `KOI_GLASS_CORNERS=0` does it for one run. Posters and cards keep their own, squarer, continuous corner (`shapes`' exponent 4.5): that is a different curve and was left alone.

**Who decides how frosted a piece of glass is on Apple's platforms** — all three, in layers:

- *The developer* picks the kind of surface for each element: regular glass, clear glass, a tint, one of the older blur materials, or an opaque fill. Apple's guidance: regular for anything with text on it, clear only over media, never both together; under clear glass over bright content the developer adds a dimming layer themselves (35%).
- *Apple's system* then renders that glass and the developer cannot tune it — there is no public blur or opacity number. It makes larger surfaces more opaque ("a larger size is more opaque, a smaller size is clearer", WWDC25 284), turns a sheet opaque at full height, adapts regular glass to what is behind it, and puts a scroll-edge effect under bars (which the developer can restyle or hide).
- *The user* shifts the whole range: Clear or Tinted (iOS 26.1; a continuous slider in iOS 27 by press reports), Reduce Transparency, Increase Contrast. Apps that adopted Liquid Glass get this automatically; no public API reads or overrides the Clear/Tinted choice.

So a frostier patch under the clear setting is either the framework (a large surface, a full-height sheet, a hard scroll edge, regular glass over busy content) or the developer (an old material, a custom bar background, regular where clear was possible, an app not rebuilt for the new design). From outside the two cannot be told apart. Sources: Apple's HIG "Materials", "Adopting Liquid Glass", the `Glass` and `UIGlassEffect` docs, WWDC25 sessions 219, 284 and 323, and press coverage of iOS 26.1 and 27 (read through a summarising fetch, as in §17.2).

Our floors are the same idea with the roles reversed: the app is both the framework and the developer, so the floor per role is where both decisions are written down.

**A check of every glass component** (the gallery, enlarged screenshots, clear setting, over the poster backdrop):

| Component | Checked | Result |
| --- | --- | --- |
| Tab bar ↔ sidebar | At rest, held (the pill lifted into a lens), and six frames of the change in slow motion | Right. The lens shows the bar under it, magnified, with its own rim and shadow; the page shows blurred through the glass all the way through the change. |
| Segmented control, slider, toggle | Rest, hover, pressed, focused, disabled | Right. The knob is solid at rest and a clear lens when held, with the track showing through. |
| Text field, search field | Empty, filled, error, focused | Right; the error line and the focus ring follow the new corner. |
| Toolbar | — | Right: one piece of glass, plain buttons on it. |
| Dialog, popover, tooltip, select list, menu | Open, over text | Drawn right. **One thing to decide:** over a page of text, a list at the clear setting lets the text behind show clearly enough to compete with its own rows. That is `PANEL_FROST` (0.5), not a bug in the glass: Apple's menus are regular glass and blur far more. Raising the floor to about 0.75 would fix it; it was left as set. |
| Flat mode | A dialog | Right; fill and rim follow the same curve as the glass. |

Nothing was found drawn wrong. Two things are matters of taste and have a control: the colour fringe on a held lens is strong (`LENS_DISPERSION`, the F1 slider), and the panel floor above.

### Lists and the Home card: how they open and close

After trying it: the lists of menus and selects did not look perfect and felt a bit glitchy, were not pretty and did not feel Apple-like, and on the Home card items moved where they should stay and be clipped. Each was photographed frame by frame in slow motion (`KOI_MOTION_SPEED`) before and after.

**What was wrong with the lists**

- A select's list grew out of its control as frosted glass *over* the control, whose own words showed through it, blurred, under the list's — the same words twice, a few points apart.
- A menu's list started as its button's shape and travelled down to its place, lying across the button on the way.
- Closing ran the opening backwards: the panel shrank back over its button in 150 ms with its rows cut off mid-word by its edge.
- Rows faded in over the whole of the opening, so what the growing panel uncovered was still half there.
- At the clear setting the page's own text could be read through a list, between its rows; and the highlighted row was a slab of the accent colour, the first thing seen when a list opened.

**What they do now** (`ui/popup.rs`, `ui/popup/list.rs`) — after two rounds; the first (a menu unrolling beside its button, a dismissed list fading in place) tried and sent back: a menu should come out of its button, and go back into it.

- *A list comes out of its button and goes back into it* (`popup::morph`), as iOS 26's do ("buttons fluidly morph into menus"). The glass starts as the button's own shape and grows into the list, which lies **over** the button from the button's corner (`place_from`); the button's words go as it starts and return as it ends. Closing is the same thing backwards, on the same spring.
- *The rows are not there while the shape is changing.* They come in once the panel is most of the way out and are the first thing to go when it closes, so there is never a row cut off by the panel's edge.
- *A select* does the same with the current choice's words exactly over the control's (`List::lead`).
- *The second click.* A list over its button puts its first row under the pointer that opened it. A click there before the pointer has moved four points closes the list and presses nothing (`State::origin`) — a double click, or the click that means "close it again", can never run the first action. A test holds this.
- *Timing:* Apple's published `.snappy` spring (duration 0.5, bounce 0.15), both ways. Apple publishes no timing for menus themselves; `.snappy` is its own curve for quick, slightly bouncy changes. **It is slower than the 0.26 s these had**, which was chosen in an earlier round because half a second "felt slow" on a list that popped up; whether it feels right now that the button itself turns into the list is still to be judged. A menu opened at the pointer (a right-click) has no button to come out of and still pops up quickly at the point.
- Panels are frostier — `PANEL_FROST` 0.5 → 0.8 — so nothing behind a list can be read through it. The highlighted row is a soft lift of the glass (`menu::HIGHLIGHT`), as on iPadOS, not the accent colour.

**The Home card** (`home/zoom.rs`). Its words and buttons were laid out in the card's own rectangle on every frame, so as the card grew from a poster to its place they shifted about among themselves and reflowed with its edges. They are now laid out at the open card's size whatever size the card is, **carried with the card by its middle** as one piece, and cut off at its edges; they fade in as the card arrives (from 55% open, as before). The first version of this pinned them to where the open card would be, so they sat still on the screen while the card grew over them, which looked static. They move with the card; they just no longer move about inside it.

**A bug caught on the way.** The account button asked "how much of my menu is showing?" from inside a write to egui's memory. Asking reads that memory; a read inside a write on the same thread never returns. The app froze on the first frame of the shell (the scenario runner caught it; egui's debug build reports it after ten seconds). Fixed, and the same pattern looked for in everything this work touched.

Checked in slow-motion frames: the button's shape growing into the list and back, no doubled words, no clipped rows, the card's title keeping its place within the card. **Not yet seen at full speed.**

### Still not measured

Integrated graphics, a 4K display, 200% scaling. The shared picture should help integrated graphics most (per-call stalls are worse there) and costs it most in memory traffic (the blur passes); neither was tested.

### Verified

`cargo fmt`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test` (240 tests) all green. The stored screenshots with glass in them differ and were re-accepted after looking at about half: same layout, smoother frost, chrome a shade lighter (its highlights are no longer darkened). `smoke` and `home` scenarios pass on the `perf` build. **It has not been seen on a screen yet**; every judgement of how it looks here was made from screenshots.

## Appendix A — reproducing the measurements

The numeric checks of §17.4 are plain arithmetic on the shader's own formulas (Snell's law for the curve table; the shader's highlight formula for A1; the distance field and its exact gradient for A4; variance of a box plus a tent for the blur widths).

The cost figures: a scenario of `wait 2 s`, `segment "steady"`, `wait 6 s`, `screenshot`, with `data = "preview"` and a 1440×900 window, run as

```
KOI_DEV_GALLERY=stress KOI_GALLERY_BACKDROP=moving KOI_MOTION=full KOI_GLASS=0|1
target/perf/koi.exe --scenario <file> --out <dir>
```

and read from `perf.json` (`segments[steady].gpu_ms`, `active_fps`, the `glass` slice's call count). In a worktree the main checkout's `vendor/mpv` has to be on `PATH`, or the exe ends with `STATUS_DLL_NOT_FOUND`. The part-by-part runs needed a temporary environment switch in `glass.rs` (skip the capture / the blur levels / the draw / everything). The flat baseline is now `KOI_GLASS_MODE=flat`, and `KOI_DEV_VSYNC=off` takes the display's limit off (§17.10).

## Appendix B — sources

Apple: [WWDC25 219 "Meet Liquid Glass"](https://developer.apple.com/videos/play/wwdc2025/219/) · [356](https://developer.apple.com/videos/play/wwdc2025/356/) · [323](https://developer.apple.com/videos/play/wwdc2025/323/) · [HIG Materials](https://developer.apple.com/design/human-interface-guidelines/materials) · [SwiftUI `Glass`](https://developer.apple.com/documentation/swiftui/glass) · [Applying Liquid Glass to custom views](https://developer.apple.com/documentation/swiftui/applying-liquid-glass-to-custom-views) · [NSGlassEffectContainerView](https://developer.apple.com/documentation/appkit/nsglasseffectcontainerview)

Reverse engineering and measurement: [ShatteredGlass](https://github.com/AlexStrNik/ShatteredGlass) · [GlassExplorer](https://github.com/ktiays/GlassExplorer) · [sspai write-up](https://sspai.com/post/100983) · [device measurements](https://github.com/shayann07/liquidglass/blob/main/docs/research/reference-measurements.md) · [CABackdropLayer notes](https://avaidyam.github.io/blog/2018/02/17/)

Optics and other implementations: [kube.io — refraction with CSS and SVG](https://kube.io/blog/liquid-glass-css-svg/) · [Optically correct Liquid Glass](https://blog.mws.rocks/p/96) · [liquid-glass-studio](https://github.com/iyinchao/liquid-glass-studio) · [Flutter liquid_glass_renderer](https://github.com/whynotmake-it/flutter_liquid_glass) · [liquidGL](https://github.com/naughtyduk/liquidGL) · [rounded-box distance](https://iquilezles.org/articles/distfunctions2d/) and [its gradient](https://iquilezles.org/articles/distgradfunctions2d/) · [gamma-correct filtering](https://iquilezles.org/articles/gamma/) · [Schlick's approximation](https://en.wikipedia.org/wiki/Schlick%27s_approximation) · [Cauchy's equation](https://en.wikipedia.org/wiki/Cauchy%27s_equation) · [Figma on iOS corners](https://www.figma.com/blog/desperately-seeking-squircles/)

Blur and compositing: [Bjørge, ARM, SIGGRAPH 2015 — dual filter blur](https://community.arm.com/cfs-file/__key/communityserver-blogs-components-weblogfiles/00-00-00-20-66/siggraph2015_2D00_mmg_2D00_marius_2D00_notes.pdf) · [Intel — fast real-time blur](https://www.intel.com/content/www/us/en/developer/articles/technical/an-investigation-of-fast-real-time-gpu-based-image-blur-algorithms.html) · [KWin blur](https://invent.kde.org/plasma/kwin/-/raw/master/src/plugins/blur/blur.cpp) · [Flutter BackdropFilter / BackdropGroup](https://api.flutter.dev/flutter/widgets/BackdropFilter-class.html) · [Firefox bug 2079474](https://bugzilla.mozilla.org/show_bug.cgi?id=2079474) · [Unity GrabPass](https://docs.unity3d.com/Manual/SL-GrabPass.html) · [egui_glow painter](https://github.com/emilk/egui/blob/main/crates/egui_glow/src/painter.rs) · [egui issue 1758 (blur)](https://github.com/emilk/egui/issues/1758) · [egui discussion 913 (no partial repaint)](https://github.com/emilk/egui/discussions/913) · [egui-wgpu CallbackTrait](https://docs.rs/egui-wgpu/latest/egui_wgpu/trait.CallbackTrait.html) · [Windows materials](https://learn.microsoft.com/windows/apps/develop/ui/materials)
