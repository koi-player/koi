# ADR-0010 — Glass shares one picture of the frame

- **Status:** Accepted
- **Date:** 2026-11-27
- **Deciders:** the owner ("implement all findings"), Claude
- **Related:** [docs/17 — Liquid Glass research](../17-LIQUID-GLASS-RESEARCH-2026-11-26.md) §17.6, §17.7, §17.11; [ADR-0005](0005-liquid-glass-unsafe-scope.md) (the glass's scoped `unsafe`); [ADR-0006](0006-ui-thread-never-waits.md); [ADR-0008](0008-motion-system.md) (the other Win32 query); [docs/13 L-0007, L-0030](../13-LESSONS-LEARNED.md)

## Context

Every glass panel took its own picture of what was behind it: `glCopyTexSubImage2D` out of the frame being drawn into a texture of its own, then `glGenerateMipmap` on that texture for its blur. Measured ([docs/17 §17.6](../17-LIQUID-GLASS-RESEARCH-2026-11-26.md)): about 45 µs of GPU time for each copy and 45 µs for each mip chain, however small the panel — it is the graphics card stopping to hand over what it has drawn so far that costs, not the pixels. The shader itself was 0.3 ms for 79 panels. With 79 frosted panels on screen the app could not hold 144 frames a second on an RTX 3080 (7.2 ms of GPU time a frame); uncapped it reached 118 frames a second against 340 with no glass at all.

`glGenerateMipmap` was also why frosted glass looked pixelated: a mip level is the picture averaged in 2×2 blocks, and one read of it shows the blocks.

Every compositor that draws many blurred surfaces shares one capture between them (Apple's glass container, Flutter's `BackdropGroup`, Unity's named grab pass, Firefox since 2026, KDE). Apple states the rule that makes it possible: "glass can not sample other glass."

## Decision

**One texture the size of the window holds the picture behind the glass, and panels share it.** `widgets/glass/backdrop.rs` owns the texture; `widgets/glass/plan.rs` decides, at the end of every pass, which panels share a picture and which need a new one.

1. **Who shares is worked out from what was drawn, not declared.** Each panel notes where it is as it is painted. At the end of the pass (`Context::on_end_pass`) the plan walks each layer's shapes in drawing order: a panel joins the group before it unless something drawn since that group's picture — a label, an image, another piece of glass — lies under it; then it starts a new group. A group's picture is taken once, by whichever member is drawn first, over all its members' areas (areas near each other as one piece).
2. **The result is what per-panel capture gave.** A lens on a bar still shows the bar; a bar over a page that scrolled under it still shows the page; a thumb still shows its track. No component or screen says anything about capture: there is no container to wrap things in and no capture point to place.
3. **Blur is drawn, not generated.** The texture's mip levels are each drawn from the one before with the "dual filter" downsample (five reads), only over the area just copied in. A shader still reads any blur with `textureLod`.
4. **A panel that the plan did not reach takes its own picture**, as before: the first pass on a context (the hook is not there yet), and panels in a layer that is moved or scaled as a whole.

Also decided here, because it came with the same change: the glass follows two operating-system settings (`ui/material/system.rs`) — transparency effects off makes the standard glass frosted, a contrast theme makes it flat. Two Win32 queries, read once before the first frame, under the same scoped-`unsafe` exception as the motion policy's (ADR-0008). `glass_ignores_system = true` in the config file turns it off.

## Alternatives considered

- **An explicit container** (`glass::group(ui, |ui| …)`, like Apple's `GlassEffectContainer`) or **capture points placed by the shell** — the design [docs/17 §17.7](../17-LIQUID-GLASS-RESEARCH-2026-11-26.md) first proposed. Simpler machinery, but every screen has to get it right, a misplaced point shows the wrong picture silently, and glass on glass needs a special case (the lens on the tab bar). Working it out from the shapes needs no cooperation and cannot be forgotten.
- **Render the page into our own framebuffer and sample that.** No reads of the frame being drawn at all, but stock `eframe` on glow has no intermediate framebuffer; it means owning the integration. Not needed once the copies are a handful a frame.
- **One capture of the whole window per group.** Fewest decisions, but at 4K it copies 33 MB a time, several times a frame — heavy on integrated graphics. Areas are copied instead.
- **Keep `glGenerateMipmap` on the shared texture.** One call instead of 79, but it can only do the whole texture, every time, and keeps the blocks.
- **wgpu.** A wgpu pass cannot read the target it draws into, so it needs this same design plus an intermediate target; no measured gain ([docs/17 §17.7](../17-LIQUID-GLASS-RESEARCH-2026-11-26.md)). This design ports to it; the per-panel one did not.

## Consequences

- **Positive:** on the stress page (79 panels, 1440×900, `perf` build): GPU time per frame 3.5–4.9 ms → 1.0 ms clear, 7.1–7.5 ms → 1.1–1.2 ms frosted; uncapped 240 → 280–300 and 118–139 → 293–309 frames a second, both now above the same page drawn flat. Frosted glass holds 144 with room to spare. The per-panel texture map, its ten-second sweep, the 16-point size stepping and `Liquid::room()` are gone. Frost is a smooth blur.
- **Negative / costs:**
  - The plan depends on egui internals that are public but not promised: `Context::graphics`, `PaintList::all_entries`, `Context::on_end_pass`, and shapes being drawn in list order within a layer. An egui update can break it; `plan.rs`'s tests cover the grouping, not egui.
  - What "lies under" a panel is judged by bounding rectangles, and only the glass's own area (plus two points) counts. Something drawn in the reach of a frosted panel's blur but not under the panel does not get it a new picture; it shows up in the blur a frame's group later or not at all. Chosen deliberately (L-0030): the alternative gave every frosted button its own picture again.
  - The texture is never smaller than the largest the window has been (rounded up to 256 pixels) and has seven levels: about 21 MB at 2560×1440.
  - The texture holds old frames wherever nothing was copied this frame. Every read is kept inside what was copied for the panel reading; a new read path must do the same.
  - The glass now draws into framebuffers of its own mid-frame and has to put egui's back. It assumes the window's own unless told otherwise (`glass::painting_into`, which the headless test renderer calls). Anything else that paints egui off screen must say so too.
- **Follow-ups:** integrated graphics, 4K and 200% scaling are still unmeasured. If panel counts grow much further, the next cost is egui's own work around each callback (0.2 ms for 79) — one callback per group, drawing its panels instanced. Not done: not worth it at today's counts.
