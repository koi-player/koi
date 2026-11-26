# ADR-0005 — Extend the `unsafe` scope to the Liquid Glass material (`widgets::glass`)

- **Status:** Accepted
- **Date:** 2026-11-22
- **Deciders:** Project author (via the AI agent building the Liquid Glass material)
- **Related:** [06 Rust Guidelines §6.6](../06-RUST-GUIDELINES.md), [15 Design System](../15-DESIGN-SYSTEM.md), [features/0003](../../features/0003-liquid-glass-material.md), [13 Lessons Learned](../13-LESSONS-LEARNED.md) L-0005/L-0006/L-0007

## Context

AGENTS.md's non-negotiable decisions state `unsafe` is only ever used in the
future `player` crate, for the MPV FFI, each block carrying a `// SAFETY:`
comment ([doc 06 §6.6](../06-RUST-GUIDELINES.md)). That rule predates the
Liquid Glass material: a genuinely single-window "liquid glass" panel,
reproducing Apple's reverse-engineered material (refraction, mip-blur,
specular, bleed), implemented as `egui_glow::CallbackFn` — a raw-OpenGL
callback that runs *inside* egui's own glow render pass, so it can capture
already-rasterized frame content (`glCopyTexSubImage2D`), generate a mip chain
for blur, and draw its own shader on top. `glow::HasContext`'s methods are
`unsafe fn`: there is no safe egui-painter API that can do any of this
(capture-to-texture, mipmap generation, raw shader uniforms/draw calls).

This is a second, narrow, justified unsafe-FFI boundary — not a general
loosening of the project's unsafe policy.

## Decision

`unsafe` is permitted in `crates/app/src/widgets/glass.rs` (and its `gl`
submodule), scoped narrowly to raw `glow`/OpenGL calls, each use carrying
either a `// SAFETY:` comment or an `#[allow(unsafe_code, reason = "...")]`
explaining the specific GL-context precondition. Every fallible GL operation
(shader compile, program link, resource allocation) returns a typed
`Result`/`GlassError` and is handled by logging + skipping that frame's
rendering — never a `panic!`/`unwrap`/`expect` — so a driver-level shader
failure degrades gracefully instead of crashing the app (docs/06 §6.3).

No other module gains new unsafe scope. `player`'s MPV FFI remains the other
sanctioned use once that crate exists.

## Alternatives considered

- **Fork/patch egui or gpui to add a safe capture API** — explored in the
  pre-crate spike; rejected as excess engineering for what `egui_glow`'s
  existing (unsafe) raw-GL escape hatch already does directly, in one window,
  with no fork to maintain.
- **A second OS window / sibling window compositing the glass over the main
  window** — prototyped in the `jellyrs-gpui-spike` phase (real OS blur via
  Acrylic). Rejected: the user wants the glass genuinely baked into the one
  window, not a second window/layer on top of it — the whole reason this
  landed on `egui_glow::CallbackFn` instead.
- **Restrict `widgets::glass`'s unsafe to a hypothetical future `player`-style
  crate instead of `app`** — rejected for now: the material is a UI widget,
  not an FFI binding to an external library, and splitting it into its own
  crate purely to satisfy the letter of the existing rule would be the kind
  of premature abstraction AGENTS.md itself warns against; revisit if/when
  `ui` is split out of `app` (doc 02 §2.2's "`core`/`player`/`ui` arrive at
  M2" plan) and `widgets::glass` naturally moves with it.

## Consequences

- **Positive:** the material lives as a real, tested, lint-clean part of the
  `app` crate (not a standalone spike) with the exact same quality bar as the
  rest of the codebase — `cargo fmt`/`clippy --all-targets --all-features -D
  warnings`/`test` all green.
- **Negative / costs:** a second place in the codebase now carries the
  project's unsafe-review burden instead of one; mitigated by keeping the
  unsafe surface as small and sourced as possible (two `unsafe fn` wrappers in
  the `gl` submodule, plus a handful of narrowly-scoped blocks in
  `ensure_shared`/`ensure_texture`/`glass_panel`) and by this ADR, so a future
  reviewer finds the reasoning in one place rather than inferring it from the
  diff.
- **Follow-ups:** not yet wired into any live screen (features/0003's "Resume
  here") — once it is, re-check whether the GL-resource lifetime story (one
  shared program, per-panel capture textures keyed by a `&'static str`) still
  fits a dynamic screen (e.g. a scrollable list of many glass cards) or needs
  a proper handle/pool instead of the current `OnceLock<Mutex<...>>` globals.

## Addendum — the profiler's GPU timer (2026-11-26)

The same scope, on the same terms, covers `crates/app/src/dev_perf/gpu.rs`:
OpenGL timestamp queries (`create_query`, `query_counter`, reading the
answer once `QUERY_RESULT_AVAILABLE` says it is ready, `GL_TIMESTAMP`),
made from `egui_glow` paint callbacks in egui's own render pass, to measure
the graphics card's side of a frame (docs/13 L-0025). Debug builds only —
`dev_perf` compiles to nothing in release — and each block carries a
`// SAFETY:` comment. No query is waited on until it has finished: an
answer that isn't ready is left for a later frame (ADR-0006).

Precisely what it costs (corrected 2026-11-26, docs/13 L-0027): any `glGet*`
is a synchronous call into the driver, ready or not. The timer issues its
queries every frame but reads back only once every four frames — one
`QUERY_RESULT_AVAILABLE` check on the newest frame at least three frames
old, then the already-finished results of those frames — and reads
`GL_TIMESTAMP` (to line the GPU's clock up with the processor's) once at
start and then once every five seconds. Most frames read nothing back. It
runs only where the context has timer queries (OpenGL ≥ 3.3 or
`GL_ARB_timer_query`, not ES); elsewhere it measures nothing rather than
call a function the driver never loaded.
