# Feature 0009 — Quality selector (resolution first, then High / Medium / Low)

- **Status:** Planned — design agreed 2026-11-25, nothing built. Blocked on `POST /Items/{id}/PlaybackInfo` and transcoding, which do not exist yet: every stream is a direct stream (`api::Client::direct_stream_url`), and the player's Quality menu offers only "Original" (features/0015).
- **Milestone:** M4 (transcoding; see [docs/07-ROADMAP.md](../docs/07-ROADMAP.md)). Replaces the "Bitrate cap setting" row in [docs/08](../docs/08-FEATURES.md).
- **Owner / last worked by:** design agreed with the owner on 2026-11-25; nothing built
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
3. **4K Low (12 Mbps) stays**, although it is close to 1080p High (12.8 Mbps). The owner's call: on a 4K screen it keeps more detail in calm scenes, and it only loses out in dark scenes, grain and fast motion.
4. **4K re-encodes are allowed.** They are the heaviest job a server can get, and HDR sources also need tone-mapping, but the owner wants them offered.

### Talking to Jellyfin

- Send **both** the bitrate and the maximum resolution. Sending only `MaxStreamingBitrate` lets the server pick the resolution itself, so the person never gets what they chose.
- `PlaybackInfo` with `MaxStreamingBitrate` set to the tier's rate, then the transcode URL (`/Videos/{id}/master.m3u8`) with `MaxWidth`/`MaxHeight` (or `MaxHeight` alone) and `VideoBitrate`. Check the exact parameter names against the server's OpenAPI spec before building (the owner's server is v12; keep 10.11 working where cheap).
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

- 2026-11-25 — Resolution first, then High / Medium / Low, never a raw bitrate (owner).
- 2026-11-25 — Tiers ×0.6 / ×1 / ×1.6 of H.264 bases 20 / 8 / 4 Mbps; HEVC/AV1 ×0.6.
- 2026-11-25 — 4K Low at 12 Mbps stays; the "hide tiers that overlap the next resolution's High" rule is dropped (owner).
- 2026-11-25 — 4K transcodes are allowed (owner).
- 2026-11-25 — Original (direct play) is the default.

## Verification

Not built. To prove it: with the real server, each option produces a stream at the chosen resolution and close to the chosen bitrate (mpv's `video-params` and `video-bitrate`), a 1080p source never offers 4K, and switching quality resumes within a few seconds at the same position.

## Resume here 👈

Design only; nothing built. Start with the option-list function and its tests (it needs no server). Then `PlaybackInfo` with a device profile and the transcode URL in `api` — that is also the M2 transcoding fallback (docs/05 §5.5), so it may be worth its own feature file first.
