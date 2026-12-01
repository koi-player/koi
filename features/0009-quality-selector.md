# Feature 0009 — Quality selector (resolution first, then High / Medium / Low)

- **Status:** Planned — design agreed 2026-11-25, nothing built. Blocked on `POST /Items/{id}/PlaybackInfo` and transcoding, which do not exist yet: every stream is a direct stream (`api::Client::direct_stream_url`), and the player's Quality menu offers only "Original" (features/0015).
- **Milestone:** M4 (transcoding; see [docs/07-ROADMAP.md](../docs/07-ROADMAP.md)). Replaces the "Bitrate cap setting" row in [docs/08](../docs/08-FEATURES.md).
- **Last worked by:** design agreed on 2026-11-25; nothing built
- **Related docs:** [docs/04 §Playback](../docs/04-JELLYFIN-API.md) (PlaybackInfo, `master.m3u8`), [docs/05](../docs/05-MPV-INTEGRATION.md) (direct play by default), [features/0008](0008-ui-foundation-and-motion.md) (menu component)

## Goal

Let people choose picture quality the way they already understand it: a resolution, then how good it should look at that resolution. Nobody has to know what "8 Mbps" means. Other clients show a bitrate on its own, which says nothing unless you also know the resolution and codec. This menu always fixes both.

## Scope

**In scope:**
- The quality menu in the player and its rules (below).
- Asking Jellyfin for exactly the chosen resolution and bitrate.
- Remembering the last choice (see "Open questions").

**Out of scope:**
- Seamless adaptive switching (ABR) mid-play. Changing quality restarts the stream at the current position, with a short re-buffer.
- Upscaling. Jellyfin never transcodes up, and we never offer it.
- A raw "Mbps" setting. If one is ever added, it belongs in an advanced settings page, not in this menu.

## Design / approach

### The menu

```
Original          ← default: direct play, no transcode
Auto
──────────
4K      ›  High · Medium · Low
1080p   ›  High · Medium · Low
720p    ›  High · Medium · Low
480p                (one option, no tiers)
```

- **Original** is the default and plays the file as it is. mpv plays almost every format, so transcoding is only for bandwidth, server limits or weak hardware.
- **Auto** picks a resolution and tier from measured throughput. It is still a fixed choice per stream, not ABR.

### Bitrates

Each tier multiplies a base rate for its resolution: **Low ×0.6, Medium ×1, High ×1.6**.

| Resolution | Low | Medium | High |
| --- | --- | --- | --- |
| 4K | 12 Mbps | 20 Mbps | 32 Mbps |
| 1080p | 4.8 Mbps | 8 Mbps | 12.8 Mbps |
| 720p | 2.4 Mbps | 4 Mbps | 6.4 Mbps |
| 480p | one option (~1.5 Mbps) | | |

These are H.264 rates. When the server encodes to **HEVC or AV1**, use about **×0.6** of each.

Why three tiers and no more: each step is about 1.6× the one before, close to the smallest difference people can see. A tier in between would look like one of its neighbours.

### Which options are shown

1. **Only resolutions at or below the source.** A 1080p file shows 1080p, 720p and 480p.
2. **No tier at or above the source's bitrate.** That tier would be bigger than the original and look no better; Original covers it. For example, a 4K web release at 18 Mbps loses 4K Medium and 4K High.
3. **4K Low (12 Mbps) stays**, although it is close to 1080p High (12.8 Mbps). On a 4K screen it keeps more detail in calm scenes, and it only loses out in dark scenes, grain and fast motion.
4. **4K re-encodes are allowed.** They are the heaviest job a server can get, and HDR sources also need tone-mapping, but they are offered.

### Talking to Jellyfin

- Send **both** the bitrate and the maximum resolution. Sending only `MaxStreamingBitrate` lets the server pick the resolution itself, so the person never gets what they chose.
- `PlaybackInfo` with `MaxStreamingBitrate` set to the tier's rate, then the transcode URL (`/Videos/{id}/master.m3u8`) with `MaxWidth`/`MaxHeight` (or `MaxHeight` alone) and `VideoBitrate`. Check the exact parameter names against the server's OpenAPI spec before building (the test server is v12; keep 10.11 working where cheap).
- Pick the codec multiplier from the codec the server actually returns in `TranscodingUrl`, not the one we asked for.
- On a quality change, stop the old transcode (`DELETE /Videos/ActiveEncodings`) and restart at the current position.

