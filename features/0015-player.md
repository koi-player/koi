# Feature 0015 — The player

- **Status:** In progress
- **Milestone:** M2 — Playback (see [docs/07-ROADMAP.md](../docs/07-ROADMAP.md))
- **Owner / last worked by:** Claude on 2026-11-27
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

- `player_screen.rs` — the screen: video, the backdrop until the first picture, visibility (controls stay while paused, while a list or the strip is open, and fade with the pointer after 2.5 s), keys, the click on the video (a single click pauses once a double click can no longer follow; a double click is full screen). It reports [`Act`]s; the app carries them out (`app.rs` `player_act`).
- `player_screen/parts.rs` — the bar, the preview, the menus, volume, tooltips.
- `player.rs` / `player/control.rs` — mpv: `time-pos`, `duration`, `demuxer-cache-duration`, `volume`, `mute`, `speed`, `paused-for-cache` observed on the events thread into `Playback`; new commands seek (keyframes while dragging, exact on release), volume, speed and track switching without a reload (`sub-add … select` for an external subtitle, reused if already added).
- `player/fullscreen.rs` — full screen by hand on Windows: frame off, the monitor's size plus one pixel (docs/13 L-0028 — winit's exact-size full screen froze and crashed playback).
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
- [ ] Report progress to the server (`/Sessions/Playing*`, docs/05 §5.4)
- [ ] Next episode / end of film

## Verification

fmt / clippy `-D warnings` / workspace tests green. Scenario `player` (preview data) passes; its screenshots show the controls, the total-length switch, the chapter strip and a long subtitles list. Tried by the owner against the real server: films and Glee episodes start with their details (resume points, subtitle picks — seen in the log), the layout and subtitle lift approved. The glass lens knob is not in a screenshot (a scenario can't hold the mouse).

Two scenario runs hung (no frames after Play, watchdog) while a second copy of the app was open; 8 of 8 passed with it closed. Not explained.

## Resume here 👈

Merged to `main`. Next: progress reporting to the server (`/Sessions/Playing*`); then what happens at the end of a film or episode (next episode). Still to watch for: trickplay on a library that has it, and the one item seen playing with no tracks listed in its details.
