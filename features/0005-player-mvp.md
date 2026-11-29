# Feature 0005 — Minimal playback MVP (M2 pulled forward)

- **Status:** **Done; superseded by [features/0015](0015-player.md).** This MVP proved libmpv's OpenGL render API inside egui against the real server; the lag fix (`video-timing-offset=0`) and moving mpv's client calls off the UI thread followed in [features/0006](0006-ui-reset-and-card-grid.md) Rounds 7 and 9. The player is now its own crate (`crates/player/src/player.rs`, `player/control.rs`, `player/surface.rs`; [ADR-0012](../docs/decisions/0012-crate-layout.md)) and the screen around it is `crates/app/src/player_screen.rs`. The embedded trailer preview mentioned below was removed in [features/0013](0013-detail-page-and-quick-switcher.md). Everything below is the original write-up, kept as history.
- **Milestone:** M2 (pulled forward per explicit owner direction via `/goal`: "Create a minimal MVP where we can play a preset movie from my actual server... so we can see the player working and select a movie")
- **Owner / last worked by:** AI agent on 2026-11-23
- **Related docs:** [05 MPV Integration](../docs/05-MPV-INTEGRATION.md), [features/0003](0003-liquid-glass-material.md) (the raw-GL-inside-egui pattern this reuses), [features/0004](0004-apple-native-shell.md)

## Goal

Play a real movie from the user's actual Jellyfin server
(`https://jellyfin.example.com`) inside the app, triggered by clicking a
card/the hero's action pill on the real (non-dev-preview) Home screen —
proving the render path works end-to-end, not a vertical slice of UI only.

## Scope

**In scope:**
- libmpv's OpenGL render API, composited via `egui_glow::CallbackFn` — the
  exact same "raw GL inside egui's own render pass" technique
  `widgets::glass` already uses (features/0003), reused deliberately rather
  than introducing a second compositing strategy.
- A direct-stream URL (`Client::direct_stream_url`) — no `PlaybackInfo`
  negotiation, always `static=true` (remux/direct-stream, no transcode).
