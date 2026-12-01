# Feature 0015 — The player

- **Status:** In progress — merged into `main` 2026-11-27 and used live with films and episodes. Since then: playback is reported to the server (2026-11-29), skip intro / Next episode / the episode list ([features/0017](0017-skip-and-episodes.md)), watch-together controls ([features/0010](0010-watch-together.md)), and the pills answer as one piece of glass. Open: `PlaybackInfo` and transcoding, marking watched past ~90 %, track indices in the reports, media keys.
- **Milestone:** M2 — Playback (see [docs/07-ROADMAP.md](../docs/07-ROADMAP.md))
- **Last worked by:** Claude on 2026-11-27; status brought up to date 2026-11-29
- **Related docs:** [docs/05](../docs/05-MPV-INTEGRATION.md) (mpv), [features/0005](0005-player-mvp.md) (the first player), [features/0014](0014-home.md) (the detail card that starts playback)

## Goal

Controls over the video worth watching a film with: a bar that shows the chapters and previews where it leads, and the choices a film needs — subtitles, audio, quality, speed, volume, full screen — on liquid glass.

## The layout (chosen 2026-11-27)

Three were built and compared in the app; the one kept (`player_screen/cinema.rs`):

- **Top left:** Back (glass) and the title, with its subtitle line.
- **Foot, over a dark fade:** the chapter playing, over a glass capsule the window's width (as Apple's player has it) holding the time played, the bar and the time left — a click on the time left shows the total length instead. The bar has a short mark where each chapter starts. Under the pointer the track thickens and a small white capsule knob grows out of it; held, the knob lifts into a clear glass lens that stretches with the drag (the volume slider's knob too). Above it floats a glass preview — the trickplay picture at that time (else the chapter's still), the chapter's name and the time.
- **Subtitles** move up above the controls in one step while they show (above the chapter strip when it is open) and back down once they have faded (mpv `sub-pos`). Not along with the fade: mpv redraws subtitles once per video frame, so a quarter-second fade moved them in ~30 px jumps.
- **Under the bar, two glass pills:** play/pause, back and forward 10 s, volume (mute + slider) on the left; chapters, subtitles, audio, quality, speed and full screen on the right. Lists open above the times. The chapters button opens a strip of every chapter's still on glass, over the bar.
- Every control has a tooltip, with its key.
- Removed: a single capsule holding everything (chapters as bar segments), and a slim bar with all choices in a panel at the side.

## How it works

- `player_screen.rs` — the screen: video, the backdrop until the first picture, visibility (controls stay while paused, while a list or the strip is open, and fade with the pointer after 2.5 s), keys, the click on the video (a click pauses at once; a double click is full screen and undoes its first click's pause, L-0034). It reports [`Act`]s; the app carries them out (`app.rs` `player_act`).
- `player_screen/parts.rs` — the bar, the preview, the menus, volume, tooltips.
- `crates/player/src/player.rs` / `player/control.rs` (the `koi-player` crate since 2026-11-29) — mpv: `time-pos`, `duration`, `demuxer-cache-duration`, `volume`, `mute`, `speed`, `paused-for-cache` observed on the events thread into `Playback`; new commands seek (keyframes while dragging, exact on release), volume, speed and track switching without a reload (`sub-add … select` for an external subtitle, reused if already added).
- `crates/player/src/player/fullscreen.rs` — full screen by hand on Windows: frame off, the monitor's size plus one pixel (docs/13 L-0028 — winit's exact-size full screen froze and crashed playback).
- `trickplay.rs` — Jellyfin trickplay tile sheets (`/Videos/{id}/Trickplay/{width}/{sheet}.jpg`, `BaseItemDto::trickplay`); `api::ImageType::Trickplay`.
- Volume is saved in the config (`volume`) when the pointer lets go, and each film starts at it. Only scenario runs start muted now.
- **Playing waits for the item's own details** (`app.rs` `play` → `start_when_ready`): resume point, the server's subtitle pick, chapters, trickplay. An episode played from its series' card used to start at 0:00 with none of them (docs/13 L-0029). A "player: starting" log line says what mpv was given.
- **A series' next episode:** `/Shows/NextUp` with `nextUpDateCutoff` far back and `enableResumable`; without an answer, where the user's own watching left off (`series::left_off`).

