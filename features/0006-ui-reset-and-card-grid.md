# Feature 0006 — UI reset + the card grid's expand-to-detail interaction

- **Status:** **Closed (2026-11-29).** The reset happened and its lasting results are in use; the card grid and detail overlay it built were replaced and deleted. Specifically:
  - **Replaced:** the card grid (`library.rs`) by Home and its detail card ([features/0014](0014-home.md), `crates/app/src/home.rs`, `home/zoom.rs`); its demo items by preview data used only in scenarios. `library.rs` and its headless tests are deleted.
  - **Removed:** the yt-dlp trailer preview (`trailer.rs`) — trailers open in the browser ([features/0013](0013-detail-page-and-quick-switcher.md)). The "first trailer load gets HTTP 403" bug went with it.
  - **Kept:** the mpv lag fix (`video-timing-offset=0`, Round 7, docs/13 L-0009); mpv's client API off the UI thread (Round 9, `crates/player/src/player/control.rs`, L-0010); "the UI thread never waits" with its guards (Round 10, [ADR-0006](../docs/decisions/0006-ui-thread-never-waits.md)); optimised dependencies in the everyday build (L-0011); the frame profiler (`crates/app/src/dev_perf.rs`).
  - **Gone tools:** the `dev_automation` command file and `tools/dev/*.ps1` used in Rounds 5–10 were replaced by the scenario runner ([features/0007](0007-agent-test-harness.md)).
- **Milestone:** M1 (foundational UI work, pulled forward)
- **Owner / last worked by:** AI agent on 2026-11-23 (Round 10); closed 2026-11-29
- **Related docs:** [features/0002](0002-design-system.md) and [0004](0004-apple-native-shell.md) (dropped by this reset), [features/0003](0003-liquid-glass-material.md) (the glass, kept), [features/0008](0008-ui-foundation-and-motion.md) (what the UI is built from now), [docs/13](../docs/13-LESSONS-LEARNED.md) L-0008 to L-0011

## Goal

The owner explicitly dropped the whole post-0002 UI direction ("remove
everything we have... besides the glass stuff we made") and asked to design
the new UI from a single interaction outward: clicking a poster card (e.g.
"Friends") should smoothly pan/grow into a detail card about it, not
navigate away. This feature is that reset plus that first interaction.

## Resume here 👈

**Closed; nothing to resume here.** Open items that started here and where they live now:
- The small hitches the profiler still names (28–59 ms on the first frame of each new stream; the first card open of a session) — not re-measured since Home replaced the grid; [features/0015](0015-player.md) is the place for player work.
- The concurrent-reopen hang from Session 5 (History, "Round 5") was never reproduced again.
- Frame pacing while resizing during playback (96–98 % on time, Round 10) is unchanged.

Paths in the History are the ones of the day: `crates/app/src/player.rs` and `player/…` are now in `crates/player/src/`, `widgets/…` and `motion.rs` became `crates/ui/src/`, `library.rs` and `trailer.rs` are deleted.

## History

The round-by-round record of this feature, unchanged apart from heading levels. Commands that drove `dev_automation` or `tools/dev/*.ps1` no longer work.

### Scope

**In scope:**
- Deleting `shell.rs`, `home.rs`, `theme.rs`, and the old
  `widgets::{button, input, icon}` — everything from the dropped "jelly" →
  Apple-native shell lineage except `widgets::glass`, `widgets::shapes`, and
  `motion.rs`, which the owner explicitly kept.
- A new `library.rs`: a poster grid (real `HomeData::latest` items when
  connected, a small static demo set otherwise) with a click-to-expand
  "shared element" transition into a detail overlay (title, subtitle,
  synopsis, a Play button, a close control, click-outside-to-close).
- `Client::direct_stream_url`'s Play button still wires into the existing
  mpv player (features/0005) — expand → Play → full-bleed playback.
- A real `Overview` field end-to-end: `api::BaseItemDto.overview` (new,
  requested via `fields=Overview` on the list endpoints) → `MediaCard.overview`
  → the detail card's synopsis text.
- Fixing the glass material's `Clear` preset, which read as frosted, not
  clear (separate quick fix, same session — see Decision log).

**Out of scope (explicitly, to avoid creep):**
- Any new chrome/titlebar/navigation (window is back to plain OS decorations
  for now — movable/closable, nothing more). The owner wants to design more
  concepts before that's rebuilt.
- Multi-account switching UI (`SwitchAccount`/`AddAccount`/`CancelAdd`) —
  it was shell-only chrome with no replacement yet; the backend
  (`Config::accounts`, `set_active`) is untouched and intentionally marked
  `#[allow(dead_code)]` pending its return.
- Hero/resume/next-up rows, library tiles — `library.rs` only renders
  `latest` right now; the rest of `HomeData` is kept (also
  `#[allow(dead_code)]`) for the Home rebuild that follows.
- Real typography/color design — this is deliberately plain egui styling.

### Design / approach

- **Crates/modules touched:** `crates/app/src/library.rs` (new),
  `crates/app/src/dev_art.rs` (new — placeholder gradient art, moved out of
  `app.rs`), `crates/app/src/widgets.rs` (now just `glass` + `shapes`),
  `crates/app/src/session.rs` (trimmed `ConnectedView`/`UiAction`, `Page`
  removed), `crates/app/src/app.rs` (rewired to `library::screen`, plain
  `connect_view`/`player_view`), `crates/app/src/main.rs` (module list,
  decorated window again), `crates/api/src/models.rs` + `client.rs`
  (`overview` field + `fields=Overview`), `crates/app/src/media.rs`
  (`MediaCard.overview`).
- **The transition itself:** the clicked card's rect is captured once at
  click time (`Selected::origin`). A `motion::spring_with` (`omega =
  2π/0.42s`, `zeta = 0.9` — slower/calmer than the glass material's own
  press spring, since this is a much bigger on-screen motion) drives a
  `0..1` progress that `lerp_rect`s between that origin and a centered,
  enlarged target rect. The same spring runs in reverse (target `0.0`) on
  close, and the `Selected` is only cleared once it's settled near zero —
  so closing plays the same animation backwards rather than just vanishing.
- **Why a plain rect-lerp, not a shape-morph:** the card's corners are
  already continuous (`widgets::shapes`) at both ends, so animating the
  bounding rect alone (not the corner radius or a path morph) was enough to
  read as "the same card growing," matching how iOS's own shared-element
  transitions work.

### Task checklist

- [x] Delete `shell.rs`/`home.rs`/`theme.rs`/old `widgets::{button,input,icon}`.
- [x] `widgets.rs` down to `glass` + `shapes`.
- [x] `library.rs`: grid + expand/collapse detail overlay.
- [x] `overview` end-to-end (API → `MediaCard` → detail card).
- [x] Play button → existing mpv player.
- [x] Fix the `Clear` glass preset (no black-floor lift, no blur, lighter tint).
- [x] `cargo fmt`/`clippy -D warnings`/`test` all green (36 tests).
- [x] **Visually verified**: dev-preview grid renders with continuous-corner
      gradient cards; click → smooth pan/grow into the detail card (title,
      subtitle, overview, Play button, close button) → close → back to the
      grid cleanly. Screenshots captured.
- [ ] Verify against a real server's `latest` items (not just dev-preview) —
      not yet done this session.
- [ ] Docs: this file. `docs/15-DESIGN-SYSTEM.md` still describes the
      dropped Apple-native shell, not this reset — not yet rewritten.

### Decision log

- 2026-11-23 — Owner: "drop everything... besides the glass stuff" →
  interpreted (and confirmed via `AskUserQuestion`) as keep `widgets::glass`,
  `widgets::shapes`, `motion.rs`; drop `shell.rs`/`home.rs`/`theme.rs`/old
  widgets entirely, not stash them behind `#[allow(dead_code)]`.
- 2026-11-23 — Window decorations turned back on (`main.rs`): the custom
  titlebar lived in the now-deleted `shell.rs`; an undecorated window with no
  replacement chrome would be unmovable/unclosable. Revisit once new chrome
  exists.
- 2026-11-23 — Dropped multi-account switching UI rather than hastily
  reimplementing it in the new, still-unstyled screen; backend kept
  (`Config::accounts`/`set_active`), explicitly marked for later.
- 2026-11-23 — Added `overview` (`BaseItemDto`, `fields=Overview` on
  `resume_items`/`next_up`/`latest_items`) — the detail card needs real
  synopsis text, and Jellyfin only returns it when explicitly requested.
- 2026-11-23 — Glass `Clear` preset fix: the black-floor lift (`face_black:
  0.125`) and a visible blur (`blur_lod: 0.2`) were what read as "frosted" —
  zeroed both and lightened the tint (`0.10` → `0.04` alpha) so Clear reads
  as genuinely see-through glass.

### Session 2 (2026-11-24) — follow-up fixes

- Split `draw_detail_content` into `draw_scrim`/`draw_close_button`/
  `draw_buttons_row`/`draw_tags_and_title`/`draw_description`/`draw_meta_row`
  to satisfy `clippy::too_many_lines`. All green again (`fmt`/`clippy -D
  warnings`/`test`, full workspace).
- Visually confirmed the new full-screen detail view in dev-preview (close
  chip, title, tags, Play/Add glass buttons, year/runtime/rating all render
  correctly) and against the real server (real posters, real metadata).
  Dev-preview's background showed visible 8-bit color banding when stretched
  full-screen — that's an artifact of the *synthetic gradient placeholder
  art* at 4x magnification, not a code bug; real server art didn't show it.
- Owner: `/Items/Latest` was mixing movies/shows — added
  `includeItemTypes=Movie` (client.rs), renamed the screen heading to
  "Recently Added Movies".
- Owner (repeated feedback — "still super frosted"): `control_style`
  (`regular_style` was reused for controls first and kept reading as
  frosted) — a new, much lighter `glass::control_style()` for Play/Add/Close
  (blur_lod 3.2→0.3, face_black 0.125→0.02, tint alpha 0.10→0.05, slightly
  more specular). Not yet re-confirmed by the owner after this change.

### Session 2, continued — more follow-up fixes

- **Fixed:** first-ever card click never animated — `motion::spring_with`
  seeds an unseen `id` at `target` itself (reasonable for hover/press, wrong
  for "play an opening animation the first time this id is ever used").
  Added `motion::reset_spring(ctx, id, pos)` and call it with `0.0` right
  when a `Selected` is first created (`library.rs::draw_grid`'s click
  handler), so the very first open always animates from a real 0, same as
  every later one.
- **Fixed:** `/Items/Latest` with `includeItemTypes=Movie` returned
  `latest_count=0` against the owner's real server (confirmed via a
  temporary `tracing::info!` in `on_home_data`, since removed) — that
  endpoint's own "latest" grouping didn't reliably honor the type filter.
  Switched `latest_items` to the documented, reliable `/Items` query
  (`Recursive=true&IncludeItemTypes=Movie&SortBy=DateCreated&SortOrder=
  Descending`, docs/04 §4.3) — confirmed `latest_count=18` against the same
  real server afterward.
