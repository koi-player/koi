# 10 — Considerations & Decisions

The **open questions and risks** worth deciding on purpose rather than by accident, and a record of the ones that have been decided since planning. An open item graduates into an [ADR](decisions/) or a feature file once it is decided; it then moves to the table in §10.10 with a pointer, and its discussion here is dropped.

Open items are marked 🟡 decide-by-M4 (shipping) or 🟢 think-about-eventually.

---

## 10.1 🟡 PlaybackInfo, the device profile and transcoding

Not built yet. Today the player asks for `/Videos/{id}/stream?static=true` directly ([doc 02 §2.5](02-ARCHITECTURE.md)); there is no `POST /Items/{id}/PlaybackInfo`, no device profile and no transcoding fallback ([doc 04 §4.5](04-JELLYFIN-API.md)).

**To decide when it is built:**
- A **permissive device profile** (mpv plays nearly everything) — tested against real files: remuxes, TrueHD/DTS, PGS/ASS subtitles. Any unexpected transcode on the server's dashboard means the profile is too narrow.
- **One HLS transcoding profile as a safety net, or none** (fail loudly). Leaning: none while developing, so direct-play failures are noticed; the safety net by M4.

## 10.2 🟡 Self-signed certificates and LAN/WAN addresses

The server-address probing is built (`api/src/server_url.rs`: https first, then http, base paths kept). There is **no way to trust a self-signed certificate** — such a server fails to connect.

- If one is added, make it explicit, per server and visibly scary, ideally pinning that one certificate — never a global "skip TLS checks".
- One address per server for now. Different LAN and WAN addresses for the same server are a real annoyance users will hit later.

## 10.3 🟡 Licensing — before any public release

There is no license file yet, and the repo is already on GitHub (`koi-player/koi`).

- **libmpv is LGPL-2.1**, and the FFmpeg inside it may be LGPL or GPL depending on the build ([doc 05 §5.1](05-MPV-INTEGRATION.md)). The installer ships a prebuilt libmpv ([features/0019](../features/0019-releases-installer-updates.md)); which licence that build carries has to be checked.
- An open-source Koi under a copyleft-compatible license (GPL-3.0, or MPL/LGPL) is straightforward; shipping libmpv as a replaceable DLL keeps the LGPL obligations simple either way.
- **Record the choice as an ADR**, and add `cargo deny` to CI to catch incompatible transitive licenses ([doc 09 §9.5](09-PROJECT-RULES.md)).

## 10.4 🟡 Packaging beyond Windows

Windows is done in outline: an Inno Setup installer with libmpv inside, built from a tag, and an in-app update check ([features/0019](../features/0019-releases-installer-updates.md)). The workflows have not run on GitHub yet.

**Still to decide:**
- **Code signing.** Unsigned, Windows SmartScreen warns on the installer. A certificate costs money and time; decide whether the first public release ships signed.
- **macOS and Linux** (M4): bundling libmpv differs per OS ([doc 05 §5.7](05-MPV-INTEGRATION.md)); macOS notarization and the keychain store features (`keyring`, ADR-0004) are the parts that will take time. CI needs libmpv on those runners too.

## 10.5 🟢 Resilience and correctness

- **Playback reports are built** (`playstate.rs`, `api::playstate`): Started, Progress every 10 s and on pause/play/jump, Stopped. Open: whether a **Stopped is sent when the app is closed mid-film** — otherwise the server keeps a stale "now playing" and a slightly old resume point. Audio/subtitle indices are not in the reports yet.
- **Marking watched past ~90 %** is not built; decide whether to rely on the server's own threshold from the Stopped position or set it explicitly.
- **Token expiry** — a 401 clears the stored token and goes back to sign-in (`tasks.rs`). Fine for now; a session that expires mid-film could be gentler.
- **Server versions.** The server in use is **12.x**; 10.11 compatibility is kept where cheap. There is no version check or warning — decide whether to read `/System/Info/Public` and warn below a version.

## 10.6 🟢 Performance and UX that matter later

- **Buffering UX** from mpv's cache state, without flicker.
- **Display refresh-rate matching** during playback (mpv can do it), HiDPI across mixed monitors.
- Per-screen **cancellation** of requests when the user navigates away is not built (image fetches are bounded by a semaphore in `images.rs`); add it if wasted requests show up in measurements.

## 10.7 🟢 Product scope discipline

- **Music, offline and cast** are each a *subsystem*. They sit at M5+ behind an ADR gate ([doc 08 §H](08-FEATURES.md)) so they don't derail films and series that work end to end.
- Keep to the **v1 line** in [doc 01 §1.8](01-VISION-AND-SCOPE.md).
- **Koi Enhanced** (a server plugin, scaffolded in a separate repo; ADR-0011 on another branch) is the place for features the stock server can't give. Decide per feature whether it needs the plugin or can be done client-side, and keep Koi working without it.

## 10.8 🟢 Accessibility and i18n

- egui exposes widgets to screen readers through AccessKit, and every interactive widget names itself (a project rule), so the base is there; it has not been tried with a screen reader. Keyboard use of every control is a rule of the UI foundation ([features/0008](../features/0008-ui-foundation-and-motion.md)).
- **i18n** is not started. Cheap to keep possible: user-facing strings stay in the screens' code, not scattered through helpers.

## 10.9 🟢 Concurrency tuning

