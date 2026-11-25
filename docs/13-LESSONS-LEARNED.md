# 13 — Lessons Learned (mistakes & course-corrections log)

A running, append-only log of **mistakes, anti-patterns, and reversed decisions** — what went wrong, *why*, how we fixed it, and the guard that stops it recurring. The point is institutional memory: a future session (human or AI) can skim this and **not repeat a known mistake**.

> This is distinct from the [ADRs](decisions/) (which record *decisions* and their rationale) and from [`features/`](../features/) (which track *work in progress*). This log records **errors and their corrections.**

## How this log is used (the policy)

This project is a non-production, vibe-coded experiment that nonetheless holds a **high quality bar** (see the README). Two rules make that work over time:

1. **Fix retroactively.** When we learn that some pattern, assumption, dependency, or API usage was wrong, we don't just do better *going forward* — we **sweep the existing codebase and fix every occurrence**, in the same change or a fast follow-up. A lesson half-applied is a lesson not learned.
2. **Document it here, then encode a guard.** Every lesson gets an entry below *and*, where possible, a **mechanical guard** so it can't silently come back: a Clippy lint, a unit/integration test, a CI check, or a rule added to [doc 06](06-RUST-GUIDELINES.md)/[doc 11](11-CODE-ORGANIZATION.md). Docs alone are weak; a failing build is strong.

**Session checklist hooks** (also in [AGENTS.md](../AGENTS.md)):
- **At session start:** skim this log so you inherit past lessons.
- **When you hit/▲cause a bug or realize a past choice was wrong:** add an entry, apply the retroactive fix, and add the guard.

## Entry format

Copy this block, increment the id (`L-NNNN`), newest at the top of the log.

```markdown
### L-NNNN — <short title>
- **Date:** YYYY-MM-DD · **Type:** bug | anti-pattern | reversed-decision | dependency · **Severity:** low | med | high
- **What happened:** the symptom / what was wrong.
- **Root cause:** *why* it happened (the real reason, not just the surface).
- **Fix:** what we changed. **Applied retroactively?** yes/no — where (files/crates swept).
- **Guard against recurrence:** the lint / test / CI check / guideline added, with a link. (Or "none — accepted risk because …".)
- **Refs:** ADRs, feature files, commits, issues.
```

---

## Log

### L-0016 — A change that looked like a regression: a game had been started between the two measurements

- **Date:** 2026-11-25
- **What happened:** After a set of performance changes the steady-animation benchmark went from 0–1 late frames in 1,440 to about 150, and from 144 to about 120 frames a second. The UI thread's time per frame had not changed. The first suspect was one of the changes (the capture texture's format), and one build-and-measure round went into it.
- **Root cause:** Nothing in the app. The baseline was measured on a quiet machine; before the second measurement a game was started on the same graphics card and was using about 40% of it. The app was simply getting fewer frames.
- **Fix:** Measured again once the game was closed.
- **Guard:** `Test-JellyGpuQuiet` in `tools/dev/jellyrs-dev.ps1` reads Windows' per-process GPU counters and warns, naming the program, when anything else is using a tenth or more of the card; `tools/dev/perf-run.ps1` calls it before and after a run. The rule it enforces: **a before/after comparison is only one if both sides were measured on the same, quiet machine — check what else is on the GPU before believing a regression, and before bisecting one.** (The same shape of mistake as L-0015: the difference was in the measuring, not in the change.)

### L-0015 — A faster build that looked slower: the measuring build paced the GPU differently from a release build

- **Date:** 2026-11-24
- **What happened:** A change that cut the UI thread's time per frame by 13% appeared to make frames *later*: in the resize benchmark the new build missed four to nine frames per run where the old one missed none to six. Three hours went into bisecting a regression that was not in the change.
- **Root cause:** The `perf` profile turned on debug assertions for every crate. With them, egui_glow calls `glGetError` after every mesh and every paint callback. That call forces the graphics driver to finish everything queued so far, so the app was being paced by dozens of forced stops per frame — which a release build never makes. How long those stops took depended on how fast the app issued its other calls, so making the app's own work cheaper moved time around rather than removing it, and the driver changed mode from run to run. Two further mistakes made it worse: comparing one baseline run against several new ones, and using a benchmark (resizing the window) whose late frames come mostly from the resize itself.
- **Fix:** `[profile.perf.package.egui_glow] debug-assertions = false`. Measured that way, old and new pace identically. A second benchmark was added for judging pace: steady animation, nothing resized.
- **Guard:** docs/14 §14.7 says what the `perf` profile does and does not share with a release build, and that with the renderer built this way the profiler's `glass` slice shows only the time to *issue* GL calls — the driver does the work later — so glass is judged by time per frame and by late frames, not by that slice. The rules that would have saved the afternoon: **compare the same number of runs on each side; measure pace with a benchmark that does nothing but draw; and before bisecting a regression, check that the build you measure with behaves like the build you ship.**