- Crates/modules touched: `api` (PlaybackInfo parameters, transcode URL), `app` player (restart at position), the `Select` / `Menu` components in `crates/ui/src/ui/components/` and the player's Quality menu (`crates/app/src/player_screen/parts.rs`).
- New dependencies: none.

## Task checklist

- [ ] Confirm the transcode parameter names against the v12 OpenAPI spec (and 10.11 where cheap).
- [ ] Pure function: source (resolution, bitrate, codec) → list of offered options. Unit-test the two hiding rules.
- [ ] `api`: request a transcode for a given resolution and bitrate.
- [ ] Player: switch quality at the current position; stop the old transcode.
- [ ] Auto: measure throughput and pick an option.
- [ ] Menu UI from `ui::components`, in the dev gallery.
- [ ] Tests (right-sized, docs/12): option list rules; wiremock test for the request parameters.
- [ ] Docs: replace the bitrate-cap row in docs/08; note it in docs/04 and docs/05.

## Open questions

- Is the choice remembered per device, per server, or per network (home Wi-Fi vs away)?
- Should Auto ever choose something other than Original when bandwidth is plenty?
- What does 480p get on HEVC/AV1: same single option at ×0.6?

## Decision log

- 2026-11-25 — Resolution first, then High / Medium / Low, never a raw bitrate.
- 2026-11-25 — Tiers ×0.6 / ×1 / ×1.6 of H.264 bases 20 / 8 / 4 Mbps; HEVC/AV1 ×0.6.
- 2026-11-25 — 4K Low at 12 Mbps stays; the "hide tiers that overlap the next resolution's High" rule is dropped.
- 2026-11-25 — 4K transcodes are allowed.
- 2026-11-25 — Original (direct play) is the default.

## Verification