Keys: Space/K pause · ←/→ (J/L) 10 s · Page Up/Down chapter · ↑/↓ volume · M mute · F full screen · Esc leaves full screen.

## Task checklist

- [x] Playback state from mpv; seek, volume, speed, tracks while playing
- [x] Bar with chapters, buffered, drag/click seeking; trickplay/still preview
- [x] Menus: subtitles, audio, quality (original only), speed; chapter strip
- [x] Full screen without the independent-flip crash; double click without a pause
- [x] Tooltips; volume remembered
- [ ] Verify with real playback: trickplay on the real server, full screen, track switching, external subtitles
- [ ] Quality: transcoding (the lower qualities are listed but not offered)
- [x] Report progress to the server (`/Sessions/Playing*`, docs/05 §5.4) — 2026-11-29: `crates/app/src/playstate.rs` + `api::playstate`; started, progress every 10 s and at once on pause, play or a jump, and stopped (the resume point)
- [ ] Mark watched past ~90 % (`POST /UserPlayedItems/{id}` exists in `api` for the menus; not called from the player)
- [ ] Audio and subtitle stream indices in the reports
- [x] Next episode at the end of an episode (features/0017); the end of a film just stops on its last frame
- [ ] Media keys and the OS now-playing panel

## Verification

fmt / clippy `-D warnings` / workspace tests green. Scenario `player` (preview data) passes; its screenshots show the controls, the total-length switch, the chapter strip and a long subtitles list. Tried live against the real server: films and Glee episodes start with their details (resume points, subtitle picks — seen in the log), the layout and subtitle lift approved. The glass lens knob is not in a screenshot (a scenario can't hold the mouse).

Two scenario runs hung (no frames after Play, watchdog) while a second copy of the app was open; 8 of 8 passed with it closed. Not explained.

## Resume here 👈

Merged and in daily use. 2026-12-01: the computer is kept awake while something plays, the screen too while there is a picture (`crates/player/src/player/awake.rs`, asked each frame from `player_housekeeping`); not yet on macOS or Linux. 2026-12-01: the Extras card is tidied (both sliders one length, values right-aligned in one slot width with a reset each, aspect ratio across its row, the switch at the row's end, hints on the names that need one) and the Playback info panel is a live dashboard: Video (codec and profile, size, file and drawn frame rate, bit rate, bit depth and chroma, range and primaries), Audio (codec, channels, sample rate, bit rate), Performance (decoder drops, display drops, late frames, A/V sync; a rising drop count turns warm), Playback (direct or transcoded, container, decoder) and Network (buffer ahead or waiting, download speed), in one to three columns as the window allows. The numbers are mpv's, read on the events thread about once a second only while the panel shows (`crates/player/src/player/control/stats.rs`, `player::want_stats` and `player::stats`); the server's range name is used only to tell Dolby Vision or HDR10+ from a plain PQ picture. Words for the numbers: `crates/app/src/player_screen/stats.rs`. Not yet looked at in the running app. Marking watched past 90 % and the stream indices in the reports were done in features/0030. Next, in order:
1. ~~Mark watched past ~90 % and the audio/subtitle indices in the reports~~ (done, 0030).
2. **`POST /Items/{id}/PlaybackInfo` with a device profile**, and the transcoding fallback (docs/05 §5.5) — the stream is always a direct stream today. The quality menu's lower qualities wait on this ([features/0009](0009-quality-selector.md)).
3. Remote control from the server (only `DisplayMessage` is handled), media keys, the OS now-playing panel.
4. The step 9 sweep of [features/0008](0008-ui-foundation-and-motion.md): the player's fades still use egui's `animate_bool_with_time`.

Still to watch for: trickplay on a library that has it; the one item seen playing with no tracks listed in its details; two scenario runs that hung while a second copy of the app was open.

## History

### Resume note as of 2026-11-27


Merged to `main`. Next: progress reporting to the server (`/Sessions/Playing*`); then what happens at the end of a film or episode (next episode). Still to watch for: trickplay on a library that has it, and the one item seen playing with no tracks listed in its details.
