# 01 — Vision & Scope

## 1.1 The one-sentence pitch

**Koi is a fast, native, "plays-anything" Jellyfin desktop client written in Rust, with MPV doing the heavy lifting for video.**

## 1.2 Why build it

There are already Jellyfin clients. We are building this one anyway because:

- **Native, not webview.** The official desktop client (`jellyfin-desktop`) and the deprecated Jellyfin Media Player both embed the *web* UI (CEF/Qt WebEngine) and drive MPV underneath. That works, but it ships a browser. We want a genuinely native UI with a small footprint and instant startup.
- **Direct play first.** MPV can decode essentially any container/codec. A correctly-built client tells the server "I can play everything," so the server hands over the original file untouched instead of burning CPU transcoding. This is the single biggest user-visible win of an MPV-based client.
- **It's a great Rust project.** It exercises networking, async, GPU/native interop (FFI to a C library), GUI, state management, and cross-platform packaging — without being open-ended. The API surface we need is bounded.
- **Learning + ownership.** The author wants a client whose behaviour they fully control and understand.

## 1.3 Who it's for

- **Primary user (v1):** a single self-hoster (the author) who wants to watch their own movies and TV on a desktop, on a home network or over the internet, with their existing Jellyfin account.
- **Secondary (later):** other Jellyfin users on Windows/macOS/Linux who want a lightweight native client.

We optimise for the **primary user first.** "Works for everyone's exotic setup" is a later concern. (Several accounts and servers were built early anyway, to test watch together with two users — [features/0021](../features/0021-accounts-and-windows.md).)

## 1.4 Product principles

1. **Start simple, build out.** Ship a walking skeleton, then add one usable layer at a time. (See [Roadmap](07-ROADMAP.md).)
2. **Direct play is the default and the point.** The client should make the server transcode only when it genuinely cannot direct-play, and that path is a fallback, not the main road.
3. **Native feel, low footprint.** Fast cold start, low idle memory, no bundled browser.
4. **Correctness with the server.** Resume points, watched state, and "now playing" must be accurate. A media client that loses your place is worthless.
5. **Fail loudly and clearly.** Network and media errors are normal; surface them in plain language, never a silent spinner.
6. **The code is a teaching codebase.** Readable, idiomatic Rust over clever Rust. (See [Rust Guidelines](06-RUST-GUIDELINES.md).)

## 1.5 In scope (the v1 destination)

The full v1 — reached gradually across milestones — covers:

- Connect to a Jellyfin server by URL; validate it; handle http/https and reverse-proxy base paths.
- Authenticate with username/password **and** Quick Connect; persist the session securely across restarts.
- Browse libraries, with artwork: movies, TV (series → seasons → episodes), and the home rows (Continue Watching, Next Up, Recently Added).
- Item detail pages with metadata and artwork.
- Search.
- **Play video through MPV**, direct-play by default, with a transcoding/HLS fallback.
- In-app transport controls overlaid on the video (play/pause/seek/volume/fullscreen), plus audio- and subtitle-track selection.
- Report playback (start/progress/stopped) so resume and watched state stay correct on the server.
- Mark played/unplayed and favourite/unfavourite.
- A settings screen (server, account, playback preferences).
- Packaged, installable builds for Windows, macOS, and Linux, with MPV bundled or declared. (So far only Windows is built and tested: an installer with libmpv inside and an update check — [features/0019](../features/0019-releases-installer-updates.md).)

## 1.6 Out of scope for v1 (deliberately)

Naming these protects the schedule. Each may become a post-v1 feature (see [Features](08-FEATURES.md) §I, the backlog).

**Pulled into scope by the owner since this list was written:** watch together (SyncPlay, [features/0010](../features/0010-watch-together.md)) and Discord rich presence ([features/0020](../features/0020-discord-rich-presence.md)). Both are built.

- **Music as a first-class experience** (queues, gapless, lyrics). Audio playback may come, but the music *UX* is not a v1 goal.
- **Offline downloads & sync.** No strong Rust prior art; it's a whole subsystem (local DB, sync reconciliation). Later.
- **Being a cast *target*** ("play on this device" via the WebSocket remote-control protocol). Nice, but not core to "I want to watch something."
- **Live TV / DVR**, despite the API exposing 41 LiveTv endpoints.
- **Server administration** (the dashboard, user management, library scans, plugin management). We are a *consumer* client. (The Koi Enhanced server plugin, scaffolded in its own repository, serves Koi data the server lacks; it is not an admin tool.)
- **Mobile / TV form factors.** Desktop only.
- **Older Jellyfin servers (< 10.11).** We track current: the server in use is v12, and 10.11 compatibility is kept where it is cheap.
- **Plugins/extensibility within Koi itself.**

## 1.7 Explicit non-goals (not "later" — "no")

- We will **not** embed a web browser to render the Jellyfin web UI. If we wanted that, `jellyfin-desktop` already exists.
- We will **not** reimplement the Jellyfin server or any server-side logic.
- We will **not** support non-Jellyfin backends (Emby, Plex, Subsonic). The abstraction cost isn't worth it for v1.

## 1.8 Definition of success

- **M2 success:** the author can pick a movie and watch it end-to-end, and the server shows it as watched with the correct resume point.
- **v1 success:** the author uses Koi as their *daily* client for movies and TV for two weeks without reaching for another client out of frustration.
- **Stretch success:** a second person installs it from a packaged build on a different OS and it "just works."

## 1.9 Risks to the vision (summary — full list in [doc 10](10-CONSIDERATIONS-AND-DECISIONS.md))

- **MPV ↔ GUI integration was the hardest part** — and is retired: libmpv's render API draws into egui's glow context on the UI thread at about 1 ms a frame ([doc 05](05-MPV-INTEGRATION.md), docs/13 L-0009 and L-0010). The `wid` fallback was never needed.
- **Cross-platform libmpv bundling** (especially Windows DLL and macOS notarization) is fiddly and is the main packaging cost.
- **Scope creep** toward music/offline/cast. The roadmap and this scope doc exist to resist it. Work pulled forward (watch together, Discord, several accounts) was the owner's deliberate choice, recorded in its feature file.

---

*See next: [02 — Architecture](02-ARCHITECTURE.md).*