The model is decided ([ADR-0002](decisions/0002-async-runtime.md), [ADR-0006](decisions/0006-ui-thread-never-waits.md)). What is left is tuning, settled by measurement with the frame profiler ([doc 14 §14.7](14-DEV-ENVIRONMENT.md)): how many image fetches run at once, and whether decoding needs its own bound.

---

## 10.10 Decided

What was an open question in planning and has been settled since. The reasoning lives at the link.

| Question | Decision | Where |
| --- | --- | --- |
| Does egui + glow + libmpv's render API hold up? (the make-or-break) | **Yes.** mpv renders into egui's own GL context on the UI thread; `video-timing-offset=0` stops `render()` waiting for the frame's display time; mpv's client API is called from a control thread only. egui stays; the gtk4 fallback is not needed. No ADR was written; an ADR recording it is still owed (§10.11). | [doc 05](05-MPV-INTEGRATION.md), [features/0005](../features/0005-player-mvp.md), [features/0015](../features/0015-player.md), [docs/13 L-0009, L-0010](13-LESSONS-LEARNED.md) |
| Where does state live? | One owned app struct (`KoiApp`); results come back over a channel drained each frame; screens borrow state and return actions; navigation is a route plus a back/forward history (`shell/nav.rs`). | [doc 02 §2.3–2.4](02-ARCHITECTURE.md), [ADR-0006](decisions/0006-ui-thread-never-waits.md) |
| Async runtime | **Tokio + `reqwest`**, trimmed features, rustls. | [ADR-0002](decisions/0002-async-runtime.md) |
| Windows toolchain and TLS provider | **windows-gnu (MinGW), no Visual Studio; rustls on `ring`**, not aws-lc. | [ADR-0003](decisions/0003-windows-toolchain.md), [doc 03 §3.5](03-TECH-STACK.md) |
| Hand-written models vs codegen | **Hand-written**, only the fields used; checked against real server JSON (`crates/api/tests/fixtures/`). | [doc 03 §3.3](03-TECH-STACK.md), [doc 04 §4.9](04-JELLYFIN-API.md) |
| Auth flow | **Username + password and Quick Connect**, giving a user access token in the `Authorization` header. No admin API keys. | [doc 04 §4.1](04-JELLYFIN-API.md), [features/0011](../features/0011-setup-and-sign-in.md) |
| Secret storage | **`keyring` 3.x**, Windows store now; a missing or unavailable token means "sign in again", never a crash. | [ADR-0004](decisions/0004-keyring-crate.md) |
| Crate structure | **Five crates split along the real seams** (`api`, `koi-ui`, `koi-player`, `koi-perf`, `app`); no `core`, no port traits. Supersedes the planned ports-and-adapters layout. | [ADR-0012](decisions/0012-crate-layout.md), [doc 11 §11.5](11-CODE-ORGANIZATION.md) |
| The UI thread and waiting | **It never waits**, with a runtime tripwire, a Clippy list and a scenario count. | [ADR-0006](decisions/0006-ui-thread-never-waits.md) |
| How UI is tested | **Headless tests (`egui_kittest`) and scenarios**, all through `cargo`; no scripts. | [ADR-0007](decisions/0007-headless-ui-tests.md) |
| HTTP mocking | **`wiremock`**. | [doc 12](12-TESTING.md) |
| UI foundation, motion, glass | Components + gallery; springs with named presets; one shared glass backdrop per frame. | [ADR-0008](decisions/0008-motion-system.md), [ADR-0009](decisions/0009-ui-foundation-and-gallery.md), [ADR-0010](decisions/0010-shared-glass-backdrop.md), [ADR-0005](decisions/0005-liquid-glass-unsafe-scope.md) |
| Image-heavy grids | Pictures fetched on the runtime (bounded), decoded off the UI thread, cached by id, BlurHash shown while loading; uploaded to egui in slices per frame. | [doc 02 §2.4](02-ARCHITECTURE.md), [features/0006](../features/0006-ui-reset-and-card-grid.md) |
| Idle repainting | Frames are drawn on demand and paced by the display; continuous only while something moves or video plays. | [features/0006](../features/0006-ui-reset-and-card-grid.md) "Round 8" |
| Windows packaging and updates | **Inno Setup installer from a tag; the app checks GitHub's latest release.** | [features/0019](../features/0019-releases-installer-updates.md) |

## 10.11 Decisions still owing an ADR

The canonical list ([doc 09 §9.9](09-PROJECT-RULES.md) points here).

| Decision | When | Discussion |
| --- | --- | --- |
| Video rendering strategy — record what was built (render API into egui's context, `video-timing-offset=0`, control/events threads) | now; it is decided, only unwritten | §10.10 |
| Project license | before a public release | §10.3 |
| Transcoding safety net: include or not | with PlaybackInfo, by M4 | §10.1 |
| Self-signed certificate policy | if a user needs it; by M4 | §10.2 |
| Code signing | before a public release | §10.4 |
| Local database for offline (if ever) | M5, offline | [doc 08 §H](08-FEATURES.md), §10.7 |

---

## The short version

1. **Build PlaybackInfo with a device profile** and tune it against real files — direct play of everything is the point.
2. **Settle the license** (libmpv is LGPL) before the first public release.
3. **Get resume right in every case** — including the app being closed mid-film.
4. **Resist music, offline and cast** until films and series work end to end.

---

*Back to the [README index](../README.md).*
