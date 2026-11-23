# ADR-0009 — UI foundation: shared components, screens that only compose, and the dev gallery

- **Status:** Accepted
- **Date:** 2026-11-23
- **Deciders:** Project owner (answered the open questions and approved on 2026-11-23), via the AI agent that wrote [features/0008](../../features/0008-ui-foundation-and-motion.md)
- **Related:** [features/0008 §1, §2, §4, §5](../../features/0008-ui-foundation-and-motion.md) (the gallery, the component set, the delete list, the migration), [ADR-0008](0008-motion-system.md) (motion), [ADR-0005](0005-liquid-glass-unsafe-scope.md) (scoped `unsafe` for the glass material), [ADR-0006](0006-ui-thread-never-waits.md), [02 Architecture](../02-ARCHITECTURE.md), [11 Code Organization](../11-CODE-ORGANIZATION.md), [15 Design System](../15-DESIGN-SYSTEM.md), feature 0007 (agent test harness)

## Context

The UI has been built and thrown away twice (features/0002, 0004). What exists now (features/0006) looks right to the owner but is one 1,404-line file, `library.rs`, holding the grid, the detail view, hand-made glass buttons, text halos and layout constants. The login screen, the player bar and the log-out dialog are unstyled egui. There is no button, no menu, no dialog of our own, so the next screen would have to invent them again.

The owner asked for two things: ground rules ("we have a button component, menu components, animations, dropdowns etc.") and a dev-only in-app page showing every component and animation so they can be tried and tested. The app is to be built by AI agents, so a rule that is only written down will drift; ADR-0006 already showed that in this project.

Forces pulling the other way: the crate layout defers a `ui` crate to M2; every abstraction layer in an immediate-mode UI costs some flexibility; and a gallery is code that ships to nobody.

## Decision

We will build the UI as three layers inside `crates/app`, with a dev gallery as the fourth piece:

1. **`ui` — the foundation.** Tokens (colour, type, spacing, radii, sizes), fonts, the motion module (ADR-0008), the glass material, continuous-corner shapes, icons, interaction state, and one file per component under `ui/components/`. This module is the seed of the `ui` crate planned for M2.
2. **`screens` — composition only.** A screen lays out components and reacts to their responses. It does not paint, does not call `ui.interact` or raw egui widgets, does not use the glass material or raw springs, and contains no literal colours, sizes or durations.
3. **The app** — state, events and I/O, unchanged.
4. **`dev_gallery` — a dev-only in-app page** (`cfg(debug_assertions)`, opened with F2), drawn from a registry with one entry per component listing its variants and states. It has live controls for the motion policy, animation speed, pause, step and replay; each component is shown both live and in a grid of forced states.

The rules that hold this in place:

- **A component is not done until it is in the gallery**, with every variant, every state and the motion it uses. This joins the Definition of Done.
- **A component draws from a state value** (rest, hover, pressed, focused, disabled), derived from the egui response or forced by the gallery or a test.
- **Every interactive component** supports the keyboard, shows focus, and reports an accessible role and label.
- **Glass is chosen by role inside components**, never passed in by a screen, and has a flat fallback drawn with ordinary shapes. *(Amended 2026-11-23, owner's decision: glass is clear by default and one app-wide setting takes it from clear to frosted. The roles are `Standard` — follows the setting; what a component uses unless it has a reason not to — `Frosted` and `Clear`, for a component whose job needs one whatever the setting.)*

Enforcement, in three kinds:

- **Compile time:** the glass material and the raw spring driver are visible only inside `ui` (`pub(in crate::ui)`).
- **Test time:** a registry test fails when a file in `ui/components/` has no gallery entry; a source-scan test fails when a file in `screens/` uses a forbidden call or a literal colour or font.
- **Lint:** Clippy `disallowed_methods` bans egui's own animation calls.

The gallery is built first — before any existing screen is changed — and existing screens are then migrated one at a time, each step deleting what it replaces (features/0008 §5).

## Alternatives considered

- **Keep iterating inside `library.rs` and extract components "when a second user appears".** Lowest cost now. Rejected: this is how the file reached 1,404 lines; the owner explicitly asked for ground rules first; and agents starting a new screen copy what they see.
- **Rules in a document only.** Rejected: ADR-0006 exists because exactly that failed three times in one subsystem.
- **A separate `ui` crate now.** Gives the strongest boundary (a real dependency arrow). Rejected for now: the roadmap splits crates at M2, and the module boundary plus visibility gives most of the protection without a workspace change in the middle of a UI rebuild. The module is laid out so the move is mechanical.
- **Use egui's built-in widgets with a custom `Style`.** Cheapest route to consistent buttons and menus. Rejected: egui's style cannot express the glass material, continuous corners, springs or forced states; the result would be themed egui, not the look the owner kept.
- **A gallery as a separate binary or example.** Keeps dev code out of the app. Rejected: it would not share the app's real GL context, fonts, scaling and motion policy, so it could look right while the app looks wrong; and the scenario runner and the profiler already live in the app.
- **Storybook-style screenshots without an interactive page.** Rejected: the owner asked for a page to try interactions by hand, and feel cannot be judged from stills.
- **Clippy lints for every rule.** Rejected for the screen rules: `disallowed_methods` is crate-wide, so components would need a blanket exemption that would also switch off the ADR-0006 lints inside `ui`. A directory-scoped source scan is cruder but aimed exactly where the rule applies.

## Consequences

- **Positive:** a new screen is assembled from parts that already have states, motion, keyboard support and tests; the look is changed in one place; the gallery gives the owner one page to judge and tune everything, and gives the harness a stable, registry-driven screenshot target; reduced motion and the flat material are checked for every component by construction.
- **Negative / costs:** more files and one more layer; an estimated 2,000–2,500 lines of new foundation and gallery code before the app looks any different; a gallery that must be kept honest (it is, only because the registry test fails otherwise); the source-scan guard is textual and can be defeated by someone determined — it catches accidents, not intent; forced states mean every component carries a small amount of code that exists for the gallery and tests.
- **Not verified:** nothing is built. The cost of many glass panels in one frame is unmeasured and may need the material to share one backdrop capture between panels. Whether the glass shader draws in the harness's headless renderer depends on a decision in feature 0007.
- **Built (2026-11-23):** `crates/app/src/ui/` and `crates/app/src/dev_gallery*` — see features/0008 §8. Of the enforcement described above, the registry test exists; the visibility restriction, the source scan of `screens/` and the lint on egui's animation calls do not yet, because there is no `screens/` directory until the first screen migrates and the old screens still use what those guards would forbid. The glass material was extended in place in `widgets/glass.rs` rather than moved under `ui/`, to stay mergeable with the test-harness branch.
- **Follow-ups:** rewrite [docs/15](../15-DESIGN-SYSTEM.md) and the liquid-glass-ui skill around this structure; add the gallery line to [docs/09 §9.6](../09-PROJECT-RULES.md); document F2 and the new environment variables in [docs/14 §14.7](../14-DEV-ENVIRONMENT.md); promote `ui` to its own crate at M2; delete `design/` and archive features 0002 and 0004.
