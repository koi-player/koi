# mpv

Read this before touching playback. It covers how Koi plays video: libmpv drawing into the app's own OpenGL context, driven from two threads of its own, reporting back to the Jellyfin server, and shipped beside the executable. The engine is `koi-player` (`crates/player/src/`); the player's screen and everything Jellyfin-specific are in the app.

| Piece | Where |
| --- | --- |
| The engine's public functions, the render side, mpv's options | `crates/player/src/player.rs` |
| The control and events threads; numbered loads and seeks | `crates/player/src/player/control.rs` |
| The offscreen target, the quad that draws it, the GL loader | `crates/player/src/player/surface.rs` |
| The player's own full screen | `crates/player/src/player/fullscreen.rs` |
| The player's screen: controls, chapters, trickplay, skip, episodes, quality | `crates/app/src/player_screen.rs`, `player_screen/` |
| Choosing the stream and tracks, starting playback | `crates/app/src/app.rs` (`start_playing`, `player_act`), `app/stream.rs`, `tracks.rs`, `quality.rs` |
| Watch together driving the player | `crates/app/src/together/driver.rs`, `app/group.rs` |
| Playback reports to the server | `crates/app/src/playstate.rs`, `api::playstate` |

## What we link against

- **`libmpv`** (ABI ≥ 2.0, mpv ≥ 0.35), linked dynamically. Windows uses shinchiro's mpv-winbuild build pinned in `xtask/src/main.rs` (URL and SHA-256).
- **`libmpv2`** 7.x with only its `render` feature. (The older `libmpv-rs` is abandoned.)
- **LGPL-2.1**, FFmpeg inside it. `packaging/windows/THIRD-PARTY-NOTICES.txt` ships with the installer.

All of mpv's `unsafe` is in `koi-player`. The app calls only the safe functions in `koi_player::player` (imported as `crate::player`).

## How video gets on screen

**libmpv's OpenGL render API (`mpv_render_context`), on the UI thread, in egui's own GL context.**

- `player::paint(ui, rect, alpha)` adds an `egui_glow` paint callback. Inside it, mpv renders its current frame into an **offscreen texture** (`surface.rs`, `Target`), which is then drawn as a quad into the callback's rectangle. The video is just another thing egui paints: controls, popovers and glass are drawn over it in the normal order, and `alpha` fades it in.
- The texture only grows, in steps of 512 px, so a resize drag reallocates it a handful of times. While the size keeps changing with no new video frame, it re-renders at most every 30 ms and stretches the last picture in between.
- mpv is created on the app's **first frame** (`player::service`, called every frame on every screen), so its ~0.25 s start-up disappears into start-up instead of freezing the first Play.
- `service` also keeps mpv answered when no video is on screen: with `AdvancedControl` on, mpv requires `update()` after each of its update callbacks, and its video thread waits for a handed-over frame to be rendered. mpv's update callback calls `request_repaint()`, so a sleeping UI wakes.
- **mpv's options** (`PlayerState::new`): `vo=libmpv`, `hwdec=auto-safe`, `video-timing-offset=0`, `keep-open=yes` with `keep-open-pause=no`. At the end of a file it stays on the last picture, still seekable, without pausing behind the app's back; without it, a seek near the end turned the picture black and broke the player. `KOI_MPV_LOG=<file>` writes mpv's own verbose log.

> **Required: `video-timing-offset=0`.** By default mpv hands the render API each frame up to 50 ms early and then blocks inside `mpv_render_context_render()` until the frame's display time. That pins the whole UI to the video's frame rate, and mpv documents it on the function itself. With the offset at 0, `render()` costs only its real GPU work (~1 ms). Don't remove it, and don't "solve" a slow `render()` with a render thread: one with a shared GL context was built and deleted (half-drawn frames, a cross-thread GL error, no speed-up).
>
> **GL state:** mpv expects GL state at its defaults on entry and leaves the viewport and scissor undefined on exit. Before `render()` the callback disables scissoring and blending and unbinds egui's program and VAO. Afterwards it rebinds egui's framebuffer and restores viewport and scissor before drawing the quad (`player.rs`, `render` / `present`). A `render()` over 8 ms is logged, and its time goes to the profiler (slice `mpv_render`).

**Full screen** (`fullscreen.rs`): on Windows the player makes the window full screen by hand, with the frame off and the window sized to the monitor **plus one pixel**, instead of winit's `ViewportCommand::Fullscreen`. A window exactly the monitor's size gets Windows' "independent flip". Switching into that froze the app for seconds inside mpv's and the glass's GL calls, then crashed it. The style and placement are saved and restored on the way out. Other platforms use winit's full screen.

**Not used:** `wid` embedding (mpv drawing its own child window), because UI over a child window is the problem it brings.

## Controlling mpv: the control and events threads

**The UI thread never calls mpv's client API** (`loadfile`, `stop`, any property get or set). Those calls wait for mpv's core, which can itself be waiting for the UI thread to render a frame: a 200 ms freeze per call at the wrong moment. `control.rs` starts two threads that live for the rest of the process:

