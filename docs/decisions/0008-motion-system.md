# ADR-0008 — Motion: closed-form springs, named presets, one policy

- **Status:** Accepted
- **Date:** 2026-11-23
- **Deciders:** Project owner (answered the open questions and approved on 2026-11-23), via the AI agent that wrote [features/0008](../../features/0008-ui-foundation-and-motion.md)
- **Related:** [features/0008 §3](../../features/0008-ui-foundation-and-motion.md#3-motion-system) (full detail, sources, what is not verified), [ADR-0006](0006-ui-thread-never-waits.md) (the UI thread never waits), [ADR-0009](0009-ui-foundation-and-gallery.md) (components and the gallery), [15 Design System](../15-DESIGN-SYSTEM.md), feature 0007 (agent test harness)

## Context

The owner wants animation to be a first-class part of the app, based on Apple's defaults, with a way to disable it "baked into the core".

Today `crates/app/src/motion.rs` steps each spring once per frame (`velocity += acceleration × dt; position += velocity × dt`, `dt` clamped to 1/30 s), and screens also call egui's `animate_bool_with_time` directly. That has four problems:

- The curve depends on the display's refresh rate, and a slow frame slows the animation instead of letting it catch up.
- A value at a given time cannot be unit-tested, because it depends on how many frames ran.
- Nothing can switch animation off or reduce it. The old doc comment says reduced motion "is the caller's job"; no caller does it.
- The first use of an animation id snaps to its target, which needed two separate workarounds in `library.rs` (features/0006, Session 2 and 3).

The test harness (feature 0007) needs screenshots that are the same on every run, which a frame-stepped animation cannot give.

Forces pulling the other way: the current stepper is 60 lines and works on screen today; the owner likes the current card zoom and it must not change feel; and the dependency budget ([doc 03 §3.8](../03-TECH-STACK.md)) discourages adding a crate for this.

## Decision

We will replace the frame-stepped springs with a small motion module of our own (`ui::motion`), built on three decisions:

1. **Springs are closed-form functions of time.** Each animation stores its start value, start velocity, target and start time, and its value is computed from the exact solution of a damped spring at the current time. Retargeting evaluates position and velocity at that instant and starts a new segment from them, so there is no jump. Eased animations (a duration and a cubic curve) are stored the same way.

2. **Components name a preset; they never write numbers.** Eight presets:

   | Preset | Parameters | Source |
   | --- | --- | --- |
   | `press` | spring, response 0.15, damping 0.86 | Apple, `interactiveSpring` defaults |
   | `hover` | spring, duration 0.35, bounce 0 | project value |
   | `snappy` | spring, duration 0.5, bounce 0.15 | Apple, `.snappy` |
   | `smooth` | spring, duration 0.5, bounce 0 | Apple, `.smooth` |
   | `bouncy` | spring, duration 0.5, bounce 0.3 | Apple, `.bouncy` |
   | `expand` | spring, duration 0.42, bounce 0.10 | project value — the existing card zoom, unchanged |
   | `fade` | ease-in-out, 0.30 s | curve Apple (`UnitCurve.easeInOut`), duration project value |
   | `fade_quick` | ease-in-out, 0.15 s | project value |

   Springs are the default tool. Plain easing is for opacity and colour cross-fades and for the fades that replace movement under the reduced policy.

3. **One policy — full, reduced, off — resolved in one place.** Every animation goes through three entry points (`animate`, `presence`, `release`); those consult the policy, so no component checks a flag.
   - **Full:** presets as specified.
   - **Reduced:** movement presets do not move; a short cross-fade replaces them. Bounce is removed, press does not scale, glass does not animate its lensing. Highlights and fades stay. This follows Apple's reduce-motion guidance, which replaces movement with fades rather than removing animation.
   - **Off:** every call returns its target at once, stores nothing and requests no repaint.

   The default follows the operating system: on Windows, `SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION)`, read once before the first frame and again off the UI thread when the window regains focus. Windows "animations off" maps to **Off** (the owner's decision, 2026-11-23); **Reduced** is only ever chosen explicitly. Overrides, highest first: a test or the dev gallery, the `JELLYRS_MOTION` environment variable, `motion` in the config file.

All animations read one motion clock, advanced once per frame from egui's input time. A test harness can supply that time.

## Alternatives considered

- **Keep the per-frame stepper, add a policy check in front of it.** Smallest change. Rejected: it leaves frame-rate dependence and cannot give the harness a deterministic value at a given time, which is the main thing the harness needs from motion.
- **Keep stepping, but with a fixed small sub-step** (integrate at 1/480 s regardless of frame rate). Fixes most of the frame-rate dependence. Rejected: still not a pure function of time (state must be advanced, cannot scrub or jump to a time), more work per frame than one `exp` and one `sin`/`cos`, and no simpler to write than the exact solution.
- **A spring or animation crate.** Rejected: the maths is about 250 lines; no crate knows about our policy or egui's clock; and it would spend dependency budget on something we must wrap anyway.
- **egui's own animation helpers everywhere** (`animate_bool_with_time`, `Style::animation_time`). Rejected: they are linear timers with no springs, no velocity and no retargeting; calls with an explicit duration ignore `animation_time`, so there is no single switch; egui 0.34.3 has no reduced-motion concept at all.
- **A boolean "animations enabled" checked in each widget.** Rejected: it is what "baked into the core" rules out — every new widget is a chance to forget the check — and it cannot express Reduced.
- **Map Windows "animations off" to Reduced** (short cross-fades), which is what browsers do with the same setting and closer to Apple's guidance that meaning-carrying animation should become a fade rather than vanish. This was the agent's recommendation. Not chosen: the owner decided that "off" in Windows should mean no animation at all in the app. Reduced remains available as an explicit setting.
- **Use only Apple's presets** (put the card zoom on `.snappy`). Open: the owner said the current zoom is the right direction and asked to test both. `expand` is kept provisionally, with a dev switch that runs the real card zoom on either spring; the owner picks, and if `.snappy` wins `expand` is removed.

## Consequences

- **Positive:** the same animation is the same curve at any frame rate; motion maths is unit-testable; reversing mid-flight is smooth by construction; an animation knows when it ends, so an idle app stays idle; slow motion, pause and scrubbing in the dev gallery come from changing the clock; screenshot tests are deterministic (Off: one frame is final; Full: sample at a supplied time); accessibility is handled once instead of per widget.
- **Negative / costs:** a module of our own to maintain; values that were tuned by eye against the old stepper (hover) are re-expressed and need one look in the gallery; "reduced" doubles the visual states to check for every transition; a machine with Windows animations switched off shows no animation at all unless the user picks Reduced or Full in the app; tests must set the policy themselves rather than inherit the machine's; the Windows reader adds one `windows-sys` feature (`Win32_UI_WindowsAndMessaging`) and a small background re-read; other platforms report "animations on" until they get their own reader at M4.
- **Not verified:** nothing is built. The settle and overshoot figures in features/0008 are calculated. Apple's duration/bounce conversion is confirmed by Apple's worked example, not by a correctly printed formula. The mapping from the Windows Settings switch to this parameter is inferred from browser sources.
- **Built (2026-11-23):** `crates/app/src/ui/motion/` — see features/0008 §8. Two things differ from the text above. The third entry point is joined by `animate_spring`, for the screens that predate the presets and still carry their own constants; it goes away with them. And reading the Windows setting needs **one `unsafe` call** (`SystemParametersInfoW`, in `ui/motion/policy.rs`) — a second scoped exception to the project's `unsafe` rule, alongside [ADR-0005](0005-liquid-glass-unsafe-scope.md)'s for the glass material: one call, one `SAFETY` comment, no pointer kept. Re-reading the setting while the app runs is not built yet.
- **Added (2026-11-23):** a ninth preset, `wobble` (spring, duration 0.32, bounce 0.5 — a project value), for the squash and stretch of a knob being dragged.
- **Added (2026-11-24):** a tenth preset, `pop` (spring, duration 0.26, bounce 0.12 — a project value), for a menu, a popover or a dialog arriving; they leave on `fade_quick`. Apple's `.snappy` was tried on them first and the owner found it slow.
- **Follow-ups:** a Clippy `disallowed_methods` entry for egui's `animate_*` calls once the last existing caller is migrated; a `references/motion.md` in the liquid-glass-ui skill holding the sourced research; a user-facing motion setting with the first settings surface; revisit the reduced-motion fade lengths once seen on screen.
