# 05 — MPV Integration

How Koi plays video: libmpv drawing into the app's own OpenGL context, driven from two threads of its own, reporting back to the Jellyfin server, and shipped beside the executable. The engine is the `koi-player` crate (`crates/player/src/`); the player's screen and everything Jellyfin-specific are in the app (`crates/app/src/`).

| Piece | Where |
| --- | --- |
| The engine's public functions, the render side, mpv's options | `crates/player/src/player.rs` |
| The control and events threads; numbered loads and seeks | `crates/player/src/player/control.rs` |
| The offscreen target, the quad that draws it, the GL loader | `crates/player/src/player/surface.rs` |
| The player's own full screen | `crates/player/src/player/fullscreen.rs` |
| The player's screen: controls, chapters, trickplay, skip, episodes | `crates/app/src/player_screen.rs`, `player_screen/` |
| Choosing tracks and starting playback | `crates/app/src/app.rs` (`start_playing`, `player_act`), `tracks.rs` |
| Watch together driving the player | `crates/app/src/together/driver.rs`, `app/group.rs` |
| Playback reports to the server | `crates/app/src/playstate.rs`, `api::playstate` |

## 5.1 What we link against

- **C library:** `libmpv` (ABI ≥ 2.0, mpv ≥ 0.35), linked dynamically. Koi is developed and shipped with shinchiro's mpv-winbuild dev build `20261111` (`libmpv-2.dll`, mpv v0.42.0-38) — see §5.7.
- **Rust binding:** **`libmpv2`** 7.x with only its **`render`** feature (`default-features = false`). The older `libmpv-rs` is abandoned.
- **License:** LGPL-2.1 (and FFmpeg inside it). Fine for an open-source app; see [doc 10](10-CONSIDERATIONS-AND-DECISIONS.md). `packaging/windows/THIRD-PARTY-NOTICES.txt` ships with the installer.

All of mpv's `unsafe` is in `koi-player`, each block with a `// SAFETY:` comment. The app calls only the safe functions in `koi_player::player` (re-exported as `crate::player`).

## 5.2 How video gets on screen

**libmpv's OpenGL render API (`mpv_render_context`), on the UI thread, in egui's own GL context.** Decided in features/0005 and features/0006 "Round 7"; this is the M2 spike's outcome (§5.8).

- `player::paint(ui, rect, alpha)` adds an `egui_glow` paint callback. Inside it, mpv renders its current frame into an **offscreen texture** (`surface.rs`, `Target`), which is then drawn as a textured quad into the callback's rectangle. The video is "just another thing egui paints": the controls, popovers and glass are drawn over it in the normal order, and `alpha` lets it fade in.
- The texture only grows, in steps of 512 px, so a window-resize drag reallocates it a handful of times, not every frame. While the size keeps changing with no new video frame (a paused picture during a drag), it re-renders at most every 30 ms and stretches the last picture in between.
- mpv is created on the app's **first frame** (`player::service`, called every frame on every screen), so its ~0.25 s start-up (mostly loading the hardware-decoding interop) disappears into start-up rather than freezing the first Play.
- `service` also keeps mpv answered when no video is on screen: with `AdvancedControl` on, mpv requires `update()` after each of its update callbacks, and its video thread waits for a handed-over frame to be rendered. mpv's update callback calls `request_repaint()`, so a sleeping UI wakes for it.
- **mpv's options** (`PlayerState::new`): `vo=libmpv`, `hwdec=auto-safe`, `video-timing-offset=0`, `keep-open=yes` with `keep-open-pause=no` (at the end of a file it stays on the last picture, still seekable, without pausing behind the app's back — docs/13 L-0032). `KOI_MPV_LOG=<file>` writes mpv's own verbose log (any build; nothing unless set).