- **Added a debug-only live glass-tuning panel** (`dev_glass_panel.rs`, new,
  `#[cfg(debug_assertions)]`-gated throughout so it compiles to nothing in
  release): a small floating window with one Clear↔Frosted slider (reusing
  `glass::style_from_intensity`) and an "Override control glass" checkbox,
  read via a `thread_local` from `library::control_glass` — lets the owner
  tune the control glass live on screen instead of a rebuild per guess.
  Owner first asked for per-parameter sliders with wide ranges; simplified
  down to the one slider on their own follow-up ("i just want a simple
  slider from clear <-> frosted").
- Made `widgets::glass::GlassStyle`'s fields `pub(crate)` (were
  module-private) so the debug panel can construct/read styles directly.

### Session 3 (2026-11-24) — dynamic glass legibility, scrim, layout revert

- **Reverted to the centered-card detail view** (owner: "Default view to
  centered card, with maybe a way to grow it to fullscreen in the future") —
  the full-screen takeover from earlier this session is out; `target_rect`
  is back to the original clamped-centered formula, corner radius no longer
  lerps to 0. Content-column layout constants (margin, column width) were
  re-tuned to suit a small floating card instead of a full window.
- **Fixed:** the poster/backdrop-cover texture lookup used a key order that
  always showed a flat `dev_art` placeholder in the big detail view even
  once the real art had loaded (grid showed real art, detail view never
  did) — real texture is now checked before the placeholder, not after.
- **Dynamic text/icon legibility on glass, properly researched** (owner
  explicitly asked for a research pass rather than another static hack —
  see the dispatched agent's findings, summarized below and in
  `widgets/glass.rs`'s new doc comments): added `glass::legible_foreground`,
  backed by an async (double-buffered PBO, 1-2 frame latency, never stalls)
  readback of each glass panel's own smallest mipmap level (an approximate
  average backdrop color) → a light-or-dark label color + a confidence-
  scaled halo. Per WWDC25 session 219 ("Meet Liquid Glass"), Apple's own
  documented mechanism is **element-level** light/dark flip + dynamic
  *shadow opacity* for uneven backdrops — not true per-pixel sampling — so
  a panel-average readback is a faithful approximation of what's actually
  documented, not just a convenient shortcut. `library.rs`'s
  `legible_glyph` now calls this for the close/play/add controls instead of
  a hardcoded white + fixed shadow.
- **Scrim is now real glass too**, not a flat alpha gradient: Apple's own
  wording ("it needs a dimming layer to darken the underlying content")
  confirms the owner's observation that Apple composites dimming *with* the
  glass material. `draw_scrim` now also runs a `regular_style` glass panel
  under its existing stacked-rect gradient (kept for the actual fade, since
  the shader has no gradient-mask support — a real smooth fade-into-glass
  would need shader work, noted as a known limitation, not done).
- Added a general research agent's full findings to `widgets/glass.rs`'s
  doc comments (`step_luma_readback`, `legible_foreground`) so the
  Apple-sourced-fact-vs-inference distinction this project already keeps
  elsewhere covers this too.
- **Known limitation, stated honestly (not oversold):** this is a
  panel-average, not true per-pixel, adaptive color — a sharply bisected
  backdrop (half bright/half dark under one label) can still read poorly on
  one half. 1-2 frame latency is invisible over static poster art; would
  need revisiting before ever placing a glass control over the live MPV
  player output.
- Still open, explicitly deferred: a true gradient-fade scrim (shader
  work), and the in-shader/glyph-mask true-per-pixel approach the research
  flagged as the "real fix" if full fidelity is ever needed.

### Session 3, continued — true smooth gradient, hover/press reactivity, cursors

- **Fixed visible banding for real:** stacked flat-alpha rects (any step
  count) always show hard edges since each rect is one uniform color.
  Replaced with `widgets::shapes::fill_smooth_vertical_fade` — a small
  vertex-colored mesh the GPU interpolates continuously, smoothstep-eased.
  Softer peak alpha + a longer feather zone too, per "its also way too
  harsh".
- **Wired up real hover/press reactivity on glass controls** — `control_glass`
  previously called `apply_dynamic` with hardcoded `hover: 0.0, press_scale:
  1.0`, so Liquid Glass's whole point (it visibly "wakes up"/lenses more
  under the pointer, dips slightly on press) never actually ran, despite
  `glass::step_interaction`/`GlassInteraction` already existing for exactly
  this. `control_glass` now does its own `ui.interact` and feeds the real
  `Response` into `step_interaction` (keeping `materialize` driven by the
  card's own expand progress, not `step_interaction`'s own spring).
- **Added pointing-hand cursors** on every clickable glass control and grid
  card (`on_hover_cursor`) — previously plain arrow, no hover affordance.

### Session 3, continued again — scrim color direction corrected, text-color flip reverted

Owner pushed back hard on two things, both backed by a close look at the
same real Apple TV reference screenshot:

- **"makes whatever behind is super saturated and bright... it needs to
  start below the tags/logo... the frosted transition also its not smooth
  at all"** → the scrim's color direction was wrong (black-tinted dimming,
  when the reference shows "a slight transition from clear -> light gray
  overlay... transparent grey with blurred bg"). Rebuilt `scrim_style` as a
  genuinely frosted (strong blur), light-gray-tinted, **uncapped-brightness**
  material (no more forcing things dark) — the actual darkening for text
  contrast now comes from `draw_scrim`'s gradient, which is a proper 3-stop
  fade (transparent → light gray, at a real non-zero alpha → near-black)
  instead of 2 stops: a naive transparent→near-black fade never actually
  shows gray, since alpha-0 colors are stored premultiplied-to-zero — any
  RGB at alpha 0 is invisible regardless, so the "light gray" moment needs
  its own real stop with real alpha to ever be seen. Implemented as two
  `fill_smooth_vertical_fade` calls back to back (transparent→gray over the
  feather zone, gray→near-black over the glass panel's own extent).
- **"I also think apple doesnt change colors of text but uses frosted
  effect more visible"** → reverted the dynamic per-panel light/dark label
  color flip from earlier this session. The WWDC25-sourced research behind
  it was real, but the owner's own concrete reference screenshot shows fixed
  white labels throughout, with legibility coming from the material's own
  visible presence, not adaptive color. `legible_glyph` is back to fixed
  white + a halo; `glass::step_luma_readback`/`legible_foreground` are left
  **defined but uncalled** (not deleted — a complete, tested subsystem,
  possibly worth revisiting for a future surface with much more extreme
  backdrop variance than a movie poster) with a doc comment explaining why
  they're dormant. `control_style` got a modest frost bump (blur/face_black
  up slightly) to compensate for no longer having the color-flip safety net.

