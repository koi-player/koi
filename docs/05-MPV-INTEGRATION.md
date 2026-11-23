# 05 — MPV Integration

Video is the reason this client exists and the hardest engineering in it. This document covers how MPV gets pixels on screen, how we control it, how we keep it in sync with the Jellyfin server, and how we ship libmpv on three operating systems.

> This is the project's **#1 technical risk**. M2 begins with a throwaway spike that proves the render path before any UI polish is built on top of it.

## 5.1 What we link against

- **C library:** `libmpv` (ABI ≥ 2.0, i.e. mpv ≥ 0.35). This is a real native dependency — present at build time and shipped at runtime.
- **Rust binding:** **`libmpv2`** (+ `libmpv2-sys`), the actively-maintained successor to the abandoned `libmpv-rs`. Enable its **`render`** feature for the OpenGL render context.
- **License:** LGPL-2.1. Fine for an OSS app; respect dynamic-linking obligations if ever shipped closed-source. (Flagged in [doc 10](10-CONSIDERATIONS-AND-DECISIONS.md).)

The `player` crate wraps all of this so the rest of the app never touches raw FFI.

## 5.2 Two ways to embed video — and which we pick

MPV can put video into our app two ways:

### (a) Render API — `mpv_render_context` (OpenGL) — **PRIMARY**