- Click-to-play from Home (card click or the hero's Play/Resume pill), a
  full-bleed player view with a close button and click-anywhere-to-toggle-pause.

**Out of scope (explicitly, to avoid overreach on an MVP):**
- Any transport bar/OSD (scrubber, volume, track/subtitle selection).
- Jellyfin playback-progress reporting (`POST /Sessions/Playing*`, docs/05 §5.4).
- `PlaybackInfo`/`MediaSourceInfo` negotiation (direct-play vs. transcode
  selection, docs/05 §5.5) — always requests direct stream.
- `wid` window embedding (the documented fallback) — not needed; the render
  API path worked architecturally on the first real attempt (see Decision log).
- Real per-OS libmpv packaging (docs/05 §5.7) — `vendor/mpv/` + a
  machine-specific `.cargo/config.toml` `-L` flag is a dev-only shortcut, not
  that story.

## Design / approach

- **Crates/modules touched:** `crates/app/src/player.rs` (now `crates/player/src/player.rs`; new — the mpv
  instance, its GL render context, an offscreen FBO+texture target, and a
  plain textured-quad blit shader), `crates/api/src/client.rs`
  (`direct_stream_url`), `crates/app/src/home.rs` (cards/hero now sense
  clicks and bubble up `(item_id, title)`), `crates/app/src/session.rs`
  (`NowPlaying`, `ConnectedView::playing`, `UiAction::Play`/`StopPlaying`),
  `crates/app/src/shell.rs` (`player_view`, wired into `shell()`'s dispatch),
  `crates/app/src/app.rs` (handles `Play`/`StopPlaying`, calls
  `player::load`/sets `view.playing`), `crates/app/build.rs` (new — copies
  `vendor/mpv/libmpv-2.dll` next to the built binary so the app/tests can
  find it at runtime).
- **New dependencies:** `libmpv2` (+ `libmpv2-sys`, transitively) with the
  `render` feature — the actively-maintained libmpv binding docs/05 already
  specifies. `windows-sys` (`Win32_Graphics_OpenGL` for `wglGetProcAddress`,
  `Win32_System_LibraryLoader` for the `opengl32.dll` fallback lookup) — mpv's
  render API requires the embedding app to resolve its own GL function
  pointers, since mpv manages its GL state separately from eframe's own.
- **Why render API, not `wid`:** docs/05 names both; `wid` (handing mpv a
  native child HWND) was the one *previously proven* approach (in the earlier,
  separate `koi-gpui-spike` prototype). But this app's window is now
  undecorated with custom hit-testing for dragging/Snap (features/0004) — a
  second child HWND for `wid` would fight that in ways the render API, which
  stays entirely inside this app's own GL context (same pattern as the glass
  material), does not. Chose the architecturally-better-fitting option over
  the previously-de-risked one, given a working pattern (`widgets::glass`)
  to model it on.
- **Packaging shortcut (not the real story):** `vendor/mpv/libmpv.a` +
  `libmpv-2.dll` were copied from the earlier `koi-gpui-spike` prototype's
  own vendored copy (itself sourced from a Jellyfin Media Player / `JF-Desktop`
  install already on this machine). `.cargo/config.toml` adds an `-L` search
  path to it (machine-specific, same reasoning as the existing linker pin —
  see that file's own comment). `build.rs` copies the DLL next to the built
  exe so `cargo run`/`cargo test` find it without a manual step. **None of
  this is the real per-OS packaging** docs/05 §5.7 describes (official
  signed builds, proper install-time placement, macOS/Linux stories) — it's
  a dev-only shortcut to get something running tonight.

## Task checklist

- [x] `direct_stream_url` on `api::Client`.
- [x] `widgets::glass`-style raw-GL player module: mpv render context, an
      offscreen FBO/texture target (not the real backbuffer directly — mpv's
      `render()` fills a target framebuffer from its own origin, which would
      be wrong for a sub-rect of the window), a plain textured-quad blit.
- [x] Click-to-play wiring: Home cards + hero pill sense clicks, bubble up
      through `content()`/`shell()` to `UiAction::Play`, handled in `app.rs`.
- [x] A minimal full-bleed player view (close button, click-to-pause).
- [x] `cargo fmt`/`clippy -D warnings`/`test` all green (including linking
      against the real `libmpv2`/`windows-sys` dependencies and the vendored
      `libmpv-2.dll`/`libmpv.a`).
- [ ] **Visual verification — blocked, not skipped.** See Verification below:
      this was attempted repeatedly and is blocked by what the evidence
      points to as an environment/display issue (confirmed affecting an
      unrelated, previously-working binary too), not a code defect. Needs a
      human glance at the actual window, or a retry once the environment
      issue clears.
- [ ] Tests: none added for `player.rs` itself — its logic is almost entirely
      raw GL/mpv FFI calls that need a live GL context + a real mpv instance
      to exercise meaningfully; `Client::direct_stream_url` is a pure
      function and could reasonably get a unit test (not yet added).
- [ ] Docs: this file. `docs/05-MPV-INTEGRATION.md` itself not yet updated
      with "this MVP slice exists" — still describes the full M2 plan as
      future work, which is now partially inaccurate.

## Decision log

- 2026-11-23 — Chose the render API over `wid` embedding — see Design/approach.
- 2026-11-23 — Vendored `libmpv-2.dll`/`libmpv.a` from the earlier
  `koi-gpui-spike` prototype rather than fetching a fresh official build,
  to move fast; flagged explicitly as a shortcut, not the real packaging
  story (docs/05 §5.7 still stands as the thing to actually do later).
- 2026-11-23 — **Debugging note, read before assuming this is broken**: while
  verifying, both this app and a completely separate, previously-confirmed-
  working binary (`koi-egui-spike`'s `egui_glow_spike.exe`) failed to
  render any content on the second monitor (one went solid black, the other
  solid white) — confirmed via two independent capture methods
  (`PrintWindow` and a raw `BitBlt` screen-region grab, ruling out the
  capture technique itself). This is strong evidence of a transient
  environment/display/GPU issue unrelated to this feature's code — not
  something to "fix" by changing `player.rs`. Mid-diagnosis, the libmpv
  integration was fully removed (module, dependencies, vendored lib) as an
  isolation test and the black screen **persisted even with zero mpv code
  present**, which is what established the issue was environmental rather
  than caused by linking against `libmpv-2.dll`. The mpv integration was
  restored afterward; nothing about it was changed as a result of this
  investigation. If this resurfaces, re-run the same isolation (comment out
  `mod player;` + the `libmpv2`/`windows-sys` deps) before assuming the mpv
  code itself is at fault.

## Verification

- `cargo fmt --check`, `cargo clippy -p koi --all-targets --all-features
  -- -D warnings`, `cargo test --workspace` all green, including real linkage
  against `libmpv2`/`libmpv2-sys`/`windows-sys` and the vendored
  `libmpv-2.dll`/`libmpv.a` (confirms the FFI/type-level integration compiles
  and links correctly end-to-end).
- **Not yet confirmed working on screen.** Multiple attempts to self-capture
  a screenshot (both against the real server and the dev-preview path) came
  back blank, and the same blank result was reproduced on an unrelated,
  previously-working binary — see the Decision log entry above. This is not
  the same as "untested": the code compiles, links, and type-checks against
  the real mpv render API and the real Jellyfin stream-URL format; what's
  missing is the final "does a picture actually appear" confirmation, which
  needs either a human glance at the window or a retry once whatever is
  affecting this machine's secondary-monitor GPU rendering clears.

## Resume here 👈

**Done; nothing open here.** Everything the old note below asked for was done later: video was confirmed on screen (features/0006 Round 5), the `flip` argument is right, the transport bar and controls are [features/0015](0015-player.md), and progress reporting exists (`crates/app/src/playstate.rs`, `api::playstate`). Still open, and tracked in 0015: `PlaybackInfo` negotiation and transcoding (docs/05 §5.5) — the stream URL is still a direct stream.

## History

### Resume note as of 2026-11-23


**Everything here is implemented and compiles/links/lints/tests clean, but
has not been visually confirmed to actually show a picture.** Before trusting
this further:

1. Run `koi.exe` normally (no `KOI_DEV_PREVIEW_SHELL`) against the
   real server, sign in if needed, click a Home card or the hero's Play
   pill, and just look at the window — does video actually appear, and does
   clicking the video toggle pause?
2. If the window is still blank on ANY content (not just video) when you
   look, that's the environment issue from the Decision log, not this
   feature — check the second monitor/GPU state, or just try again later/on
   a fresh boot, before assuming the player code is broken.
3. If video appears but something's off (orientation, color, size), the
   first thing to check is `RenderContext::render`'s `flip` argument in
   `player.rs`'s `paint` callback (currently `true` — this was never actually
   confirmed visually, see above, so it's a reasonable guess, not a verified
   value).
4. Next real work after basic playback is confirmed: a transport bar (at
   least play/pause + a scrubber), Jellyfin playback-progress reporting
   (docs/05 §5.4), and replacing the always-direct-stream URL with real
   `PlaybackInfo` negotiation (docs/05 §5.5) so transcoded content works too.