### Session 3, continued a third time — found the real cause of the hard line

Owner's screenshot showed a still-very-visible hard horizontal line, despite
the smooth mesh gradient from the previous round. **Root cause:** it was
never alpha banding — it was `scrim_glass`'s own blur/refraction *panel*
having a real rectangular edge. A strong-blur glass panel is sharp above its
own boundary and blurred immediately below it, no matter how smoothly a
color/alpha gradient is drawn on top of it — that discontinuity in blur
itself *is* a hard line. Dropped the glass panel from the scrim entirely —
it's now a single plain 0%→100%-opacity gray `fill_smooth_vertical_fade`,
nothing else, per the owner's own exact framing. `scrim_glass`/
`glass::scrim_style` are removed from the call path (the latter left defined
in `glass.rs`, dead_code-allowed, in case a real glass scrim is revisited
with shader-level blur-fade support).

### Session 3, continued a fourth time — backdrop art instead of the poster

Owner asked "Do we have a poster without the logo?" — good catch: the
detail view was using the item's `Primary` image (the poster) as its big
background, but a poster is normally *designed* with the title baked into
the artwork, which duplicates/clashes with our own logo/title text on top.
Jellyfin items also carry a `Backdrop` image (`BaseItemDto.backdrop_image_tags`,
already returned by the browse endpoints we call, no `fields=` request
needed) — normally textless promotional art made for exactly this
"background behind other UI" use. `MediaCard` gained `backdrop_tag`; the
detail view now prefers Backdrop (on-demand fetch, same pattern as the
logo/bigger-poster fetches) and only falls back to the `Primary` poster for
items that don't have one. Split `draw_grid`'s click handler out into
`select_card` (clippy's `too_many_lines`, same as before).

### Session 3, continued a fifth time — resize/close bugs + a design-polish pass

Owner reported two more bugs in the same breath as asking for a dedicated
design pass, and explicitly said to fix the bugs regardless ("don't forget
the rest"):

- **"When resizing the screen, the animation back to the original position
  fails"** — `Selected.origin` was a `Rect` frozen at click time; if the
  window resized while a card was open, the grid's own columns/positions
  shift (`draw_grid`'s layout depends on `ui.available_width()`), so closing
  animated back to a now-stale position. Fixed with `LibraryState::card_rects:
  HashMap<String, Rect>`, refreshed for *every* card (even culled/off-screen
  ones — the rect is recorded before the `is_rect_visible` check) every
  frame in `draw_grid`; `draw_detail_overlay` reads the item's *current* rect
  from there instead of the frozen one (`sel.origin` kept only as a fallback
  for the one frame before `card_rects` is first populated).
- **"When closing the card it shows the wrong cover and jumps when its
  back"** — the detail view painted whichever art it preferred (backdrop >
  bigger poster > grid poster) for the *entire* open/close animation, but
  the grid only ever shows the plain `Primary`/`POSTER_REQ_W` poster — so
  the instant the overlay fully closed and handed back to the grid, the
  image could visibly swap to a different crop/image. Fixed by splitting
  `draw_card_art` into two layers: a base layer that's *always* the exact
  same texture/cache-key the grid itself uses (so there's never a mismatch
  to snap to), plus the richer backdrop/bigger-poster art as a separate,
  non-morphing crossfade on top (new `shapes::paint_continuous_texture_cover_tinted`,
  threading a `tint: Color32` through the existing cover/plain texture
  painters) whose alpha is tied to `t` — fully faded out again by the time
  `t` returns to 0, so there's nothing left to pop at the handoff.

Then dispatched a forked agent for the actual design-polish ask ("Make the
logo aligned, properly sized, padding, and such... make the bottom
cornered, and add the synopsis (thats missing) and make it a fully fleged
detail page") on top of the bug fixes above. It:
- Replaced the scrim's plain-rect mesh fade with
  `shapes::fill_continuous_rect_vertical_fade` — the fade mesh's own
  boundary is the card's exact continuous-corner shape (same points
  `fill_continuous_rect`/`paint_continuous_texture` already use), so the
  fade is naturally clipped to (and follows) the card's rounded corners,
  top *and* bottom, instead of squaring off the bottom like a plain rect
  always did (owner: "make the bottom cornered"). Takes `fade_top`/
  `fade_bottom` as separate parameters from the rect itself, so the color
  ramp can start partway down the card while the mesh shape — and so the
  rounding — still matches the full card at both ends.
- Found and fixed the actual reason the synopsis never rendered: the old
  vertical budget left a *negative* gap between the buttons row and the
  meta line (the description's own "is there room?" check always failed).
  Replaced the whole stack with an explicit bottom-up budget
  (`DESCRIPTION_H`, `BUTTON_H`, and four named `GAP_*` constants forming a
  deliberate spacing rhythm — tight within the logo/title/tags header
  cluster, progressively more air moving into the buttons row, the
  synopsis, and the meta line) instead of ad hoc per-call magic numbers.
- Widened the gap before the meta line specifically to clear the rating
  badge's own height (it hangs *above* its text baseline, so "clear the
  baseline" alone left it nearly touching the description), and gave the
  badge itself a bit more internal padding/height and a softer corner
  radius (4 → 6) to read less like an afterthought.
- Bumped the outer card margin slightly (a narrower, more consistent
  22–48px clamp instead of 20–56, which in practice only ever landed in a
  narrow 20–25px band for this card's actual size range anyway).
- Verified the new stack still fits comfortably within the card's min
  height (420px) with room to spare, and left `fmt`/`clippy -D warnings`/
  `test` green throughout.

### Session 3, continued a fifth time — fixed the image "flash" on open

Owner: "I don't like that the image flashes when you initially open a new
show, can we somehow do smart loading?" Root cause: the backdrop/bigger-
poster crossfade's alpha was tied to the card's expand progress `t`, but
that art is fetched on demand right as the card is clicked and routinely
takes longer to arrive than the ~0.4s expand animation — so whenever it
finished loading *after* the card had already opened, it just popped in at
whatever alpha `t` had already reached (often fully visible). Decoupled the
crossfade from `t` entirely: it now fades in on its own 0.3s timer
(`ctx.animate_bool_with_time`, keyed per item) starting from the moment
that specific texture actually becomes available, however late that is.
Had to seed that animation's state in `select_card` the same way as
`motion::reset_spring` — confirmed in egui's own source that
`animate_bool_with_time` has the identical "first use snaps straight to
the target, no animation" behavior as the custom spring did.

### Session 3, continued a sixth time — the flash fix broke closing

Owner: "It now broke the image when it goes back again" — the previous fix
animated the crossfade toward a hardcoded `true` whenever the enriched
texture was loaded, with no way to ever reverse; closing the card no longer
faded it back out, so it stayed fully visible all the way down to the small
grid-card size before vanishing abruptly — the "wrong cover" bug,
reintroduced on the close path instead of the open path. Fixed by animating
toward `sel.open` instead of a fixed `true`, so the same fade now reverses
the moment the card starts closing, independently of both the loading timer
and the expand spring `t`.

### Resume note as of Session 3 (2026-11-24)

> **2026-11-25:** the embedded trailer preview (yt-dlp) described above was **removed** in [features/0013](0013-detail-page-and-quick-switcher.md); trailers now open in the browser from the detail page. The first-trailer HTTP 403 bug went with it.

Both the resize-origin and wrong-cover-on-close bugs, plus the design-polish
pass above, are implemented and `fmt`/`clippy -D warnings`/`test` all green
(2026-11-24). **Not yet visually re-verified on screen** — do that next:
launch, click a card, and check:
1. Resize the window while a card is open (or closed, then reopen after a
   resize) — the open/close animation should track the grid's *current*
   card position, not jump to a stale one.
2. Open then close a card a few times — the art shown just before closing
   finishes should already match the grid's own poster crop (no visible
   "pop"/swap at the moment it hands back).
3. The scrim's bottom edge should follow the card's rounded corners, not
   square them off.
4. The synopsis should actually render now, with sensible spacing above the
   meta line and below the buttons row — not cramped against either.
5. Logo (if the item has one) vs. the plain-text title fallback — both
   should look considered, not just whichever renders by default for most
   items tested.

Still open, unchanged from before: quality/CC/subtitle/audio-type icons
remain intentionally out (needs real `MediaStreams`/`PlaybackInfo` data,
docs/05 §5.5 — still out of scope); `docs/15-DESIGN-SYSTEM.md` still needs
its full rewrite once the UI direction settles further.

### Session 4 (2026-11-24) — player preload + embedded preview + zoom-to-fullscreen

Owner: "I wanna do the player. I wanna sort of preload the first chunk of
the movie... I also want to make the top to be a video player, and make it
zoom into fullscreen when you click play." This is also the "maybe grow to
fullscreen in the future" idea noted at the end of Session 3 — it landed
this session, scoped to the Play button specifically (not a general
grow-the-card-itself gesture).

**`crates/app/src/player.rs`:**
- `load(url)` now *always* leaves the stream paused + muted (previously it
  set `paused = false`, i.e. autoplayed on load) — decoupling "loaded/
  buffering" from "actually playing out loud". This is what makes preloading
  safe: the detail card can call `load` the instant it opens without any
  sound or picture starting on its own.
- New `is_loaded(url) -> bool`, `video_ready() -> bool` (queries mpv's own
  `width` property — only populated once a real frame has decoded, so this
  is a real readiness signal, not a guessed delay), `commit_playback()`
  (unmutes + unpauses — the explicit "yes, actually play this now" step).
- `paint(ui, rect, alpha)` — added an `alpha` parameter; the blit shader
  (`BLIT_FRAG`) gained a `u_alpha` uniform and `paint` now enables standard
  alpha blending around the draw call. This is what lets the embedded
  preview crossfade in over the static poster using the exact same
  `animate_bool_with_time` pattern the backdrop-art crossfade already uses.

**`crates/app/src/library.rs`:**
- `select_card` now also computes `Selected.stream_url` (via
  `NetworkContext::client.direct_stream_url`) and calls `player::load` on it
  immediately — the preload. Seeds the new `"video_fade"` `animate_bool`
  id at `false` up front (same first-use-snaps-to-target fix already applied
  to `"enriched_art_fade"` and the expand spring).
- `draw_card_art` gained a third layer: once `player::is_loaded(url) &&
  player::video_ready()`, it crossfades the live mpv feed in over the art
  via `player::paint(ui, cur_rect, video_t)`, faded by `sel.open` (so it
  fades back out on close, same reasoning as the enriched-art layer).
  **Known limitation:** this is a raw GL quad, not the continuous-corner
  mesh the textures use, so the video's corners are square while the card's
  are rounded during the embedded-preview phase. Acceptable for now since it
  shrinks to 0 by the time it reaches fullscreen; worth fixing if the
  embedded preview turns out to be visually prominent in practice.
- Play no longer emits `UiAction::Play` directly. It sets a new
  `Selected.zooming = true`, which drives a second spring
  (`ZOOM_SPRING_ID`, same omega/zeta as the open/close spring) in
  `draw_detail_overlay` that grows `cur_rect` the rest of the way from the
  detail card's rect to the full window (`screen_rect`), shrinking
  `radius` to 0 as it goes, while the live video (already playing in the
  embedded surface) keeps rendering throughout — so the transition reads as
  one continuous zoom, not a cut. `UiAction::Play` is only emitted once
  `zoom_t >= 0.999`, handing off to the existing fullscreen `player_view`
  (which also calls `commit_playback()` — redundant if the stream was
  already committed, but ensures it always happens even if a fullscreen
  playback request ever skips the zoom in the future).
- The detail content (title/buttons/synopsis/scrim) now also fades out as
  the zoom progresses (`reveal` is multiplied by `(1.0 - zoom_t)`) — it's
  the detail card's own chrome, not the fullscreen player's, so it
  shouldn't still be sitting there mid-zoom.

**Verified:** `cargo fmt --check` / `clippy --all-targets --all-features -D
warnings` / `test` all green. **Not yet visually verified on screen** against
the real server — rebuilt and relaunched (no-focus-steal, second monitor)
for the owner to check next:
1. Open a card — within a couple seconds (however long mpv takes to buffer
   enough to report a frame size), the static art should crossfade into a
   live, paused video frame.
2. Press Play — the card (video included) should visibly grow into the full
   window rather than cutting straight to the fullscreen player; audio
   should start right as it finishes (not before, not noticeably after).
3. Closing a card that was still only in its embedded-preview phase (video
   not yet ready) should behave like before — no regression to the
   close/reopen bugs fixed in Session 3.

Not yet done: no cleanup of the preloaded-but-never-played stream if the
user closes a card without pressing Play (the shared player holds exactly
one loaded item — opening a *different* card's preload will naturally
replace it via `load`'s own "already loaded?" check, but there's currently
no explicit "unload" on close; low priority unless it turns out to matter
for bandwidth/battery in practice).

**Follow-up fixes the same session, after first real-server testing:**

- **Pivoted to a trailer *source* fix first:** the owner's actual ask became
  "can the plugin do this on the server instead" — researched (SSH into the
  homelab's Jellyfin 12.4 container; checked NuGet for matching
  `Jellyfin.Controller`/`Jellyfin.Model` 12.4.0 packages, confirmed they
  target `net10.0`) and started scaffolding a plugin, but the owner redirected
  back to "local POC first, simplify later" before that went further — no
  server plugin exists yet, this is still 100% client-side.
- **Trailers were geo-blocked, not broken:** the first real test showed every
  attempted trailer failing with YouTube's "not available in your country".
  `MediaCard.trailer_url: Option<String>` (first `RemoteTrailers` entry only)
  became `trailer_urls: Vec<String>` (all of them), and
  `trailer::resolve_any` falls through the whole list instead of giving up
  on the first failure — several titles only have *some* of their trailer
  uploads geo-blocked.
- **Added `tracing::info!` throughout `trailer.rs`/`select_card`** (which
  URL is being tried, which one resolved, or that none did) — the owner
  asked for visibility beyond just the `WARN`-level failures.
- **Fixed a chicken-and-egg bug that silently blocked the preview entirely:**
  `draw_card_art` only called `player::paint` once `player::video_ready()`
  was already true — but mpv's render API can't make decode progress (and so
  can never actually report `video_ready`) unless something is regularly
  calling `render_ctx.render` to pull frames. `paint` is now called
  unconditionally once the resolved stream is the one loaded (at alpha 0
  until ready), so mpv's pipeline actually gets pumped and `video_ready`
  can become true in the first place.
- **Added a debug-only FPS overlay** (`dev_fps.rs`, `#[cfg(debug_assertions)]`
  throughout) after the owner reported fullscreen playback feeling laggy —
  a small top-right readout of both the app's own UI frame rate and mpv's
  actual `render_ctx.render` call rate (`player::rendered_frame_count`), so
  a slowdown can be pinned on one or the other. Shown on every screen, not
  just the library's.

**A second, outer chicken-and-egg deadlock** (found via the owner's own
screenshot — trailer still invisible, `mpv 0.0 fps` on the new overlay):
`player::load`/`load_with_user_agent` silently no-ops until `PLAYER` has
been initialized, but `PLAYER` only ever gets created from *inside*
`player::paint`'s GL callback (`ensure_player` needs a live GL context).
`paint` was only being called once a trailer was already loaded — so
`load`'s very first (and only) call, fired once from the background resolve
task, had a good chance of losing the race against `paint` ever running at
all, permanently. Restructured: `Selected.resolved_trailer` now holds the
full `ResolvedTrailer` (url + user-agent), and `draw_card_art` itself calls
`player::load_with_user_agent` every frame once it's `Some` (cheap no-op
once already loaded) and calls `player::paint` unconditionally for any item
with `has_trailer` — even before anything has resolved, at alpha 0 — so
`PLAYER` gets bootstrapped as early as possible instead of waiting on a
precondition only `paint` itself can satisfy.

Also fixed the 16:9 sizing: `video_rect` is now actually computed as
`cur_rect.width() × 9/16` anchored at the card's top (the owner's screenshot
showed the full card-height backdrop, not a 16:9 box) — this only affects
where the *trailer* paints; the full-bleed poster/backdrop art underneath is
unaffected by design, so once the trailer renders it should visibly appear
as a strip at the top, not fill the whole card.

**Not yet visually re-confirmed after these fixes** — rebuilt and relaunched;
next session should confirm the trailer preview actually renders now (not
just resolves) as a 16:9 strip, and use the FPS overlay to look into the
fullscreen playback lag report (app 144 fps / mpv 0 fps observed on the
library screen, per the owner's screenshot — expected there since nothing
was rendering yet; worth re-checking once the deadlock fix is confirmed).

### Round 3: deadlock fixed `paint`/`load` bootstrapping, but still no visible trailer

After the fix above, `player: mpv render context initialized` and
`player: hwdec-current ... hwdec="nvdec"` both now log successfully — so
`paint` *is* running and mpv *is* hardware-decoding (rules out the
software-decode-fallback theory). But `video_ready`'s own diagnostic
(`player: first decoded frame observed`) still never logs once, and the
owner also reports the app's fps dropping to track the video's while
something is playing. Made `main.rs`'s `vsync: true` explicit (was already
eframe's default, so not the actual fix) and added real instrumentation
instead of further guessing:
- `render_ctx.render`'s own wall-clock duration is now timed and `WARN`-logged
  past 8ms — mpv's render API is documented as allowed to block to pace
  output, which would directly explain "app fps tracks video fps".
- A throttled (1/sec) `player: playback state` log dumps `width`/`height`/
  `pause`/`core-idle`/`eof-reached`/`time-pos`/`video-codec` straight from
  mpv, to see *why* `width` never reports > 0 instead of guessing.

Rebuilt and relaunched — not yet re-tested. Next step is genuinely just
reading what these new logs say; this round deliberately stopped designing
further fixes blind.

### Round 4: the close button, diagnosed from a real played movie's logs

The owner played an actual movie (fullscreen) and asked to check the new
`player: playback state` diagnostic. It showed the movie loaded via its
real Jellyfin stream URL, `width=1920 height=800`, `video_codec=H.264` —
genuinely decoding fine — but `paused=true`/`mpv_pause=true` and
`time_pos=24.148999999999997` held **completely unchanged** across a full
minute of logged samples (16:31:54 → 16:32:53). That's the "close button
doesn't work" report made concrete: closing the fullscreen player
(`UiAction::StopPlaying`) only ever switched the screen away
(`view.playing = None`) — the movie stayed loaded in the shared player
(paused, in this case, but not actually freed), and every other detail
card's embedded trailer preview kept fighting over that same stuck slot.

Fixed: `player::stop()` (new) actually issues mpv's `stop` command and
clears `loaded_url` back to `None`, instead of the player just sitting
there loaded; `app.rs`'s `UiAction::StopPlaying` handler now calls it before
switching the screen away. `fmt`/`clippy -D warnings`/`test` green, rebuilt
and restarted per the owner's request.

**Still open, unresolved from Round 3:** why `video_ready`'s `width` check
never reports > 0 for the *trailer* preview specifically, and the app-fps-
tracks-video-fps report — the render-timing/hwdec diagnostics from Round 3
are still in place for the next test.

### Round 5: a self-driving automation tool; trailer + close-button fixed, lag confirmed NOT fixed

Owner asked for a way to drive and verify the app without a real cursor or
watching the screen, so logs/screenshots alone could confirm fixes. Built
`dev_automation.rs` (`#![cfg(debug_assertions)]`): a newline-delimited JSON
command file (`<cache_dir>/automation/commands.jsonl`) the app tails once a
frame; commands drive real **app state** (`open_card`, `press_play`,
`close_player`, `mute`), not simulated pointer/keyboard events — confirmed
live that synthetic `egui::Event`s injected via `ctx.input_mut()` never
once registered (not even hover), because this frame's pointer state is
derived from input *before* `App::ui` runs; real OS `PostMessage` input hit
the same wall one layer out (egui/winit appear to gate pointer input on the
window having OS focus, which this app has a standing rule never to steal).
Screenshots are a real GL framebuffer readback (`glow::read_pixels`,
flipped, saved via `image::save_buffer`) — proved finicky inside an
`egui::Area`/`Order::Foreground` (silently stopped firing whenever a detail
card was also open) until switched to queuing the callback through the same
top-level `Ui`/painter `player::paint` already uses on every screen.

With the tool actually working, confirmed two of the three reported bugs
fixed for real (not just by inspecting logs), and confirmed the third is
**not**:
- **The close button restarting playback**: root cause was in last
  session's own zoom-to-fullscreen code — `sel.zooming` was set `true` by
  Play and **never reset**, so the instant the owner closed the fullscreen
  player and the library screen rendered one more frame, `draw_detail_
  overlay`'s own "hand off to fullscreen once the zoom has settled" check
  re-fired `UiAction::Play` immediately. Fixed by resetting `sel.zooming =
  false` (and starting the card closing, `sel.open = false`) the moment
  that hand-off fires. Verified via automation: open → press_play →
  fullscreen plays → close_player → back to the grid, confirmed clean on a
  second screenshot a couple seconds later (no restart).
- **The trailer never showing**: with the automation tool able to wait
  cleanly (without racing the owner's own concurrent testing), confirmed
  the embedded preview *does* now render — a real decoded frame of the
  item's actual trailer, correctly positioned as a 16:9 box at the top of
  the card. The very first "nothing ever shows" reports were this feature's
  genuine bootstrap deadlock (fixed earlier this session); what looked like
  a *recurrence* was ordinary interrupted-by-switching-cards behavior
  (confirmed via mpv's own verbose log: `Stream opened successfully` →
  video/audio decoders opened → a *second* `loadfile` for a different
  card's URL arrives ~1s later → `Terminating demuxers...` before the first
  could ever report dimensions) — correct behavior when rapidly switching
  cards, not a bug, once given time to settle on one card.
- **Lag — attempted fix landed, but confirmed via clean measurement that
  it does NOT resolve the owner's report.** `render_ctx.render` was
  confirmed (via a timing diagnostic) to block ~35-40ms per call — almost
  exactly a 24fps frame interval. First attempt: `RenderParam::
  BlockForTargetTime(false)` at context creation — turned out to be a
  *per-`render()`-call* param libmpv2's safe `render()` wrapper doesn't
  expose, so it silently did nothing. Second attempt:
  `RenderParam::AdvancedControl(true)` plus gating — `paint` now calls
  `render_ctx.update()` each frame and only actually renders when it
  reports a new frame is ready. This measurably works *during buffering*
  (confirmed via counters: `skipped` climbed into the hundreds while
  `rendered` barely moved, before playback settled). **But during steady
  playback it changes nothing**: a fresh, isolated automation-driven
  measurement (`fps` log line, no concurrent interaction) showed
  `app_fps=23.99` and `mpv_fps=23.99` — identical, exactly like before the
  fix. Reading: once decoding is steady, mpv reports a new frame ready on
  essentially every poll (since 40ms ≈ one 24fps interval), so the "only
  render when there's something new" gate stops mattering — every poll
  *does* have something new. The real bottleneck is that each actual
  render+blit call costs ~35-40ms by itself (likely the `cuda` hwdec
  interop copy, unconfirmed — see the hang note below), and our
  architecture ties the *entire* UI frame (buttons, everything) to that one
  synchronous call every time it runs. A real fix needs either a cheaper
  per-frame render path or moving video decode/render off the UI thread
  entirely (mpv's render API's own intended use of "advanced control" —
  background thread + update *callback*, not synchronous polling — would
  let the UI redraw at full rate and just display whatever frame is latest,
  but that's a materially bigger architecture change than this session's
  scope). **Not fixed — left open, instrumentation left in place**
  (`render_ctx.render`/`render_ctx.update`/whole-callback timing warnings,
  `rendered`/`skipped` counters, the `fps` log line) for whoever picks this
  up next.
- **A real hang, found and only partially addressed.** While trying to
  A/B-test whether `hwdec=no` (software decode) changed the per-frame cost,
  the app stopped responding entirely (`Get-Process ... Responding: False`)
  after a burst of concurrent card reopens (the owner testing by hand at
  the same time as this session's own automation). Root-caused one
  contributing factor: reopening the same card — or the owner and an
  automated test both opening it — before the *first* trailer resolution
  finishes spawns a second, fully independent multi-second `yt-dlp` run;
  once *that* also completes, it calls `player::load_with_user_agent` with
  its own valid-but-different resolved URL, racing and re-interrupting
  whichever one was already loading. Fixed with an in-flight guard
  (`trailer::IN_FLIGHT`) — a second resolution request for an item already
  being resolved is now skipped outright rather than duplicating the work.
  **Not confirmed to be the actual cause of the hang** — reverted the
  `hwdec=no` experiment (back to `auto-safe`) out of caution and did not
  attempt to reproduce the hang again this session. Worth specifically
  trying to reproduce before considering this closed.

Also added, at the owner's request mid-session ("can u keep the app muted
so i dont hear it 😜 we can test audio later"): `Automation::muted`, a
standing force-mute re-applied every poll (defaults to `true`), with a
`mute`/`unmute` command to toggle it — survives `commit_playback`'s own
unmute so automated `press_play` testing never makes real audio.

`fmt`/`clippy -D warnings`/`test` green throughout. All scratch test
screenshots/scripts cleaned up (none were ever committed).

### Round 6 (2026-11-23): ~~the lag is actually fixed~~ — background render thread (SUPERSEDED, see Round 7)

> **Correction (Round 7, same day).** This section's conclusion was wrong
> and its design has been deleted. The owner's own testing contradicted it
> ("still locked to 24fps… when resizing while watching it lags hard"), and
> a controlled re-test confirmed that: this design ran at ~41fps in steady
> playback and ~25fps while resizing, on a 143Hz display. The "fixed
> ~35-40ms cost" it was built around was mpv *waiting*, not working. The
> text below is kept as the record of what was believed and why; do not
> build on it. Read **Round 7** instead.


Round 5 left the lag open with a specific, falsified hypothesis: the
~35-40ms per-call cost of `render_ctx.render` is fixed (not proportional to
render-target size, confirmed by capping the target to 960px with zero
timing change) and paid synchronously on the UI thread, capping the whole
app's frame rate to the video's own (~24fps) regardless of `AdvancedControl`
+ gating, since during steady playback a new frame is essentially always
ready by the next poll. `hwdec=no` was also tried as an A/B test of whether
GPU-decode interop was the cost, but it reliably hung the whole app
(`Get-Process ... Responding: False`), confirmed twice including once with a
single clean isolated open→play sequence — ruled out as a mitigation, not as
an explanation, and reverted to `auto-safe` permanently (now with a warning
comment in `ensure_player` so nobody reintroduces it casually).

The real fix, per Round 5's own write-up of what mpv's render API actually
intends ("advanced control" + a background thread, not synchronous
polling): moved `render_ctx.update`/`render` entirely off the UI thread onto
a dedicated background thread (`player::render_thread_main`), so the UI
thread's own `paint` callback no longer calls either — it just binds and
blits whatever texture the background thread last published, a cheap GL
operation with no mpv involvement at all.

**How the cross-thread GL sharing works** (the actual engineering problem
here): the background thread gets its own WGL context
(`wglCreateContext` against the main thread's own window `HDC`, queried via
`wglGetCurrentDC`/`wglGetCurrentContext` from inside `paint`'s
`PaintCallback`), shared with the main thread's context via `wglShareLists`
*before* it's ever made current anywhere (WGL's documented precondition for
sharing). Object names (textures, buffers, programs) are shared across a
WGL share group, but **framebuffer objects are not** — the GL spec excludes
them, as "container objects," from sharing — so the background thread owns
the *entire* FBO/texture allocation (`ensure_target`, moved out of
`PlayerState` into a thread-local in `render_thread_main`) and the UI thread
only ever touches the shared *texture id*, published lock-free via a plain
`AtomicU32` (`SHARED_TEX_ID`) rather than through `PLAYER`'s mutex — using
that mutex for the handoff would have recreated the exact problem being
fixed, since the background thread holds it for the render call's whole
~35-40ms. `PLAYER`'s mutex still protects `mpv`/`render_ctx` themselves
(so `load`/`stop`/etc. from the UI thread still serialize correctly against
the background thread's `update`/`render`), it's just no longer on the
critical path for every UI frame.

**Verified via a clean, isolated automation-driven measurement** (fresh
process, waited for `home data loaded`, single `open_card` + `press_play`
on "Alien: Covenant", no concurrent interaction) — sustained over ~10
seconds of real steady-state fullscreen playback (`time_pos` genuinely
advancing second-for-second, confirming real decode, not a stall):

```
app_fps=39.90  mpv_fps=23.94
app_fps=34.00  mpv_fps=24.00
app_fps=36.97  mpv_fps=24.03
app_fps=35.91  mpv_fps=23.94
app_fps=37.98  mpv_fps=23.99
app_fps=39.99  mpv_fps=23.99
```

`app_fps` is no longer pinned to `mpv_fps` — it's consistently ~1.4-1.7x
higher and visibly independent frame-to-frame, which is exactly what the
owner's "still laggy" report asked to see fixed. (`app_fps` itself tops out
around 35-42 here, likely the second monitor's own refresh rate or
remaining compositor/egui overhead — not investigated further since the
reported bug, UI frame rate capped *to the video's own rate*, is what's
fixed; chasing a higher absolute ceiling is a separate, lower-priority
question.) `render_ctx.render` itself still logs the same ~38-40ms per call
on the background thread — that per-call cost was never eliminated, only
moved off the thread the owner actually feels lag on.

Also re-confirmed, after this change, that the other two Round 5 fixes
still hold and nothing regressed: the trailer/embedded preview still
renders real decoded frames correctly (confirmed visually — e.g. a
screenshot mid-scene showing an actual frame from "Alien: Covenant", not a
black/corrupt texture from the cross-thread handoff), and `close_player`
still drops `mpv_fps` to `0.0` (stopped cleanly) rather than restarting.

`fmt`/`clippy -D warnings`/`test` all green (still 36 tests — no new test
surface; this is a background-thread architecture change with no new pure
logic to unit-test, verified live instead per the exit criteria this
feature and M2 actually care about). `windows-sys` gained the
`Win32_Graphics_Gdi` feature (for the `HDC` type the WGL calls need) in the
root `Cargo.toml` — no new crate, just one more feature of an existing one.

This closes the `/goal` Stop-hook condition from Session 5 — all three
reported bugs (trailer, close button, lag) are now fixed and verified, and
the automation tool it asked for is built and was used to verify all three.

### Round 7 (2026-11-23): the lag, actually — it was one mpv option

**What the owner reported after Round 6:** "It's still locked to 24fps btw
the app, when resizing while watching it lags hard btw so it's not fixed."
And, while this round was in progress: "Currently it's also flashing black
-> video frame."

**Reproduced first, on Round 6's code, before changing anything** (same
automated scenario for every run below: "Alien: Covenant", RTX 3080,
`nvdec`, 143Hz second monitor; the window resized continuously by an
external `SetWindowPos` loop that never activates it):

| | Round 6 code | Round 6 code + `video-timing-offset=0` | Round 7 code |
| --- | --- | --- | --- |
| Steady fullscreen playback, `app_fps` (min / avg / max) | 33.8 / 40.9 / 47.4 | 143.8 / 144.0 / 144.1 | 143.7 / 144.0 / 144.4 |
| Resizing during playback, `app_fps` | 23.8 / 25.1 / 27.9 | 129.9 / 142.2 / 144.8 | 137.1 / 143.6 / 145.0 |
| Time for the app to answer one resize step (mean / p95 / max) | 90 / 118 / 160 ms | 18 / 22 / 47 ms | 18 / 22 / 44 ms |
| `render()` calls over 8ms, 12s steady | 288 (38-42ms each) | 0 | 0 (avg 0.9ms, max 3.3ms) |
| Resizing with no video at all | ~142 fps | — | — |

So: the report was accurate, resizing the OS window has no cost of its own,
and the middle column — the *same binary* with one option toggled by an
environment variable — isolates the cause.

**Root cause.** By default mpv gives the render API each frame up to 50ms
early and makes `render()` block until that frame's display time. At 24fps
that is ~40ms inside every call — the "fixed cost, not proportional to
target size" Rounds 5 and 6 measured and never explained. It is documented
on the very function being called (mpv's `render.h`, and `libmpv2`'s own
`render()` doc comment): "This will limit your rendering to video FPS. You
can prevent this by setting the "video-timing-offset" global option to 0."
Round 6 moved the wait to a background thread, but that thread held
`PLAYER`'s mutex while it waited, and the UI thread took the same mutex
every frame — including, every frame, from `dev_automation::pump` calling
`player::force_mute` — so the UI stayed tied to the video. The 34-42fps
Round 6 called a win was just how often the UI thread happened to get the
lock in between.

**Fix.**
- `video-timing-offset=0` at mpv init (`PlayerState::new`).
- Round 6's whole apparatus **removed**: the render thread, the second WGL
  context and `wglShareLists`, the lock-free texture-id handoff, the
  deferred-delete "retiring" target, the capacity atomics. `render()` runs
  on the UI thread again, inside `paint`'s callback, in egui's own GL
  context, and costs about a millisecond. That also removes, by
  construction, the three other faults that design had: the UI sampling a
  texture another context was mid-way through drawing (the black
  flashing), textures deleted on one thread while possibly bound on the
  other (the stray `GL_INVALID_OPERATION`), and mpv's render context being
  used from a different GL context than it was created on.
- `player.rs` split into `player.rs` (mpv state, the public API, per-frame
  logic) and `player/surface.rs` (render target, blit shader, GL lookup).
- The picture is only shown once a frame of the *currently loaded* item has
  been rendered (`has_frame`), so a newly loaded item no longer starts from
  the previous one's last frame.
- While the requested size changes with no new video frame (paused picture
  during a resize, or the preview-to-fullscreen zoom), mpv re-renders at
  most every 30ms (`RESIZE_REDRAW_INTERVAL`) and the existing picture is
  stretched in between.
- `force_mute` is remembered by the player and applied when playback
  starts, instead of being sent to mpv on every frame.
- The render target keeps its grow-only, 512px-stepped capacity from the
  unverified end of Round 6 (that part was sound), now cleared to black on
  allocation (docs/13 L-0007) rather than uploaded as a zeroed buffer.
- Dropped the `Win32_Graphics_Gdi` feature of `windows-sys` (only the
  second context needed it).

**Verified on the final code** (numbers in the right-hand column above come
from phases in which no screenshots were taken — a debug-build PNG encode
stalls the UI thread for ~0.5s and would pollute them):
- Steady fullscreen playback, 12s: 143.7-144.4fps; the longest gap between
  two frames in any half-second window was 9.1ms.
- Continuous resize during playback, 8s: avg 143.6fps, min 137.1.
- Preview/fullscreen transitions, three slow cycles and five rapid ones
  (open, play, close within ~3s each): app alive and responding at the end,
  no errors.
- No `GL error` and no `ERROR` line in the log across the run.
- Black-frame check: 7 screenshots while resizing over the film's bright
  opening logo, and 5 while resizing with the trailer preview paused on its
  first frame — every one shows the picture, correctly placed and
  proportioned. (An earlier run did capture one black frame mid-resize; the
  film was on its black title cards at that moment, which is why this check
  was redone over content known to be bright.)
- `fmt`/`clippy -D warnings`/`test` green (37 tests; one new, for the
  capacity rounding).

**What this did not fix, or costs:**
- A render at a size mpv has not rendered at before costs ~9-12ms on this
  machine (it rebuilds its scaler passes). So the first sweep of a resize
  drops the occasional frame (worst single gap seen: 32ms, once, on the
  first capacity grow), and the preview-to-fullscreen zoom runs at ~126fps
  with gaps up to ~22ms rather than a clean 144. Raising
  `RESIZE_REDRAW_INTERVAL` trades that for a softer picture mid-animation.
- `render()` is on the UI thread, so its real cost is the UI's cost. Here
  that is ~1ms. On a much weaker GPU or with software decoding it could be
  more; `dev_fps` logs it (`render_ms_avg`/`render_ms_max`) so that would
  be visible, and a properly built render thread is the fallback.
- With `video-timing-offset=0` a frame is shown on the first UI frame after
  it comes due — up to one refresh interval (7ms at 143Hz, 17ms at 60Hz)
  late. Not perceptible, but it is the trade.
- The resize test drives the window with `SetWindowPos`, not a real mouse
  drag (the no-focus-stealing rule). Both go through the same resize path
  in winit, but an actual drag has not been measured.
- Everything was measured on a debug build, on one machine, with one film.
- `hwdec=no` hanging the app (Round 6) was not re-tested; the warning
  comment stays.

**Found along the way, not fixed (separate, older bug):** on a fresh launch
the first trailer load fails. mpv's own log (new debug option
`KOI_MPV_LOG=<file>`) shows the resolved googlevideo URL answering
`HTTP error 403` within 35ms of `loadfile`, despite `user-agent` having
been set immediately before; mpv then falls back to its built-in
`ytdl_hook`, which spends ~3s running `yt-dlp` on the URL and gives up
("loading failed"). Loading the same cached URL again later (after a film
has been played, at least) works and the preview shows. Nothing in this
round touches request headers, and Round 6's code never showed a first-open
preview in today's runs either. Worth its own look: whether the
`user-agent` property reaches the first request, and whether `ytdl` should
be off for this player altogether.