Not built. To prove it: with the real server, each option produces a stream at the chosen resolution and close to the chosen bitrate (mpv's `video-params` and `video-bitrate`), a 1080p source never offers 4K, and switching quality resumes within a few seconds at the same position.

## Built 2026-11-30

- `quality.rs`: the options for a file, the bit rates, what Auto picks (70 % of the measured speed), how a choice is kept in the config (`"auto"`, `"original"`, `"1080p-medium"`). Tested.
- `api::transcode`: `POST /Items/{id}/PlaybackInfo` with a profile that offers only HLS, H.264 and AAC; the answer's `TranscodingUrl` with `MaxHeight`, `MaxWidth` and `VideoBitrate` set to what was chosen (so the server doesn't pick the resolution); `DELETE /Videos/ActiveEncodings`; `GET /Playback/BitrateTest`. Tested with a mock server.
- `app/stream.rs`: `start_playing` asks for a transcode when the quality means one, and plays it when the answer comes; if the server won't, it says so and plays the original from the same place. A change of quality, audio or subtitles restarts the stream at the current position. The reports carry the server's play session id and `PlayMethod: Transcode`.
- Subtitles in a transcode: text subtitles are loaded as files from the server (even embedded ones); image subtitles (PGS, DVD) are burned in by the server.
- The panel (`player_screen/quality.rs`, the gauge button on the right pill): Original, Auto and the resolutions the file offers; the tiers of the one chosen with its rate; the line's measured speed, when, and a Test speed button.
- The speed test (`app/stream.rs`): downloads 1, 4 and 16 MB from the server's bit rate test, stopping at the first that takes over 3 s; run at the start when nothing was measured or the last is over 12 h old, and not while a film plays; the result is kept in the config (`bitrate_bps`, `bitrate_at`).
- Remembered: the choice is kept per user in the config for every film (the open question's answer for now). Auto is the default; with no measurement it plays the original.

- 2026-11-30 (later): the panels over the picture (Extras, Quality, Playback info) use the app's floating-panel glass (`Glass::Panel`, part-way frosted) rather than fully frosted; the quality button is a signal icon. Subtitle sync says when it can't work: image subtitles (PGS, DVD) in a transcode are burned in by the server, so the slider is replaced by the reason (play the original, or pick a text subtitle) and Z/X show it. In the original, mpv shifts image subtitles too, so sync stays on there.

- 2026-11-30 (last): image subtitles (PGS, DVD) hold the original: with one chosen, the film plays as it is whatever the quality, rather than having the server burn them in where they can't be moved, sized or turned off (`transcode_plan`; the card says why). A transcode is always asked for with no subtitle stream (`SubtitleStreamIndex: -1`): left out, the server picked the user's default and burned it in, over Koi's own, which is how subtitles showed twice. The Extras and Quality options are one card each, opened by their buttons on the right pill (`player_screen/card.rs`): every option is a row with its control beside it (speed, sync, aspect, playback info; Original and Auto, a row of Low / Medium / High per resolution, what plays, the connection and Test speed). The playback info keeps its own panel at the top right.

- 2026-12-01: the card and its button redone, because rows of different lengths, a lone chip for 480p and a status sentence made it hard to read. **The button** is a badge with the resolution on screen (`4K`, `1080p`, `720p`), filled with the accent colour while the server transcodes, so what plays and whether it is the file itself show without opening anything; it still names itself "Quality" (the right pill makes room for its width, `quality::button_width`). **The card** (320 wide): Auto and Original, with one line under them saying what the choice plays and why ("720p Medium, 4 Mbps, to fit your line", "The original: these subtitles are images", "About 8 Mbps instead of 40 Mbps"); a row per resolution up to the file's, every row with Low, Medium and High in the same places, the ones the file can't give dimmed with the reason on hover (`quality::missing`: no smaller than the original, 480p comes in one size), the others showing their rate on hover; a footer with the line's speed, when it was measured, and Test speed. Only the choice is lit. Not yet looked at in the running app.

- 2026-12-01 (later): the measured speed is a small "54 Mbps" with a refresh button at the end of the Auto / Original row (when it was measured is in the button's hint), not a footer, and the card says "speed", not "line". A choice that makes the same stream as the one playing (Auto when the original fits, then Original) does not reload (`set_quality`, `wanted_target`); it only drops any transcode still being made.

- 2026-12-01 (last): the quality card has no hairlines and no sentence for the original (the badge and the lit chip say it); a note shows only when something is not plain (a transcode and why, image subtitles, a small file). The reasons a tier is dimmed are hints on a hover of their own over the chip, since egui never reports a dimmed widget as hovered. The speed is in the secondary ink, with a film icon beside it whose hint is the file's native bit rate.

- 2026-12-01 (after): the native bit rate is words, not an icon: "51 Mbps · 54 Mbps" then the refresh button, each with a hint ("This video's native bitrate", "Your connection speed to the server"). Low, Medium and High share their row equally (`Chip::min_width`). Words on the card and the other panels over the picture use `PANEL_SECONDARY`, not `TEXT_SECONDARY`, which is too dim over glass.

- 2026-12-01 (switcher): the card's top is a glass switcher, Auto / Original / Manual, filling the width (`Segmented::min_width`); Manual is lit once a tier is chosen below and, pressed, starts from 1080p (or the highest the file has) at Medium. Under it one row: "51 Mbps · 54 Mbps ↻". Then the note, if any, and the resolution rows as before.

- 2026-12-01 (two options): no Manual. The switcher is Original (left, and now the default quality) | Auto, with neither lit while a tier below is chosen (`Segmented` takes an index past its last option as "none chosen"). The numbers are above it: a film icon and the video's bit rate at the left, a wifi icon, the measured speed and the refresh button at the right. The notes "The original: ..." are gone; a note shows only for a transcode and its rate, or the test running. A config that already holds "auto" keeps it.

## Resume here 👈

Try it on the real server: each fixed quality produces a stream near the chosen size and rate; check the parameter names the server accepts (`MaxHeight`/`MaxWidth`/`VideoBitrate` in the `TranscodingUrl`), that an audio change and a PGS subtitle restart the stream, and that 4K HDR is tone-mapped. Not done: the HEVC and AV1 rates (the profile asks for H.264 only), a per-network choice.