- **`mpv-control`** takes `Command`s from a channel and makes the blocking calls, in order: `Load`, `Play`, `SetPause`, `SetMute`, `Seek`, `SetVolume`, `SetAudio`, `SetAudioDevice`, `ListAudioDevices`, `SetSpeed`, `SetSubPos`, `SetTracks`, `Stop`. A call over 50 ms is logged.
- **`mpv-events`** observes `time-pos`, `duration`, `demuxer-cache-duration`, `volume`, `mute`, `speed`, `paused-for-cache` and `eof-reached` into the shared `Playback` (position, duration, buffered, volume, muted, speed, waiting, ended). `PlaybackRestart` means the first frame of a load (or the end of a seek) is there; `EndFile` means ended. It wakes the UI on any change it shows.

The UI thread keeps its **own record** of what it asked for (`PlayerState`: loaded URL, chosen tracks, paused) and reads mpv's state only from what the events thread published. Nothing is polled per frame.

**Numbered loads ("generations").** Every load or stop gets the next number. A queued command for an older number is dropped instead of reaching whatever is loaded now (for example, un-pausing a film that was closed before mpv got to it). `Stop`, mute, volume, the sound's setup, speed and subtitle position are never stale. A picture counts as ready only when mpv announces the first frame of the *current* number, matched by URL, so a new item never shows the previous one's last frame.

**Numbered seeks.** `seek` and `set_tracks` return a number; `seek_landed()` reaches it once mpv has finished (the next `PlaybackRestart` after a seek; at once after a track switch). Watch together says Ready only once a jump has landed.

### The engine's functions (`koi_player::player`)