**New debug-only tooling from this round:**
- `KOI_DEV_NO_ACTIVATE=1` / `KOI_DEV_WINDOW_POS=x,y` (`main.rs`) —
  start the window without taking focus, on a chosen monitor. winit
  force-activates new windows itself, so this is the only reliable way; the
  earlier capture-focus/launch/restore-focus dance is no longer needed.
- `KOI_MPV_LOG=<file>` — mpv's own verbose log.
- The `fps` log line gained frame-gap and render-cost fields (reworked
  again in Round 8, which replaced `dev_fps` with a frame profiler).
- Note for reading `app_fps`: an idle debug build logs ~11.9. That is
  `dev_automation`'s 100ms repaint timer on an otherwise sleeping,
  repaint-on-demand UI — not a cap. The same build draws at 144 the moment
  anything animates.

### Round 8 (2026-11-23): frame pacing made visible — the frame profiler

Owner, right after Round 7: "make the frames fixed to the rate of the screen
so it's always smooth sort of like requestAnimationFrame in JS I guess, make
fps counters and history easily debugable so make tools which show or can
capture what lags this so we can set agents up to fix it."

**Pacing.** Nothing needed changing in how frames are scheduled: the app
already draws on demand and vsync aligns each frame to the display, which is
the `requestAnimationFrame` model. What was missing was being able to *see*
that — the old counter averaged sleeping and drawing together and so read
"12fps" on an idle app. Measured with the new tool on the final code (144Hz
display): 143.9fps over 10s of steady playback with 1 late frame (11.4ms);
144.0fps while resizing during playback with 98.4% of frames on time (worst
12.2ms); 144.0fps and 100% on time straight after. No always-on render loop
was added; say so if one is wanted.