> **Required: `video-timing-offset=0`.** By default mpv hands the render API each frame up to 50 ms early and then blocks inside `mpv_render_context_render()` until the frame's display time — about one video-frame interval per call, which pins the whole UI to the video's frame rate when called on the UI thread. mpv documents this on the function itself. With the offset at 0, `render()` costs only its real GPU work (~1 ms here). Do not remove it, and do not "solve" a slow `render()` with a render thread before checking this ([docs/13 L-0009](13-LESSONS-LEARNED.md)). A render thread with a second, shared GL context was built once and deleted: it gave half-drawn frames, a cross-thread GL error and no speed-up. A dedicated render thread stays a fallback only if real render cost ever exceeds the frame budget on weak hardware (ADR-0006).
>
> **GL state:** mpv expects GL state at its defaults on entry and leaves the viewport and scissor undefined on exit. Before `render()` the callback disables scissoring and blending and unbinds egui's program and VAO; afterwards it rebinds egui's framebuffer and restores the viewport and scissor before drawing the quad (`player.rs`, `render` / `present`). A `render()` over 8 ms is logged as a warning, and its time goes to the frame profiler (`koi_perf`, slice `mpv_render`).

**Full screen** (`fullscreen.rs`): on Windows the player makes the window full screen by hand — frame off, sized to the monitor **plus one pixel** — instead of winit's `ViewportCommand::Fullscreen`. A window exactly the monitor's size gets "independent flip" from Windows, and switching into that froze the app for seconds inside mpv's and the glass's GL calls and then crashed it ([docs/13 L-0028](13-LESSONS-LEARNED.md)). The style and placement are saved and put back on the way out. Other platforms use winit's full screen.

**Not used:** `wid` window embedding (mpv drawing its own child window). It was the fallback if the render API had failed; overlay UI over a child window is the problem it brings.

## 5.3 Controlling mpv — the control and events threads

**The UI thread never calls mpv's client API** (`loadfile`, `stop`, any property get or set). Those calls wait for mpv's core, which can itself be waiting for the UI thread to render a frame — a 200 ms freeze per call at the wrong moment ([docs/13 L-0010](13-LESSONS-LEARNED.md), ADR-0006). `control.rs` starts two threads that live for the rest of the process:

- **`mpv-control`** takes `Command`s from a channel and makes the blocking calls, in order: `Load`, `Play`, `SetPause`, `SetMute`, `Seek`, `SetVolume`, `SetSpeed`, `SetSubPos`, `SetTracks`, `Stop`. A call over 50 ms is logged (harmless off the UI thread, but it is how long the user waited).
- **`mpv-events`** observes properties and listens to mpv's events, and publishes what it learns:
  - observed: `time-pos`, `duration`, `demuxer-cache-duration`, `volume`, `mute`, `speed`, `paused-for-cache`, `eof-reached` → the shared `Playback` (position, duration, buffered, volume, muted, speed, waiting, ended);
  - `PlaybackRestart` → the first frame of a load (or the end of a seek) is there;
  - `EndFile` → ended.
  - It wakes the UI on any change it shows (not on cache progress alone).

The UI thread keeps its **own record** of what it asked for (`PlayerState`: loaded URL, chosen tracks, paused) and reads mpv's state only from what the events thread published. Nothing is polled per frame.

**Numbered loads ("generations").** Every load or stop gets the next number. A queued command for an older number is dropped instead of reaching whatever is loaded now (e.g. un-pausing a film that was closed before mpv got to it); `Stop`, mute, volume, speed and subtitle position are never stale. A picture counts as ready only when mpv announces the first frame of the *current* number, matched by URL — so a new item never shows the previous one's last frame.

**Numbered seeks.** `seek` and `set_tracks` return a number; `seek_landed()` reaches it once mpv has finished (the next `PlaybackRestart` after a seek; at once after a track switch, since `sub-add` returns when the file is in). Watch together uses this to say Ready only once a jump has landed.

### The engine's functions (`koi_player::player`)

