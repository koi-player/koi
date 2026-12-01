# Feature 0031 — Casting to Chromecast, AirPlay and DLNA devices

- **Status:** Planned. Nothing built. The Cast button (0030) lists the user's own Jellyfin sessions only; this adds devices that are not Jellyfin clients.
- **Milestone:** post-v1
- **Last worked by:** Claude on 2026-11-30
- **Related docs:** [0030](0030-remote-control-and-device-info.md), [0009](0009-quality-selector.md), [docs/10 §10.1](../docs/10-CONSIDERATIONS-AND-DECISIONS.md), [docs/03](../docs/03-TECH-STACK.md)

## Goal

The Cast button also lists Chromecasts, Apple TVs and DLNA/UPnP renderers (most smart TVs) on the local network. Choosing one plays what plays here on it, and the button drives it (pause, seek, volume, stop) like a Jellyfin session.

## Why it is more than a list of devices

- **The device fetches the video itself**, from the server, by a URL it can reach. Jellyfin wants the access token in that URL (`api_key`); Koi has no admin keys (AGENTS.md §2), so the URL carries the user's own token to a device on the LAN. That needs a decision (a short-lived token, or Koi serving the file itself).
- **Most of these devices play far less than mpv.** A Chromecast takes H.264 (HEVC on the Ultra) with AAC, MP4 or HLS; a library of MKV, TrueHD and PGS subtitles mostly needs the server to transcode to HLS. Koi has no `PlaybackInfo`, device profile per target or transcoding yet (0009, docs/10 §10.1). **Transcoding is a prerequisite for Chromecast, and for much of AirPlay and DLNA.**

## The three protocols

| | Discovery | Control | Notes |
| --- | --- | --- | --- |
| **DLNA / UPnP** | SSDP (UDP multicast 239.255.255.250:1900) | `AVTransport` over SOAP: `SetAVTransportURI`, `Play`, `Pause`, `Seek`, `Stop`; `RenderingControl` for volume | The simplest: plain HTTP and XML, no pairing, no new heavy crate. Support varies by TV. |
| **Chromecast** | mDNS `_googlecast._tcp` | CASTV2: protobuf messages, length-prefixed, over TLS to port 8009 (self-signed certificates); launch the Default Media Receiver (`CC1AD845`), then `LOAD`, `PLAY`, `PAUSE`, `SEEK` | Needs an mDNS crate and protobuf (hand-written, the messages are tiny, or `prost`) and a TLS verifier that accepts the device's certificate. |
| **AirPlay (Apple TV)** | mDNS `_airplay._tcp` | HTTP to the device, but AirPlay 2 Apple TVs ask for HomeKit-style pairing (a PIN shown on the TV) before they accept `/play` | The least documented and the most likely to break between tvOS versions. Last. |

## Plan

1. Own devices only (done in 0030: the list is this user's sessions, not others').
2. Transcoding to HLS, with a device profile per target (0009 first).
3. DLNA / UPnP renderers: SSDP and `AVTransport`; the list shows them beside the sessions.
4. Chromecast.
5. AirPlay, if pairing proves workable.

## New dependencies (to justify before adding, docs/03 §3.8)

- An mDNS client for Chromecast and AirPlay discovery (`mdns-sd`, pure Rust).
- Protobuf for CASTV2 (hand-written, or `prost`).
- A rustls verifier that accepts a device's self-signed certificate, for that one connection only (rustls is already in the build).

## Task checklist

- [ ] Decide: the token in the URL (short-lived token or Koi serves the file).
- [ ] Transcoding and a device profile per target (0009).
- [ ] DLNA discovery and control.
- [ ] Chromecast discovery and control.
- [ ] AirPlay discovery, pairing and control.
- [ ] The Cast list: devices of every kind in one list, each with its own name and state.

## Decision log

- 2026-11-30: the Cast list shows the user's own Jellyfin sessions only (a session of another user on the server is not theirs to drive).

## Resume here

Nothing is started. Decide the order (the plan above puts transcoding first, then DLNA, Chromecast, AirPlay) and how the device gets the video.