**The tooling** (all debug-only; reference in `dev_perf`'s module doc and
[docs/14 §14.7](../docs/14-DEV-ENVIRONMENT.md)):
- `dev_perf` replaces `dev_fps`: a 32,768-frame history (gap, time in
  `App::ui`, active/late, named slices of UI-thread time), a display-rate
  estimate taken from the frames themselves, late-frame detection, an
  on-screen readout with a strip chart (F3 cycles it), an `fps` log line
  that now separates `active_fps` from idle time, and a `jank:` warning per
  hitch naming where the time went.
- Automation commands `perf_mark` / `perf_dump` / `perf_reset` (a
  self-describing JSON report, overall and per marked segment, with the 40
  worst frames) and `toggle_pause`.
- Slices recorded so far: `mpv_render`, `mpv_init`, `mpv_load`, `mpv_stop`,
  `mpv_control`, `mpv_query`, `ui_screen`, `screenshot`, `perf_dump`.
- `tools/dev/koi-dev.ps1` (launch inactive, send commands, resize
  stress) and `tools/dev/perf-run.ps1` (the standard scenario, one command,
  one row per phase).
- Screenshots are now read back on egui's topmost layer, so they include
  the readout (they used to miss anything above the background layer).

**What the tool found on its first run** (the first two were fixed in
Round 9, just below):
- `mpv_init` ≈ 250ms: creating the mpv instance happens inside the first
  paint of any video surface, i.e. the first time a card with a trailer is
  opened.