| Function | What it does |
| --- | --- |
| `load(url, &PlayOptions)` | Loads a stream **paused and muted**; a no-op if that URL with those tracks is already loaded. Tracks and start position are set as options for this file only (`aid`, `sid`, `start`, `sub-files`), so one item's choice never carries over. |
| `commit_playback()` | Unmutes and plays — the user pressed Play. |
| `unmute_paused()` | Heard but still paused — a watch-together group's film waiting for the group's start. |
| `stop()` | Unloads (`stop`), so nothing stays loaded behind a closed player. |
| `toggle_pause()`, `set_paused(bool)` | The controls toggle; watch together says which. |
| `seek(seconds, exact)` | `absolute+exact` for a click or key, `absolute+keyframes` for a drag (fast enough to follow the pointer). Shows the new position at once (`assume_position`). |
| `set_tracks(&PlayOptions)` | Switches audio/subtitles without reloading; an external subtitle file is added once (`sub-add … select`) and reselected after. |
| `set_volume`, `set_mute`, `set_speed` | As named. |
| `lift_subtitles(covered, height)` | Moves subtitles above the controls while they show (`sub-pos`, in fractions of a percent; mpv 0.37+). |
| `playback()`, `video_ready()`, `seek_landed()` | What the screen, the reports and watch together read each frame. |
| `paint(ui, rect, alpha)`, `service(ui)` | §5.2. |
| `fullscreen::{set, is_on, remember_window}` | §5.2. |

### How the app drives it

- **Play** (`app.rs`, `start_playing`): the URL is `api::Client::direct_stream_url` ([doc 04 §4.5](04-JELLYFIN-API.md)). The tracks come from the detail card's choice, or the series' choice for an episode, or the server's default (`tracks.rs` maps Jellyfin's `MediaStreams` to mpv's track numbers; an external subtitle becomes a URL). The start is a chosen scene or Start over, else the resume point. Then `load`, then `commit_playback` (or `unmute_paused` for a group's item), then the volume last used.
- **The player screen** (`player_screen.rs`, layout in `player_screen/cinema.rs`, pieces in `parts.rs`) paints the video, shows the backdrop until `video_ready()`, and draws the controls on glass: the bar with chapters and trickplay, play, skip ±10 s, volume, subtitles, audio, quality (original only; transcodes listed but disabled), speed, episodes, full screen, and intro/credits skip (`skip.rs`, from media segments). It never talks to mpv itself: it returns `Act`s, and `App::player_act` carries them out.
- **Watch together** (`together/driver.rs`): a pure state machine runs on the UI thread. Each frame `watch_player` feeds it the first frame of its load (`video_ready`), landed seeks (`seek_landed`), stalls (`Playback::waiting`) and the position; its `Output::Player` orders (`Load`, `Pause`, `Play`, `Seek`, `Speed`, `Stop`) are carried out in `app/group.rs` through the same functions above. features/0010 has the protocol.

## 5.4 Mapping player state → Jellyfin reporting

Built (2026-11-29). `crates/app/src/playstate.rs` holds a `Tracker` that looks at the player once a frame on the UI thread (pure and quick) and a `Sender` that posts the reports in order from one task on the runtime (`api::playstate`, [doc 04 §4.5](04-JELLYFIN-API.md)).

What the tracker sees each frame (`App::report_playstate`): the item playing in this window, **only once `video_ready()`** and until `Playback::ended` — its position (ms), paused, muted and volume from `player::playback()`.

| Player change | Report |
| --- | --- |
| An item's first picture is on screen | `POST /Sessions/Playing` (start) |
| Playing, 10 s since the last report | `Progress`, `EventName: TimeUpdate` |
| Paused / unpaused | `Progress` at once, `Pause` / `Unpause` |
| Position more than 3 s from where it should be (a seek, a skip, a chapter) | `Progress` at once, `TimeUpdate` |
| Player closed, film ended, or nothing playing any more | `POST /Sessions/Playing/Stopped` with the last position |
| Another item replaces it (next episode) | `Stopped` for the old one, then start for the new |

- **Resume:** the stopped position is what the server keeps; on the next Play the detail page's resume point becomes mpv's `start` option.
- **Units:** mpv speaks seconds (float), the app milliseconds, Jellyfin 100-ns ticks. The conversion to ticks happens in `api` (`playstate.rs`, `syncplay.rs`).
- **Not done yet:** audio/subtitle indices in the reports, a `PlaySessionId`, and marking the item played past ~90 % on Koi's side.

## 5.5 Direct play vs transcode

