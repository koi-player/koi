# JellyRS

A **native Rust desktop client for [Jellyfin](https://jellyfin.org/)**, using **MPV** (via `libmpv`) for video playback.

> ### 🛠️ A vibe-coded experiment — high quality, but low expectations
>
> JellyRS is a personal playground: an experiment in **how far "vibe coding" can go** — how much of a real, non-trivial application can be designed and built primarily by an AI assistant, with **minimal hands-on intervention from me as a programmer**.
>
> **Quality is still the bar.** Vibe-coded does **not** mean sloppy. The architecture, [Rust guidelines](docs/06-RUST-GUIDELINES.md), and [testing standards](docs/12-TESTING.md) here are real and taken seriously, and decisions are made on their technical merits. The aim is genuinely good, idiomatic, well-tested code.
>
> **But it's an experiment, not a product — so don't *expect*:**
> - **Production-readiness** — it's not hardened for serious/critical use.
> - **A bug-free experience** — bugs are expected; there's no guarantee against them.
> - **Support** — issues, questions, and help requests may go unanswered.
> - **New features on request** — the scope is whatever the experiment explores; requests may never be added.
>
> In short: **good code, no promises.** If you want a battle-tested Jellyfin desktop client, use [Jellyfin Media Player](https://github.com/jellyfin/jellyfin-media-player) / the official [jellyfin-desktop](https://github.com/jellyfin/jellyfin-desktop). If you want to watch an AI build one to a high standard — welcome. 🎈

> **Status: Planning / pre-code.** This repository currently contains design and planning documentation only. No application code has been written yet. These documents are the agreed blueprint we build against.

---

## What this is

JellyRS is a from-scratch, native desktop client — *not* an Electron app, *not* an embedded web view. The UI is drawn in Rust; the video is decoded and rendered by MPV, the same engine the official Jellyfin Media Player uses under the hood. The goal is a fast, lightweight, "plays anything" client that direct-plays media without forcing the server to transcode.

**Target platforms:** Windows, macOS, Linux (in that order of initial test priority for the author; all three are first-class goals).

**Server compatibility target:** Jellyfin **10.11.x** (the attached OpenAPI spec is `10.11.11`). Older servers are out of scope for v1.

## Headline technology choices

A core goal is to **minimize dependencies** — each crate must earn its place.

| Concern | Choice | Notes |
| --- | --- | --- |
| Language | Rust (2024 edition) | Native, no GC |
| GUI | **egui / eframe** with the **glow (OpenGL)** backend | Only mature pure-Rust toolkit that pairs cleanly with the MPV OpenGL render API |
| Video | **MPV** via **`libmpv2`** + render API | `libmpv2` is the actively-maintained binding; `libmpv-rs` is abandoned |
| HTTP | **`reqwest`** (async, rustls) | Mature client; the egui-proven stack (Rerun uses it) |
| Concurrency | **Tokio runtime** (feature-trimmed) + channel→`request_repaint()` bridge | Gives real cancellation + the async WebSocket ecosystem; cost is negligible vs egui+mpv. See [ADR-0002](docs/decisions/0002-async-runtime.md) |
| API models | Hand-written, serde-typed (seeded from the spec) | Full OpenAPI codegen is known to break on Jellyfin's spec |
| Auth | **Username + password** → user access token in the `Authorization: MediaBrowser …` header | **Not** `X-Emby-Authorization` (breaks on 10.11.x); **not** admin API keys |

The GUI, video, networking, and auth choices are **decided** (with rationale + fallbacks recorded). See [Considerations & Decisions](docs/10-CONSIDERATIONS-AND-DECISIONS.md) for what's still open, and [Tech Stack](docs/03-TECH-STACK.md) for the full required-vs-optional breakdown.

## Documentation index

Read in order if you're new to the project:

| # | Document | Purpose |
| --- | --- | --- |
| 01 | [Vision & Scope](docs/01-VISION-AND-SCOPE.md) | What we're building and (importantly) what we're *not* |
| 02 | [Architecture](docs/02-ARCHITECTURE.md) | Crate layout, module boundaries, threading & data-flow model |
| 03 | [Tech Stack](docs/03-TECH-STACK.md) | Every dependency, its version, and *why* it was chosen |
| 04 | [Jellyfin API](docs/04-JELLYFIN-API.md) | Auth, the endpoints we use, DeviceProfile & playback reporting (grounded in the 10.11.11 spec) |
| 05 | [MPV Integration](docs/05-MPV-INTEGRATION.md) | How video actually gets on screen and stays in sync with the server |
| 06 | [Rust Guidelines](docs/06-RUST-GUIDELINES.md) | Coding standards, error handling, concurrency rules |
| 07 | [Roadmap](docs/07-ROADMAP.md) | Phased milestones M0 → M5, simple first |
| 08 | [Features](docs/08-FEATURES.md) | The full feature catalogue, prioritised and mapped to phases |
| 09 | [Project Rules](docs/09-PROJECT-RULES.md) | Git/commit/PR conventions, CI, Definition of Done, versioning |
| 10 | [Considerations & Decisions](docs/10-CONSIDERATIONS-AND-DECISIONS.md) | Open questions, risks, licensing, and the things to think about |
| 11 | [Code Organization](docs/11-CODE-ORGANIZATION.md) | Module/file splitting, visibility, crate layout for scalability |
| 12 | [Testing](docs/12-TESTING.md) | Right-sized unit/integration testing strategy; headless UI tests and scenarios |
| 13 | [Lessons Learned](docs/13-LESSONS-LEARNED.md) | Log of mistakes & course-corrections, fixed retroactively so they don't recur |
| 14 | [Dev Environment](docs/14-DEV-ENVIRONMENT.md) | Prerequisites, the RustRover editor + MCP build integration, standard commands; testing, driving and measuring the app with `cargo` alone |
| 15 | [Design System](docs/15-DESIGN-SYSTEM.md) | The brand/visual system and its egui translation (source of truth in [`design/`](design/)) |
| 16 | [Review 2026-11-25](docs/16-REVIEW-2026-11-25.md) | Critical code review, architecture answers (unsafe, OpenGL, mpv, size, cross-platform) and product direction from one session |
| 17 | [Liquid Glass research 2026-11-26](docs/17-LIQUID-GLASS-RESEARCH-2026-11-26.md) | The glass material checked against Apple's and against the optics, what it costs per frame (measured), and how to make it cheaper |

**For contributors & AI agents:** [AGENTS.md](AGENTS.md) is the session-handoff guide (read it first), and [`features/`](features/) holds per-feature working docs so any session can pick up where the last left off. There is also an [Architecture Decision Records](docs/decisions/) folder, with a [template](docs/decisions/0000-template.md), [ADR-0001](docs/decisions/0001-record-architecture-decisions.md) (why we keep ADRs), [ADR-0002](docs/decisions/0002-async-runtime.md) (Tokio + reqwest), [ADR-0003](docs/decisions/0003-windows-toolchain.md) (Windows = MinGW, no Visual Studio), and [ADR-0006](docs/decisions/0006-ui-thread-never-waits.md) (the UI thread never waits — the threading rule and how it is enforced).

## Guiding principle

> **Start simple, then build out.** The first milestone is a "walking skeleton" that logs in and proves the session persists. Every milestone after that ships something demonstrably usable. We do not build infrastructure for features we have not reached yet.

---

*Last updated: 2026-06-15. The Jellyfin OpenAPI spec used as ground truth is `jellyfin-openapi-stable.json` (v10.11.11).*