- `mpv_load` ≈ 225–235ms and `mpv_query` ≈ 210ms: `loadfile` and the
  `width` property read (`video_ready`) block the UI thread when issued
  right after a stop — every time the player is closed or a card reopened.
  Both are synchronous calls waiting on mpv's own thread; the fix direction
  is mpv's asynchronous command/property API (or observing properties)
  rather than calling in from the frame.
- `mpv_render` ≈ 9–12ms at a not-yet-seen size (already noted in Round 7).

**Two mistakes made and caught while building it:** the first display-rate
estimate took the fast end of individual frame gaps and reported a 200Hz
display on a 144Hz one, flagging hundreds of ordinary frames as late (gaps
alternate around the interval; it now averages unbroken runs, with tests).
And the first driver script appended commands with `Add-Content`, which
wants exclusive access to a file the app re-reads every frame.

**Not verified:** the readout was checked from screenshots, not by eye on
the live window; the estimate reads ~145–146Hz on this 144Hz display (the
best run of 64 frames is slightly fast), which is close enough for a 1.5×
late threshold but is an estimate; one machine, debug build.

`fmt`/`clippy -D warnings`/`test` green (41 tests: +2 report statistics,
+2 refresh estimate).

### Round 9 (2026-11-23): the close/reopen freezes — mpv was waiting on us