- **Now:** always direct play — `GET /Videos/{id}/stream?static=true` handed to mpv, which decodes the original file. Reports say `PlayMethod: DirectPlay`. Nothing asks the server first.
- **Planned:** `POST /Items/{id}/PlaybackInfo` with a permissive DeviceProfile, and, where a source only allows DirectStream or Transcode, the server's `TranscodingUrl` (HLS) handed to mpv the same way, reported as `Transcode`; on stop, release the transcode (the Stopped report and/or `DELETE /Videos/ActiveEncodings`). The Quality menu already lists the transcodes, disabled. Details in [doc 04 §4.5](04-JELLYFIN-API.md).
- **Hardware decoding:** `hwdec=auto-safe`. `hwdec=no` once reliably hung the app shortly after playback started (under the old blocking render path, not re-tested); do not change it without re-investigating. The decoder actually in use (`hwdec-current`) is logged once.

## 5.6 Subtitles and audio tracks

- **Embedded tracks:** mpv numbers each kind from 1 in the file's order; `tracks.rs` maps the chosen Jellyfin stream to that number (`aid` / `sid`, or `sid=no` for off).
- **External subtitles:** the Jellyfin subtitle URL ([doc 04 §4.7](04-JELLYFIN-API.md)) is passed as a subtitle file — in `sub-files` on load, or `sub-add … select` on a switch while playing.
- **Rendering:** mpv renders ASS/SSA/PGS and the rest itself — a key reason to use mpv rather than a browser engine.
- **Planned:** tell the server the chosen indices too (PlaybackInfo and progress reports).

## 5.7 Shipping libmpv

**Windows — built.**

- **Development:** `vendor/mpv/` holds `libmpv-2.dll` and its import library `libmpv.a` (gitignored). `crates/app/build.rs` links against it, copies the DLL into `OUT_DIR` (so `cargo run` and `cargo test` find it) and next to the executable in `target/<profile>/`, and falls back to the main checkout's `vendor/mpv/` from a git worktree ([doc 14 §14.8](14-DEV-ENVIRONMENT.md)). `KOI_MPV_DIR` points it elsewhere.
- **CI, releases and developers** (features/0019, 0022): `cargo run -p xtask -- setup` downloads shinchiro's pinned mpv-winbuild dev build (`xtask/src/main.rs` holds the URL and SHA-256) into `vendor/mpv/<arch>/`; `crates/player/build.rs` finds it (or the system's libmpv through `pkg-config` on Linux/macOS), and the installer and the portable zip ship its `libmpv-2.dll`.
- **Installer:** `packaging/windows/koi.iss` (Inno Setup) installs `koi.exe`, `libmpv-2.dll` and `THIRD-PARTY-NOTICES.txt` side by side. The workflows have not yet run on GitHub (features/0019).
- Use official, full builds: stripped builds silently lose codecs. Code-signing (SmartScreen) is not done.

**Linux and macOS — planned, not built.**

| OS | What to ship | Notes |
| --- | --- | --- |
| Linux | Distro `libmpv` (pkg-config), or `libmpv.so.2` bundled in an AppImage | Declare the runtime dependency in `.deb` / `.rpm`. |
| macOS | `libmpv.2.dylib` in `Contents/Frameworks` | Fix `@rpath` (`install_name_tool` / `dylibbundler`), then codesign and notarize. The fiddliest step. |

`fullscreen.rs` already uses winit's own full screen off Windows; nothing else in the engine is Windows-only.

## 5.8 The M2 spike — done

The spike was to prove, before building player UI: an eframe **glow** window gives a usable GL context; `libmpv2` with `render` draws video into it through an offscreen texture; egui can draw over the video; position updates arrive and seeking works. All four held (features/0005, features/0006), so egui + the render API stayed; neither the `wid` fallback nor the gtk4 alternative was needed.

## 5.9 Open questions

- **First-frame hitches:** 28–59 ms on the first rendered frame of each new stream (features/0006 "Round 9"), still unexplained.
- **Repaint while paused:** `paint` asks for a repaint every frame while a video is on screen; a paused or hidden picture could let the UI sleep.
- **Buffering UX:** `Playback::waiting` (`paused-for-cache`) and `buffered` exist; how they show without flicker.
- **hwdec** per OS, and whether it becomes a setting.
- **PlaybackInfo and transcoding** (§5.5) — the largest missing piece of playback.

---

*See next: [06 — Rust Guidelines](06-RUST-GUIDELINES.md).*