### L-0014 — Glass drawn in the wrong place at the window's edge: a paint callback's viewport is not always the rectangle you asked for

- **Date:** 2026-11-24
- **What happened:** The owner sent a screenshot of a glass button, partly off the right edge of the window, drawn wrongly. Every glass control that hung off any edge of the window had been drawn like that since the material was written.
- **Root cause:** The shader treated the viewport egui hands a paint callback as the control's whole rectangle and put the glass shape at its centre. egui clamps that viewport to the window (`ViewportInPixels::from_points`), so for a control hanging off an edge it is only the part on screen — and the shape was centred in that part. Nothing in the gallery or the screenshots ever put glass at the window's edge, so it was never seen.
- **Fix:** The callback computes where the control's centre really is, from its unclamped rectangle, and passes it to the shader (`u_panelCenter`). Wrapping rows also stop at the visible edge now (`layout::wrap`), which is what had pushed the button there.
- **Guard:** `a_panel_hanging_off_the_window_keeps_its_centre_where_it_is` covers the arithmetic. The general rule: **when a framework hands back a rectangle, read how it derives it before assuming it is the one passed in** — clamping to the screen is common. And look at the edges: narrow the window when taking screenshots of a page, not only the comfortable size.

### L-0013 — A switch that did nothing for a day: `Context::add_font` ignores a font it already knows

- **Date:** 2026-11-24
- **What happened:** The dev gallery's Typography page had a "UI font" switch that was meant to make any candidate typeface the font of the whole app. It never did anything. The owner compared fonts with that page and chose one. The side-by-side samples on the page were real (each candidate under its own family name), so the choice stands — but the switch, and the claim that "every component switches at once", were false from the day they were written.
- **Root cause:** `egui::Context::add_font` returns early when a font with the same *name* is already installed, without looking at the families asked for. Every candidate was registered up front for the samples, so asking again with the UI families added was silently dropped. The only test covered a pure function that listed the intended bindings; nothing asked egui what it had actually bound, and nobody clicked the switch and looked.
- **Fix:** `ui/fonts.rs` keeps its own record of what is installed and gives egui a complete `FontDefinitions` through `Context::set_fonts` on every change. Control labels got their own family the same way.
- **Guard:** `switching_the_ui_font_works_after_the_first_frame` switches on a context that has already drawn a frame — the condition under which it failed — and reads the result back from egui's live definitions, not from our own intent. The general rule: **test a setting by reading back what it changed, from the thing it changes**; a test of the request is not a test of the effect. And a UI control is not done until it has been clicked and its effect seen.

### L-0012 — The text renderer silently dropped kerning: check what the renderer supports before judging (or blaming) a font

- **Date:** 2026-11-23
- **What happened:** While choosing a UI font, research into egui 0.34.3's text code found it reads only the legacy `kern` table and has no code for `GPOS`, where every modern font keeps its kerning. The bundled Inter has `GPOS` only, so it had been drawn with no kerning at all since it was added. Nobody had noticed; a font comparison done on that version would have compared spacing bugs, not typefaces.
- **Root cause:** A font was chosen from how it looks elsewhere, without checking what our renderer actually does with it. Dependencies were also three minor versions behind — egui 0.37 shapes text properly.
- **Fix:** Upgraded egui / eframe / egui_glow 0.34.3 → 0.37.0 (features/0008 Appendix C). Still missing in 0.37: any way to switch OpenType features on, so tabular numerals need a font that has them by default.
- **Guard:** Before picking or judging a font, read the renderer's own code for kerning, hinting and feature support (features/0008 Appendix C.1 is the checklist). And keep dependencies current, as [doc 06 §6.1](06-RUST-GUIDELINES.md) already says — this one cost visible quality for months.