Owner: "Yes, fix freezes" (the two hitches Round 8's profiler run named:
~250ms on the first card open, 210–235ms on every close/reopen).

**Cause.** Not teardown cost, as first assumed. mpv's client API calls
(`loadfile`, a property read) are synchronous; when mpv has a frame waiting
to be rendered its video thread waits for that render — which only the UI
thread performs — for up to 200ms. Called *from* the UI thread, those calls
waited on something only their caller could do, until mpv's timeout.
Evidence: moved to a thread of their own, the same calls never took 50ms in
any run. The 250ms was mpv being created lazily inside the first paint that
needed it (nearly all of it loading the hardware-decode interop).

**Fix** (`player.rs`, new `player/control.rs`):
- The UI thread no longer calls mpv's client API. Commands (`load`, play,
  pause, mute, `stop`) go down a channel to a control thread; the UI keeps
  its own record of what it asked for, so `is_loaded` and friends answer
  instantly.
- `video_ready` is no longer a property read. An events thread listens for
  mpv's "playback restarted" event and publishes which load has reached
  its first frame; the picture counts as ready once that frame has been
  rendered. (The old `width > 0` test was also simply wrong right after a
  switch — it still held the previous stream's width.)
- Loads are numbered. A queued command belonging to a load the user has
  already left is dropped rather than applied to whatever is loaded
  instead (e.g. Play for a film that was closed again must not un-pause
  the trailer).
- `player::service`, called every frame from `App::ui`: creates the player
  on the app's first frame, and keeps answering mpv's render requests when
  no video surface is on screen. mpv's update callback now wakes a
  sleeping UI.
- The `Mpv` is leaked to a `&'static` (one player, process lifetime), which
  removes the `transmute` the render context's lifetime used to need.

**Measured** (`tools/dev/perf-run.ps1`, before → after):

| | Round 8 | Round 9 |
| --- | --- | --- |
| Worst frame, close-and-reopen phase | 237 ms (`mpv_load` / `mpv_query`) | 51–63 ms (`mpv_render`) |
| Worst frame, first card open | 256 ms (`mpv_init` 249) | 116 ms (`ui_screen` 74–93; no mpv) |
| Steady playback, 10 s | 143.9 fps, 1 late | 144.0 fps, 0 late (143.9 / 1 in a second run) |
| Resize during playback | 144.0 fps, 98.4% on time | 143.6–144.0 fps, 97.7–99.3% on time |
| mpv calls slower than 50 ms (now logged) | n/a | 0 in every run |

Also checked on the final build: six screenshots (first card, playing,
paused, trailer preview after a film, playing after five rapid
open/play/close cycles plus a resize, closed) all correct; app responding;
no GL errors or `ERROR` lines; focus never taken.

**An A/B that corrected the story:** `service`'s per-frame pump was added on
the theory that *it* was what let mpv proceed. Disabling it changed no
number in the scenario — the off-thread calls are the fix. The pump stays
because mpv's API requires `update()` after each update callback, and its
doc comment says exactly that.

**A contaminated run, for the record:** one run showed the film pausing,
resuming and then stopping by itself mid-"steady playback". The log had a
card opened with no automation command next to it — someone clicked in the
test window. Re-run clean. `docs/14 §14.7` now says how to check for this.

**What is left (not fixed):**
- 28–59 ms `mpv_render` on the first frame of each newly loaded stream —
  real work (mpv setting up for a new video), on the UI thread. One dropped
  handful of frames per load. This is the cost a render thread would move.
- 74–93 ms inside `ui_screen` the first time a detail card opens in a
  session (not on later opens). Not investigated; first-use cost of
  something in the card's UI (large-text glyph rasterization is the usual
  suspect in egui, and a debug build exaggerates it).
