# 10 — Considerations & Decisions

The "things to think about." This doc collects **open questions, risks, and decisions you should make consciously** rather than by accident. Some are technical, some are product, some are legal. Items here graduate into [ADRs](decisions/) once decided.

Organised as: 🔴 decide-before/early-M2 · 🟡 decide-by-M4 · 🟢 think-about-eventually.

---

## 10.1 🔴 The MPV ↔ GUI integration (the make-or-break)

**The question:** does egui + glow + the MPV render API actually work smoothly enough to build on?

This is the single highest-risk part of the whole project ([doc 05](05-MPV-INTEGRATION.md)). Everything else is conventional Rust; this is novel GPU/FFI interop.

**Think about:**
- Run the **M2 spike first** ([doc 05 §5.8](05-MPV-INTEGRATION.md)). Don't design the player UI until video provably renders.
- Decide the compositing model empirically: **FBO-to-texture** (video as an egui widget) vs **draw-then-overlay**.
- Have the **fallback ready in your head**: `wid` child-window embedding, or switching the toolkit to **gtk4/relm4** (the most proven MPV-in-Rust path — it's what Delfin uses). Switching toolkits late is expensive, so timebox the egui spike and decide honestly.
- GL state hygiene between MPV and egui is a real source of subtle bugs (black frames, corrupted UI). Budget time for it.

**Decision owed:** ADR on "video rendering strategy" after the spike.

## 10.2 🔴 Where does state live? (UI architecture)

egui is immediate-mode; there's no built-in app-state story. Pick one *before* the codebase grows or you'll retrofit painfully.

**Think about:**
- Message-passing + small owned state vs one big `Arc<Mutex<World>>` (recommendation: the former — [doc 02 §2.4](02-ARCHITECTURE.md)).
- How async results re-enter the UI (channels drained per frame + `request_repaint()`).
- How navigation/routing works in an immediate-mode world (a screen enum + a small history stack is usually enough — don't import a router framework).
- Request **cancellation** when the user navigates away mid-load.

## 10.3 🔴 Hand-written models vs codegen (and how much to model)

**Think about:**
- Confirmed: **hand-write** the ~25–30 endpoints' models; full OpenAPI codegen breaks on Jellyfin's spec ([doc 03 §3.2](03-TECH-STACK.md)).
- But *how much* of `BaseItemDto` do you model? It's huge. **Model only the fields you use**, add `#[serde(flatten)] extra` or just ignore unknown fields (`serde` does by default). Resist transcribing all 357 schemas.
- Capture **real JSON fixtures** from your own 10.11 server early — the spec says one thing, servers sometimes return another (nullability especially). Your serde structs should be validated against *real* payloads, not just the schema.
- PascalCase + nullable-everything: almost every field is effectively `Option`. Decide a convention for "missing vs null vs empty."

## 10.4 🟡 The DeviceProfile is load-bearing — tune it against your real library

The permissive DeviceProfile ([doc 04 §4.5](04-JELLYFIN-API.md)) is what makes or breaks "direct play everything."

**Think about:**
- Test it against your **actual files** (your weird remuxes, your TrueHD/DTS tracks, your PGS subs). Watch the server's transcode indicator — any unexpected transcode means the profile is too narrow or a CodecProfile slipped in.
- Decide whether to ship the **single HLS safety-net** transcoding profile (graceful degradation) or none (never transcode, fail loudly). Recommendation: include the safety net by M4, omit it earlier so you *notice* direct-play failures during development.
- Subtitle handling: confirm embedded PGS/ASS direct-play instead of forcing a remux.

## 10.5 🟡 Self-signed certificates & local/remote networking

Self-hosters very commonly run HTTPS with self-signed certs, or plain HTTP on the LAN.

**Think about:**
- The server-URL probing logic (https→http fallback, base paths, `:8096`) is more fiddly than it looks ([doc 04 §4.2](04-JELLYFIN-API.md)). Budget for it in M0.
- **Cert validation bypass** is a security trade-off. If you offer "trust this self-signed cert," make it explicit, per-server, and visibly scary — never a global "disable TLS verification." Better: let the user pin a specific cert. Decide the policy deliberately.
- LAN vs WAN behaviour (different URLs for the same server) — v1 can punt (one URL), but know it's a real-world annoyance users will hit.

## 10.6 🟡 Licensing (do this before any public release)

**Think about:**
- **libmpv is LGPL-2.1** (and links FFmpeg, which may be LGPL or GPL depending on build) ([doc 03 §3.1](03-TECH-STACK.md), [doc 05 §5.1](05-MPV-INTEGRATION.md)). This constrains JellyRS's license and distribution:
  - For an **open-source** JellyRS this is straightforward (a GPL/LGPL-compatible license).
  - If you ever wanted to ship **closed-source**, you must honour LGPL dynamic-linking obligations (ship libmpv replaceably, provide relinking means) — and a **GPL** FFmpeg build would be more restrictive still. Pick your libmpv/FFmpeg build accordingly.
- Choose JellyRS's own license early (GPL-3.0 and MIT/Apache-2.0 are the usual poles; the libmpv linkage nudges toward a copyleft-compatible choice). **Record it as an ADR.**
- Run `cargo deny` to catch incompatible transitive licenses ([doc 09 §9.10](09-PROJECT-RULES.md)).

## 10.7 🟡 Secrets, at rest and in logs

**Think about:**
- The **keyring v4 split** — **resolved at M0 ([ADR-0004](decisions/0004-keyring-crate.md))**: use mature batteries-included `keyring` 3.6.3 (`windows-native` now; macOS/Linux store features at M4), not `keyring-core`.
- What happens when the keychain is **unavailable** (headless Linux, locked keychain)? Need a graceful fallback path or a clear error — don't crash.
- Redact tokens in `Debug`/`Display` and error chains ([doc 06 §6.8](06-RUST-GUIDELINES.md)). It's easy to leak a token via a derived `Debug` on a session struct.

## 10.8 🟡 Packaging is a project in itself

**Think about:**
- **Bundling libmpv** is the bulk of packaging work, and it's different on each OS ([doc 05 §5.7](05-MPV-INTEGRATION.md)). Windows DLL provenance (codecs!) and **macOS notarization** are the two that will eat time.
- CI needs libmpv present on the macOS/Windows runners — a setup cost.
- Code-signing certificates (Apple Developer ID, Windows Authenticode) cost money and time; decide if v1 ships signed or accepts the OS warnings initially.
- Auto-update: nice via `cargo-dist`, but a P3.

## 10.9 🟢 Performance & UX details that matter later

- **Image-heavy grids** are the other place egui can feel bad. The async-decode-and-cache pipeline ([doc 02 §2.6](02-ARCHITECTURE.md)) is P0 at M1 for a reason.
- **Buffering UX** from MPV's cache state without flicker.
- **Idle CPU/GPU:** an immediate-mode UI can busy-repaint. Make sure it sleeps when nothing's happening and only repaints continuously *while video plays*.
- **HiDPI / multi-monitor / display refresh-rate matching** (MPV can do the latter — a quality feature later).

## 10.10 🟢 Resilience & correctness edge cases

- **Progress reporting must survive crashes/network blips** — a dropped Stopped report leaves a stale "now playing" session and a wrong resume point. Consider reporting Stopped on app exit and on focus-loss as belt-and-braces.
- **Clock/tick math** is a classic bug source (100-ns ticks ↔ seconds). One tested helper, used everywhere ([doc 04 §4.9](04-JELLYFIN-API.md)).
- **Token expiry mid-session** — detect 401, refresh or prompt, don't lose the user's place.
- **Server version drift** — you target 10.11; what's the behaviour against 10.10 or 10.12? Decide whether to detect and warn via `System/Info`.

## 10.11 🟢 Product scope discipline

- The seductive features (**music, offline, cast**) are each a *subsystem*. They have a milestone (M5+) and an ADR gate ([doc 08 §H](08-FEATURES.md)) precisely so they don't quietly derail movies-and-TV-that-work.
- Decide your **personal "v1 done" line** ([doc 01 §1.8](01-VISION-AND-SCOPE.md)) and protect it.

## 10.12 🟢 Accessibility, i18n, theming

- egui's accessibility/IME is weaker than a webview — acceptable for v1, but know it. (If a11y were a hard requirement, that would push toward gtk4 or a webview toolkit.)
- i18n (Delfin uses `fluent`) — P3, but cheap to *not preclude*: avoid hardcoding user-facing strings in scattered places.

## 10.13 🟢 Concurrency model — RESOLVED (Tokio + reqwest)

**Decided → Tokio + `reqwest`.** The decision and full rationale are in **[ADR-0002](decisions/0002-async-runtime.md)**; how it shapes the architecture is in [doc 03 Decision C](03-TECH-STACK.md) / [doc 02 §2.3](02-ARCHITECTURE.md). Recorded here only so the *still-open tuning items* below have a home:

- **Feature-trim** `tokio`/`reqwest` (`default-features = false`) and **confine `async` to the I/O layer** so it doesn't "color" `core`/`ui`.
- **rustls crypto provider:** reqwest 0.13 defaults to `aws-lc-rs` (cmake/C build dep). If Windows/CI builds hurt, switch to `ring` — verify at scaffolding ([doc 03 §3.9](03-TECH-STACK.md)).
- Image-load concurrency (`Semaphore` bound) and per-screen cancellation tokens are tuning knobs to settle empirically in M1.

---

## Resolved during planning (recorded as / promote to ADRs)

| Decision | Outcome | Doc ref |
| --- | --- | --- |
| Async runtime | **Tokio + `reqwest`** (trimmed features, rustls); no-runtime is the fallback | §10.13, [ADR-0002](decisions/0002-async-runtime.md) |
| HTTP client | **`reqwest`** (async, rustls) | [03 §3.1](03-TECH-STACK.md) |
| Auth flow | **Username + password** (user access token); not API keys, not Quick Connect for v1 | [04 §4.1](04-JELLYFIN-API.md) |
| Top-level structure | Layered crates, deps inward to a dependency-free `core` (ports & adapters) | [11](11-CODE-ORGANIZATION.md), [02](02-ARCHITECTURE.md) |
| HTTP mocking | **`wiremock`** (async, gold standard for reqwest) | [12 §12.4](12-TESTING.md) |

## Decisions queued for ADRs

| Decision | Trigger | Doc ref |
| --- | --- | --- |
| Video render strategy — render API vs `wid`; FBO vs overlay — and whether the spike forces the **gtk4 fallback** (egui is the chosen toolkit; only the spike outcome could unseat it) | after M2 spike | [05](05-MPV-INTEGRATION.md), §10.1 |
| App state / UI architecture pattern | start of M1 | [02](02-ARCHITECTURE.md), §10.2 |
| Project license | before public release | §10.6 |
| ~~keyring store-crate choice per OS~~ → **decided: [ADR-0004](decisions/0004-keyring-crate.md)** (`keyring` 3.x) | M0 ✅ | [03 §3.4](03-TECH-STACK.md), §10.7 |
| Transcoding safety-net: include or not | M4 | [04](04-JELLYFIN-API.md), §10.4 |
| Self-signed cert policy | M0/M4 | §10.5 |
| Local DB for offline (if/when) | M5 offline | [08 §H](08-FEATURES.md), §10.11 |

---

## The short version (if you read nothing else here)

1. **Spike the MPV render path before anything else in M2.** It's the only part that can sink the project; everything else is ordinary Rust.
2. **Tune the DeviceProfile against your real files** — direct-play-everything is the entire value proposition.
3. **Settle the license** (libmpv is LGPL) before you publish.
4. **Resist music/offline/cast** until movies-and-TV genuinely work end to end.
5. **Get tick math, progress reporting, and resume correct** — a media client that loses your place is worthless.

---

*Back to the [README index](../README.md).*