### L-0011 — "Images lag the UI" was mostly the debug build: measure optimized before designing a fix
- **Date:** 2026-11-23 · **Type:** debugging methodology · **Severity:** med (nearly built machinery for a problem that wasn't there)
- **What happened:** the owner felt image loading lag the UI. The logs agreed: 45–75ms frames as posters arrived, with almost no time in our own UI code. I wrote that up as "likely texture uploads on the UI thread" and proposed a per-frame upload queue as the fix.
- **What measurement showed:** every number so far in this investigation had come from a plain debug build. In an optimized build with the same tools, uploads cost about a millisecond per megabyte, browsing cards ran at 144fps with 99.5% of frames on time, and "opening a card takes 85ms" was 7ms. The 45–75ms was the *dependencies* — egui's tessellation and layout, font rasterization — compiled unoptimized. [docs/14 §14.4](14-DEV-ENVIRONMENT.md) had said "debug builds of egui/video are misleadingly slow" all along; nothing made it easy to act on, because the profiler only existed in debug builds.
- **Root cause:** two gaps. No optimized build carried the dev tools, so the only measurable build was the misleading one. And the owner's everyday build *was* that build — so the lag was real to them even though it was not real in the product.
- **Fix:** `[profile.perf]` (release + debug assertions) so the profiler runs optimized; `[profile.dev.package."*"] opt-level = 3` so everyday `cargo run` gets optimized dependencies (after which the everyday build also browses at ~144fps, 99.7% on time). The profiler gained an `egui_pre_paint` slice and a per-frame count of texture bytes, so "is it the uploads?" is answered by a number. The upload queue was still built, smaller than planned (1MB a frame), because one measured frame did spend 8ms on a 2MB burst — but as a bound on a real, modest cost, not as the cure for a 75ms stall that did not exist. **Applied retroactively?** partly — the *fixed* behaviour from Rounds 7–9 was re-measured on the `perf` build and holds (Round 10's table). Their "before" numbers were never re-measured optimized; they were waits on a timer (mpv's 40ms and 200ms), which optimization does not shorten, but that is an argument, not a measurement.
- **Guard against recurrence:** [docs/14 §14.7](14-DEV-ENVIRONMENT.md) opens with the two builds and says which one counts; `tools/dev/perf-run.ps1` prints the build it measured and its examples use `-Profile perf`; the Definition of Done ([doc 09 §9.6](09-PROJECT-RULES.md)) names the `perf` profile.
- **Refs:** [features/0006](../features/0006-ui-reset-and-card-grid.md) "Round 10"; root `Cargo.toml` profiles; [ADR-0006](decisions/0006-ui-thread-never-waits.md).

### L-0010 — A blocking call into mpv from the UI thread waited on the UI thread itself
- **Date:** 2026-11-23 · **Type:** bug (threading) + debugging methodology · **Severity:** med
- **What happened:** the window froze for 210–235ms every time the fullscreen player was closed or a detail card reopened, and for ~250ms the first time any card with a trailer was opened. Found by the frame profiler on its first run ([docs/14 §14.7](14-DEV-ENVIRONMENT.md)), which attributed the time to `player::load` (`loadfile`), `player::video_ready` (a `width` property read) and player creation — not to rendering.
- **Root cause:** mpv's client API calls are synchronous: they wait for mpv's core. When mpv has handed the render API a frame, its video thread waits for that frame to be *rendered* — which only our UI thread does — giving up after 200ms. So a client API call made from the UI thread at that moment waits on the core, which waits on the video thread, which waits on the caller; the "stall" is mpv's own 200ms timeout plus change. The first guess ("mpv is slow while it tears a stream down") was wrong, and the measurement that showed it: made from another thread, the *same* calls never took 50ms in any run. The 250ms was separate and simpler — creating mpv (its hardware-decode interop) lazily, inside the first paint that needed it.
- **Fix:** the UI thread no longer calls mpv's client API at all (`player/control.rs`): commands are queued to a control thread; "is there a picture yet" comes from an events thread (`PlaybackRestart`) rather than a property read; loads are numbered so a queued command for a stream the user has already left is dropped instead of applied to the wrong one. `player::service` runs every frame to create the player on the app's first frame and to keep answering mpv when no video surface is on screen, and mpv's update callback wakes a sleeping UI. **Applied retroactively?** yes — every `mpv.command`/`set_property`/`get_property` call site in `player.rs` (seven) moved; none remain on the UI thread.
- **Measured** (standard scenario, before → after): worst frame while closing/reopening 237ms → 51–63ms; first card open no longer carries the 250ms; steady playback 143.9–144.0fps with 0–1 late frames in 10s either way. What is left in those 51–63ms is mpv rendering the *first frame* of a newly loaded stream (28–59ms, once per load) — real work on the UI thread, not a wait.
- **Also learned:** (1) a test run can be contaminated by a person. One run showed playback "stopping" on its own; the log showed a card opened with no automation command beside it — the owner had clicked in the test window. Check for that before explaining an anomaly (`trailer: card opened` lines without a matching `automation: opened card`). (2) An A/B can refute your own fix's story: the per-frame `service` pump was added on the theory that it removed the wait; turning it off changed nothing measurable, so its doc comment now says it is there for API correctness, not because a number demanded it.
- **Guard against recurrence:** `player.rs`'s module doc states both rules (render must not block; no client API from the UI thread) and why; `control.rs`'s module doc gives the wait chain; a unit test pins the stale-command rule; and the profiler's `ui_screen` slice makes any blocking call that creeps back into a frame show up by name in `tools/dev/perf-run.ps1`.
- **Refs:** [features/0006](../features/0006-ui-reset-and-card-grid.md) "Round 9"; `crates/app/src/player.rs`, `crates/app/src/player/control.rs`; mpv `render.h` (`MPV_RENDER_PARAM_ADVANCED_CONTROL`, `mpv_render_context_update`).

### L-0009 — mpv's `render()` wasn't slow, it was waiting: read the API's own docs before engineering around a number (corrected 2026-11-23)
- **Date:** 2026-11-23 · **Type:** bug + debugging methodology + reversed-decision · **Severity:** high
- **What happened:** During playback the whole app ran at the video's frame rate (~24fps on a 143Hz monitor), and resizing the window while a film played was badly laggy. `render_ctx.render()` (libmpv's render API, called from `player::paint`'s GL callback on the UI thread) measured 38-40ms per call, every call.
- **What this entry originally said (wrong):** that `render()` has a *fixed ~35-40ms cost* that "belongs on its own thread". On that belief the render calls were moved to a background thread with a second, object-sharing WGL context, and this entry declared the lag fixed on the strength of one measurement: `app_fps` ~34-42 against `mpv_fps` ~24. The owner's own testing contradicted it the same day ("still locked to 24fps… when resizing while watching it lags hard").
- **Root cause (corrected):** the 38-40ms was never work. By default mpv hands each frame to the render API up to 50ms early (`video-timing-offset`) and then **blocks inside `render()` until that frame's display time** — at 24fps, almost exactly one frame interval. mpv's header says so in as many words, and so does the doc comment on `libmpv2`'s own `render()`: *"This will limit your rendering to video FPS. You can prevent this by setting the "video-timing-offset" global option to 0."* Nobody read it; the number was treated as a cost to be moved rather than a behavior to be understood. Everything else followed from that:
  - The background thread still held `PLAYER`'s mutex for the whole wait, and the UI thread took that same mutex every frame — via `is_loaded`/`video_ready`, and via `dev_automation::pump` calling `player::force_mute` **every frame**. So the measuring tool was itself part of what was being measured, and the UI stayed tied to the video's rate.
  - The UI thread sampled a texture the other context was still drawing into, with nothing synchronizing the two — the "flashing black → video frame" the owner then reported.
  - mpv's render context was created with one GL context current and used with another, outside what its API allows, and textures were deleted on one thread while possibly bound on the other (a `GL_INVALID_OPERATION` seen once in the log and never run down).
- **Evidence:** A/B on one binary, toggling only that option, same automated scenario ("Alien: Covenant", RTX 3080, `nvdec`, 143Hz): steady fullscreen playback `app_fps` 40.9 → 144.0; resizing during playback 25.1 → 142.2; `render()` calls over 8ms in 12s of steady playback 288 → 0. With no video at all, resizing ran at ~142fps — window resizing never had a cost of its own.
- **Fix:** `video-timing-offset=0` (`PlayerState::new`), and the background thread, second WGL context, shared-texture handoff and deferred-delete machinery all **deleted** — `render()` is back on the UI thread, in egui's own context, where it now costs ~1ms (max 3.3ms in steady playback). `force_mute` is remembered by the player instead of re-sent every frame. **Applied retroactively?** yes — `player.rs` rewritten and split (`player/surface.rs`); `dev_automation.rs`; the `Win32_Graphics_Gdi` feature that only the second context needed is gone. Verified on the final code, measured phases only: steady fullscreen 143.7-144.4fps for 12s (worst gap between frames 9.1ms); continuous resize during playback 137-145fps (avg 143.6) for 8s, each resize step answered in 18ms on average against 90ms before; no GL errors in the log; 12 screenshots taken mid-resize over bright content (7 playing, 5 paused) with no black frame among them.
- **Not perfect — what's left:** a render at a size mpv hasn't rendered before costs ~9-12ms here (it rebuilds its scaler passes), so the first sweep of a resize and the preview→fullscreen zoom each drop the odd frame (worst gap seen 32ms once, typically ≤22ms; ~126fps during the zoom). `player::RESIZE_REDRAW_INTERVAL` bounds how often that can happen. On a much weaker GPU, or with software decoding, `render()` on the UI thread could cost more than this; a render thread done properly (context created on that thread, double-buffered handoff with a sync fence) is the fallback if that ever shows up in `render_ms_max`. The ~0.2s freezes on closing the player turned out to be a different problem — see L-0010. Also found and **not** fixed (separate, older bug): the first trailer load after launch gets HTTP 403 from the resolved stream URL and never shows; later loads of the same URL work.
- **Guard against recurrence:**
  - The option carries a comment at its one call site quoting mpv's documentation and the before/after numbers, and the module doc of `player.rs` leads with it.
  - The frame profiler that replaced `dev_fps` (`dev_perf`, [docs/14 §14.7](14-DEV-ENVIRONMENT.md)) records every frame's gap and what the UI thread spent it on, separates frames the app was trying to draw from idle ones, logs a `jank:` line naming the cause of each late frame, and has a one-command scenario (`tools/dev/perf-run.ps1`) that includes resize-while-playing. An averaged frame rate hid both the stall and its cause; a steady stream of ~40ms `mpv_render` slices means the blocking is back.
  - Method, for any performance claim from now on: (1) read the library's documentation for the call that is slow before measuring around it; (2) say what "fixed" would look like before measuring — 34-42fps on a 143Hz display was never it; (3) check the measuring tool isn't on the path being measured; (4) measure the scenario the report describes (resize while playing), not only the easy control; (5) prefer an A/B that changes one thing.
- **Refs:** [features/0006](../features/0006-ui-reset-and-card-grid.md) "Round 6" (superseded) and "Round 7"; `crates/app/src/player.rs`, `crates/app/src/player/surface.rs`; mpv `render.h` (`mpv_render_context_render`, `MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME`).

### L-0008 — A blank-screen rendering regression turned out to be the environment, not the code
- **Date:** 2026-11-23 · **Type:** debugging methodology · **Severity:** low (cost real time chasing the wrong cause, not a shipped bug)
- **What happened:** While adding the libmpv player integration (features/0005), self-captured screenshots of the real app started coming back solid black — on both the real-server path and the already-working dev-preview path. The natural suspicion was the new `libmpv2`/`windows-sys` linkage (a 121MB vendored `libmpv-2.dll` is an unusually large, "fat" build, and DLL-load-time symbol collisions with OpenGL loading are a real category of bug).
- **What actually happened:** Removing the entire mpv integration (module, dependencies, vendored lib) as an isolation test did **not** fix the black screen — it persisted with zero mpv code present. Launching a completely unrelated, previously-confirmed-working binary (`jellyrs-egui-spike`'s own exe, untouched this session) on the same monitor **also** failed to render — one went solid black, the other solid white. Confirmed with two independent capture methods (`PrintWindow` and a raw `BitBlt` screen-region grab) to rule out the capture technique itself being broken.
- **Root cause (corrected):** originally written up as "an environment/
  display/GPU-state issue" — that diagnosis was itself wrong. The actual
  cause, confirmed later the same session: **the user's PC was locked**
  (Windows blanks every monitor on lock, which is indistinguishable from a
  GPU/driver fault from screenshots alone — a plain Notepad window and an
  unrelated binary both went blank too, exactly as a real hardware issue
  would look). Not a defect in any of the day's code changes either way, but
  the specific "GPU/environment" diagnosis was a misdiagnosis, not just an
  unresolved unknown.
- **Guard against recurrence:** when a previously-working visual verification
  suddenly goes blank/black mid-session, **first rule out the simplest cause
  — the screen being locked or the monitor asleep** (ask the user, or check
  session-lock state if possible) before escalating to "test a known-good,
  unrelated binary" or any deeper GPU/driver investigation. A locked screen
  and a genuine rendering fault produce identical blank screenshots, so the
  cheap check must come first, not after an isolation test.
- **Refs:** [features/0005](../features/0005-player-mvp.md) (its Decision log has the full blow-by-blow), [features/0006](../features/0006-ui-reset-and-card-grid.md).

### L-0007 — New GL texture memory left uninitialized shows through as stray colors at edges
- **Date:** 2026-11-22 · **Type:** bug (rendering) · **Severity:** low (cosmetic, but easy to misdiagnose as a math bug)
- **What happened:** A stray color seam appeared right at a glass panel's exact right edge, only at the window's true boundary. Looked like a shape/math bug at first.
- **Root cause:** the capture texture was allocated with `PixelUnpackData::Slice(None)` (no initial data), leaving its GPU memory as whatever garbage was already there. Wherever a panel's capture region didn't *exactly* cover the allocated size (e.g. a 1px viewport/framebuffer rounding at a window's true edge from DPI scaling), that uninitialized memory showed through directly.
- **Fix:** always allocate capture textures with a defined fill (`vec![0u8; w*h*4]`, opaque black), never `Slice(None)`. Also inset capture rects 1–2px from a window's true edges as a second, independent guard against the rounding itself.
- **Guard against recurrence:** `widgets::glass::ensure_texture`'s doc comment states this explicitly; any future capture-texture code in the crate should follow the same rule.
- **Refs:** [features/0003](../features/0003-liquid-glass-material.md), [ADR-0005](decisions/0005-liquid-glass-unsafe-scope.md).

### L-0006 — A profile term left non-zero outside its valid domain silently dominated the whole shape
- **Date:** 2026-11-22 · **Type:** bug (shader logic) · **Severity:** high (the material looked flat/wrong by design, not by a visible glitch — easy to mistake for "this is just how it looks")
- **What happened:** The Liquid Glass material's "looks flat" / "I can see the center clearly" symptom — full-strength bending and specular highlight visible even at a shape's dead center, when it should fade to near-zero there.
- **Root cause:** the outer-refraction-band weight was computed as `quarterCircleProfile(clamp(outsideDist / bevel, 0, 1))`, where `outsideDist = max(sdEdge, 0.0)`. That expression is `0.0` for **every** point inside the shape — not just points "near" the boundary — so `outerT` was always `0`, and `quarterCircleProfile(0) == 1.0` (the profile's value *at* the rim, not "no effect"). The outer term was therefore evaluating to full strength across the *entire* interior and dominating `max(innerProf, outerProf)` everywhere, including dead center.
- **Fix:** gate the term explicitly on actually being outside: `outerProf = sdEdge > 0.0 ? quarterCircleProfile(outerT) : 0.0`. A distance clamped to a boundary (here, `max(x, 0.0)`) reading as `0` does not mean "at the boundary" — it means "anywhere on the clamped side," which is a much larger set than intended.
- **Diagnosed via:** a dedicated debug-visualization shader mode (`u_debugMode` uniform, toggled via an env var read at startup rather than a keypress, specifically to avoid stealing window focus from whatever else was on screen) that rendered the raw profile term as grayscale — made the "full white across the whole interior" bug immediately visible instead of guessing from the composited result.
- **Guard against recurrence:** any future SDF-derived profile term must be reviewed for what its driving distance actually equals away from the boundary it's meant to gate, not just at the boundary itself. `widgets::glass`'s shader comment calls this out at the exact line.
- **Refs:** [features/0003](../features/0003-liquid-glass-material.md), [ADR-0005](decisions/0005-liquid-glass-unsafe-scope.md).

### L-0005 — Two independently-singular gradient fields don't cancel each other's singularity by blending
- **Date:** 2026-11-22 · **Type:** bug (shader logic) · **Severity:** med (visible crease/triangle artifact, several fix attempts before the real cause was found)
- **What happened:** A visible crease/triangle artifact at a rounded shape's medial axis (both diagonals for a square, the exact center for a circle) survived two separate attempted fixes (blending the exact analytic SDF gradient with a radial gradient at increasing weights).
- **Root cause (two compounding bugs, found in sequence):** (1) the *exact* analytic gradient of a rounded-box SDF has a genuine mathematical discontinuity along the medial axis — blending it with a second field that is *also* singular at the same point doesn't remove the discontinuity, since both vanish/flip at the same location. (2) Separately, the specular term's `pow(dot(normal, light), specPower)` amplified any tiny residual direction jitter in that gradient far more than the (linear) refraction offset did, turning a barely-visible wobble into a sharp visible triangle — confirmed by disabling specular entirely and observing clean rendering.
- **Fix:** (1) replace the exact analytic gradient with a *finite difference* of the SDF using a step size scaled to the shape's own size (matching Apple's documented "smoothness: 8" parameter) — this is the real documented technique, not a workaround; a finite-difference step naturally averages over the sharp transition instead of reporting it exactly. (2) decouple the specular term's normal to use a separate, purely-radial gradient (singular only at the exact center, where the profile weight is already ~0) instead of the box-SDF gradient used for refraction.
- **Guard against recurrence:** when two fields each have their own singularity, suspect that blending them won't fix either; isolate each shader term independently (toggle it off) before concluding a visible artifact comes from "the gradient" generically — it narrowed this from "the gradient is wrong" to "specifically the specular term's coupling to it is wrong."
- **Refs:** [features/0003](../features/0003-liquid-glass-material.md), [ADR-0005](decisions/0005-liquid-glass-unsafe-scope.md).

### L-0004 — RustRover's Cargo run failed to link (`cannot find -lshlwapi`) — wrong MinGW on the IDE's PATH
- **Date:** 2026-06-16 · **Type:** bug (toolchain/config) · **Severity:** med (blocked running from the IDE; the CLI build was fine)
- **What happened:** `cargo build`/`clippy`/`test` from the shell were all green, but launching the app from RustRover's Cargo **run configuration** failed at link time: ``ld: cannot find -lshlwapi`` (a Windows import lib pulled in by `arboard`/`eframe`).
- **Root cause:** the `x86_64-pc-windows-gnu` target drives linking through `x86_64-w64-mingw32-gcc`, resolved from the **invoking process' PATH**. The shell resolves the **WinLibs** gcc (complete — it has `libshlwapi.a`); RustRover's process PATH resolves a *different, incomplete* MinGW that lacks the Windows import libs. Same project, same toolchain target — links from the CLI, not from the IDE.
- **Fix:** pin the linker to the known-good WinLibs gcc in **`.cargo/config.toml`** (`[target.x86_64-pc-windows-gnu] linker = "…/winlibs/mingw64/bin/x86_64-w64-mingw32-gcc.exe"`). cargo reads it on every invocation, so the shell and RustRover now link against the same complete toolchain. **Confirmed:** the app builds and launches from the "Run jellyrs" config. **Applied retroactively?** n/a. Machine-specific (absolute path) ⇒ **gitignored** (like `.mcp.json`).
- **Guard against recurrence:** documented in [docs/14 §14.1](14-DEV-ENVIRONMENT.md); a wrong/missing import lib re-surfaces as an immediate, explicit ``cannot find -l…`` error, so it can't pass silently. Alternative real fix: ensure WinLibs is first on RustRover's PATH (relaunch the IDE from an environment that has it).
- **Refs:** [ADR-0003](decisions/0003-windows-toolchain.md), [docs/14 §14.1](14-DEV-ENVIRONMENT.md).

### L-0003 — RustRover MCP never connected: the stdio bridge can't open a loopback NIO selector
- **Date:** 2026-06-15 · **Type:** bug (tooling) · **Severity:** med (blocked the IDE/MCP integration; not the build)
- **What happened:** The `rustrover` MCP server (configured in `.mcp.json`) showed as "connecting" at session start but its tools never appeared. The config looked correct — paths valid, RustRover running, the MCP server listening on the configured port 64342.
- **Root cause:** The configured transport was JetBrains' **stdio bridge** (`com.intellij.mcpserver.stdio.McpStdioRunnerKt`, run via RustRover's bundled JBR `java`). Run directly, that bridge dies at startup with `java.io.IOException: Unable to establish loopback connection` in `sun.nio.ch.PipeImpl$Initializer.init` — a freshly-spawned JBR `java` can't create the **loopback self-pipe** its ktor NIO selector needs. The failure is on a worker thread, so the bridge's main thread then hangs "connecting" forever → no tools. Verified the failure is **independent of** the selector provider (`WEPollSelectorImpl` *and* the classic `WindowsSelectorImpl` both fail), `-Djava.net.preferIPv4Stack`, and the Claude Code tool sandbox (reproduced with it disabled). RustRover itself (same JBR, already running) and Rust/.NET loopback all work — so it's specific to newly-spawned JBR `java`, most likely **security/firewall software blocking the JVM's loopback self-connection**.
- **Fix:** Bypass the bridge entirely. RustRover's MCP server also exposes a standard **MCP HTTP+SSE** endpoint, so point Claude Code at it directly: `{"type":"sse","url":"http://127.0.0.1:64342/sse"}`. Verified end-to-end with a manual handshake (GET `/sse` → `event: endpoint`; POST `initialize` → `serverInfo: "RustRover MCP Server" 2026.1.3`, `tools` capability). **Applied retroactively?** yes — `.mcp.json` switched to SSE; [docs/14 §14.3](14-DEV-ENVIRONMENT.md) rewritten (SSE primary; explicit warning against the stdio bridge). *Takes effect on the next Claude Code session (MCP loads at session start).*
- **Guard against recurrence:** [docs/14 §14.3](14-DEV-ENVIRONMENT.md) now documents SSE as the config and warns off the stdio bridge, with a one-line `curl http://127.0.0.1:64342/sse` smoke check. (A stronger mechanical guard isn't possible — `.mcp.json` is gitignored/machine-specific.)
- **Refs:** [docs/14 §14.3](14-DEV-ENVIRONMENT.md).

### L-0002 — `rust-toolchain.toml` `channel = "stable"` selected the linker-less MSVC toolchain
- **Date:** 2026-06-15 · **Type:** bug (config) · **Severity:** med (caught at scaffold, before it broke a build)
- **What happened:** The M0 scaffold called for pinning `channel = "stable"`. On this machine a bare `channel = "stable"` resolved to **`stable-x86_64-pc-windows-msvc`**, *not* the intended GNU toolchain — even though `rustup`'s **default toolchain** was `stable-x86_64-pc-windows-gnu`. The MSVC toolchain has no linker installed here (the entire reason for [ADR-0003](decisions/0003-windows-toolchain.md)), so taking the instruction literally would have failed every build with ``linker `link.exe` not found``.
- **Root cause:** `rustup` tracks two independent settings — the **default toolchain** (set to GNU by the env setup) and the **default host triple** (left at the install default, `…-msvc`). A bare channel name in `rust-toolchain.toml` resolves against the **default host**, not the default toolchain, so it picked MSVC. Verified empirically before writing the file.
- **Fix:** Aligned the host with ADR-0003 via `rustup set default-host x86_64-pc-windows-gnu`, so the portable `channel = "stable"` now resolves to GNU here — and still resolves correctly per-OS for future macOS/Linux contributors and CI, unlike hard-coding `stable-x86_64-pc-windows-gnu` in the committed file. **Applied retroactively?** n/a (first code). Verified: bare `channel = "stable"` → `stable-x86_64-pc-windows-gnu`; the workspace builds, links, and runs its tests with no MSVC tooling (ring TLS included).
- **Guard against recurrence:** documented in [docs/14 §14.1](14-DEV-ENVIRONMENT.md) (the Windows default-host must be GNU); the committed `rust-toolchain.toml` carries a comment pointing here. A wrong host re-surfaces immediately as a hard linker error on the first build — it cannot pass silently.
- **Refs:** [ADR-0003](decisions/0003-windows-toolchain.md), [docs/14](14-DEV-ENVIRONMENT.md), [features/0001](../features/0001-server-connection-and-login.md).

### L-0001 — Initial "no async runtime" choice was reversed
- **Date:** 2026-06-15 · **Type:** reversed-decision · **Severity:** med (caught at planning, before code)
- **What happened:** Planning first chose **no async runtime** (blocking `ureq` + threads); on review it was reversed to **Tokio + `reqwest`**. *The decision and its full rationale live in [ADR-0002](decisions/0002-async-runtime.md) — not repeated here.*
- **Retroactive fix (what this log uniquely records):** the reversal was swept across **all** docs (02, 03, 04, 06, 07, 09, 10, 12, AGENTS.md, features/0001, README) so no stale `ureq`/no-runtime references survive as the current plan — only deliberate rejected-alternative framing.
- **Guard against recurrence:** the [dependency budget](03-TECH-STACK.md#38-dependency-budget--what-each-major-choice-costs) now frames runtime/dep choices on multiple axes.

> **Meta-lesson (the generalizable takeaway — the reason this is a *lesson* and not just an ADR):** weigh a dependency/architecture decision on *all* the axes that will matter later — ecosystem fit, cancellation/lifecycle, future features — not just the one salient today (here, dep count). Pressure-test load-bearing choices against the roadmap before committing.

<!-- Add new entries ABOVE this line, newest first. -->

---

*See also: [ADRs](decisions/) (decisions), [09 — Project Rules §9.12](09-PROJECT-RULES.md) (the retroactive-fix + stay-current policy this log implements), [AGENTS.md](../AGENTS.md) (session hooks).*