- The first trailer load after launch still fails with HTTP 403 (Round 7).
- Player creation now happens at startup for every launch, whether or not
  anything is played (~250 ms before the first frame, and mpv's memory).
- Commands are applied a little later than they are issued (queue + mpv);
  none took 50 ms here, but Play is now "as soon as mpv gets to it" rather
  than "before this function returns".

`fmt`/`clippy -D warnings`/`test` green (42 tests; +1 for the stale-command
rule).

### Round 10 (2026-11-23): "the UI thread never waits" — the rule, its guards, and what images really cost

Owner: "Let's make the entire app multithreaded by default keep stuff off the
UI thread and make clear rules about this", then "What about image load, feel
like those lag the UI too? API calls etc are those off the main thread?"

**The rule** is [ADR-0006](../docs/decisions/0006-ui-thread-never-waits.md):
the UI thread never waits on anything. Not "put it on a thread" (that was
Round 6's mistake) — a list of what the UI thread may do, what it may not,
a table of where each kind of work goes, and a 4ms budget. Summarised in
[docs/06 §6.4](../docs/06-RUST-GUIDELINES.md); `docs/02` no longer tells the
reader to call mpv from the UI thread.

**Guards** (a written rule had already failed three times):
- `ui_thread::must_not_block("…")` at the top of every function of ours that
  can wait: logs an error naming the function and caller if reached from
  the UI thread.
- Clippy `disallowed_methods` for the std calls that wait; each legitimate
  use carries `#[expect(…, reason = "runs on <thread>: …")]`.
- `tools/dev/perf-run.ps1` prints the violation count (must be 0), errors,
  slow mpv calls, and warns if someone clicked in the window mid-run.

**What was still on the UI thread, and where it went:**

| Was on the UI thread | Now |
| --- | --- |
| Writing the config file; storing/deleting the token in the Windows credential store (login, logout) | `persist.rs`: one thread, a queue, flushed when the app closes |
| Reading the token during session restore (on an async worker — a different rule, same spirit) | `spawn_blocking` |
| Generating a 240×360 placeholder gradient per card on the grid's first frame | Generated 24×36 and stretched by the GPU |
| Handing decoded images to egui all at once as they arrive | A queue, 1MB a frame (`images::upload_ready`) |
| Dev tools: re-reading the command file every frame; a 100ms repaint timer; PNG-encoding screenshots; writing the perf report | A watcher thread that wakes the UI; an encoder thread; a writer thread. An idle app is now actually idle |
| Every log line (a file write and a stderr write from whichever thread logged) | `tracing_appender::non_blocking` writer threads |

API calls (login, restore, home data) and image download/decoding were
already off it.

**What images really cost — and a correction to my own earlier claim.** I
told the owner the 45–75ms frames seen as posters arrived were "likely
texture uploads". Measured properly, they were not: that was a plain debug
build, in which the *dependencies* (egui's layout and tessellation, font
rasterization) run 10–25× slower. So two build changes came first:
- `[profile.perf]` — release with the dev tools kept, so the profiler can
  measure an optimized build at all;
- `[profile.dev.package."*"] opt-level = 3` — everyday `cargo run` now has
  optimized dependencies.

Same scenario (`perf-run.ps1`, opening Green Book, Summer Wars, Atonement,
then Alien: Covenant; 144Hz display):

| | plain debug build, before | everyday build, after | `perf` build, before | `perf` build, after |
| --- | --- | --- | --- | --- |
| Browsing cards: active fps / on time | 71 / 70% ¹ | 143.8 / 99.7% | 143.9 / 99.5% | 143.4 / 99.8% |
| Opening a card, time in our UI code | 82–90 ms | 4.7–5.5 ms | 7.4 ms | 3.3–4.7 ms |
| Placeholder art for a fresh grid | 45–75 ms | gone | 3.3 ms | gone |
| Steady playback, 10 s | — | 144.0 fps, 1 late | 144.0 fps, 0 late | 143.9 fps, 1 late |
| UI-thread rule violations | n/a | 0 | n/a | 0 |

¹ contaminated: an optimized build was compiling in the background during
that run. The per-frame attributions (placeholder 45–75ms, card open
82–90ms) are still what an unloaded debug build showed in earlier rounds.

So in the product, images were already close to free; what the owner felt
was the debug build they run every day, and optimizing dependencies fixes
that more than any queue could. The upload queue was built anyway, smaller
than first proposed: one measured `perf` frame did spend 8ms on a 2MB burst.

**Profiler changes:** an `egui_pre_paint` slice (egui's own tessellation and
texture/glyph uploads); texture bytes per frame and per segment; a segment
for everything before the first mark, so startup is in the report; and a
stricter definition of an "active" frame — with the polling timer gone, a
frame woken from outside after a long sleep was being counted as a
1.5-second late frame (caught on the first run after the timer was removed).

**Not verified / limits:**
- The logging change (writer threads) was built, linted and tested but
  **not run live**: the owner was using the app when it went in. The next
  launch exercises it; an empty `koi.log` would be the symptom.
- The persistence queue has a unit test for ordering and flush-on-drop, and
  the scenario ran with it (session restore works), but a fresh login and a
  logout were not exercised live in this round.
- The 4ms budget and every number here are from one machine.
- `must_not_block` only covers our own functions; `disallowed_methods`
  cannot know which thread a call runs on.
- Resizing during playback still shows 96–98% of frames on time rather
  than 100%, and it varies run to run (20–69 late frames in 8s across four
  runs today).

`fmt`/`clippy -D warnings`/`test` green (46 tests: +2 upload queue, +1
persist ordering, +1 UI-thread claim).