| Function | What it does |
| --- | --- |
| `load(url, &PlayOptions)` | Loads a stream **paused and muted**; a no-op if that URL with those tracks is already loaded. Tracks and start are options for this file only (`aid`, `sid`, `start`, `sub-files`), so one item's choice never carries over. A load of the same film at another quality is a new stream. |
| `commit_playback()` | Unmutes and plays: the user pressed Play. |
| `unmute_paused()` | Heard but still paused: a group's film waiting for the group's start. |
| `stop()` | Unloads, so nothing stays loaded behind a closed player. |
| `toggle_pause()`, `set_paused(bool)` | The controls toggle; watch together says which. |
| `seek(seconds, exact)` | `absolute+exact` for a click or key, `absolute+keyframes` for a drag. Shows the new position at once (`assume_position`). |
| `set_tracks(&PlayOptions)` | Switches audio and subtitles without reloading; an external subtitle file is added once (`sub-add … select`) and reselected after. |
| `set_volume`, `set_mute`, `set_speed` | As named. The volume goes to `MAX_VOLUME` (200): mpv's own `volume` stops at 100, and above it the rest is a `volume` filter in `af` (labelled `@koi-boost`, the same cubic curve as mpv's), followed by `alimiter` so peaks don't clip. A change within the boost goes through `af-command`, without rebuilding the chain. `playback().volume` reports the boosted value. |
| `set_audio(AudioSetup)` | The channels sent (`audio-channels`: `auto-safe`, `stereo`, `5.1`, `7.1`, with `audio-normalize-downmix`), clearer voices (`audio-swresample-o=clev=1.414,slev=0.5`: the centre channel louder in a mix down to stereo), passthrough (`audio-spdif`: Dolby and DTS sent untouched, so no filter, volume or screen share hears them), the delay (`audio-delay`), and the filters before the boost: `dynaudnorm` (`@koi-loudness`, even out loudness), the equalizer (a `volume` that lowers the sound by the largest lift, `@koi-eq-pre`, then one `equalizer` per band at `EQ_FREQUENCIES`, `@koi-eq0` to `@koi-eq5`, left out while all bands are flat) and `acompressor` (`@koi-night`, night mode). Only what changed is set: a chain that keeps its shape gets new band gains through `af-command`, since setting `af` rebuilds the chain with an audible gap. A change of channels, clearer voices or passthrough runs `ao-reload`. |
| `test_sound::{keep, stop, playing}` | Settings → Audio's test sound: a beat made by `aevalsrc` (kick, chord, hi-hat), looped, on a second mpv with no picture on a thread of its own, so a video loaded in the player is never touched. It goes through the same output and setup (the same `Sound` code), and plays only while the page calls `keep` each frame: it stops by itself 1.5 s after the calls stop. |
| `set_audio_device(name)`, `ask_audio_devices()`, `audio_devices()` | The output (`audio-device`; empty is `auto`, the system's default), reopened only when it differs from the last. The list comes from `audio-device-list`, read on the control thread into a shared copy; the UI is woken when it is there. Before the first video there is no player to ask, so the test sound's thread asks an idle mpv of its own. |
| `lift_subtitles(covered, height)` | Moves subtitles above the controls while they show (`sub-pos`). |
| `playback()`, `video_ready()`, `seek_landed()` | What the screen, the reports and watch together read each frame. |
| `paint(ui, rect, alpha)`, `service(ui)`, `fullscreen::{set, is_on, remember_window}` | Above. |

### How the app drives it

- **Play** (`start_playing`, `app/stream.rs`): the stream is either the original file (`api::Client::direct_stream_url`, direct play) or, at any other quality, the server's transcode: `POST /Items/{id}/PlaybackInfo`, then its HLS address, with a play session id ([jellyfin-api](jellyfin-api.md#playback)). Tracks come from the detail card's choice, the series' choice, or the server's default (`tracks.rs` maps Jellyfin's `MediaStreams` to mpv's numbers; an external subtitle becomes a URL). The start is a chosen scene or Start over, else the resume point. Then `load`, `commit_playback` (or `unmute_paused` in a group), then Settings → Audio's `set_audio` and `set_audio_device`, and the last volume, at most 100: a boost lasts until the next video, and neither the saved volume nor Jellyfin's reports go past 100. The audio language (Settings → Audio) picks the default track when nothing else chose one (`tracks::Streams::chosen`).
- **Spatial sound** (`app/spatial.rs`): a thread asks Windows (`SpatialAudioDeviceConfiguration`) whether spatial sound such as Dolby Atmos for Headphones is on for the output Koi plays through (the one chosen under Output, else the default), and asks again when it or the output changes. Windows has no yes or no for it: the active format's GUID is read, and empty or zero is off. Settings → Audio then warns while Sound channels isn't Stereo: with spatial sound on, a surround track's centre channel (the voices) is lost in a Discord screen share, which captures what Koi sends. Stereo puts the voices in left and right.
- **The player screen** paints the video, shows the backdrop until `video_ready()`, and draws the controls on glass. It never talks to mpv itself: it returns `Act`s, and `App::player_act` carries them out.
- **Watch together** (`together/driver.rs`): a pure state machine on the UI thread, fed each frame with `video_ready`, `seek_landed`, stalls (`Playback::waiting`) and the position. Its `Output::Player` orders are carried out in `app/group.rs` through the same functions.

## Reporting to Jellyfin

`playstate.rs` has a `Tracker` that looks at the player once a frame (pure and quick) and a `Sender` that posts the reports in order from one task on the runtime (`api::playstate`). The tracker sees the item playing in this window **only once `video_ready()`** and until `Playback::ended`.

| Player change | Report |
| --- | --- |
| An item's first picture is on screen | `POST /Sessions/Playing` |
| Playing, 10 s since the last report | `Progress`, `TimeUpdate` |
| Paused or unpaused | `Progress` at once, `Pause` / `Unpause` |
| Position more than 3 s from where it should be (a seek, skip, chapter) | `Progress` at once, `TimeUpdate` |
| Player closed, film ended, nothing playing, or the window closed with its X | `POST /Sessions/Playing/Stopped` with the last position |
| Another item replaces it (next episode, or a switch between direct play and a transcode) | `Stopped` for the old one, then a start for the new |

- Reports carry the play method, the play session id, and the audio and subtitle stream indices. A stopped transcode is released (`DELETE /Videos/ActiveEncodings`).
- **Watched:** stopped past 90 % (`WATCHED_FROM_PERCENT`) counts as watched.
- **Resume:** the stopped position is what the server keeps; the next Play passes it as mpv's `start`.
- **Units:** mpv speaks seconds (float), the app milliseconds, Jellyfin 100-ns ticks. Conversion to ticks happens in `api` (`time`, `playstate`, `syncplay`).
- A crash or a killed process still leaves the session open on the server.

## Decoding, subtitles and tracks

- **Hardware decoding:** `hwdec=auto-safe`. `hwdec=no` once reliably hung the app shortly after playback started (under an older render path, not re-tested), so don't change it without re-investigating. The decoder in use (`hwdec-current`) is logged once.
- **Embedded tracks:** mpv numbers each kind from 1 in the file's order; `tracks.rs` maps the chosen Jellyfin stream to that number (`aid`/`sid`, or `sid=no`).
- **External subtitles:** the Jellyfin subtitle URL is passed as a subtitle file, in `sub-files` on load or `sub-add … select` while playing.
- mpv renders ASS/SSA/PGS itself, a key reason to use mpv rather than a browser engine.

## Shipping libmpv

- **Development:** `cargo run -p xtask -- setup` puts `libmpv-2.dll` and its import library `libmpv.a` in `vendor/mpv/<arch>/` (gitignored). `crates/player/build.rs` links against it (or the system's through `pkg-config` on Linux and macOS); `crates/app/build.rs` copies the DLL next to the executable and where `cargo test` finds it, falling back to the main checkout's from a worktree. `KOI_MPV_DIR` points elsewhere.
- **Windows installer:** `packaging/windows/koi.iss` (Inno Setup) installs `koi.exe`, `libmpv-2.dll` and `THIRD-PARTY-NOTICES.txt` side by side; the portable zip has the same files. Use full builds of libmpv: stripped ones silently lose codecs.
- **Linux and macOS aren't shipped.** Linux would use the distro's `libmpv` or bundle `libmpv.so.2` in an AppImage; macOS needs `libmpv.2.dylib` in `Contents/Frameworks` with `@rpath` fixed, then codesigning and notarizing. Only `fullscreen.rs` has Windows-only code, and it uses winit's full screen elsewhere.