We create an MPV render context bound to **our** OpenGL context (eframe's `glow` backend) and ask MPV to render a frame into our framebuffer each paint. 

- **Pro:** we composite our own UI *over* the video — transport bar, OSD, dialogs. This is what a real media UI needs.
- **Pro:** MPV upstream *recommends* this over window embedding precisely because window embedding "causes issues with GUI toolkits."
- **Con:** requires an **OpenGL** context (hence egui + `glow`, not wgpu). Some GL-state hygiene needed so MPV and egui don't stomp each other's GL state.
- **Fit:** egui + glow is a direct fit; a working proof-of-concept (`mpv-egui`) exists to learn from (treat it as reference, build on `libmpv2`'s safe `render` module rather than its raw approach).

**Compositing approach (decide in the M2 spike):**
1. **Render MPV into an offscreen FBO → use the texture as an egui image.** Cleanest: the video becomes "just another widget" in egui's paint, so z-order, resizing, and overlay UI are natural. Preferred if performance is fine.
2. **Render MPV to the default framebuffer first, then paint egui on top.** Simpler to wire, but overlay compositing and layout are more manual.

**Decided (features/0005, features/0006 "Round 7"):** approach 1, rendered **on the UI thread** inside an `egui_glow` paint callback — MPV draws into our offscreen texture, which is then drawn as a quad.

> **Required option: `video-timing-offset=0`.** By default MPV hands the render API each frame up to 50ms early and then blocks inside `mpv_render_context_render()` until the frame's display time — about one video-frame interval per call, which pins the whole UI to the video's frame rate if the call is made on the UI thread. MPV documents this on the function itself. With the offset at 0 the call costs only its real GPU work (~1ms here). Do not remove it, and do not "solve" a slow `render()` with a render thread before checking this — that mistake cost two rounds ([docs/13 L-0009](13-LESSONS-LEARNED.md)). A dedicated render thread (context created on that thread, double-buffered handoff) is only the fallback if real render cost ever exceeds the frame budget on weak hardware.
>
> **And never call MPV's client API from the UI thread** (`loadfile`, `stop`, property reads/writes). Those calls wait for MPV's core, which can itself be waiting for the UI thread to render a frame — a 200ms freeze per call at the wrong moment. They go through a control thread, and state comes back through events (`player/control.rs`, [docs/13 L-0010](13-LESSONS-LEARNED.md)). This is how §5.3/§5.4 below must be implemented too: observe properties and events, don't poll them from a frame.
>
> **GL-state hygiene, concretely:** MPV expects GL state at its defaults on entry and leaves the viewport and scissor rectangle undefined on exit, so the callback disables scissoring/blending and unbinds egui's program/VAO before `render()`, then restores egui's framebuffer binding, viewport and scissor before drawing the quad (`player.rs`).

### (b) `wid` window embedding — **FALLBACK**

Give MPV a native window handle (HWND / X11 Window / NSView) via the `wid` option; MPV renders a child window itself.

- **Pro:** works regardless of GUI backend; simplest to get *a picture*.
- **Con:** MPV owns that child surface — overlay UI, z-order, and resize get glitchy; fighting the toolkit's compositor.
- **Use it if:** the render-API spike stalls, or for a dedicated full-screen/pop-out window where overlay isn't needed.

**Decision:** target (a) render API + FBO-to-texture. Keep (b) as the documented escape hatch. The `Player` trait is designed so the rendering strategy is an implementation detail behind it.

## 5.3 Controlling MPV — commands & properties

When embedded via libmpv we use the **C client API directly** (not the JSON IPC socket — that's for the standalone `mpv` process).

- **Commands** (`mpv_command` / async): `loadfile <url>`, `seek <pos> absolute`, `cycle pause`, `set aid <n>`, `set sid <n>`, `stop`.
- **Properties** — the heart of both control and state:
  - **Set/get:** `pause`, `volume`, `aid` (audio track), `sid` (subtitle track), `speed`.
  - **Observe** (subscribe to changes): **`time-pos`** (current position), **`duration`**, **`pause`**, **`eof-reached`** (or `idle-active`), `demuxer-cache-state` (buffering), `track-list` (available tracks).
- **Events:** each MPV handle has an async event queue; we pump it from the UI thread (per frame and/or via a wakeup callback) and translate events into our own `PlayerEvent` enum.

The `player` crate exposes something like: load(url, start_ticks), play/pause, seek(pos), set_audio_track / set_subtitle_track, stop, and a stream/callback of `PlayerEvent { PositionChanged, DurationKnown, Paused, Ended, Buffering, … }` — this is the `core::Player` port. The rest of the app speaks only that vocabulary.

## 5.4 Mapping MPV state → Jellyfin reporting

This is the playback coordinator in `core`, the bridge between [doc 04 §4.5](04-JELLYFIN-API.md) and the `Player`:

| MPV signal | JellyRS reaction |
| --- | --- |
| `loadfile` succeeded, playback started | `POST /Sessions/Playing` (start), with `PlayMethod`, `PlaySessionId`, `PositionTicks` |
| `time-pos` changed | throttle to **~every 10 s** → `POST /Sessions/Playing/Progress`; update scrubber UI every frame |
| `pause` toggled | immediate `Progress` with `IsPaused` + `EventName=Pause/Unpause` |
| user seeked | immediate `Progress` with new `PositionTicks` (+ `EventName`) |
| audio/sub track changed | `Progress` with new `AudioStreamIndex`/`SubtitleStreamIndex` |
| `eof-reached` / user stops | `POST /Sessions/Playing/Stopped` with final `PositionTicks`; consider mark-played if > ~90% |
| resume requested | on load, seek MPV to `UserData.PlaybackPositionTicks` (converted to seconds) |

**Tick conversion lives in one place** (`core` helpers): seconds ↔ 100-ns ticks (×/÷ 10,000,000). MPV speaks seconds (float); Jellyfin speaks ticks. Never scatter the magic number.

**Progress throttling** must also fire on the discrete events above, not only the 10-s timer, or the server's "now playing" lags reality.

## 5.5 Direct play vs transcode, from the player's side

- Default: PlaybackInfo → DirectPlay URL (`static=true`) → `loadfile`. MPV decodes the original file. `PlayMethod=DirectPlay`.
- If the chosen `MediaSourceInfo` only supports DirectStream/Transcode, use the server-provided `TranscodingUrl` (HLS) → `loadfile`. `PlayMethod=Transcode`. On stop, ensure the server-side transcode is released (Stopped report and/or explicit `DELETE /Videos/ActiveEncodings`).
- MPV-side hardware decoding (`hwdec`) is a later optimisation toggle; default to MPV's auto behaviour first, expose a setting in M4.

## 5.6 Subtitles & audio tracks

- **Embedded tracks (direct play):** the file already contains them; switch with MPV `sid`/`aid` *and* report the index to the server.
- **External subtitles:** point MPV at the Jellyfin subtitle stream URL ([doc 04 §4.7](04-JELLYFIN-API.md)) as a sub-file, or download and `sub-add`.
- **Font rendering:** MPV renders ASS/SSA/PGS/etc. natively — that's a key advantage over browser playback and why our DeviceProfile declares broad `SubtitleProfiles`.

## 5.7 Shipping libmpv per OS (the packaging cost)

| OS | What to ship | Gotchas |
| --- | --- | --- |
| **Linux** | Depend on distro `libmpv` (pkg-config) **or** bundle `libmpv.so.2` (+ codec deps) in an AppImage | Easiest platform. Declare runtime dep in `.deb`/`.rpm`. |
| **Windows** | `libmpv-2.dll` next to the `.exe` | Use **official** mpv shared/dev builds (e.g. shinchiro) — stripped builds silently lose codecs. Provide the import lib at build time or load dynamically. Code-sign to dodge SmartScreen. **Most setup-heavy target.** |
| **macOS** | Bundle `libmpv.2.dylib` in `Contents/Frameworks` | Fix `@rpath` (`install_name_tool`/`dylibbundler`), then **codesign + notarize** the `.app`/DMG for Gatekeeper. **Fiddliest CI step.** |

Build-side: `libmpv2-sys` links dynamically; on Unix it can use `pkg-config`, on Windows point it at the import lib / DLL. Pin to libmpv ABI ≥ 2.0 to match `libmpv2`.

## 5.8 The M2 spike — definition of "the risk is retired"

Before building player UI, prove in a throwaway branch:

1. eframe window with the **glow** backend gives us a usable GL context.
2. `libmpv2` + `render` feature renders a local test video into that context (FBO-to-texture path).
3. We can draw an egui rectangle/button **over** the video.
4. `time-pos` observation ticks up and we can `seek`.
5. It runs on at least the author's primary OS; note any per-OS surprises.

If 1–4 work, the architecture in [doc 02](02-ARCHITECTURE.md) holds. If they don't, fall back to `wid` (§5.2b) or reconsider the toolkit (gtk4/relm4 is the proven-MPV alternative) — and record the decision as an ADR.

## 5.9 Open questions for implementation

- FBO-to-texture vs draw-then-overlay — settle empirically in the spike.
- GL state save/restore boundaries between MPV render and egui paint.
- Where to pump MPV events: per-frame poll vs `mpv_set_wakeup_callback` waking the UI via `request_repaint`.
- `hwdec` defaults per OS (and whether to expose it as a setting).
- Buffering UX: surfacing `demuxer-cache-state` as a spinner without flicker.

---

*See next: [06 — Rust Guidelines](06-RUST-GUIDELINES.md).*
