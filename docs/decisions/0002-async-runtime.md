# ADR-0002 — Use Tokio + reqwest (an async runtime), not a no-runtime/threads model

- **Status:** Accepted
- **Date:** 2026-06-15
- **Deciders:** Project author
- **Related:** [03 Tech Stack — Decision C](../03-TECH-STACK.md), [02 Architecture §2.3–2.7](../02-ARCHITECTURE.md), [10 Considerations §10.13](../10-CONSIDERATIONS-AND-DECISIONS.md)

## Context

JellyRS needs to do networking (many small Jellyfin JSON calls + concurrent image downloads) from a synchronous, immediate-mode egui UI, with MPV handling the actual video stream. A planning iteration initially chose **no async runtime** (blocking `ureq` + std threads + channels) to minimize dependencies, reasoning that the workload is low-concurrency and MPV owns streaming.

That decision was challenged: would "no runtime" cause problems as the app grows? Focused research (2026-06) produced these load-bearing findings:

1. **The UI bridge is mandatory either way.** egui is synchronous; background work — blocking *or* async — must run off the UI thread and return via a channel + `request_repaint()`. So a runtime does **not** add an architectural layer we'd otherwise avoid. The egui maintainers state the pattern is "identical whether using Tokio or plain threads."
2. **Cancellation.** You cannot abort a blocking OS-thread socket read; on fast navigation, in-flight `ureq` calls run to completion. An async runtime gives first-class cancellation (`JoinSet`/`AbortHandle`/`CancellationToken`).
3. **Ecosystem.** The mature HTTP client (`reqwest`) and the credible WebSocket client (`tokio-tungstenite`) are Tokio-based. "Async without Tokio" has no ergonomic HTTP client (`surf` unmaintained — RUSTSEC-2025-0036; `smol` has none first-party). Our planned **remote-control WebSocket** is the concrete trigger for ecosystem lock-out.
4. **Cost.** Tokio's "heavy" reputation comes from serverless/embedded contexts. This app already links egui (wgpu/glow) and libmpv2 (a large C lib); Tokio + reqwest-rustls is a rounding error. It can be feature-trimmed.
5. **Precedent.** Rerun (the canonical large egui app) ships tokio + reqwest + poll-promise.

## Decision

Use an **async runtime: Tokio**, with **`reqwest`** (rustls, `default-features = false` + minimal features) as the HTTP client. Run the runtime on background thread(s) owned by `app`; bridge to the synchronous egui UI via channels + `request_repaint()` (optionally `poll-promise`). Model cancellation with `CancellationToken`/`JoinSet`. Confine `async` to the I/O/data layer; keep `ui` synchronous and `core` mostly pure. The future WebSocket uses `tokio-tungstenite`.

## Alternatives considered

- **No runtime (`ureq` + threads).** Minimal deps and genuinely fine for v1. Rejected because (a) it can't cleanly cancel in-flight work for a fast-navigating media UI, and (b) it locks out async-only crates — concretely the WebSocket — and the owner wants the project to be scalable for the future. The "simplicity" upside is smaller than it appears because the channel bridge exists regardless.
- **`smol` runtime.** Lighter than Tokio, but has no ergonomic HTTP client and a Tokio-centric WebSocket story; weak momentum. Gives Tokio's main downside (swimming against the ecosystem) without a meaningful upside for an HTTP-heavy GUI app.
- **`async-std`.** Discontinued (RUSTSEC-2025-0052). Dead.

## Consequences

- **Positive:** first-class cancellation; access to the full async HTTP/WebSocket ecosystem; the validated, future-proof egui stack; timeouts/retries/concurrency are ergonomic.
- **Negative / costs:** a larger dependency tree and the risk of `async` "function coloring" spreading. Mitigated by feature-trimming Tokio/reqwest and by the rule that async stays in the I/O layer while `ui` stays synchronous ([doc 06 §6.4](../06-RUST-GUIDELINES.md)).
- **Build caveat:** reqwest 0.13 / rustls 0.23 default the crypto provider to `aws-lc-rs` (cmake/C build dep). If that bites on Windows/CI, switch to the `ring` provider — verify at scaffolding ([doc 03 §3.9](../03-TECH-STACK.md)).
- **Follow-up:** revisit only if `async` proves to genuinely harm clarity in practice; the no-runtime model remains a documented fallback for a hypothetical minimal build.
