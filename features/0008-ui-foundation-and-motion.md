# Feature 0008 — UI foundation: dev gallery, shared components, motion system

- **Status:** **In progress — the foundation is built and every screen is built from it; the clean-up steps are open.** On 2026-11-29 it moved into a crate of its own, `koi-ui` (`crates/ui/src/ui/` and `crates/ui/src/widgets/`; [ADR-0012](../docs/decisions/0012-crate-layout.md)). See "Where things are now" just below and "Resume here" at the foot; §1–§8 and the appendices are the proposal and the round-by-round record, with the paths of their day (`crates/app/src/ui/…` is now `crates/ui/src/ui/…`).
- **Milestone:** M1 (foundational UI work, same as 0003/0006)
- **Owner / last worked by:** AI agent on 2026-11-23 onwards; status brought up to date 2026-11-29
- **Related docs:** [ADR-0008](../docs/decisions/0008-motion-system.md) (motion, Accepted), [ADR-0009](../docs/decisions/0009-ui-foundation-and-gallery.md) (components + gallery, Accepted), [ADR-0006](../docs/decisions/0006-ui-thread-never-waits.md) (UI thread never waits), [features/0006](0006-ui-reset-and-card-grid.md) (the reset it started from), [features/0007](0007-agent-test-harness.md) (the test harness), [features/0016](0016-shared-glass-backdrop.md) (the glass's rework), [docs/15](../docs/15-DESIGN-SYSTEM.md) (the design system as built)

## Where things are now (2026-11-29)

- **Code:** `crates/ui/src/ui/` — `tokens.rs`, `motion.rs` (+ `motion/`), `fonts.rs`, `label.rs`, `state.rs`, `material.rs` (+ `material/system.rs`), `popup.rs`, `layout.rs`, `components/` (28 components, one file each), `testing.rs`; `crates/ui/src/widgets/` — the glass shader (`glass.rs`, `glass/backdrop.rs`, `glass/plan.rs`, `glass/drops.rs`), continuous corners (`shapes.rs`), Lucide icons (`icon.rs`). Fonts in `crates/ui/assets/fonts/` (Inter, Nunito for the logo, Lucide; Segoe UI read from the system).
- **The gallery** (F2, or `KOI_DEV_GALLERY=1` in a dev build) is `crates/app/src/dev_gallery.rs`; a test fails if a component file has no gallery entry.
- **The migration (§5) is done in substance:** `library.rs`, the old `motion.rs`, `connect_view` and the raw-egui player bar are gone. The setup (0011), shell (0012), detail page (0013), Home (0014), player (0015) and accounts dialog (0021) are built from these components. The steps were not done in §5's order or form — Home and the shell replaced the grid rather than migrating it.
- **Step 0:** `design/` is deleted (2026-11-29). Not done: moving features 0002 / 0004 to `features/archive/` (they are marked Dropped in place instead); `docs/15` is being rewritten from what exists.
- **Not done:** step 9's sweep — the player still animates with egui's `animate_bool_with_time` (`player_screen.rs`, `player_screen/cinema.rs`, `player_screen/parts.rs`) and the Clippy ban on it is not on; scenario steps for the gallery; headless screenshots of the state grids.

## Read this first

**What you asked for**, in your words: a dev-only in-app page with "all components and animations/interactivity"; "start fresh" but "keep iterating on top of" what is nice, with "ground rules (e.g. we have a button component, menu components, animations, dropdowns etc.)"; animations "based off Apple defaults, liquid and easing properly"; and "a way to disable animations from the start so it's baked into the core". You added on 2026-11-23, while this was being written, that the current poster → zoom-into-detail "is already going in the right direction" for animation and looks.

**What this proposes:**

1. **A gallery page** (press **F2** in a dev build) that shows every component in every state and every animation, with live controls to switch motion between full / reduced / off, slow animations down, and replay them. It is built first, before any real screen is touched.
2. **About 16 shared components** (button, icon button, text field, card, dialog, menu, dropdown, …) and a short list of rules that stop screens from growing their own one-off widgets again.
3. **A motion system** with eight named presets. Four are Apple's documented SwiftUI springs with their real parameters; the card zoom keeps exactly the feel it has today. One switch — full / reduced / off — sits in the core and every animation goes through it. It follows the Windows animation setting by default.
4. **A delete list.** The look stays (poster grid, zoom to detail, Liquid Glass). `library.rs` (1,404 lines) is dissolved into components and two small screens; `motion.rs`, the `design/` folder (76 files) and the stale design documents go.
5. **Ten small steps**, each checkable with the 0007 harness, each naming what it deletes.

**Second round (2026-11-23).** You approved the egui upgrade and a first build, and asked for research on a good default component set, liquid inputs, and — "importantly" — interaction with the mouse and surrounding elements (hover and hold). That research is [Appendix D](#appendix-d--liquid-glass-components-and-pointer-interaction-research), the component set in §2.2 is revised from it, and [§8](#8-what-is-built-first-version) says what was built.

**Your answers** to the eight questions are recorded in [§6](#6-decisions-answered-by-the-owner-2026-11-23), and the sections they affect have been updated. Three of them changed the proposal: Windows "animations off" now means fully **Off**; the card zoom gets a live switch between today's spring and Apple's `.snappy` so you can pick; and the multi-account code stays, with an account switcher added as its own step. The font is not settled — see [Appendix C](#appendix-c--font-shortlist).

Nothing below has been built or run. Everything I could not verify is listed in [§7](#7-what-is-not-verified).

---

## 1. The gallery

### 1.1 What it is

One page inside the app, compiled only into dev builds (`cfg(debug_assertions)`, the same gate as the frame profiler and the automation tool; this includes the optimized `perf` profile). It needs no server and no login. It is the place where a component is looked at, tried by hand, tuned, and screenshot-tested.

### 1.2 How you reach it

| Way | For |
| --- | --- |
| **F2** toggles it from any screen, including the login screen. F2 or Esc returns to where you were. (F3 stays the frame profiler, which keeps working on top of the gallery.) | you |
| `KOI_DEV_GALLERY=1` starts the app directly in the gallery; `KOI_DEV_GALLERY=button` scrolls to one section | you, agents |
| automation command `{"type":"open_gallery","section":"button"}` | the 0007 scenario runner |

### 1.3 What the page looks like

```
┌────────────────────────────────────────────────────────────────────────────────────────────┐
│ Gallery · dev only                                                              F2 to close │
│ Motion  [ System │ Full │ Reduced │ Off ]   Speed [ 1× │ ½ │ ¼ │ ⅒ ]   ⏸ Pause  ⏭ Step  ↻ Replay all │
│ Backdrop [ Poster │ Bright │ Dark │ Busy │ Moving ]   Material [ Glass │ Flat ]   Scale [ 1 │ 1.25 │ 1.5 │ 2 ] │
├────────────────┬───────────────────────────────────────────────────────────────────────────┤
│ FOUNDATIONS    │  Button                                              ui/components/button.rs │
│   Colour       │  ┌─ Try it ──────────────────────────────────────────────────────────────┐ │
│   Type         │  │    ( ▶ Play )     ( + Add to list )     ( Cancel )        last: clicked Play │ │
│   Spacing      │  └────────────────────────────────────────────────────────────────────────┘ │
│   Icons        │  ┌─ States ───────────  rest     hover    pressed   focused   disabled ──┐ │
│   Material     │  │ Glass · large        (▶ Play) (▶ Play) (▶ Play)  (▶ Play)  (▶ Play)   │ │
│ MOTION         │  │ Glass · medium       ( Play ) ( Play ) ( Play )  ( Play )  ( Play )   │ │
│   Presets      │  │ Prominent · large    …                                                │ │
│   Policy       │  │ Plain · medium       …                                                │ │
│   Transitions  │  └────────────────────────────────────────────────────────────────────────┘ │
│ COMPONENTS     │  Motion used:  press (down / up) · hover (highlight)            ↻ replay    │
│ ▸ Button       │                                                                             │
│   Icon button  │  Icon button                                    ui/components/icon_button.rs │
│   Text field   │  …                                                                          │
│   Card         │                                                                             │
│   Dialog       │                                                                             │
│   Menu …       │                                                                             │
│ PATTERNS       │                                                                             │
│   Card → detail│                                                                             │
│   Open a menu  │                                                                             │
│ STRESS         │                                                                             │
└────────────────┴───────────────────────────────────────────────────────────────────────────┘
```

The top two rows stay pinned while the page scrolls. The left list jumps to a section. The right side is one long scrolling page so everything can also be seen at a glance.

**The top bar** — these act on the whole app, not just the gallery, so you can set "Reduced, ¼ speed" here, press F2, and watch the real card zoom that way:

| Control | What it does |
| --- | --- |
| **Motion** System / Full / Reduced / Off | Overrides the motion policy ([§3.5](#35-the-switch-full-reduced-off)). "System" shows what Windows currently says next to it, e.g. `System (Full)`. |
| **Speed** 1× / ½ / ¼ / ⅒ | Slows every animation. Possible because animations are functions of one clock ([§3.4](#34-implementation-closed-form-springs)). |
| **Pause / Step** | Freezes the motion clock; Step advances one 1/60 s tick. |
| **Replay all** | Restarts every specimen's animation in view. |
| **Backdrop** | What sits behind the specimens. Glass looks different over a poster, a bright sky, a dark scene, busy detail, and something moving — the last is a slowly drifting gradient standing in for video. |
| **Material** Glass / Flat | Flat is the fallback that draws with plain shapes ([§2.4](#24-where-the-glass-material-applies)). |
| **Scale** | egui's pixels-per-point, to check 100–200% display scaling. |

**Each component section** has three parts:

- **Try it** — live instances over the chosen backdrop. You hover, press, hold, drag, tab to them, type in them, open and close them with your own mouse and keyboard. A small readout shows what the component reported (`clicked`, `value = 0.42`, `opened`), so you can see the interaction registered.
- **States** — the same component drawn once per state in a fixed grid: rest, hover, pressed, focused, disabled, plus the component's own (open, selected, error, loading). These are *forced* states: no pointer is needed, so you can compare all states side by side, and a test can screenshot them.
- **Motion used** — which presets this component uses and for what, with a replay button.

**The Motion section** shows each preset as a specimen:

```
 expand    spring · duration 0.42 · bounce 0.10                 project value — today's card zoom
 ┌────────────────────────────────────────────────────┐   ┌─ value over time ──────────┐
 │  ●─────────────────────────────────────────────○   │   │         ╭───────────────   │
 └────────────────────────────────────────────────────┘   │       ╱                    │
  [ ▶ Play ]  [ ⇄ Reverse now ]   scrub ├──────●──────┤ 0.21 s   │  ___╱      settles ≈ 0.58 s  │
  Full: spring        Reduced: 0.30 s cross-fade        Off: jumps   └────────────────────────────┘
```

- **Play** runs it. **Reverse now** flips the target while it is still moving — this is how you see that a spring can be turned around mid-flight without a jump.
- **Scrub** holds the animation at an exact time. Tests use the same control to take a screenshot at, say, 0.20 s.
- The line under it shows what the preset turns into under Reduced and Off.

**Card zoom A/B.** Above the Transitions specimens sits one switch: `Card zoom [ Today's │ Apple .snappy ]`. It applies to the whole app, so you can flip it, press F2 and open real cards with either spring. It exists because you asked to test both before choosing (§6, answer 3); it is removed once you have picked.

Below the presets, **Transitions** shows the compound motions with real components: card → detail → fullscreen (the current interaction, with fixture posters), glass appearing, a menu opening from its button, a dialog, press and release, a dragged slider being let go.

**Patterns** holds whole arrangements (the detail card with its buttons, a dialog with two actions) so spacing between components can be judged. **Stress** draws 100 of a component at once with the F3 profiler's cost readout, to keep each inside the 4 ms frame budget.

### 1.4 How each interaction can be exercised by hand

| Interaction | In the gallery |
| --- | --- |
| Hover | Move over any "Try it" instance. The States grid shows the settled hover look next to it. |
| Press / release | Press and hold to see the pressed state stay; release to see it spring back. |
| Keyboard focus | Tab moves through the section. Enter / Space activates. Esc closes menus and dialogs. |
| Open / close | Menus, dropdowns and dialogs open from their real trigger. Click it again mid-animation to reverse it. |
| Drag | Slider thumb; a "throw" specimen where you drag a chip and let go, and it springs to the nearest end keeping its speed. |
| Text entry | Text fields accept typing, selection, paste; one is in the error state. |
| Disabled | Each section has a "disabled" checkbox that disables its live instances. |
| Slow / frozen | Speed, Pause and Step in the top bar; Scrub on a motion specimen. |

### 1.5 How it serves the 0007 harness

The gallery is built from a **registry**: one entry per component, listing its variants and states. The page is drawn from that list, and so are the tests.

- **One specimen at a time.** A test can render a single registry entry, in one forced state, on a fixed backdrop, at a fixed scale, and crop to it. No pointer simulation, no network, no real images (backdrops are generated).
- **Deterministic by construction.** With motion **Off**, the first frame is the final picture. With motion **Full**, animations are functions of a clock the harness supplies, so "the expand spring at 0.20 s" is the same picture every run.
- **Automatic coverage.** Adding a component adds a registry entry, and its screenshots follow without writing a test.
- **Findable.** Every component reports a role and a label to egui's accessibility tree, so a headless test can find "the Play button" by name and click it.
- **One open point for 0007:** the Liquid Glass material is drawn with raw OpenGL inside egui's paint pass. A headless renderer that is not OpenGL will presumably not draw it (not verified). The **Flat** material exists for that case; pictures of real glass come from the in-app runner's existing screenshot readback. Which renderer the headless tests use is 0007's decision. My notes for that session are in the shared notes folder.

### 1.6 The rule

> **A component is not done until it is in the gallery** — every variant, every state, and the motion it uses.

It is enforced, not just written down: a test lists the files in `ui/components/` and fails if any has no registry entry. It also goes into the Definition of Done ([docs/09 §9.6](../docs/09-PROJECT-RULES.md)).

---

## 2. Components and ground rules

### 2.1 Where things live

```
crates/app/src/
  ui.rs                    the foundation (becomes the `ui` crate at M2, docs/02)
  ui/
    tokens.rs              colours, type scale, spacing, radii, control sizes
    fonts.rs               loads the UI font (see Appendix C) + the Lucide icon font
    motion.rs + motion/    spring.rs (math) · preset.rs · policy.rs · clock.rs · driver.rs
    material.rs + material/glass.rs      the Liquid Glass shader (moved from widgets/glass.rs)
    shapes.rs              continuous corners (moved from widgets/shapes.rs)
    icon.rs + icon/lucide.rs
    state.rs               rest / hover / pressed / focused / disabled, real or forced
    components.rs + components/          one file per component
  screens.rs + screens/    connect.rs · library.rs · detail.rs · player.rs — compose components only
  dev_gallery.rs + dev_gallery/          the gallery (dev builds only)
```

### 2.2 The component set

> **Revised 2026-11-23 from the research in Appendix D.** The tables below are the original proposal; the set Apple's own catalogue points to for an app like this is the priority list in **Appendix D.1**, and the seven built so far are in §8. The differences that matter:
> - **Toggle, Slider and Segmented control moved up** — they are where the liquid behaviour shows most (knobs that lift into glass, a pill that follows the pointer), and you asked for inputs to be liquid.
> - **Pop-up button and pull-down button** are Apple's two names for what this document called "Dropdown": one picks an exclusive option, the other holds actions. Both are a button plus a Menu.
> - **Sheet, Alert and Popover** are three different things in Apple's set; this document's "Dialog" is the Alert. A settings panel is a Sheet.
> - **Added to the list:** toolbar, sidebar, search field, list rows, progress indicator, scroll-edge fade, player transport controls. None is built yet.
> - **Text fields:** Apple's own are not glass. Ours can be (your choice) — see §2.4.

Sizes are `S` 28 / `M` 36 / `L` 44 px tall (project values). Every interactive component has the five states and returns an `egui::Response`.

**Needed by the screens that exist today (steps 1–6):**

| Component | API sketch | States beyond the five | Glass |
| --- | --- | --- | --- |
| **Button** | `ui.add(Button::new("Play").icon(Icon::PLAY).kind(Kind::Glass).size(Size::L))` — kinds: `Glass`, `Prominent`, `Plain` | loading | `Glass` kind: control glass |
| **IconButton** | `ui.add(IconButton::new(Icon::X, "Close"))` — the label is required (accessibility, tooltip) | selected | control glass, circular |
| **TextField** | `ui.add(TextField::new(&mut form.server).hint("Server address").error(err))`, `.password(true)` | error, filled | none on a plain background; control glass when over artwork |
| **MediaCard** | `MediaCard::new(&card, texture).progress(0.4).show(ui, rect)` → response + the art rect the zoom starts from | selected, loading (placeholder art) | none — it is content |
| **Hero** (the zoom) | `Hero::new(id).from(card_rect).to(detail_rect).open(open).show(ui, \|ui, frame\| …)` — `frame` gives the current rect, corner radius, content reveal and opacity | opening, open, closing | none itself |
| **Scrim** | `Scrim::dim(amount).show(ui)` → response (click outside); `Scrim::fade(rect, …)` for the gradient under detail text | — | none (a glass scrim was tried twice and dropped, 0006 Session 3) |
| **Dialog** | `Dialog::new(id).title("Log out?").body(text).primary("Log out").secondary("Cancel").show(ctx, &mut open)` → which action | — | regular glass sheet over a dim scrim |
| **Surface** | `Surface::new(Glass::Frosted).radius(r).show(ui, name, rect, \|ui\| …)` — the container the others are built from | — | standard (follows the app's glass setting) / frosted / clear |
| **Badge** | `ui.add(Badge::outline("TV-14"))` | — | none |
| **Spinner** | `ui.add(Spinner::new(Size::M))` | — | none |
| **Notice** | `ui.add(Notice::error("Wrong password."))` | — | none |

**Asked for by name, built next (step 7):**

| Component | API sketch | States beyond the five | Glass |
| --- | --- | --- | --- |
| **Menu** | `Menu::new(id).show(ui, &anchor, \|m\| { m.item(Icon::SETTINGS, "Settings"); m.separator(); m.item(Icon::LOG_OUT, "Log out").destructive(); })` | open; item: highlighted, checked, disabled | regular glass list |
| **Dropdown** | `Dropdown::new(id, &mut value).options(&opts).show(ui)` — a button showing the value, opening a Menu with a check on the current one | open | button: control glass; list: regular |
| **SegmentedControl** | `SegmentedControl::new(&mut policy).segment(Full, "Full")…` | selected segment | track: control glass; the selection pill slides |
| **Toggle** | `ui.add(Toggle::new(&mut on, "Autoplay trailers"))` | on / off | thumb becomes glass while pressed |
| **Slider** | `ui.add(Slider::new(&mut v, 0.0..=1.0).label("Volume"))` | dragging | thumb becomes glass while dragged |

Later, when a screen needs them: Tooltip, ProgressBar / scrubber (with the M2 player controls), list rows.

**Built on egui, not from scratch.** egui 0.34.3 already has the hard parts: `Popup` (placement, close behaviour, keyboard) for Menu and Dropdown, `Modal` (focus trap, Esc, backdrop click) for Dialog, `TextEdit` for TextField. The components put our look, motion and rules on top.

### 2.3 Ground rules

1. **Screens compose; components paint.** Files in `screens/` lay out components and handle their responses. They do not call the painter, `ui.interact`, raw egui widgets (`ui.button`, `TextEdit`, `ComboBox`), or the glass material.
2. **No literal values outside the token files.** No colour, font size, radius, spacing step or duration is written in a component or a screen; it comes from `ui/tokens.rs` or a motion preset.
3. **All animation goes through `ui::motion` with a named preset.** No frame-stepped state of your own, no `ctx.animate_bool…`.
4. **A component draws from a state value, not straight from the pointer.** `state.rs` turns an egui `Response` into rest / hover / pressed / focused / disabled, and the gallery or a test can force one. That is what makes the States grid and screenshot tests possible.
5. **Every interactive component** has all five states, works from the keyboard, shows a focus ring, sets the pointing-hand cursor, and reports a role and label for accessibility.
6. **One component, one file, one gallery entry** ([§1.6](#16-the-rule)). A file past about 300 lines is split.
7. **Variant before new component.** A new look for the same job is a variant (`Kind::…`). A new component needs a gallery entry and a line in docs/15.
8. **Components do not know the app.** They take values and return responses; they never see the session, the API client or the player.
9. **Dev tools go through the same inputs.** No thread-local style overrides (how `dev_glass_panel` works today); the gallery passes ordinary parameters.
10. **A one-off in a screen is allowed only with a written reason** (`#[expect(…, reason = "…")]` plus a note in the feature file), and is promoted to a component or removed before that feature is Done.

**How the rules are checked** — the project already learned that a written rule alone does not hold (ADR-0006):

| Rule | Guard |
| --- | --- |
| 1 (glass, raw springs) | Rust visibility: the glass material and the raw spring driver are `pub(in crate::ui)`, so a screen cannot name them. Compile error. |
| 1, 2 (painting, raw widgets, literals in screens) | A test scans `screens/**/*.rs` for a short list of forbidden calls (`.painter()`, `ui.interact(`, `ui.button(`, `TextEdit::`, `Color32::from_`, `FontId::`) and fails with the file and line. Crude, cheap, scoped to the directory. |
| 3 | Clippy `disallowed_methods` on `Context::animate_bool*` / `animate_value_with_time`, the same mechanism ADR-0006 uses. |
| 6 | The registry test in §1.6. |
| 5 | The States grid makes a missing state visible; the harness's find-by-label fails without an accessible name. |

### 2.4 Where the glass material applies

- **Glass is for controls and floating surfaces** that sit above content: buttons over artwork, icon buttons, menus, the dialog sheet, the selected pill, a thumb while it is held. **Content is never glass**: posters, text, badges.
- **No glass on glass.** A button inside a glass menu or dialog uses a plain highlight, not a second layer of glass. *(Both points are now verified: the HIG Materials page keeps glass out of the content layer, with the held knob of a slider or toggle as the one exception, and WWDC25 session 219 at 13:13 says to always avoid glass on glass — Appendix D.2.)*
- **Liquid inputs are our choice, with a boundary.** Apple's text and secure fields are not glass; only search fields that live in a bar are. A glass text field is right where the field floats directly over artwork (the login screen over a backdrop). Inside a glass sheet or a form it would be glass on glass — there the field is a plain fill. The same goes for a segmented control: its track is glass over content, a fill when it sits on glass.
- **Three presets, by role:** `Control` (near-clear, strong rim — today's `control_style`, the one you tuned), `Regular` (frosted — menus, dialogs), `Clear` (see-through — kept for large surfaces over rich art). Components pick by role; a screen never passes a glass style.
- **Labels on glass are one plain colour — no outline, no halo.** *(Changed 2026-11-23: the halo kept from 0006 read as a 1-pixel border round every label and made everything busy. Removed everywhere, including the old detail view.)* The glass behind a label is what keeps it readable.
- **Flat fallback.** `Material::Flat` draws the same shape with a translucent fill and a rim using ordinary egui shapes. It is used when the GL shader fails to initialise (today the controls would simply not draw), in headless tests that cannot run the shader, and as the gallery's Material switch.
- **Material hardening needed before the gallery can show dozens of glass specimens:** panels are keyed by `&'static str`, which cannot serve a list of buttons — they will be keyed by `egui::Id`; about twenty uniform lookups by name per panel per frame will be cached; capture textures for panels that are gone will be freed (today they are never freed). The per-frame cost of many glass panels is **not measured** — the Stress section exists to measure it.

---

## 3. Motion system

### 3.1 What it is based on

Sources were fetched on 2026-11-23, not recalled. Apple's wording is paraphrased; the numbers are theirs.

**Human Interface Guidelines — Motion** ([link](https://developer.apple.com/design/human-interface-guidelines/motion)):
- Add motion only where it supports the experience; never make it the only way something is communicated.
- Feedback motion should be brief and precise, and should follow the gesture that caused it.
- Avoid adding motion to interactions that happen very often.
- Do not make people wait for an animation to finish before they can act.
- Liquid Glass responds more strongly to direct touch and more subtly to a pointer — we are a pointer app, so the subtle end.
- **The HIG gives no durations at all**, only "brief". Every duration below is either a SwiftUI default or our own value, and is labelled.

**Springs** — WWDC23 "Animate with springs" ([10158](https://developer.apple.com/videos/play/wwdc2023/10158/)), WWDC18 "Designing Fluid Interfaces" ([803](https://developer.apple.com/videos/play/wwdc2018/803/)), and the SwiftUI [`Animation`](https://developer.apple.com/documentation/swiftui/animation) / [`Spring`](https://developer.apple.com/documentation/swiftui/spring) reference:
- Since iOS 17 / macOS 14 SwiftUI's default animation is a spring: `spring(response: 0.55, dampingFraction: 1.0)`. Before that it was ease-in-out.
- A spring is described by a perceptual **duration** and a **bounce** (0 = no overshoot). Bounce 0 is "smooth", about 0.15 is brisk without reading as bouncy, about 0.3 is noticeably bouncy, and above about 0.4 needs care.
- A spring that is retargeted keeps its current velocity; spring animations on the same property replace each other rather than stacking.
- Animations must be interruptible and redirectable at any moment; a gesture's speed is handed to the animation when it is released.
- Start with no bounce; add bounce only when the gesture that drives the motion has momentum.

**Liquid Glass in motion** — WWDC25 "Meet Liquid Glass" ([219](https://developer.apple.com/videos/play/wwdc2025/219/), timestamps from the transcript):
- It appears by *materialising* — the lensing is brought up gradually, not a plain fade (2:55).
- On interaction it flexes and lights up at once (3:41), with a gel-like give that follows the interaction (3:51).
- Elements such as slider and toggle knobs lift into glass only while held (4:10).
- Menus open in place from the button that was pressed (5:07); glass that grows larger reads as thicker (6:55).
- With Reduce Motion it lowers the intensity of some effects and switches off the material's elastic behaviour (18:35).

### 3.2 Springs first; where plain easing is still right

**Springs** for anything that has a position, size, scale or shape, and anything the user can interrupt: press, hover lift, the card zoom, a menu opening, a pill sliding, a thumb being let go. They keep their speed when retargeted, so reversing mid-flight is smooth.

**Plain easing** (a fixed duration and curve) where there is nothing to carry over and overshoot means nothing:
- **Opacity and colour cross-fades** — art fading in when it finishes loading, text revealing, the dim behind a dialog. An alpha cannot usefully overshoot.
- **The replacement fades used by Reduced** ([§3.5](#35-the-switch-full-reduced-off)).
- **Things tied to a timer**, such as player controls fading out after a few seconds.

**Linear** only for motion that loops (a spinner). **No animation at all** for anything tracking the pointer directly — a dragged thumb follows the pointer 1:1 and a spring takes over only on release.

### 3.3 The presets

Ten named presets (eight at first; `wobble` was added for dragged knobs and `pop` for things that pop up). A component names a preset; it never writes numbers.

| Preset | Kind | Parameters | Where the numbers come from | Use it for |
| --- | --- | --- | --- | --- |
| `press` | spring | response 0.15, damping 0.86 | **Apple**: `interactiveSpring(response: 0.15, dampingFraction: 0.86)` | Press-down and release on any control; anything that follows a pointer |
| `hover` | spring | duration 0.35, bounce 0 | **Ours.** Apple publishes no hover timing. Chosen to match today's hover (reaches 63% in 0.12 s) | Hover highlight, glass "waking up", card hover lift |
| `snappy` | spring | duration 0.5, bounce 0.15 | **Apple**: `.snappy` | Small state changes that should feel alive: toggle, segmented pill, menu / dropdown opening |
| `smooth` | spring | duration 0.5, bounce 0 | **Apple**: `.smooth` (also UIKit's spring default) | The default when unsure: dialog in and out, layout shifts, anything larger that should not bounce |
| `bouncy` | spring | duration 0.5, bounce 0.3 | **Apple**: `.bouncy` | Glass materialising and morphing only. Used sparingly, per Apple's own caution about bounce |
| `expand` | spring | duration 0.42, bounce 0.10 | **Ours — exactly today's card zoom** (`omega = 2π/0.42`, `zeta = 0.9` in `library.rs`), which you said is the right direction. Sits between Apple's smooth and snappy. **Provisional:** you will compare it against Apple's `.snappy` with the gallery's A/B switch and decide (§6, answer 3); if `.snappy` wins, this preset is removed and the zoom uses `snappy` | Card → detail, detail → fullscreen, and any future "this thing becomes that thing" |
| `fade` | ease | 0.30 s, ease-in-out (0.42, 0, 0.58, 1) | Curve: **Apple** `UnitCurve.easeInOut`. Duration: **ours**, today's art cross-fade (SwiftUI's default would be 0.35 s) | Content cross-fades; what large movements become under Reduced |
| `fade_quick` | ease | 0.15 s, same curve | **Ours** | Small reveals; what small movements become under Reduced |
| `wobble` | spring | duration 0.32, bounce 0.5 | **Ours** — added 2026-11-23, matched by eye to Apple's slider video. Apple documents the behaviour (a slider thumb keeps its momentum and stretches), not the numbers | A dragged knob's squash and stretch: wide while moving, then taller than wide for a moment when it stops |
| `pop` | spring | duration 0.26, bounce 0.12 | **Ours** — added 2026-11-24. Apple publishes no timing for menus; its `.snappy` (half a second) felt slow on them | A menu, a popover or a dialog arriving. What pops up leaves on `fade_quick` |

For reference, the springs in physical terms (mass 1; Apple's conversion is stiffness = (2π ÷ duration)², damping = (1 − bounce) × 4π ÷ duration, damping ratio = 1 − bounce). Overshoot and settle time are **calculated by me from the standard formulas, not published by Apple and not yet run**:

| Preset | stiffness | damping | damping ratio | overshoot | settles within 0.1% after about |
| --- | --- | --- | --- | --- | --- |
| `press` | 1754.6 | 72.0 | 0.86 | 0.5% | 0.21 s |
| `hover` | 322.3 | 35.9 | 1.00 | none | 0.51 s |
| `snappy` | 157.9 | 21.4 | 0.85 | 0.6% | 0.71 s |
| `smooth` | 157.9 | 25.1 | 1.00 | none | 0.73 s |
| `bouncy` | 157.9 | 17.6 | 0.70 | 4.6% | 0.82 s |
| `expand` | 223.8 | 26.9 | 0.90 | 0.15% | 0.58 s |

The `bouncy` row reproduces the example on Apple's `Spring` page (`Spring(duration: 0.5, bounce: 0.3)` → stiffness 157.9, damping 17.6), which is how the conversion was checked.

**How the glass material moves** (unchanged in feel from today, re-expressed in presets):

| Moment | What changes | Preset | Source of the amount |
| --- | --- | --- | --- |
| Appears | lensing, specular and glow go 0 → 1 (not an opacity fade) | `bouncy` | Apple describes the behaviour; the curve choice is ours (0003) |
| Hover | lensing +22%, specular +40% | `hover` | Ours, tuned by feel — Apple publishes neither |
| Press | shape **grows** about 3 points on its long side *(changed 2026-11-23: it used to shrink to 0.94. Apple says a pressed glass control "scales and bounces"; the third-party measurements of iOS all show it growing — Appendix D.3)* | `press` | Curve is Apple's; the amount is ours |
| Release | springs back to 1.0 | `press` | same |
| Opens into a menu / changes size | half-size and corner radius animate together | `snappy` | Apple describes the behaviour; the curve choice is ours |
| Held thumb (slider, toggle) | plain → glass while held | `press` | Apple describes the behaviour |

### 3.4 Implementation: closed-form springs

**Today** `motion.rs` advances each spring one frame at a time: `velocity += acceleration × dt; position += velocity × dt`, with `dt` clamped to 1/30 s. Three consequences:

- **The curve depends on the frame rate.** The error of this method grows with `omega × dt`. For the press spring that is 0.29 at 144 Hz, 0.70 at 60 Hz and 1.40 at 30 Hz — and the method goes unstable near 2. The same animation is a different curve on a 60 Hz and a 144 Hz display.
- **A slow frame slows the animation down** instead of letting it catch up, because of the clamp.
- **It cannot be tested as a function.** The value at 0.2 s depends on how many frames happened to run.

**Proposed:** a damped spring has an exact solution. With `y` the distance to the target, `y0` and `v0` the distance and velocity when the animation started, `ω = 2π ÷ duration` and `ζ = 1 − bounce`:

```
ζ < 1 (bouncy):   ωd = ω·√(1 − ζ²)
                  y(t) = e^(−ζωt) · ( y0·cos(ωd·t) + ((v0 + ζω·y0) / ωd)·sin(ωd·t) )
                  v(t) = e^(−ζωt) · ( v0·cos(ωd·t) − ((ζω·v0 + ω²·y0) / ωd)·sin(ωd·t) )
ζ = 1 (smooth):   y(t) = e^(−ωt) · ( y0 + (v0 + ω·y0)·t )
                  v(t) = e^(−ωt) · ( v0 − ω·(v0 + ω·y0)·t )
```

Each animation stores four numbers — start value, start velocity, target, start time — and its value is computed from the current time. That gives:

- **Frame-rate independence.** 30, 60, 144 Hz and a dropped frame all land on the same curve.
- **Unit tests** on plain functions: value at a given time against the formula, the settle time, that Apple's example parameters reproduce.
- **Retargeting without a jump.** When the target changes, evaluate `y` and `v` at that instant and start a new segment from them. Position and velocity are continuous by construction. This is the "Reverse now" button in the gallery, and it is the behaviour Apple describes for its own springs.
- **Hand-off from a drag.** A release starts a segment with the pointer's velocity as `v0`.
- **A known end.** The settle time is computed once; after it the value is exactly the target and no more repaints are requested, so an idle app stays idle.
- **Slow motion, pause and scrub for free**, by changing the clock instead of the animations.
- **Cost:** one `exp` and at most one `sin`/`cos` per running animation per frame. Negligible against the 4 ms budget, and nothing here waits (ADR-0006).

Eased presets work the same way: start value, target, start time, a curve.

**One clock.** `motion::begin_frame(ctx)` runs once at the top of the frame and advances a motion clock from egui's own time (`ctx.input(|i| i.time)`), multiplied by the dev speed setting. Every animation reads that clock. A test harness supplies egui's time itself (`RawInput::time`), so tests control it exactly.

**One entry point**, with the awkward cases of today's API designed out:

```rust
// A value that follows a target (hover amount, press scale, a sliding pill).
// The first time an id is seen it starts at the target — nothing to animate yet.
motion::animate(ctx, id, target, Preset::Hover) -> f32

// Something that appears and disappears (a card opening, a menu, a dialog, glass materialising).
// The first time an id is seen with `open = true` it animates in from closed.
motion::presence(ctx, id, open, Preset::Expand) -> Presence { progress, opacity, visible }

// A drag being let go: continue from this value and velocity toward a target.
motion::release(ctx, id, value, velocity, target, Preset::Snappy) -> f32
```

`presence` removes the bug class from 0006 where the first open of a card did not animate and needed `reset_spring` and a seeded `animate_bool` as workarounds.

**No new crate.** This is about 250 lines of our own code. (A spring crate would add a dependency for less than that, and would not know about the policy.)

### 3.5 The switch: full, reduced, off

The policy is one value, resolved in one place. Components never look at it — they ask for a preset and get numbers back. That is what "baked into the core" means here: there is no `if animations_enabled` in any widget.

| | **Full** | **Reduced** | **Off** |
| --- | --- | --- | --- |
| Movement presets (`expand`, `smooth`, `snappy`) | spring | **no movement; a cross-fade instead** (`fade` for large, `fade_quick` for small) | jumps to the target |
| `bouncy` (glass appearing / morphing) | spring with bounce | cross-fade; lensing is not animated | jumps |
| `press` | scale to 0.94 and back | no scaling; a quick highlight instead | instant highlight |
| `hover` | spring | unchanged — it is a highlight, not movement | instant |
| `fade`, `fade_quick` | as specified | unchanged | instant |
| Dragging | follows the pointer 1:1 | same | same |
| Spinner | spins | a slow pulse instead of rotation | static |
| Repaints requested | while moving | while fading | never |

**What Reduced does, and why.** Apple's reduce-motion guidance is not "remove animation". Its accessibility guidelines list five practices ([HIG Accessibility](https://developer.apple.com/design/human-interface-guidelines/accessibility)): tighten springs to reduce bounce; track animations directly with the gesture; avoid animating depth changes; **replace x/y/z transitions with fades**; avoid animating into and out of blurs. Apple's [App Store criteria for reduced motion](https://developer.apple.com/help/app-store-connect/manage-app-accessibility/reduced-motion-evaluation-criteria/) add: keep animation that conveys meaning, but substitute a dissolve, highlight fade or colour shift. The table above is that list applied: movement becomes a fade, bounce goes away, glass does not animate its lensing, press does not scale, highlights and fades stay.

**How a zoom turns into a cross-fade without the component knowing.** `presence` returns two numbers: `progress` (geometry) and `opacity`. The Hero draws itself at `progress` with `opacity`.
- Full: `progress` follows the spring 0 → 1; `opacity` is 1. The card grows.
- Reduced: opening — `progress` is 1 at once and `opacity` fades 0 → 1: the detail card dissolves in at its final place. Closing — `progress` stays 1 while `opacity` fades to 0, then it is gone.
- Off: both jump.

The same Hero code produces all three.

**Where the default comes from.** I confirm your suggestion — follow the Windows setting, with an in-app override:

- **The setting:** `SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, …)` (0x1042), which Microsoft documents as whether "the user wants to disable animations in UI elements". It is what Chromium and Firefox read to answer `prefers-reduced-motion` on Windows, and it is the *Settings → Accessibility → Visual effects → Animation effects* switch. (That last mapping is inferred from MDN plus the two browsers' source; no single Microsoft page states it.) On this machine it currently reads "on".
- **Mapping (your decision, §6 answer 2):** Windows animations on → **Full**. Windows animations off → **Off** — no animation at all. I had recommended Reduced here, which is what browsers do with the same setting; you chose Off. **Reduced is therefore only ever chosen explicitly** (the in-app setting, the config file, the environment variable). It is still built and still shown for every component in the gallery.
- **Consequence for tests:** a test must never inherit the machine's setting. The harness always sets the policy itself.
- **Reading it without breaking ADR-0006:** once in `main` before the first frame (allowed: nobody is waiting on a frame yet), then again from a background task whenever the window regains focus — you have to leave the app to change a Windows setting. The result arrives as an atomic the UI thread polls. The call measured at about 4 µs here; if it fails, assume animations are on, as Chromium does. winit does not pass on the change message for this setting (checked in winit 0.30.13), hence re-reading on focus rather than listening.
- **Dependency:** one more feature of a crate we already have (`windows-sys`: `Win32_UI_WindowsAndMessaging`). No new crate. Other platforms return "on" until M4 gives them their own reader.
- **Override, highest wins:** a test or the gallery setting it directly → `KOI_MOTION=full|reduced|off` → `motion = "system" | "full" | "reduced" | "off"` in the config file (default `"system"`) → Windows.
- **In-app control:** the gallery's top bar from step 1; the user-facing one is the first row of the small settings dialog built in step 7 (§6, answer 7).

**egui's own animations** (scroll easing, its built-in fades) only obey `style.animation_time`. The policy sets it to 0 under Off. Our components do not use egui's animation calls at all (rule 3), because the ones with an explicit duration ignore that setting.

**How Off behaves for tests.** Every `animate` / `presence` / `release` call returns its target immediately, stores nothing, and requests no repaint. One rendered frame is the final picture, so a screenshot test needs no waiting and cannot catch an animation halfway. `motion::is_animating(ctx)` reports whether anything is still moving, for tests that run under Full and want to wait for rest. Tests of the motion itself run under Full with a supplied clock and sample at fixed times.

---

## 4. Inventory: keep, rebuild, delete

"Start fresh but keep what's nice" would concretely mean: **the pictures on screen stay the same** — poster grid, the zoom into detail, the glass controls, the trailer preview, the zoom to fullscreen. **What changes is where the code lives and what it is built from.** Line counts are from the current tree.

### 4.1 Code (`crates/app/src`)

| Piece | Lines | Verdict | Reason |
| --- | --- | --- | --- |
| `library.rs` — whole file | 1,404 | **Rebuild, then delete the file** | Grid, detail, hand-made controls and data fetching in one file; becomes `screens/library.rs`, `screens/detail.rs` and components |
| ↳ `draw_grid`, card hover | ~90 | Rebuild | Becomes `MediaCard` + a grid layout in the screen |
| ↳ `draw_detail_overlay`, expand + zoom springs | ~130 | Rebuild | Becomes `Hero` with the `expand` preset — same curve, same behaviour |
| ↳ `draw_card_art` (base art, late-arriving art cross-fade, trailer layer) | ~140 | Rebuild | Behaviour kept exactly (each fix in 0006 Session 3 stays); cross-fades move to the `fade` preset |
| ↳ `control_glass`, `legible_glyph`, `draw_close_button`, `draw_buttons_row` | ~230 | **Delete** | Replaced by `Button` / `IconButton` |
| ↳ `draw_scrim` | ~35 | Rebuild | Becomes `Scrim::fade` |
| ↳ `draw_tags_and_title`, `draw_description`, `draw_meta_row`, spacing constants | ~200 | Rebuild | Detail screen composed from type tokens and `Badge`; the spacing rhythm moves to tokens |
| ↳ `select_card` (art prefetch, trailer resolve) | ~130 | **Keep**, move | Not drawing code; goes to the detail screen unchanged |
| ↳ `demo_items` and the "no items → show demo items" fallback | ~70 | **Delete from the app**, move to gallery fixtures | Today a real user with an empty library, or while it loads, sees made-up titles ("Friends", "Night City"). Replaced by a real loading / empty state |
| ↳ `debug_apply_automation` | ~55 | Keep, move | Belongs with the screen; 0007 decides its future |
| `motion.rs` — whole file | 159 | **Delete** | Replaced by `ui/motion` |
| ↳ `ease_jelly`, `ease_out`, `spring` (the "jelly" house spring), `DUR_BASE`, `DUR_SLOW` + their tests | ~60 | Delete in step 1 | No caller today; leftovers of the dropped "jelly" look |
| ↳ `spring_with`, `reset_spring`, `smooth_approach`, `lerp`, `DUR_FAST` | ~70 | Delete when their last caller moves (step 5) | Frame-stepped; replaced by presets |
| `widgets/glass.rs` — shader, GL setup, presets | ~780 | **Keep** (moves to `ui/material/glass.rs`) | The material you kept through the reset |
| ↳ backdrop-brightness readback (`step_luma_readback`, `legible_foreground`, its buffers) | ~170 | **Delete** | Switched off since you chose fixed white labels; allocates GL objects per panel for nothing |
| ↳ `scrim_style` | ~30 | Delete | Unused since the glass scrim was dropped |
| ↳ `step_interaction`, `apply_dynamic`, press / hover / materialise constants | ~110 | Rebuild | Same behaviour through presets; constants move to the preset table |
| ↳ panel keys, uniform lookups, texture lifetime | — | Rebuild | See §2.4 hardening |
| ↳ `style_from_intensity` | ~25 | Keep | The gallery's Material slider uses it (it was the dev panel's) |
| `widgets/shapes.rs` | 282 | **Keep as is** (moves to `ui/shapes.rs`) | Continuous corners; used by cards and scrim |
| `widgets/icon.rs`, `icon/lucide.rs` | 31 + 1,973 | **Keep as is** | Lucide icon font; the big file is generated |
| `widgets.rs` | 11 | Delete | The module becomes `ui.rs` |
| `dev_glass_panel.rs` | 67 | **Delete** | Replaced by the gallery's Material section; its thread-local override breaks rule 9 |
| `dev_art.rs` | 80 | Keep, rename `placeholder_art` | It is not dev-only: it draws real placeholders. Also the gallery's backdrops |
| `dev_perf*`, `dev_automation.rs` | ~1,430 | **Keep as is** | Working dev tools; the gallery sits beside them |
| `app.rs` — state, events, login, persistence | ~470 | **Keep as is** | Not UI drawing |
| ↳ `connect_view`, `connecting_view`, `player_view`, `show_logout_confirm` | ~150 | Rebuild | Plain egui today; become screens built from components |
| ↳ `install_icon_font`, `Visuals::dark()` placeholder styling | ~25 | Rebuild | Becomes `ui::fonts` + tokens |
| `session.rs`, `media.rs` | 89 + 280 | Keep | Screen state and the view-model; the blanket `dead_code` allow in `media.rs` is narrowed |
| Multi-account leftovers: `Config::set_active`, `ImageSource::User`, `ImageKey::user`, `ConnectedView.account` | ~25 | **Keep** (your decision, §6 answer 5) | You want an account switcher; step 8 gives these their caller again, and the `dead_code` allowances on them come off then |
| `player*`, `trailer.rs`, `images.rs`, `persist.rs`, `tasks.rs`, `ui_thread.rs`, `secrets.rs`, `config.rs` | — | **Keep as is** | Not part of the UI foundation |
| `assets/fonts/Inter-*.ttf` | — | **Undecided** — keep until the font is chosen | Bundled but not loaded since `theme.rs` was deleted. You want the font researched and compared before committing (§6 answer 6, Appendix C) |
| `assets/fonts/JetBrainsMono-Medium.ttf` | — | Delete | No role left; egui's built-in monospace covers dev readouts |
| `assets/fonts/README.md` | — | Rebuild | Says the fonts are loaded by `theme.rs`, which no longer exists |

Roughly: about 1,900 lines of UI code are deleted or dissolved, about 1,200 are kept and moved (not counting the generated icon file), and the new foundation adds an estimated 2,000–2,500 including the gallery. **This is an estimate, not a measurement** — and it was too low: the first version (§8), which is only step 1 with seven components, is already about 5,300 lines including its tests and doc comments. The gain is not fewer lines; it is that the second screen costs a fraction of the first.

### 4.2 Design material and documents

| Piece | Verdict | Reason |
| --- | --- | --- |
| `design/` (76 files: the "jelly" HTML/CSS kit, tokens, UI kits, a JS bundle) | **Delete** (your decision, §6 answer 4) | Describes the look you dropped; AGENTS.md and README still call it the "source of truth" |
| `docs/15-DESIGN-SYSTEM.md` | **Rebuild** | Describes a shell, tab bar, theme and files that were deleted; outline in Appendix B |
| `.claude/skills/liquid-glass-ui/SKILL.md` | **Rebuild** | Its trigger and "what exists" section name `shell.rs`, `home.rs`, `theme.rs`, `widgets/button.rs` — all gone |
| ↳ `references/liquid-glass-material.md` | Keep, update one section | Shader maths and sourcing still true; the interaction section points at presets |
| ↳ `references/typography.md`, `iconography.md`, `spacing-layout.md`, `color-materials.md` | Keep, edit | Research still valid; remove pointers to deleted files |
| ↳ `references/navigation-chrome.md` | Keep, with a header | Research for chrome that does not exist yet; mark it "nothing here is built" |
| ↳ new `references/motion.md` | **Add** | The Apple motion research from §3 with its sources, so it is not lost |
| `features/0002-design-system.md`, `features/0004-apple-native-shell.md` | **Move to `features/archive/`** (your decision, §6 answer 4) | Dropped features; they mislead anyone listing `features/` |
| `features/0003-liquid-glass-material.md` | Keep, close out | Says "wired into the live shell's topbar" — untrue; mark Done, material folded into this feature |
| `features/0006-ui-reset-and-card-grid.md` | Keep, close at step 5 | Its UI is the starting point; open player bugs move to 0005 |
| `AGENTS.md` §1 ("Styling → docs/15 + `design/`"), §4, §7 | Rebuild | Stale pointers; add the gallery rule |
| `README.md` ("Status: Planning / pre-code", doc 15 row) | Rebuild | Untrue for months |
| `docs/09 §9.6`, `docs/12`, `docs/14 §14.7` | Add to | Gallery line in the Definition of Done; UI testing; F2 and the new env vars |

---

## 5. Migration plan

Each step is one small change set that leaves `fmt` / `clippy -D warnings` / `test` green and the app working. "Check" is what the 0007 harness (headless tests plus the in-app scenario runner) verifies; where the harness is not ready, the existing `dev_automation` screenshots and `tools/dev/perf-run.ps1` stand in. Every UI step also runs `perf-run.ps1 -Profile perf`: 0 UI-thread violations, no new late frames.

| # | Step | Builds | Deletes | Check |
| --- | --- | --- | --- | --- |
| **0** | **Paper cleanup** (docs only, as soon as this is approved) | ADR-0008/0009 accepted; docs/15 rewritten from Appendix B; skill updated; `references/motion.md` | `design/`; 0002 and 0004 to `features/archive/`; stale lines in AGENTS.md / README | A search finds no pointer to `design/`, `shell.rs`, `home.rs`, `theme.rs` outside the archive and history |
| **1** | **Gallery + motion core + first components.** No real screen is redesigned | `ui/motion` (springs, presets, policy, clock) with unit tests; the Windows setting reader and `motion` config; `dev_gallery` with its top bar, the Motion section, the Material section; `Surface`, `Button` (including the `Prominent` variant, for comparison — §6 answer 8), `IconButton`; glass moved and hardened; registry test; the card-zoom A/B switch (§6 answer 3) | `ease_jelly`, `ease_out`, the house `spring`, `DUR_BASE`, `DUR_SLOW` and their tests. The old `spring_with` / `smooth_approach` become thin wrappers over the new driver, so the existing screens already obey the policy | Unit tests: formula values, same result at 30 / 60 / 144 Hz, retarget keeps position and velocity, settle time, policy table. Screenshots: each Button / IconButton state under Off; `expand` at four fixed times under Full. Scenario: the card zoom looks unchanged at Full, cross-fades at Reduced, jumps at Off |
| **2** | **Tokens, fonts, form components → login** | `ui/tokens`, `ui/fonts`; the gallery's Type section with the font shortlist side by side (Appendix C) — Inter is loaded as the default until you pick; `TextField`, `Spinner`, `Notice`; `screens/connect.rs` | `connect_view`, `connecting_view`, the placeholder dark visuals, `install_icon_font`, JetBrains Mono | Headless: type into the three fields by label, press Connect, see the error Notice; tab order; screenshots of the screen and each new state |
| **3** | **Dialog → log-out confirmation** | `Scrim::dim`, `Dialog` | The raw-egui body of `show_logout_confirm` | Open, confirm, cancel, Esc, click outside; Reduced shows a fade, not a scale |
| **4** | **Card → the grid** | `MediaCard`; `screens/library.rs`; a real loading and empty state | `draw_grid`; the demo-items fallback in the app; `dev_art` renamed | Grid screenshot with fixture data at three window widths; hover state; resize keeps cards aligned; Stress: 100 cards inside budget |
| **5** | **Hero → the detail view.** The big one | `Hero`, `Scrim::fade`, `Badge`; `screens/detail.rs` | The rest of `library.rs` (file gone); `motion.rs` (file gone); `widgets.rs` and `widgets/`; `dev_glass_panel.rs`; the glass readback and `scrim_style`; then the clippy ban on egui's `animate_*` switches on | Scenario: open → close; open → reverse mid-flight (no jump); open → Play → fullscreen → close (the 0006 regression list: no restart, no wrong cover, resize while open). Sampled positions of the zoom match today's curve. Reduced and Off variants |
| **6** | **Player chrome** | Close button and title bar from `IconButton` + `Surface`; `screens/player.rs` | `player_view`'s raw egui | Scenario: play, pause, close; screenshot of the bar over video |
| **7** | **Menu, Dropdown, SegmentedControl, Toggle, Slider** — and their first real use | The five components; an account menu (Settings, Log out) replacing the plain "Log out" button; a small settings dialog with Motion as its first row (§6 answer 7) | The plain "Log out" button | Menu: open, arrow keys, Enter, Esc, click outside, reverse mid-open. Changing Motion in settings changes the next animation and survives a restart |
| **8** | **Account switcher** (§6 answer 5) | The account menu lists the saved accounts with their avatars, switches between them, and has "Add account…" (which reuses the login screen with a Cancel). May move to its own feature file if it grows | The `dead_code` allowances on `Config::set_active`, `ImageSource::User`, `ImageKey::user`, `ConnectedView.account` — they have callers again | Scenario with two fixture accounts: switch, add, cancel adding, log out of one and land on the other; the active account survives a restart |
| **9** | **Sweep** | Source-scan guard on for all of `screens/`; Definition of Done line; docs/15 brought to final | Every remaining `#[allow(dead_code)]` except the generated icon file and a narrowed one in `media.rs`; 0003 and 0006 closed | The guards themselves: a deliberately bad screen file fails the scan; a component without a gallery entry fails the registry test |

**Done so far (2026-11-23):** an added step before step 1 — the egui 0.34.3 → 0.37 upgrade (commit `8cb400d`) — and most of step 1, with three more components than step 1 planned (text field, toggle, slider, segmented control instead of waiting for steps 2 and 7). §8 lists what is and is not done.

Steps 1–3 can each land in a session. Step 5 is the only large one, and by then every part it uses is already in the gallery and tested. Steps 6 and 7 can swap; step 8 needs step 7's Menu. The Home rebuild (hero, resume, next up) and navigation chrome come **after** this feature, built from these components — they are not part of it.

---

## 6. Decisions (answered by the owner, 2026-11-23)

All eight questions were put to the owner one by one. Where the answer differs from my recommendation, both are shown.

| # | Question | Your answer | What it changes |
| --- | --- | --- | --- |
| 1 | Is the reading right — keep the look, rebuild the structure on shared components, delete the rest as listed in §4? | **Yes.** You first excepted `motion.rs`; after I explained that the file is *replaced* by a larger `ui/motion/` module that keeps the springs and the zoom's feel, you chose **Replace it**. | Nothing. §4 stands, apart from answers 4–6 below. |
| 2 | When Windows has animations switched off: Reduced or fully Off? | **Fully Off.** (I recommended Reduced.) | ✅ (`Toolbar`) |
| 3 | Keep the card zoom's own preset, or move it onto Apple's `.snappy`? | **"Test both and I will tell."** | ✅ (`Sidebar`, one level) |
| 4 | Delete `design/` and archive dropped features 0002 / 0004? | **Yes — delete and archive**, logos included. | ✅ (`SearchField`) |
| 5 | Delete the unused multi-account leftovers? | **Keep them for a switcher.** (I recommended deleting.) | §4.1: kept. New step 8 builds the account switcher that uses them. |
| 6 | Load the bundled Inter font? | **"I want a good font, Inter could be it but research."** | The font is open. Research and shortlist in Appendix C; step 2 puts the shortlist side by side in the gallery for you to choose. Inter is the default until then. |
| 7 | Where does the user-facing Motion setting live? | **A small settings dialog in step 7.** | As proposed. |
| 8 | Primary button: glass or solid white? | **Keep glass, and build the solid variant in the gallery to compare.** | Step 1 includes the `Prominent` variant. |

**Still yours to decide, by looking — none of these blocks the build:**

| Decision | Where you make it |
| --- | --- |
| Card zoom: today's spring or Apple's `.snappy` | Gallery A/B switch, from step 1 |
| Play button: glass or solid white | Gallery → Button, from step 1 |
| The UI font | Gallery → Type, from step 2 (Appendix C) |
| Glass appearing: keep `.bouncy` or calm it to `.snappy`; hover speed; press depth (0.94); the Reduced fade lengths | Gallery → Motion, from step 1 |

## 7. What is not verified

- **Nothing here has been built or run.** The spring formulas are the standard solution of a damped spring; the overshoot and settle figures in §3.3 are my calculations from them. Step 1's unit tests are where they get checked.
- **Apple's conversion from duration / bounce to stiffness / damping.** Apple's published snippet for the damping formula (WWDC23 session 10158) is garbled as printed. The form used here reproduces the worked example on Apple's `Spring` page, so it is confirmed by example, not by a quoted formula. The formula for *negative* bounce could not be confirmed; no preset uses negative bounce.
- **`Animation.easeInOut`'s curve.** Apple documents the control points for `UnitCurve.easeInOut` (0.42, 0, 0.58, 1) and a 0.35 s default duration for `Animation.easeInOut`; that the second uses the first is an inference.
- **No Apple numbers exist** for hover timing, press depth, glass effect strength, or any transition duration. Those are ours and are marked "ours" above.
- **"Glass is for controls, not content" and "no glass on glass"** (§2.4) are from my memory of Apple's material guidance; the research pass for this document did not re-confirm the wording.
- **The Windows Settings switch ↔ `SPI_GETCLIENTAREAANIMATION`** mapping is inferred from MDN and the Chromium and Firefox sources. The call's cost was measured on this machine only (about 4 µs); Microsoft documents nothing about it.
- **Whether the glass shader draws in a headless test renderer** — presumed not if that renderer is not OpenGL. 0007 decides the renderer.
- **The cost of many glass panels in one frame** is unmeasured; today's screens have three.
- **Line counts in §4** for parts of files are approximate; the estimate of new code is a guess.
- **Fonts:** see the "Not verified" paragraph at the end of Appendix C; in particular, the egui 0.37 upgrade has not been tried.
- **Not looked at:** `player/`, `trailer.rs`, `images.rs` beyond their public functions — they are outside this feature.

---

## 8. What is built (first version)

Built on 2026-11-23 on branch `claude/hungry-wiles-8184b5`. `cargo fmt`, `cargo clippy --all-targets --all-features -D warnings` and `cargo test` are green. **What "built" means here is stated per row — most of it has been compiled and unit-tested, and only part of it has been looked at on screen.**

### 8.1 What exists

| Piece | Where | Verified how |
| --- | --- | --- |
| egui / eframe / egui_glow 0.37.0 | `Cargo.toml`, commit `8cb400d` | Builds, lints, all pre-existing tests pass |
| Motion core: closed-form springs, the eight presets, the policy, the clock, `animate` / `presence` / `release` | `crates/app/src/ui/motion/` (now `crates/ui/src/ui/motion/`) | 20 unit tests: the closed form against a fine numerical integration in all three damping regimes; Apple's worked example; frame-rate independence; retargeting without a jump; settle times never early; Off asks for no frames; Reduced cross-fades in place; slow motion and pause |
| Windows animation setting → policy; `motion` in the config file; `KOI_MOTION` | `ui/motion/policy.rs`, `config.rs`, `app.rs` | Compiles; mapping unit-tested. **The Windows call itself has not been exercised with the setting switched off** |
| Design tokens (colours, sizes, radii, spacing, type styles, every interaction amount) | `ui/tokens.rs` | Compiles; used by everything below |
| Inter registered as the UI typeface under its own family names (egui's default font untouched, so existing screens look the same) | `ui/fonts.rs` | See §8.3 |
| Interaction state: hover, press, hold, focus, pointer proximity, light spilling from a pressed neighbour; forced states | `ui/state.rs` | Unit tests for the proximity falloff, the spill falloff and the forced pictures |
| Liquid material: grow on press, lift on hover, lean toward a nearby pointer, stretch after a dragged-off pointer, a pool of light at the pointer that spreads while held, rim light swinging toward the pointer, materialise by lensing, cross-fade by opacity; flat fallback | `ui/material.rs`, `widgets/glass.rs` | Unit tests for the geometry; **the shader changes are checked only by running the app — see §8.3** |
| Layout helpers: row, wrap, stack, section, reflowing grid | `ui/layout.rs` | Unit tests for the grid maths |
| Components: **Button** (glass / prominent / tinted / plain, three sizes, icon), **IconButton**, **TextField** (liquid, icon, password, error), **Toggle**, **Slider**, **Segmented control**, **Surface** | `ui/components/` | A test draws all of them in every state under all three policies without a window; small unit tests for slider and segment maths |
| The gallery: F2, `KOI_DEV_GALLERY`, the pinned bar (motion policy, speed, pause, step, replay, backdrop, material, card-zoom A/B), motion presets with play / reverse / scrub / curve, transitions, a section per component with "try it" and a state grid, neighbours, stress | `dev_gallery.rs`, `dev_gallery/` | The registry test (every file in `ui/components/` has an entry); a test that an untouched gallery stops asking for frames; **see §8.3 for what was seen on screen** |

### 8.2 What is not done, against step 1 as written

- **The existing screens are untouched** (the login, the grid, the detail view, the player). That is by design for step 1, but it also means they do not yet use the new components.
- **The old `motion.rs` is a thin layer over the new driver**, so the card zoom and the existing glass controls obey the policy and the A/B switch — but the detail view's art cross-fades still use egui's own timer and do not.  Under Reduced the card zoom **jumps** rather than cross-fades until step 5 rebuilds it on `presence`.
- **Re-reading the Windows setting while the app runs** (on regaining focus) is not built; it is read once at start.
- **Neighbouring glass does not merge.** Apple's containers blend nearby shapes into one; ours share light but not shape. That needs the shader to draw several shapes in one pass (Appendix D.3, item 6).
- **Material hardening is partial:** panels are keyed by `egui::Id` and scale with the display; uniform lookups are not cached and capture textures of controls that are gone are not freed.
- **No headless screenshot tests yet** — those come with the 0007 harness. The scenario runner has no gallery commands yet.
- **Not built at all:** Menu, pop-up and pull-down buttons, Sheet / Alert / Popover, MediaCard, Hero, Scrim, Badge, Spinner, Notice, toolbar, sidebar, search field.
- **Paper cleanup (step 0) is not done:** `design/` is still there, features 0002 / 0004 are not archived, `docs/15` is not rewritten.

### 8.3 What was seen on screen

The app was launched without taking focus, on the second monitor, with the gallery open (`KOI_DEV_GALLERY`), and screenshots were read back from the window (2026-11-23, debug build, 144 Hz display):

- **Seen and correct:** the pinned bar and navigation; every motion preset with its curve (the bouncy one visibly overshoots, the smooth ones do not); the Button, Icon button, Text field, Toggle, Slider, Segmented control and Surface sections with their state grids — rest, hover, pressed, focused and disabled are visibly different, the pressed state shows the pool of light, the focus ring and the error ring draw, the three glass kinds differ; the glass refracts the posters behind it; jumping to a section by name works; Inter draws with kerning.
- **Seen:** a few seconds after launch the frame profiler reads "idle (drawing on demand)" — the gallery does not keep the app awake.
- **Not seen — nobody has moved a mouse over it yet.** Hover, press, hold, drag, the lean toward the pointer, light reaching neighbours, the knob stretching, the pill following a drag, keyboard focus and typing have only been checked through the forced-state stills and the unit tests. The app is driven without a real pointer on purpose (it must not take focus), so **the feel of every interaction is unverified until the owner tries it.**
- **Not checked:** the Reduced and Off policies on screen (unit-tested only); the Bright / Dark / Busy / Moving backdrops; the Flat material; display scaling above 100%; cost under the Stress section; an optimized build.
- **One layout bug was found this way and fixed** (rows stretching to the full height of their container).

Also to know: `cargo clippy --release` reports two unused-code warnings in `player/control.rs` and `ui_thread.rs`. Both are in files this work did not touch and are there on `main`; nothing in the new code is flagged in a release build.

### 8.4 After the owner's first try (2026-11-23)

You clicked around the gallery and gave six points. What was done about each:

| Your feedback | What changed | Checked how |
| --- | --- | --- |
| Hover moves the button around, which looks unstable; it should only change reflection and refraction | Hovering now moves nothing. The lift, the lean toward the pointer and the pool of light on the face are gone; instead the border nearest the pointer lights, the lensing deepens and the reflection swings toward the pointer. Pressing still grows the control, in place | A unit test asserts a hovered control's body is exactly its rectangle wherever the pointer is. **The new light has not been seen with a real pointer** |
| The focus highlight sits on top instead of following the item's border | The focus ring is drawn on the control's own edge, with the same corner — it used to be a separate shape 3 points outside, with a different corner curve. Controls now all use the same true-circle corners as the glass | Seen in screenshots (button, slider bauble, segmented control) |
| A glass slider with steps, a glass bauble at the end; look at Apple's | Rebuilt from Apple's guideline pictures (Appendix E): 6-point track, accent-colour fill, optional steps as dots under the track which the bauble snaps to, arrow keys step. The thumb is a clear glass bauble **all the time — Apple's is solid white until held, so that part is our choice** | Seen in screenshots; dragging not tried |
| A typography page to compare the fonts | Built — see Appendix C | Seen in a screenshot; switching the UI font not tried |
| Optimise UI drawing | Measured first (table below), then: uniform locations cached instead of 28 lookups per glass control per frame; only the mip levels a glass style needs are built; a control nobody is near costs one lookup and no animation work; text is drawn once instead of five times | Measured, below |
| No 1-pixel border round text — plain colours | The halo is gone everywhere, including the old detail view | Seen in screenshots |

**Second round, the same day.** You sent Apple's two adoption-guide videos (slider and segmented control) and one more point:

| Your feedback | What changed | Checked how |
| --- | --- | --- |
| Clicking and holding should also interact — it just stops the glass highlight | Found the cause with a test that plays pointer events: egui stops calling a button "pressed" as soon as the pointer moves a few points, or after most of a second, and then no click follows either. Controls now stay pressed for as long as the button is held, wherever the pointer goes; they act when it is let go over them and cancel when it is let go elsewhere. While held, the light follows the pointer and spreads | Three tests that simulate press, move, hold and release. **Not yet tried with a real mouse** |
| The slider video | Thumb solid at rest; pressed, it swells (×1.4) into a clear lens with a bright edge; stretches with the drag and swings past round when it stops | Seen in screenshots (rest and pressed); the drag itself not tried |
| The segmented-control video | Plain track; the pill swells into a lens when pressed, follows the pointer continuously while held, labels under it read as selected, and it settles on the nearest segment on release | Seen in screenshots (rest and pressed); the drag itself not tried |

**Third round, the same day.** You asked for clearer glass with a setting, keyboard and drag everywhere, the two lens faults fixed, Inter confirmed, an icon font, and stable line heights:

| Your feedback | What changed | Checked how |
| --- | --- | --- |
| The glass in Apple's video is much clearer than ours; a setting for how glassy things are, clear by default, components may override | Two causes found. The standard control glass had a blur and a blue tint; and on a small control the whole face was "edge", bent so hard that pieces of the backdrop from 24 points away showed up inside it. Now: **glass is clear by default** — no blur, no colour of its own — and bends light only in a band of at most 9 points along its edge, never further than 0.8 of that band, so the middle of a control is flat and see-through. A faint lift (3.5%) and a hairline of light on the edge keep clear glass visible on a dark page. **One setting, `glass_intensity` in the config (0 = clear … 1 = frosted), drives every component that uses the standard glass**; a component that needs a particular glass asks for it by name (`Glass::Frosted` for panels with text, `Glass::Clear` for lenses). The gallery bar has the slider; `KOI_GLASS=0.5` sets it for one run | Screenshots at 0 and at 1, over the poster backdrop. A test for the edge-band rule and one for the setting |
| Everything keyboard accessible | Tab reaches every control and a control that gets focus is scrolled into view (egui does not do that by itself). Space or Enter presses buttons, icon buttons and toggles, and the control looks pressed while the key is held. Slider: arrows one step, Page Up/Down a larger one, Home/End to the ends. Segmented control: left/right, Home/End. Sliders and segmented controls keep the arrow keys for themselves instead of letting them move focus | Tests that play key events at each control. **Not tried on a real keyboard** |
| Everything drag-interactive | The toggle's knob can now be dragged: it follows the pointer and stays on the side it is let go on (a press that does not travel is still a click). A held knob, thumb or pill gives a little toward a pointer pulled above or below it. Buttons, slider and segmented control already answered a drag | Tests that play press, move and release. **Not tried with a real mouse** |
| The segmented lens does not bend the labels at its edge | The lens used to have the selected label drawn on top of it, flat. Now everything is drawn under the lens — quiet labels beside the pill, bright labels inside it — and the lens magnifies what is under it by 8% and bends it in a band at its rim | Screenshot of the pressed state, 5x. The moving lens with two labels under it has not been seen |
| No soft shadow under either lens | The glass shader can now cast a soft shadow under a shape; both lenses use it | Clearly visible under the segmented lens in the screenshot; under the slider's it falls on a near-black page and can hardly be seen |
| Inter is the font | Inter 4.1 is bundled in four weights — Regular, Medium, Semibold, Bold — all from one release, so their vertical metrics are identical. Medium is new (a `ui-medium` family and a `text::label()` style) | Tests |
| Stable line height; it shifted when typing `!` | **I could not reproduce the shift** in tests at 100%, 125% and 150% scale. What I did instead removes the ways it could happen. One rule for all text: a line box is 1.3 times the font size, rounded to a whole point (`text::line_height`). Labels use it. The text field gives its line a box of exactly that height at a fixed place, lays out the hint and the typed text in that same box, takes its position from the field rather than from the glass (which grows when pressed), and no longer inherits egui's own minimum height for text boxes, which was 1 point taller than the line | A test types `!`, `g`, accents, Chinese characters and an emoji at three scales and checks the line does not move or change height. If you still see it, I need to know which field and what was in it before |
| An icon font that fits | Researched; nothing downloaded yet — see Appendix F. Recommendation: Phosphor in three weights | — |

Glass drawing cost was **not re-measured** after this round.

**Fourth round, 2026-11-24.**

| Your feedback | What changed | Checked how |
| --- | --- | --- |
| Slider, toggle and segmented control should only move left and right, not up and down | In the round before I had made a held knob "give" a few points toward a pointer pulled above or below it. Removed from all three: a knob, thumb or pill travels along its track and nowhere else | Tests drag each one far below its control and check the lens stays on the track's line |
| Clicking the right side of an input and dragging glitches the glass | Found the cause. A text field is two parts — the glass body and the editable text on top. As soon as egui decided the text was being *dragged* (a selection), the body was treated as "something else is being dragged", lost sight of the pointer, and its pool of light jumped from the pointer to the middle of the field — furthest when you start at the right. A pressed control now always knows where the pointer is. A field also no longer leans after a pointer dragged off it, as buttons do: its text stays put, so its glass stays with it | A test reproduces the lost pointer and now passes. **The fix itself has not been seen with a real mouse** — if a glitch is still there, it is a different one |
| The glass setting has no effect on the slider | Left as it is, on your word: the lens is always clear, as Apple's is | — |
| Disabled states are still interactable | The gallery's "disabled" column only *drew* controls as disabled. It now really disables them. Outside the gallery a disabled control already ignored input | A test clicks a disabled toggle: nothing happens |
| Use proper mouse cursors | One rule for every component: pointing hand over something that can be pressed (and for as long as it is held, wherever the pointer goes), "not allowed" over something disabled, the text cursor over the whole of a text field | Tests read the cursor back |
| A better font for buttons; Inter looks messy there | The sidebar is Inter Semibold at 13 px. Two things done. **(1) Buttons now have a font of their own** — typeface and weight chosen apart from the rest of the text — and the Typography page has a "Buttons" row to switch both live, with real buttons to look at. It also has two switches for how letters are fitted to the pixel grid (hinting, and quarter-pixel positioning, which egui itself describes as making text softer). **(2) Nothing is changed by default yet** — you choose by looking. My own read from enlarged screenshots is that Medium is calmer than Semibold at these sizes; the pixel-grid switches made little visible difference | Screenshots of each variant |
| — | **A mistake of mine, found while doing this:** the "UI font" switch on the Typography page has never switched anything. egui ignores a request to register a font whose name it already knows, and every candidate was already registered for the side-by-side samples. **Your choice of Inter was made from those samples, which were always real**, so it stands — but if you used the switch and saw no difference, that is why. Fixed, with a test that switches after a frame has been drawn (docs/13 L-0013) | Test |
| Icon font: yes, download | Phosphor Regular, Bold and Fill (1.43 MB) are in the app's cache folder under `icon-candidates/` — not in the repository or the app. New **Icons** page in the gallery: 23 media icons in Lucide and in each Phosphor weight at 16, 20 and 24 px, and both sets beside Inter text the way buttons and list rows pair them, including a selected (filled) state | Seen in a screenshot |

**Fifth round, 2026-11-24.**

| Your feedback | What changed | Checked how |
| --- | --- | --- |
| Inter for text, Segoe UI for buttons, Lucide for icons | **Buttons are now Segoe UI Semibold**, everything else Inter. Segoe UI is Windows' own font and may not be shipped inside the app, so it is read from this PC's font folder when the app starts; where it is missing, buttons fall back to Inter. **Lucide stays**; Phosphor is not adopted (the Icons page stays in the gallery, and says so). Which *weight* of Segoe UI is my assumption — Semibold, what the page showed unless you changed it. Say if you chose another | Screenshots |
| Toggles a bit flatter; the handle can go over the edge a bit | Track 54 × 26 (was 50 × 30) with a capsule knob 32 × 20 (was a 24-point circle). Held, the lens is larger than the track (× 1.45) and overhangs its edges. A knob dragged past an end follows a little way — at most 4 points — and then holds | Screenshot of rest and pressed; a test for the overshoot. I have no Apple footage of the switch, so this is from memory of its shape, not measured as the slider and segmented control were |
| Missing a dropdown, select, checkbox and other common elements | Six new components, each in the gallery with its states: **Checkbox**, **Radio button**, **Select** (pick one from a drop-down — Apple's pop-up button), **Menu** (a button that drops down actions — Apple's pull-down button), **Progress** (bar and spinner), **Badge** (4K, HDR, New). Select and Menu share one floating list on frosted glass: it opens below its button (above when there is no room), closes on a choice, a press elsewhere, Escape or Tab, and works from the keyboard | Tests play the pointer and the keyboard at each. Seen in screenshots, including an open list. **None tried with a real mouse** |
| The screenshot: a button that does not fit on screen | Two faults. **(1)** A glass control hanging partly off the edge of the window was drawn in the wrong place: egui hands over only the part that is on screen, and the shader took that part for the whole control and centred the glass in it. It now draws the glass where the control really is. **(2)** A wrapping row could run off the visible page instead of wrapping, when something else on the page had stretched it wider than the window. Wrapping rows now stop at what can be seen | A test for each; a screenshot of a narrow window with the Stress buttons wrapping and a glass panel cut cleanly by the window edge (docs/13 L-0014) |

Still missing from the list of common elements (Appendix D.1), not built in this round: tooltip, sheet and alert (dialogs), popover, search field, sidebar, toolbar, list rows. A menu's rows cannot yet have icons, separators, or be disabled one by one.

**Sixth round, 2026-11-24.**

| Your feedback | What changed | Checked how |
| --- | --- | --- |
| Segmented control: the background should follow the glass setting | The track is now the app's standard glass (it was a plain fill, as Apple's is). The lens stays clear | Screenshot |
| …it should not switch before you let go | Holding the control and moving over the options now changes nothing: the lens shows where the choice would land, and the choice is made on release. A plain click still chooses at once (it is a press and a release) | A test holds, drags and releases |
| …an option with an icon and its word below, like Apple | `Segmented::icons(&[…])` — one icon per option, drawn above the word; the control is 54 points tall for it | Screenshot; a test for the height and for a wrong number of icons |
| Buttons regular weight by default | Control labels are Segoe UI Regular (were Semibold) | Screenshots |
| Select and menu pop-outs should follow the glass setting too | They did use frosted glass whatever the setting. Every floating panel — list, popover, tooltip, dialog — is now the standard glass. **One thing I added that you did not ask for:** a clear panel darkens what is behind it (60% at fully clear, fading to nothing at frosted), because text on clear glass over other text is not readable. Say if you want it gone | Screenshots at clear and at frosted |
| Research menus on Liquid Glass | Done — Appendix G. Applied now: a list **grows out of its button**; a select's list **opens over its button with the current choice in place**, as a macOS pop-up button does; the highlighted row is **accent-coloured**; **typing a letter** jumps to a row; a deeper shadow. Not applied: Apple's menus are frosted (regular) glass and never clear — yours follow the setting, as you asked | Tests for each; screenshots |
| Yes — tooltip, dialog, popover, search field | Four more components: **Tooltip** (shows after the pointer rests 0.6 s; never takes the pointer), **Popover** (a small panel of controls from a button), **Dialog** (alert and sheet: dims and blocks the page, keyboard stays inside, Escape cancels, the button that goes ahead at the right), **Search field** (capsule, magnifying glass, a clear button, Escape clears) | Tests play the pointer and keyboard at each; a screenshot of an open alert. **None tried with a real mouse** |

Seventeen components now. Still missing from Appendix D.1: sidebar, toolbar, list rows, scroll edge fade. A menu's rows cannot yet have icons, separators, shortcuts, sub-menus, or be disabled or destructive one by one — Appendix G says how Apple lays those out.

**Seventh round, 2026-11-24.**

| Your feedback | What changed | Checked how |
| --- | --- | --- |
| The pop-outs and the dialog feel unstyled next to the other components | They were clear glass with a heavy black wash over it, which read as a flat dark box. Floating panels now have their own glass (`Glass::Panel`): it still follows the glass setting, but starts half-way frosted, so the page behind is blurred and tinted through it and its edges catch light — and the black wash is cut from 60% to 22%. The dialog has a rounder panel, more room, and its buttons are glass capsules side by side across its width (they were bare words pushed to the right) | Screenshots of a menu, a select and an alert at the clear setting and at frosted |
| The select jumps to the chosen option before it is gone | Found it: the list was placed again on every frame, around the *current* choice. Choosing another option changed the current choice, so the list re-placed itself while it was still closing. A list is now placed once, when it opens, and keeps that place until it has gone | A test opens a select, chooses another option and checks the list has not moved, during and after |
| Scrolling a select out of the screen makes it stick to the top | Same cause, other symptom: placed afresh each frame, it was pushed back inside the window. The list now keeps its place *relative to its button*, so it scrolls with the page, and closes once its button is out of sight. The popover does the same | The same test scrolls the page a little (the list follows) and then far (the list closes) |
| Yes — richer menu rows | A row can have an **icon** before its words and a **keyboard shortcut** after them, be **switched off** (dimmed, skipped by the pointer and the keyboard), be **destructive** (red; a red highlight), and rows are grouped by **separators** — the layout of a macOS menu row (Appendix G). `Menu::with_items(label, &[MenuItem…])`; plain lists of words still work. The shortcut is only shown: making the keys do something is the screen's job | Tests for stepping over separators and switched-off rows; a screenshot |

Not built: sub-menus, section headers, a row with a check mark inside a menu of actions.

**Eighth round, 2026-11-24.**

| Your feedback | What changed | Checked how |
| --- | --- | --- |
| The animations look so slow; it needs to feel snappier | Lists, popovers and dialogs opened and closed on Apple's `.snappy` spring, which takes half a second and has a long tail. They now arrive on a new, faster spring (`pop`: 0.26 s) and **leave in 0.15 s** — something dismissed should be gone at once. One function decides this for everything that floats, so they all move alike. A dialog also fades in and settles from 94% of its size instead of appearing at once | A test: three-quarters arrived after a tenth of a second, gone a fifth of a second after being dismissed. **Not judged by eye in motion** — I can only take stills |
| Closing a dialog shows a frame with all its buttons empty | Found it: a closing dialog fades its content, which faded the buttons' labels — but their glass bodies are drawn by the GPU directly and did not know. Glass now fades with whatever it is drawn in. The slow close made the empty frame last long enough to see | A test: a button in a faded-out container draws no glass |
| Yes — sidebar, toolbar, list rows | **List row** (icon, title, optional second line; a value, a chevron or a control at its end), **Sidebar** (a glass panel of headed groups of places, one current), **Toolbar** (a glass capsule as wide as its controls). Icon buttons gained a **plain** kind with no glass body, for sitting on a toolbar or a panel — Apple's rule is no glass on glass | Tests play the pointer at each; screenshots |

Twenty components now.

**Clean-up and performance before the merge, 2026-11-24.** You asked for the code and comments to be cleaned up and performance made "perfect". What I can report is what was measured; "perfect" is not something a measurement can show.

*Performance.* Optimized dev-tools build, the gallery's Stress section on its moving backdrop (about 65 glass controls on screen, the whole gallery page laid out every frame), 10 seconds of continuous frames at 144 Hz, RTX 3080, three runs each:

| | Before | After |
| --- | --- | --- |
| UI-thread time per frame | 3.5 ms | 3.0 ms (2.5–3.4) |
| Frames that missed their slot | 1–4 of 1,440 | 1–4 of 1,440 |
| Frame gap, 95th percentile | 7.8–8.0 ms | 7.7–7.8 ms |
| At rest | no frames drawn | no frames drawn |

What changed:

- **Glass, per control:** its 32 numbers were uploaded to the GPU one by one, each found by comparing names; they now go up in one call. Pixels outside the glass shape — most of a small control's area — no longer run the shader. Three GPU objects per control that were created for a feature never switched on are gone.
- **A leak closed:** every glass control ever drawn kept a GPU texture for as long as the app ran. Textures not drawn for ten seconds are now given back.
- **Controls out of sight** skip their interaction bookkeeping.
- **The measuring build was wrong in one way, and is fixed.** With debug assertions on, the renderer asks the graphics driver for errors after every draw, which makes the driver stop and catch up each time; a release build does not do that. The `perf` profile now builds the renderer as a release build does (docs/13 L-0015).

Not improved, and not caused by this branch: **while the window is being resized, about one frame in five takes two refresh intervals.** It is the same before and after these changes and only shows once the renderer is built as in release. It needs its own look.

Not done: neighbouring glass controls still each copy what is behind them. Sharing one copy between them cannot be done safely — the app cannot know what else was drawn in between — so that idea is dropped, not postponed.

*Code.*

- Unused code is now an error in dev builds (it was silenced for the whole foundation). What had no caller was deleted; the few things kept ahead of their first use each say why.
- The Icons comparison page is removed — Phosphor was turned down. Its font files are still in the app's cache folder (`icon-candidates/`) and can be deleted.
- The floating-list module and the gallery's specimen file, the two largest new files, are split into smaller ones.
- Comments and gallery text that no longer matched the code are corrected.

Still large, left as they are: `widgets/glass.rs` (1,200 lines, a quarter of it shader; step 5 moves it), `ui/material.rs`, `ui/motion/driver.rs`, `ui/fonts.rs`, `ui/state.rs` (600–760 lines each, a third or more of each being tests).

**Tab bar that opens into a sidebar, 2026-11-24.** You asked for "the iPadOS top bar, that morphs into a side menu".

*What Apple publishes* (Human Interface Guidelines, "Tab bars" and "Sidebars"; SwiftUI's sidebar-adaptable tab view): on iPad the tab bar floats near the top of the screen over the content; a button at its leading end turns it into a sidebar on the leading edge, and the same button turns it back; Apple's own words for the change are that the tab bar *morphs* into the sidebar; in a wide window a tab shows its icon and its word side by side; the sidebar can show headed groups that the bar does not. Its advice: five tabs or fewer, one word each. *What Apple does not publish*, so ours: every measurement, the capsule shape, how the current tab is marked, and where the button sits on the sidebar.

*What is built* — `TabBar` (`ui/components/tab_bar.rs`), the twenty-first component, in the gallery as "Tab bar":

| | |
| --- | --- |
| As a bar | A capsule of glass centred at the top, as wide as its tabs: the button, then each place as icon and word. A pill sits behind the current tab. The tabs are chosen from as the segmented control is (below). |
| As a sidebar | The same glass down the leading edge, 240 wide: the button in its top corner, then the places as rows under their headings — the rows the Sidebar component uses. |
| The change | One piece of glass throughout. Its rectangle and its corner travel between the two shapes on the `expand` spring (0.42 s). The tabs fade out over the first two fifths, the rows fade in over the last two fifths, so the two are never on screen together. Everything on the glass is placed from the glass's own corner, so it travels with it. The button is drawn once, stays in the leading top corner the whole way and never fades. |
| The page | The caller draws its page through the component, which puts it *under* the glass and gives it the area the glass leaves free: below the bar, or beside the sidebar. That area moves with the change. |
| Glass | `Glass::Panel`, like the other floating panels: it follows the glass setting but is never fully clear. Tabs, rows and the button are plain — no glass on glass. |

*Your first look, 2026-11-24: "It doesn't have the same glass drag effect that segmented control has."* It has now. The tabs are one control, built as the segmented control is: press the bar and the pill swells into a clear glass lens; keep holding and the lens follows the pointer along the bar, taking the width of whichever tab it is over (tabs are each as wide as their word, so the lens changes width as it travels); whatever is under it reads as chosen; **the choice is made by letting go**. The lens moves along the bar only, never up or down. With keyboard focus the bar is one stop: left and right arrows move the choice, Home and End go to the ends. The part both controls share — following a hold and reporting where it was let go — is now one function (`state::hold`) used by both.

*Measured* (two runs — which turned out to be lucky ones; see the performance pass below). Optimized dev-tools build, moving backdrop, the bar opening and closing without pause for 10 seconds at 144 Hz, RTX 3080: 144.0 frames a second, 1 frame late of 1,440 in each run, UI-thread time 3.0 ms a frame (the whole gallery page is laid out each frame, as in the other measurements).

*Seen and not seen.* Seen in screenshots: the bar, the sidebar, and frames caught part-way between them (`KOI_GALLERY_SIDEBAR=cycle` makes the gallery's sample open and close on its own). A test presses the button, checks there is still exactly one piece of glass and that it has the sidebar's shape, presses a row, and presses the button again. Two more tests cover the tabs: one holds the bar, drags, and checks nothing is chosen until the button is let go and that the lens stays on the bar's line; one moves the choice with the arrow keys. **Not tried with a real mouse or keyboard.** The sidebar's rows and the button are ordinary pressable controls, which take focus and answer Space and Enter elsewhere in the foundation, but no test checks that here.

*Not built:*

- A search tab pinned at the bar's trailing end (Apple has one).
- Places that appear only in the sidebar: the bar shows every place, headings left out.
- Anything for a bar wider than its window — it is held inside the window and its last tabs are cut off. With five one-word tabs that takes a window narrower than about 510 points.
- Letting the user rearrange or hide tabs; the bottom tab bar Apple uses in a narrow window.
- A page that runs under the sidebar. The page is moved aside; a screen that wants artwork under the glass can draw it over the whole area itself.

**Independent performance pass, 2026-11-25.** You asked for one last, independent pass. A separate reviewer, given the code and not my conclusions, read everything that runs each frame; separately I measured. Both arrived at the same first finding.

*The finding that mattered.* A piece of glass keeps a texture the size of the area it draws into. Whenever that size changed, the old texture was thrown away, a new one made, and a buffer of zeros as large as the texture uploaded to it. Glass that changes size a little is rounded to 16-point steps, so that was rare — but the tab bar opening into a sidebar crosses dozens of steps in 0.4 seconds, and a list growing out of its button does the same. On a quiet machine, with the bar opening and closing non-stop, five runs of 1,440 frames missed 26, 4, 3, 49 and 3 frames: fine most of the time, and badly off in two runs of five. (The 1-in-1,440 I reported for the tab bar the day before was two lucky runs.)

*What changed:*

| | |
| --- | --- |
| Glass that changes size | Keeps its texture; the capture itself gives it its new storage (`glCopyTexImage2D`), so nothing is allocated or uploaded from the app. |
| Glass that changes size a lot | Can be given room for the largest size it will reach, for the length of the change (`Liquid::room`). The tab bar does. |
| The glass shader | Reads the backdrop once where it read it three times for an effect that is switched off (colour dispersion), and skips a fourth read when there is no bleed. Same picture. |
| Text | Laid out once whatever colour it is drawn in. A fading label used to be laid out again on every frame of the fade. Font names are shared instead of made anew for every label. |
| Animations | An animation's stored state is written only when it changes, not on every frame. |
| Controls that settle | The list of controls with an animation still settling forgot nothing: a button that led to another screen stayed on it for good. It now drops what is no longer drawn. |

*Measured.* Old and new builds run alternately, four rounds, the tab bar opening and closing non-stop. Time the UI thread spends issuing the glass's drawing commands: **0.67 ms a frame (0.46–0.90), worst single frame 13 ms (5–21) → 0.03 ms a frame, worst 0.13 ms (0.07–0.18)**. The ranges do not overlap. That is the stall that produced the bad runs.

**Not measured: late frames after the change.** A game was started on this machine during the comparison and took a third of the graphics card; from then on both builds missed about 200 frames in 1,400, which says nothing about either (docs/13 L-0016). The rounds before it showed no difference to speak of (old: 3, 2 and 1, 12 late; new: 6, 19 and 3) — too few runs to claim anything. This needs four or five rounds on a quiet machine: build the commit before this pass and this one, and run them alternately.

*Looked at and left:*

- **Animations run on for about a fifth of a second after the eye can see no change** (they stop within a thousandth of their target; a hundredth would do for light amounts). Stopping them sooner saves frames after every hover, but it is a change to how every control settles and wants a look by eye first. Not done.
- The reviewer's other suggestion — one window-sized texture shared by all clear glass, each piece still copying its own area — might be cheaper than a texture each. It needs measuring before building. Not done.
- Checked and found fine: nothing asks for frames at rest; glass out of sight is not drawn; a press does not resize a capture.

The benchmark scripts now warn, naming the program, when something else is using the graphics card.

**Splash screen, 2026-11-25.** You asked for a splash: a working name, and a piece of fully clear Liquid Glass changing from one shape to another until the app has loaded, then covering the whole window and fading into the app — and left the details to me.

*The name:* **Aurelia**, for now. It is the moon jellyfish — a jelly that is as good as clear glass — which ties the server's name to the look. It is one constant (`splash::NAME`); the window title, the client name sent to the server and the repository are untouched. Others I considered: Vitro ("in glass"), Lumen. Medusa was ruled out — another media tool has it.

*What is built* (`crates/app/src/splash.rs`, numbers in `tokens::splash`):

| | |
| --- | --- |
| Behind | Near-black, with four large soft lights (teal, violet, rose, amber) drifting slowly round the middle, and eleven small points of light among them. Clear glass can only be seen by what it bends; smooth light alone gave it almost nothing, which is what the small points are for. |
| The glass | One piece of fully clear glass in the middle, a lens: it magnifies what is under it and bends it along its edge, with a bright rim and a soft shadow. It arrives by its lensing coming up. |
| While loading | Every 0.72 s it goes to the next shape: a circle, a rounded square, a capsule lying down, a soft blob, a capsule standing up, and round again. Its width, height and corner each travel on their own `bouncy` spring, so they do not arrive together — that, and a slight swell and settle, is what makes it read as liquid. The name sits under it. |
| When the app is ready | The glass opens (`expand`) to the window's own shape and a little beyond, so its four edges leave the window together; the name fades as the glass passes over it. Then the whole splash fades (`fade`) to the app's first screen. |
| "Ready" | A saved session restored, or none to restore, and — when signed in — the home rows loaded. The splash is never up for less than 1.5 s, so a fast start still shows it; from then it takes about 0.8 s to open and fade. |
| Reduced motion | Nothing moves: a still circle, then a cross-fade. With motion off there is no splash. |

All five shapes are the glass shader's one shape — a rounded box — at different sizes and corners. **A free-form blob is not possible without changing the shader**, and I did not: the "blob" is a rounded box with unequal sides and a large corner.

*One thing I changed after seeing it:* I first had the glass open as a circle large enough to cover the window. A lens bends light in a band half as wide as its corner, so a circle that large bent most of what it showed, left a grey haze in one corner, and its bright edge could not be drawn (the UI library cannot stroke a corner larger than 255 points). It opens as the window's shape instead.

*Seen and not seen.* Seen in screenshots: four of the five shapes, the opening part-way and nearly complete, and the fully covered frame before the fade. The app held 144 fps while it played, with a game running on the same card. Five tests: the shapes cycle; the opened glass keeps its light-bending edge off screen; it stays while the app loads and goes once it is ready; a fast start still shows it for its least time; no splash with motion off. **Not seen in motion by me, and not tried by you yet.** The timing of the changes of shape, the 1.5 s minimum and the lights' colours are first guesses.

*In a dev build:* **F4** toggles it (you asked for a key, 2026-11-25): pressed when the splash is over, it brings it back from its start and it stays, changing shape, for as long as you like; pressed again, it opens over the window and fades to the app at once. `KOI_SPLASH=off` skips it — the dev scripts set this unless told otherwise, or every screenshot and measurement would begin under it — and `KOI_SPLASH=hold` keeps it loading for ever.

**Splash screen, rebuilt from your storyboard, 2026-11-25.** After seeing the first one you said: no white outline; make it creative — the glass should become several balls that interact, as liquid glass does; it looked frosted and must be fully clear whatever the settings; it must be impressive; and it must be plain that something is loading. I drew a storyboard of eight frames, you said to build it, and this replaces the first version above (its shapes, its outline and its fade are gone).

| | |
| --- | --- |
| The drop | Lights rise in the dark and a drop of clear glass forms in the middle. |
| It divides | Three smaller beads bud off it, one after another, and circle it. The drop shrinks by what they take. |
| They meet | Each bead swings nearer and further as it circles. Near, the glass reaches across, a neck forms and the two are one; further, the neck thins and lets go. |
| One per step | Each step of loading that finishes pulls one bead back into the drop, which swells and wobbles. Under the name a thin line fills by a third, and the step under way is named in words: "Starting up", "Signing in", "Loading your library", "Ready". |
| It opens | With the last bead in, the drop opens over the whole window — and what is seen through it is **the app**, already there, while the dark is still all around the drop. Its edge bends the app as it sweeps outward. |
| It thins | Covering the window, the glass thins to nothing and the splash is gone. There is no fade. |

*Your first look at it: "small circles seem to have a visible center, also it's just moving circles now, not morphing/turning; shapes make it more complex. It's getting better tho!"* Both changed the same day:

- **The mark in the middle of a small drop** was the bending not having faded out before the centre was reached: the band along the edge that bends light was wider than a small drop is, and at the exact centre "which way is inward" turns right round. The band is now never wider than the drop is thick, so the bending is gone before the middle, and a small drop bends light less far.
- **Every drop is now a shape that morphs and turns.** Each goes from circle to rounded square to capsule to pebble to a capsule on end and round again, every 0.66 s and each in its own time, with its width, height and corner on separate bouncy springs; it turns about a quarter-turn with each change, over a slow steady turn, alternate drops the other way. They still bridge and merge, so the joined forms are no longer circles stuck together. To open over the window the drop goes back to a circle.

*The glass* is a new, small shader beside the main one (`widgets/glass/drops.rs`): the smooth joining of up to eight drops — each a rounded box, turned its own way, so a circle, a capsule and a rounded square are all the same thing to it — which is what lets them bridge and pinch off. It is fully clear whatever the glass setting — no tint, no frost, no lift — and has **no outline**. Its edge is seen by what it does to the light: a band along the rim bends what is behind it inward, the colours part a little there, the very edge is a shade darker, there is one small glint toward the light and a brighter crescent on the side away from it.

*The steps are real, and there are three.* The app says how many are done; the splash shows them one at a time, a third of a second apart, so each bead is seen going in even when everything was ready at once. That pacing is the splash's least length: about 2.0 s to the opening, 2.8 s in all on a fast start. **The line moves in three steps, not smoothly** — the app has no finer measure of its start-up, and a smooth bar would be invented.

*Seen and not seen.* Photographed in slow motion, thirty frames across the whole of it (`KOI_MOTION_SPEED=0.17`): the drop forming, the three beads leaving, necks between beads and drop, each step's label, the gathered drop, the app showing through the opening drop, and the app alone. Seven tests: the drop gives up what its beads take, and each bead's swing takes it both within reach and out of it; opened, its bending edge is off screen; it stays while the app loads and goes when it is ready; steps are shown one at a time however fast the app is; F4 brings it back to stay and sends it away; reduced motion is a still drop and a fade, with no opening; none with motion off. **Not seen in motion by me, and the timing is a first guess.** Not measured for frame pace: while it opens it copies the whole window twice a frame.

*Sizes and timings* are in `tokens::splash`; the steps' names in `splash::STEPS`.

**Splash screen: the loading part redone after Google's loading indicator, 2026-11-25.** Two more looks from you. First: the drop in the middle should turn smoothly and a bit faster, five circles should fly out, and those must not spin. Then, before I had shown you that: "It's too slow and I feel like it can be better, sort of like the Google 'busy' animation — do research online for good ideas. I just don't love it. I do love the zoom effect at the end tho."

*What I looked up.* I took "the Google busy animation" to be the loading indicator of Material 3 Expressive (2025) — say so if you meant another. It is **one** shape that turns constantly and snaps between seven very different outlines: a soft burst, a nine-sided cookie, a pentagon, a pill, a sun, a four-sided cookie and an oval ([Android reference](https://developer.android.com/reference/kotlin/androidx/compose/material3/LoadingIndicatorDefaults)). Ports that say they match Google's timing change outline about every 0.65 s and turn once in about 4.7 s ([loading_indicator_m3e](https://pub.dev/documentation/loading_indicator_m3e/latest/)); Google describes it as for waits under five seconds and "meant to capture attention" ([9to5Google](https://9to5google.com/2025/05/16/material-3-expressive-loading-indicator/)). What I took from it: one bold thing instead of several small ones; a steady beat; outlines that differ a lot from each other; a quick, springy change. My two versions had the opposite of each — several beads, slow circling, shapes that were all rounded boxes.

*What is built now* (it replaces the beads that circled):

| | |
| --- | --- |
| The drop | One drop of clear glass, larger than before, turning steadily at 2.4 radians a second — a full turn in about 2.6 s, no jumps. |
| Its outlines | Every half second it snaps to the next of Google's seven, in Google's order, on the `wobble` spring: quickly, past the mark and back. The waved ones — burst, cookies, sun — bend light along every wave, which is where clear glass shows best. |
| Each step that finishes | Five droplets are flung out of the drop, all round it, and fall straight back within half a second, bridging as they leave and as they land. They are circles, drawn out along their way while in flight; they do not spin. The drop is a little larger for each step, and wobbles. |
| A slow step | The same burst every 1.5 s, so a long wait is not a still one. |
| The line and the words | As before: a third per step, and the step named. |
| The ending | Unchanged — the part you love: the drop opens over the window with the app seen through it, and the glass thins to nothing. |
| Length | About 2.2 s on a fast start (it was 2.8 s): the first step is shown at 0.55 s and the others a third of a second apart. |

*In the shader* a drop's edge can now carry two sets of waves, each a count and a depth. Going from nine waves to five is nine fading while five grow, so the change never passes through eight, seven and six.

*Seen and not seen.* Photographed frame by frame in slow motion: a whole fast start — the burst, the cookie and the pentagon, three bursts of droplets, the opening and the app — and, with the splash held, all seven outlines and a burst from the sun and from the soft burst. Only three of the seven outlines fit in a fast start. Not seen in motion by me. Tests: 157, among them that every outline keeps a body of glass thicker than the band that bends light.

**Splash screen: your next look, 2026-11-25.** "A little too fast now; maybe make them go out, spin other way until they're in the same pos of another thing and go back in, like counter clockwise; also I don't like the long shape — only symmetrical shapes! Maybe add some mouse interaction?"

| | |
| --- | --- |
| Pace | The drop keeps an outline for 0.66 s (was 0.5) and turns once in about 3.5 s (was 2.6). A fast start is about 2.9 s in all (was 2.2). |
| Outlines | Only ones that are the same from every side. The pill and the oval are gone; in their place a six-sided cookie and a rounded triangle. The other five are still Google's, in its order. |
| Droplets | No longer flung out and straight back. Five leave the drop, all round it; then each travels one place round the drop **the other way from the drop's turning**, to where its neighbour was; then they go back in. That round repeats every 1.9 s for as long as the app loads, and each round leaves them one place further on. They are drawn out along whichever way they are going, and do not spin. They no longer wait for a loading step: the line and the words show the steps, and the drop still grows with each. |
| The pointer | It is a droplet of glass too: it follows the pointer a little behind, as liquid would, and whatever glass it comes near reaches for it and joins it. Pressing anywhere makes the drop swell and wobble. With the pointer over the window the glass is drawn across the whole window, since its droplet may be anywhere. |

*Seen and not seen.* Photographed in slow motion: the droplets leaving, part-way round and stretched along their path, landed, and going back in; the pentagon; the opening. The pointer's droplet appeared in those frames because the cursor happened to be over the window; **I cannot move a real pointer over the window myself, so how it follows and merges is untried by me**, and pressing is untested beyond the code. Tests: 159, with two new ones — the round goes out, one place on, and back, and a place further each time; and with the pointer over it the glass takes the whole window.

**Splash screen: a slider for its pace, 2026-11-25.** "It's a bit too slow again — give me a slider to set speed so I can set a speed I like." A held splash (F4 in a dev build, or `KOI_SPLASH=hold`) now has a slider in its bottom-left corner, from 0.4× to 2.5×, with the number it is at. It changes the pace of the whole splash at once — the turning, the outlines, the droplets' round, the opening — by running the animation clock at that speed while the splash is up, and puts the app's own speed back when the splash is gone. The setting stays while the app runs (F4 away and back keeps it) and is not saved: **tell me the number you settle on and I will make it the splash's speed** (`tokens::splash::SPEED`, now 1.0). Seen in a screenshot; the slider itself is the foundation's, but I have not dragged it on the splash.

**Splash screen: two paces and two sliders, 2026-11-25.** "Make all circles the same size, make the outer circle slower than the inner spinner and morphing, and give me 2 controls."

- **The droplets are all one size** (they used to get smaller round the ring), and the pointer's droplet is that size too.
- **The splash has two paces instead of one.** The drop in the middle — its turning and its changes of outline — and the droplets' round about it. They start at 1.25× and 0.7×, so the droplets go slower than the drop. The droplets now travel their one place at an even, eased pace that follows their slider; before, that hop took the same half second whatever the speed.
- **Two sliders** on a held splash, bottom-left, 0.2× to 3×, each with its number: "Drop: turning and outlines" and "Droplets: their round". Moving one changes how fast things go from there on without making them jump. The one slider for the whole splash is gone, and with it the splash running the app's animation clock at its own speed — the opening, the steps and the springs are at their written timings again.
- **Tell me the two numbers you settle on** and I will make them the defaults (`tokens::splash::DROP_SPEED` and `DROPLETS_SPEED`).

Seen in three screenshots; I have not dragged the sliders. 159 tests.

**Splash screen: outlines, your paces, a new ending, a new background, 2026-11-25.** Four messages from you in a row:

- *"Remove the complex circle with like 30 exits, it's too busy; add square and circle back."* The twelve-waved burst is gone. A plain circle and a rounded square are back. The drop now goes circle, nine-sided cookie, pentagon, rounded square, sun, four-sided cookie, six-sided cookie, rounded triangle.
- *"0.40 and 0.7."* Those are the defaults now: the drop at 0.40×, the droplets at 0.7×. The sliders on a held splash start there.
- *"Make the droplets … go around in a circle and go in quite quickly after one another — stop circling and then they go into the centre one."* The ending before the drop opens: all five are out and go round one place more (0.7 s); they stop; then they go into the drop one after another, 0.09 s apart, and the drop swells a little as each lands. Then the opening you like, unchanged. I first read "align" as lining up in a row above the drop and built that; you corrected it before I showed it, and the row is gone.
- *"Make the background more streaming-app related, it's just too random now."* The drifting coloured lights and points are gone. Behind the glass is a wall of poster cards — rows of two-by-three cards drifting slowly past, alternate rows the other way, darker towards the window's edges. **The cards are plain colours with a pale line where a title would be: no artwork is loaded this early.**

*"That finishing animation should be quicker"* — your next message. The last lap is 0.4 s (was 0.7), the droplets go in 0.055 s apart (was 0.09), the last has 0.16 s to land (was 0.3), and the pause before it all is 0.1 s (was 0.2): the ending is 0.84 s, down from 1.45 s. The opening itself is unchanged. A fast start is now about 3.4 s in all.

Seen in slow-motion stills: the wall, the drop bending the cards' edges, the droplets out round the drop at the end and merging into it, the opening. On flat cards the clear glass shows mostly where it crosses a card's edge — less than it did over the lights. 160 tests.

*Your question: could the background be real posters, cached from the server after signing in — or is that too much for a splash?* Not too much, and it would look far better than coloured cards. What it involves: after the home rows load, save a few dozen small poster images to the app's cache folder; at the next start, read them off the UI thread and fade them onto the cards as they arrive. What to know: the very first start, and any start after signing out, has no posters and shows the coloured cards; the cache has to be cleared on signing out, or one person's library would show on the next person's sign-in screen; and it touches the image loader and the cache folder, not only the splash. **Not built — it is yours to say.**

**Splash screen: real posters, a grey wall, colour through the glass, 2026-11-25.** "Yes build poster cache; make them gray by default (?) or maybe up the contrast a bit so it pops better with the liquid glass; when finishing the animation make it snap to the nearest point instead of a fixed pos so it's fast and dynamic; and inner shape a circle." And, while I was building it: "the glass is now a little too invisible, esp the smaller dots — how can we solve that?"

*The poster cache* (`crates/app/src/splash/posters.rs`):

| | |
| --- | --- |
| Saved | Once the home screen has loaded: up to 24 portrait posters from it, 240 pixels wide, into `splash-posters/` in the app's cache folder, with a list of which they are. If the list is unchanged from last time, nothing is fetched. They are fetched one after another, so they do not crowd out the art the home screen is loading. |
| Read | At the next start, on a background thread; each is decoded there and handed over, and the window takes one in per frame. The wall's cards fill with them a few frames into the splash, each fading in. |
| When there are none | The first start ever, and any start after signing out: plain grey cards. |
| Signing out | **Clears the cache** — the posters are that account's library, and would otherwise be on the next person's sign-in screen. |
| The UI thread | Never touches the disk or the network for any of this (ADR-0006); the guard that panics in a dev build if it does is in every function that reads or writes. |

On this machine the first run saved 18 posters, 1.4 MB.

*Grey, and how the glass shows up.* With real posters behind it, clear glass was all but invisible — a picture bent slightly over the same picture. So the wall is now drawn in **grey** (each poster is also kept in grey, a little harder in contrast, and held back in brightness), and **the glass shows the same wall in colour**. The drop and every droplet are the only colour in the window. It is done by drawing the wall in colour first, having the glass remember that, and drawing the grey over it. The glass's shadow is also stronger, its edge a shade darker, and the droplets a little larger (radius 20, from 17). With no posters, the cards are grey and the glass shows them warmed.

*The opening* now reads differently, and I think better: the drop opens as a growing circle of full colour over the grey, and inside it the colour gives way to the app.

*The ending.* The drop becomes a plain circle. The droplets no longer do a set lap: wherever each has got to, it snaps to the nearest place (0.22 s), and then they go in one after another. The whole ending is about 0.75 s.

*Seen and not seen.* Seen in the app with this machine's real posters: the grey wall, colour in the drop and the droplets, the opening circle of colour, the app. In slow-motion stills, not live. **Signing out and seeing the cache go is not tried** — it would have signed your account out; the function that clears is three lines and is not covered by a test either. 164 tests: among the new ones, which cards are kept (portrait, with art, each once, no more than 24), that what is saved is read back in order and a later save replaces it, that a greyed poster has no colour and more contrast, and that a poster fills its card without being squeezed.

*Cost.* While the splash is up the window is now drawn twice a frame behind the glass (the wall in colour, then in grey) and the area round the drop is copied twice. Not measured.

**Splash screen: the loader was too small, 2026-11-25.** "I like the greyscale effect a lot but now I feel like the loading is too small — how can we solve this?"

Two causes, both fixed:

- **The drop was a fixed size**, the same in a small window and a large one, so on a 1500 by 1000 window it was a fifth of the height. Everything about the loader — the drop, the droplets and how far out they go, the band that bends light, the shadow, the name, the line and the step's words — now grows and shrinks with the window's shorter side. The drop is about a third of the window's height at any size (between a quarter and two fifths; a test holds it there), up to 2.4 times its written size on very large windows and down to three quarters on very small ones.
- **The posters were larger than the drop**, so the drop showed part of one poster. There are now 4.4 rows of posters to the window's height instead of 3.3: the drop covers more than one, and the colour through it is a picture, not a patch.

After the first try at this the name and the step's words were pushed off the bottom of the window; the droplets now go out 1.8 of the drop's radius (was 1.95) and the name sits closer under them, and everything fits with room to spare at any window size. The colour fringe at the glass's edge, which grows with the glass, is a third weaker.

Seen in a 1500 by 1000 window with this machine's posters. Other window sizes are covered by the test, not looked at. 165 tests.

**Drawing cost**, optimized dev-tools build (`--profile perf`), the gallery's Stress section on screen, six seconds of continuous frames, RTX 3080, one run each:

| | Before | After |
| --- | --- | --- |
| Glass, per control | 0.056 ms | 0.041 ms (−26%) |
| Glass, per frame | 3.8 ms for 68 controls | 2.2 ms for 52 controls |
| Building the page (all sections), per frame | 1.21 ms | 1.05 ms |

Read these with care: one run each, one machine, and the page changed between the runs (a typography section was added and fewer glass controls were on screen), so the per-control figure is the comparable one. What it shows is that **drawing glass is the cost, and it is per control**: each one copies what is behind it out of the frame buffer. A screen with a handful of glass controls is far inside the 4 ms budget; sixty at once are not. The real fix is the one Apple's own containers use — neighbouring glass sharing one copy of what is behind it — and it is **not done**; it needs the shader to sample from a shared texture.

**The build you tried was the unoptimized one.** I launched the debug build, in which our own code runs several times slower; the project's own notes say to use the optimized dev-tools build for anything about how the app feels (docs/13 L-0011), and I did not. The app is now launched from the `perf` build.

## Appendix A — Task checklist

- [x] Proposal, draft ADRs, docs/15 outline, STATUS entry
- [x] Owner answers §6 (2026-11-23)
- [x] Owner's go-ahead (2026-11-23); ADR-0008 / ADR-0009 marked Accepted
- [x] egui 0.34.3 → 0.37 (commit `8cb400d`)
- [ ] Step 0 — paper cleanup
- [~] Step 1 — gallery, motion core, Surface / Button / IconButton, card-zoom A/B switch — **built**, plus TextField / Toggle / Slider / Segmented and the liquid pointer interaction; open: see §8.2
- [ ] Step 2 — tokens, fonts and the font comparison, TextField / Spinner / Notice → login
- [ ] Step 3 — Scrim / Dialog → log-out confirmation
- [ ] Step 4 — MediaCard → grid
- [ ] Step 5 — Hero / Badge → detail; `library.rs`, `motion.rs`, `widgets/` gone
- [ ] Step 6 — player chrome
- [ ] Step 7 — Menu / Dropdown / SegmentedControl / Toggle / Slider; account menu; settings dialog
- [ ] Step 8 — account switcher
- [ ] Step 9 — sweep and guards
- [ ] Owner picks: card zoom spring, Play button look, UI font

## Appendix B — Outline of the rewritten `docs/15-DESIGN-SYSTEM.md`

Short, and about what exists. Research and sourcing stay in the skill's reference files; this document states the rules and points at the code and the gallery.

1. **What this is** — the look in three sentences (posters as content, Liquid Glass controls floating over them, motion that follows Apple's defaults); where the truth lives: the code in `ui/`, seen in the gallery (F2).
2. **The ground rules** — the ten rules from §2.3 and how each is checked.
3. **Tokens** — colour, type scale (Inter), spacing steps, radii, control sizes; one table each, matching `ui/tokens.rs`.
4. **Material** — the three glass presets and when to use each; where glass applies and where it does not; labels on glass; the flat fallback.
5. **Motion** — the eight presets with parameters and sources; springs versus easing; the full / reduced / off policy and where the default comes from; how glass moves.
6. **Components** — one row per component: purpose, variants, states, the file, the gallery section.
7. **Patterns** — the card → detail → fullscreen transition; dialogs; menus opening from their button.
8. **The gallery** — how to open it, the top bar, the "not done until it is in the gallery" rule, how the harness uses it.
9. **Adding or changing a component** — the checklist an agent follows.
10. **Sourced versus ours** — one table of every number that is Apple's and every number that is this project's, so nobody rounds a guess up to a citation.

## Appendix C — Font shortlist

You asked for the font to be researched rather than assumed ("I want a good font, Inter could be it but research"). Researched 2026-11-23. The short version: **Inter is still the best candidate, but the research found that our current egui version draws every modern font without kerning** — so no font can be judged fairly until that is fixed.

### C.1 What the text renderer can and cannot do (egui / epaint 0.34.3)

Checked in the source on this machine; the first two rows I re-checked myself.

| | Finding | Consequence |
| --- | --- | --- |
| **Kerning** | epaint 0.34.3 reads only the old `kern` table (`pair_kerning_pixels` in `epaint-0.34.3/src/text/font.rs`). It has no code for `GPOS`, where modern fonts keep their kerning. | The bundled Inter files have `GPOS` and no `kern` table, so **Inter is currently drawn with no kerning at all**. The same is expected of every modern candidate below (not checked file by file). Pairs like "To", "AV", "Ty" will look loose, most visibly in a 40 px title. |
| **The fix exists upstream** | epaint **0.37.0** (already in the local cargo registry) shapes text with `harfrust`, which applies `GPOS` kerning. We are on 0.34.3. | Upgrading egui fixes kerning for any font. It is a separate piece of work: three minor versions, API changes, the pinned `glow` / `egui_glow` versions, and the harness's `egui_kittest` must match. |
| **OpenType features** | None in 0.34.3, and 0.37.0 still offers no way to switch features on. | No tabular numerals, no stylistic sets. In a font whose digits are proportional by default, numbers change width as they change — a ticking `1:11:41` jitters. Ways round it: a font with tabular digits by default, or a build of Inter with tabular digits made the default (the licence allows it, and Inter has no reserved name). |
| **Variable fonts** | Supported: a weight can be chosen per font or per run of text. The glyph cache key appears to leave out the weight, so two weights of one variable file at the same size may collide (read from the source, **not run**). | Bundle static per-weight files, or register the variable file once per weight under separate names. |
| **Hinting / antialiasing** | Hinting is on by default (vertical only for fonts without their own instructions). Antialiasing is greyscale, not sub-pixel. egui draws white-on-dark text slightly heavier. | Small text is acceptable but not ClearType-sharp; weights read a touch bolder on dark art than in a design tool. |
| **Tracking** | Letter-spacing can be set per run of text. | Apple-style tracking (slightly tight on titles, slightly open on tiny text) is possible. |
| **Optical sizes** | Nothing automatic. | A "Display" cut for large titles is a separate font we load and choose by size. |
| **System fonts** | A font can be loaded from bytes read at runtime, and Microsoft permits installed apps to draw with installed fonts (no bundling; Windows only). | Segoe UI can be offered as a "native Windows" comparison without shipping it. The file is read off the UI thread (ADR-0006). |

### C.2 The candidates

All are under the SIL Open Font License and may be bundled with their licence text, except Segoe.

| Font | Closeness to Apple's SF Pro | Notes |
| --- | --- | --- |
| **Inter 4.x**, with **Inter Display** for large sizes | The closest open match (88% on one third-party similarity ranking) | Tall x-height, made for screens, has a real Display cut like SF's Text / Display split, no reserved name. Digits are proportional by default. About 320 KB per weight as bundled. |
| **Geist** (Vercel) | Next closest (84%); its makers name SF Pro and Inter as influences | Tighter and more technical; about 126 KB per weight; no Display cut. |
| **IBM Plex Sans** | Less Apple, more character (my judgement) | Designed for UI, carries its own hinting instructions, so it should be the crispest at small sizes. Reserved name "Plex". |
| **Figtree** | Friendlier and rounder than SF (my judgement) | Small files, about 57 KB per weight. |
| **Segoe UI** (Windows system font, loaded at runtime) | Reads as Windows, not Apple (my judgement) | Properly hinted. Classic Segoe UI is the only face checked that has both an old-style `kern` table and tabular digits by default — the only one that draws *correctly* on egui 0.34.3 today. No Medium weight. |
| Looked at, not shortlisted | | Hanken Grotesk, Instrument Sans, Mona Sans, Public Sans, Onest, Albert Sans, Manrope, DM Sans — further from SF Pro or less complete; Public Sans is Latin-only and unmaintained. |

### C.3 Recommendation

**Decided (2026-11-24): Inter for text, Segoe UI Regular for the labels on buttons and other controls.** Segoe UI is read from the PC's own font folder at start-up (it is Microsoft's and cannot be bundled); without it, controls use Inter.

**Decided (2026-11-23): Inter.** You compared the candidates on the Typography page and kept Inter. Inter 4.1 Regular, Medium, Semibold and Bold are bundled (`crates/app/assets/fonts/` then, `crates/ui/assets/fonts/` now). Inter Display for large titles and a tabular-digits build are not done — say if you want them. The page stays in the gallery for comparing later.

What was recommended before the decision:

1. **Keep Inter as the front-runner, and add Inter Display** for titles of about 20 px and up. Nothing found is closer to the Apple look, and the weaknesses found are in how egui draws it, not in the font.
2. **Upgrade egui to 0.37 before judging any font** — ideally before step 1, so the gallery, the components and the harness are written once against the new version. Without it every candidate except classic Segoe UI is drawn unkerned. *This recommendation is new; it came out of the research, is not yet in the migration table, and needs your yes.*
3. **Compare four side by side** in the gallery's Type section (step 2): Inter with Inter Display · Geist · IBM Plex Sans · Segoe UI as the native-Windows control. You pick by looking.
4. **Bundle Regular, Medium, Semibold and Bold.** Today only Regular, SemiBold and Bold are in the repo; Medium is missing and Apple's hierarchy leans on it. Add Display Semibold and Bold if Inter wins.
5. **Digits:** if Inter wins, ship a build with tabular digits as the default, so times and durations do not jitter.

**Built (2026-11-23):** the gallery has a Typography page (F2 → Typography). You approved downloading the candidates; Geist, IBM Plex Sans, Figtree, Inter Medium and Inter Display are in the app's cache folder (`font-candidates/`, not in the repository or the app), Segoe UI is read from this PC, and all six can be compared side by side. A switch at the top makes any of them the UI font for the whole app, live. **The choice is still yours to make.** Segoe UI Variable is not included (one variable file; egui's handling of several weights from one file was not trusted without testing).

**What the Type section shows for each font**, at 100% scale, over dark and bright art:

- a 40 px title with kerning-sensitive pairs ("To", "AV", "Ty", "LT");
- a 13.5 px bold card title, and an 11.5 px secondary line at 60% white;
- `2h 14m · 2024` and a ticking `1:11:41`, to show digit jitter;
- 14–16 px button labels on glass;
- tracking on and off (about −0.02 em on titles, 0 to +0.01 em below 12 px — a starting point, tuned by eye).

**Not verified:** whether the candidates other than Inter also lack a `kern` table (expected; no font files were downloaded); the variable-font cache collision (read, not run); Inter 4.1's static file sizes; Manrope's licence; whether egui 0.37 changes anything else that affects us — the upgrade has not been tried. The similarity percentages are one website's own metric, not a standard.

## Appendix D — Liquid Glass components and pointer interaction (research)

Researched 2026-11-23 from Apple's Human Interface Guidelines, the SwiftUI / UIKit / AppKit reference, and WWDC25 sessions 219 ("Meet Liquid Glass"), 356, 323, 310 and 284 — fetched, not recalled. Apple's text is paraphrased. Third-party numbers are labelled as such.

### D.1 A good default component set

Apple's catalogue has about seventy components in eight groups. For a desktop media app in this style, in priority order:

| # | Apple's name | Variants | Glass? | When to use it rather than its neighbour | Built |
| --- | --- | --- | --- | --- | --- |
| 1 | Button | glass, prominent glass, bordered, plain; sizes; roles (cancel, destructive, close, confirm) | only floating or in bars | Glass over artwork or video; a plain fill inside a form or on glass | ✅ |
| 2 | Toolbar | grouped items, one prominent action | yes | Window-level commands | ✅ (`Toolbar`) |
| 3 | Sidebar | up to two levels | yes (regular) | Many sections; a tab bar when few | ✅ (`Sidebar`, one level) |
| 3a | Tab bar | at the top; opens into a sidebar and back | yes | A few top-level places, one word each; Apple says to try it before a sidebar | ✅ (`TabBar`) |
| 4 | Search field | in a toolbar, or inline | toolbar yes, inline no | Global search versus filtering in place | ✅ (`SearchField`) |
| 5 | Collection | grid, shelf | no | Poster browsing | (layout helper only) |
| 6 | Poster lockup | poster, card, monogram | no — a focus highlight | One focusable media unit | |
| 7 | Text field / secure field | bordered, plain | **no (Apple)** | Short input | ✅ (liquid — ours) |
| 8 | Slider | plain, with ticks | knob, while dragged | Scrubber, volume | ✅ |
| 9 | Toggle | switch, checkbox | knob, while held | Switch for a setting that takes effect at once; checkbox in dense lists | ✅ (switch, checkbox, radio) |
| 10 | Menu / context menu | with icons | yes | A context menu's items must also be reachable elsewhere | |
| 11 | Pop-up button | — | its menu | Pick one exclusive option (audio track, sort order) | ✅ (`Select`) |
| 12 | Pull-down button | — | its menu | Three or more actions that belong to the button ("More") | ✅ (`Menu`) |
| 13 | Segmented control | 2–7 segments | selection, while interacting | Switch between closely related views — not top-level navigation | ✅ |
| 14 | Sheet | modal | yes, with dimming | A scoped task: add a server, settings | ✅ (`Dialog`, with content) |
| 15 | Alert | 1–3 buttons | yes | Rare, critical, irreversible | ✅ (`Dialog`) |
| 16 | Popover | — | yes | A small transient panel; never for a warning | ✅ (`Popover`) |
| 17 | Progress indicator | bar, spinner | no | Known versus unknown duration | ✅ (`Progress`) |
| 18 | List / table | grouped form | no | Settings, episode lists | ✅ (`ListRow`; no table) |
| 19 | Scroll view with edge fade | soft, hard | — | Under any floating bar | |
| 20 | Player transport controls | — | clear glass, with dimming | Over video only | |
| — | Surface (ours) | regular, clear, control | yes | The glass the others are made from | ✅ |

Safe to leave out: column and outline views, token fields, combo boxes, colour and image wells, path controls, panels, action sheets (use a menu or an alert), steppers, gauges, charts, and all the "system experiences".

### D.2 Apple's rules for where glass goes

- **No glass in the content layer.** Lists, tables, posters and backgrounds are not glass. The one exception is the knob of a slider or toggle, and only while it is being used.
- **Never glass on glass.** What sits on glass uses fills, transparency and vibrancy.
- **Apply glass to the control, not its inner parts**, and use custom glass sparingly.
- **Regular** is the default variant: adaptive, any size, right for surfaces with text (alerts, sidebars, popovers). **Clear** is for media-rich content only, with bold bright content on top, and a dimming layer behind it — the HIG gives a dark layer at 35% opacity over bright content, none over dark content. Never mix the two in one place.
- **Tint** only a primary action or a status; colour the background, not the label; do not tint several controls.
- **Shapes** are concentric: a capsule (radius half the height), a fixed radius, or the parent's radius minus the padding. On the Mac, small and medium controls stay rounded rectangles and large ones become capsules. Apple gives no absolute radii.
- **Hit targets:** 28 points by default and 20 at minimum on the Mac; 44 and 28 on touch. Apple publishes no Mac control *heights*.
- **Text fields:** nothing in Apple's material says they are glass. The text-field guideline has not changed since 2023; the only glass text input is a search field in a bar.

### D.3 How Liquid Glass answers a pointer and its neighbours

**What Apple documents** (behaviour only — it publishes no numbers for any of this):

- Interactive glass reacts to touch *and pointer*; a pressed control scales, bounces and shimmers.
- On contact it flexes and lights up at once, with a gel-like give that follows the interaction (session 219, 3:38).
- The light starts under the contact point, spreads through the element, **and carries onto nearby glass** (219, 12:05).
- Slider thumbs, toggle knobs and the selected segment turn into glass while they are being used; a slider thumb keeps its momentum and stretches (219 4:10, 323 1:09, 284 17:43).
- Nearby glass shapes in one container blend into each other as they get close, like droplets, and separate again; glass cannot sample other glass, which is why they share a container.
- With a pointer (iPadOS): a highlight materialises under bar buttons and segments; free-standing glass controls lift — scale up slightly, gain a shadow and a soft specular highlight that marks where the pointer is.
- Glass answers a pointer more quietly than a finger (HIG, Motion).
- Reduce Motion lowers the effects and switches off the elastic behaviour; Reduce Transparency makes the glass frostier.

**What we implement**, in the order of the research's priorities. The amounts are in `ui/tokens.rs` (`liquid`), all ours, started from third-party measurements of the touch versions and roughly halved for a mouse:

| # | You do | The glass does | Amount | Basis | Reduced / Off | Built |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | Press and hold | **Stays pressed for as long as the button is held, wherever the pointer goes** *(fixed 2026-11-23 — it used to let go as soon as the pointer moved)*. Lights up from the pointer; the pool of light follows the pointer and spreads through the control while held | even lift +0.07; pool 0.15, radius 1.5× the short side growing to 2.5× | Apple behaviour; numbers from an Android reimplementation | stays, as a fade | ✅ |
| 2 | Press / release | Grows slightly, then springs back | +3 points on the long side, `press` spring | Apple: "scales and bounces"; iOS measures about 17 points, far too much for a mouse | no growth | ✅ |
| 3 | Hover | **Only the light changes — nothing moves.** The border nearest the pointer lights up, the lensing deepens, the reflection swings toward the pointer *(changed 2026-11-23: a first version also lifted the control and laid a pool of light on its face; you found that unstable)* | rim light 0.22; lensing +22% | Apple: glass changes how it bends and reflects light; numbers ours | unchanged | ✅ |
| 4 | Come near without touching | The edge nearest the pointer lights *(changed 2026-11-23: it no longer leans toward the pointer)* | reach 56 points | Ours | unchanged | ✅ |
| 5 | Press a knob | A slider's thumb, a toggle's knob and a segmented control's pill are solid at rest and swell into a clear glass lens with a bright edge while held | thumb ×1.4, pill ×1.22 (measured from Apple's videos), toggle knob ×1.25 | Apple behaviour, and Apple's own videos for the sizes | no growth; a cross-fade to glass | ✅ |
| 6 | Drag a slider fast | The lens stretches along its travel; when the drag stops it swings past round — taller than wide — before settling | up to 22% at 900 points/s, on the `wobble` spring | Apple's video; numbers ours | no stretch | ✅ |
| 7 | Press and drag off a control | It leans and stretches after the pointer. Pressing *inside* a control grows it in place and never shifts it | lean up to 4 points, stretch up to 6% | Third-party | none | ✅ |
| 8 | Press near other glass | The light reaches the neighbours | within 72 points, up to 60% of the pressed control's light, one frame late | Apple behaviour (219, 12:11); method ours | stays, as a fade | ✅ |
| 9 | Appear / disappear | Lensing comes up; it does not fade | `bouncy` | Apple (219, 2:55) | plain cross-fade | ✅ |
| 10 | Two glass shapes close together | They merge into one shape | — | Apple behaviour; needs a multi-shape shader | — | ❌ |
| 11 | Press and drag a segmented control | The pill becomes a glass lens that follows the pointer along the track; labels under it read as selected; on release it settles on the nearest segment | follows on the `press` spring, settles on `snappy` | Apple's video | follows without growing | ✅ — except that the lens does not bend the neighbouring labels at its edges as Apple's does |

**Not verified:** every number above (Apple publishes none); whether Apple's interactive glass reacts to hover alone on the Mac; how far and how strongly its light spreads to neighbours; the third-party claims of having measured iOS. The iPadOS pointer "magnetism" (the pointer snapping to controls) is reported gone in iPadOS 26 by a third party only, and is not implemented.

## Appendix E — Apple's slider (reference)

Researched 2026-11-23. Sizes are measured from Apple's guideline illustrations — Apple publishes no slider dimensions.

- **Thumb:** a capsule ("a narrow lozenge" on the Mac), about 24 × 20 points on a 6-point track in the Mac illustration; third-party recreations of the iPhone one use about 38 × 24. **Solid white at rest; it turns to clear glass only while held** (WWDC25 sessions 323, 219, 284), grows, and keeps its momentum and stretches when moved.
- **Track:** 6 points tall with capsule ends; a plain fill, not glass. The part from the minimum to the thumb is filled with the accent colour.
- **Steps:** tick marks appear when a slider has a step. In the Mac illustration they are round dots 2 points wide, centred 5 points below the track, both ends included; Apple's examples use five and nine. A slider can be limited to tick values, in which case the thumb settles on the nearest one.
- **Neutral value:** the fill can start from a point other than the minimum (Apple's example: playback speed anchored at 1×). Not built.
- **Guidance:** label the ends, show the value on hover, do not use a slider for audio volume on iPhone.
- **From Apple's adoption-guide video** (you supplied it on 2026-11-23; read frame by frame): at rest the thumb is a solid light capsule about 5 track-heights wide and 3.4 tall. Pressed, it swells to about 1.4× and turns into a clear lens with a thin bright edge; the fill is visible through it up to its centre. Moving fast it is wider and flatter; when it stops it is for a moment taller than wide.
- **What ours does:** the same — a solid thumb (32 × 21 points) that swells into a lens when pressed. *An earlier version made the thumb glass at rest; the video shows it solid, so that was changed back.* It differs in snapping to steps while being dragged rather than on release, and it has no shadow under the lens.
- **Not verified:** what tick marks look like on iPhone; whether the Mac thumb turns to glass while dragged; any shadow or haptic values.

## Appendix F — Icon font (research, 2026-11-23)

Nothing was downloaded. "Verified" means read at the source; "my judgement" means it is not a fact.

**Why change at all.** Measured from the bundled Inter files, Inter's stems are 0.088 em (Regular), 0.107 (Medium), 0.127 (Semibold), 0.147 (Bold). Lucide — today's icon font — has one stroke, 2 units on a 24 grid. At 20 px next to 13 px text that is 1.67 px against Inter Regular's 1.14 px: the icons are about 46% heavier than the text beside them (arithmetic on verified numbers). Apple's guidance is to match an icon's weight to the text next to it, and to use a filled variant to show selection. Lucide has one weight and no fills (verified: no fill glyphs in the font).

| Set | Licence | Icons | Weights and fills | Shipped as | Size |
| --- | --- | --- | --- | --- | --- |
| **Phosphor** | MIT | 1,512 | Thin, light, regular, bold; **a fill for every icon**; the same codepoint in every weight (verified) | One TTF per weight | 449–568 KB each |
| **Material Symbols Rounded** | Apache-2.0 | 4,304 | Continuous weight 100–700 and a fill axis | One variable TTF | 15.2 MB — needs cutting down to the icons used |
| **Tabler** | MIT | 5,491 | Strokes 1, 1.5 and 2; only 1,054 filled, on other codepoints | TTFs | 1.96 MB per stroke |
| Lucide (today) | ISC | 2,434 | One stroke (2 px), no fills | One TTF | 0.83 MB |

Looked at and set aside: Remix (own licence since 2026), MingCute (WOFF2 only), Fluent System (reads as Windows 11), Bootstrap (no TTF), Iconoir, Ionicons, Heroicons, Feather, Carbon, Solar, Hugeicons (no font, or too few icons). **Framework7 / Cupertino icons** look closest to Apple's and are avoided on purpose: their glyph names mirror SF Symbols, so where the drawings come from is a legal risk (my judgement).

**Recommendation: Phosphor — Regular, Bold and Fill** (about 1.43 MB against 0.83 MB today).

- Regular (1.25 px at 20 px) matches Inter Regular; Bold suits semibold and bold labels (about 14% heavy against Semibold); Fill gives every icon a selected state.
- One constant per icon stays valid in every weight — the weight is a choice of font family, like the text weights.
- Material Symbols is mechanically the closest thing to SF Symbols and has the most icons, but it needs a subsetting step in the build and it looks like Google's (my judgement).
- Gaps in Phosphor for a media app: no 10/15/30-second skip glyphs (draw digits over its circular arrows), no HDR or Dolby badges (text pills), no `server` (it has `hard-drives`). It has 4K, HD, picture-in-picture, subtitles and captions.
- Only 12 Lucide glyphs are used in `crates/app/src` today; all have a Phosphor equivalent except the server one.
- Do not keep two sets: mixed stroke widths are exactly what Apple's guidance warns against.

**Rules to adopt with it** (Apple's Human Interface Guidelines, Icons and SF Symbols pages): icon weight follows the text beside it; outline beside text, fill for selection and emphasis; change emphasis with size, not weight; centre lopsided glyphs such as "play" by eye.

**Not verified:** how any of these looks drawn by egui at 14–20 px — nothing has been rendered; the stroke figures are geometry. Whether Framework7's glyphs derive from Apple's.

**Decided (2026-11-24): Lucide stays.** You compared the two on the Icons page and kept Lucide. Phosphor is not adopted; its files remain only in the app's cache folder.

**Removed (2026-11-24, clean-up before the merge):** the Icons page, since Phosphor was turned down. The comparison is in the history (`git show 457a8d0`).

**Built (2026-11-24):** you approved the download. Phosphor Regular, Bold and Fill are in the app's cache folder (`icon-candidates/`), and the gallery has an Icons page (F2 → Icons) showing Lucide and Phosphor side by side and next to Inter text. **Next: you look and decide.** If Phosphor wins, the three files move into `crates/app/assets/fonts/`, `widgets/icon.rs` gets a weight per text weight, and the 12 Lucide glyphs in use are swapped. Sources and the full list of candidates are in the session notes (`0008-ui-foundation-notes.md`).

## Appendix G — Menus in Apple's Liquid Glass (research, 2026-11-24)

"Verified" means read on Apple's own page; "judgement" means it is not stated and was read off Apple's illustrations or inferred. Sources: Apple's Human Interface Guidelines (Menus, Context menus, Pop-up buttons, Pull-down buttons, Materials, Pointing devices), "Adopting Liquid Glass", WWDC25 sessions 219, 284, 310, 323 and 356, Apple Support pages on keyboard use. **Apple publishes no measurement for a menu** — no row height, padding, radius, shadow or timing.

| Question | What Apple says | Ours |
| --- | --- | --- |
| Which glass | Verified: menus "adopt Liquid Glass" and are a thicker glass that "casts deeper, richer shadows"; large elements like menus do not flip between light and dark with what is behind. Regular (frosted) glass is named for text-heavy components. Judgement: menus are regular glass, never clear; no dimming behind an ordinary menu | **Differs, on your instruction:** the list follows the glass setting. It starts half-way frosted rather than clear (a clear panel with a dark wash looked unstyled — round seven), with a light darkening; at the frosted end of the setting it matches Apple |
| How it opens | Verified: "buttons fluidly morph into menus and popovers"; "the bubble simply pops open… keeps everything right where you just tapped"; on iOS the open menu covers its button. Not stated for macOS | The panel grows out of the button's own rectangle and shape. A select's list covers its button; a menu's drops below |
| Pop-up button (our Select) | Verified: for "a flat list of mutually exclusive options"; macOS places the current item over the button | Same |
| Pull-down button (our Menu) | Verified: for actions, "a minimum of three items"; opens below | Same |
| Row layout | Verified: "a selection indicator, icon, label, and accessory item"; check mark and icons on the leading edge; icons for all items in a group or none; separator "a horizontal line or a short gap"; sub-menu chevron after the label; unavailable items dimmed; destructive items in red (stated for iOS). Since macOS 27: "use menu item icons sparingly" | Check mark, icon, label, shortcut; separators; dimmed rows that cannot be chosen; red destructive rows. **Not built:** sub-menus and section headers |
| Row size | Not published. Judgement, measured off Apple's illustrations: rows about 24 points apart, label inset about 16, corner 8–12 | 30-point rows, corner 15 — ours, sized to our larger controls |
| Highlight | Not described in words for macOS. Judgement, from Apple's artwork: an accent-coloured rounded rectangle with white text, inset from the menu's edge | Same |
| Keyboard | Verified: arrow keys move, Return chooses, typing a name jumps to the item, Escape cancels; Space chooses with Full Keyboard Access on | Same, plus Home and End; Space always chooses |
| When to use which | Verified: a segmented control for "about five to seven" options at most, when the choice must stay visible; a pull-down for actions, several selections or a sub-menu; a context menu's items must also be reachable elsewhere | Written into each component's notes |

**Could not be found:** any number; a description of the macOS highlight; whether macOS menus morph from their button; section-header styling; sub-menu hover delay.

## Decision log

- 2026-11-23 — Owner, mid-session: the current poster → zoom-into-detail is the right direction for animation and looks. Consequence: the zoom's spring is kept unchanged as the `expand` preset instead of being replaced by an Apple preset; §4 treats the visible result of 0006 as fixed and only moves the code.
- 2026-11-23 — Owner answered the eight questions (§6). Against my recommendation on two: Windows "animations off" maps to **Off**, not Reduced; and the unused multi-account code is **kept**, with an account switcher added as step 8. Deferred to the gallery by the owner: the card zoom spring (A/B switch) and the font (research first — Appendix C).
- 2026-11-23 — Font research (Appendix C): egui / epaint 0.34.3 applies no `GPOS` kerning and no OpenType features, so the bundled Inter is drawn unkerned; epaint 0.37.0 shapes with `harfrust` and fixes kerning. Recommendation added: upgrade egui before judging fonts, ideally before step 1. Not in the migration table yet — it needs the owner's yes.
- 2026-11-23 — Owner, second round: "Yes upgrade and research what a good set of default components is. Look into Apple Liquid glass docs for reference. Inputs can be liquid too and importantly: interact with the mouse and surrounding elements (e.g. hover and hold) research this and then you are approved to make a first version of the design. Make sure we make base logic so we can build pages/ui more easily." Read as: approval of the proposal as amended, and the go-ahead to build step 1.
- 2026-11-23 — Pressing glass now **grows** it slightly instead of shrinking it to 0.94 (Appendix D.3). The old glass controls in `library.rs` keep their shrink until step 5 moves them onto the components.
- 2026-11-23 — Liquid text fields are built although Apple's own are not glass — the owner's choice, bounded to fields over artwork (§2.4).
- 2026-11-23 — The gallery's own chrome (bar, navigation, section panels) is plain dark panels, not glass: its controls are glass, and glass does not go on glass.
- 2026-11-23 — New code went into new files only (`ui/`, `dev_gallery*`), with small hooks in `app.rs`, `main.rs`, `config.rs`, `motion.rs` and additive changes to `widgets/glass.rs`, because the 0007 harness session is changing `app.rs` and `library.rs` on its own branch at the same time. The glass module was therefore extended in place rather than moved to `ui/material/` as §2.1 plans; the move waits for step 5.
- 2026-11-23 — One more scoped `unsafe`: the single Win32 call that reads the animation setting (`ui/motion/policy.rs`), recorded in ADR-0008.
- 2026-11-23 — Owner's feedback after trying the gallery (§8.4): hovering must not move a control, only change its light; the focus ring must follow the control's border; no outline round text; a glass slider with steps; a typography page; faster drawing. All six acted on the same day.
- 2026-11-23 — Controls use true-circle corners (egui's own rounded rectangles), matching the glass shader's shape, so a ring or a fill lines up with the glass edge exactly. The continuous (superellipse) corners stay for artwork — cards and posters — where the shape is large enough for the difference to show.
- 2026-11-23 — A slider's bauble is glass at rest: the owner's choice, beyond Apple, whose thumb is solid until held (Appendix E).
- 2026-11-23 — Candidate fonts are loaded at run time from the app's cache folder by the dev gallery; none is added to the repository or the app until one is chosen.
- 2026-11-23 — Owner's second round (§8.4): press-and-hold must keep interacting; Apple's adoption-guide videos are the reference for the slider and the segmented control. Controls now keep their own idea of "pressed" (`ui::state::pressable`) instead of egui's, which gives up on movement and on time.
- 2026-11-23 — The slider thumb is solid at rest again, as in Apple's video; the "glass bauble at rest" of the round before is withdrawn. The segmented control's track is a plain fill and only its pill becomes glass, while held — Apple's rule for glass in the content layer.
- 2026-11-23 — A ninth motion preset, `wobble`, for a dragged knob's squash and stretch.
- 2026-11-23 — Owner's third round (§8.4). **Glass is clear by default**, with one app-wide setting from clear to frosted (`glass_intensity`); components use `Glass::Standard` and follow it, or name `Glass::Frosted` / `Glass::Clear` when their job needs one. The earlier roles (`Control`, `Regular`, `Clear`) are replaced by these three.
- 2026-11-23 — Glass bends light only in a band along its edge, at most 9 points wide, and never further than 0.8 of that band (0.4 for a lens). Before, a small control was all edge and showed displaced pieces of the backdrop.
- 2026-11-23 — A lens is drawn over what it shows, never under it: fill, then labels, then the glass. It magnifies by 8% and has a soft shadow (new in the shader: `magnify`, `shadow`, `bevel_scale`).
- 2026-11-23 — **Inter is the UI font** (owner's decision after comparing). Inter 4.1 in four weights is bundled.
- 2026-11-23 — One line-height rule for all text: 1.3 × size, rounded to a whole point. A text field's line is a fixed box that nothing typed can change.
- 2026-11-23 — Every control answers the keyboard and a drag, and tests play pointer and key events at each one (`ui/testing.rs`, test builds only).
- 2026-11-24 — Owner's fourth round (§8.4). A knob, thumb or pill moves along its track only; the vertical "give" added the round before is withdrawn.
- 2026-11-24 — A slider's or toggle's lens stays clear whatever the glass setting — as Apple's does; the owner confirmed.
- 2026-11-24 — Cursors come from one place (`state::cursor`): pointing hand on what can be pressed, not-allowed on what is disabled. A group of controls is disabled with `state::enabled`, not egui's `add_enabled_ui`, which would fade them a second time.
- 2026-11-24 — Control labels have their own font family (`ui-control`), so their typeface and weight can differ from the rest of the text. Which font and weight they should be is the owner's to choose on the Typography page; the default is unchanged (Inter Semibold).
- 2026-11-24 — `ui/fonts.rs` owns the full set of font definitions and hands egui a complete set on every change (`Context::set_fonts`). `Context::add_font` is not used: it cannot change what an installed font is bound to (docs/13 L-0013).
- 2026-11-24 — Owner's fifth round (§8.4). **Fonts: Inter for text, Segoe UI (the system's, read at start-up) for control labels. Icons: Lucide stays.**
- 2026-11-24 — The toggle takes Apple's 26 shape: a long low track, a capsule knob, a held lens larger than the track.
- 2026-11-24 — Menus and selects share one floating list (`ui/popup.rs`), always on frosted glass. The control that opened a list keeps keyboard focus while it is open; rows are pressed, never focused.
- 2026-11-24 — Checkbox, radio button, progress and badge are not glass, as Apple's are not.
- 2026-11-24 — A spinner is the one thing allowed to animate without a preset: it has no end state to settle on. It asks for no frames when motion is off, and the gallery shows one only on request so the page still comes to rest.
- 2026-11-24 — `layout::wrap` wraps at the visible edge, not only at the layout's.
- 2026-11-24 — Owner's sixth round (§8.4). **Control labels are regular weight.**
- 2026-11-24 — **Every floating panel follows the glass setting** (list, popover, tooltip, dialog) — the owner's instruction; Apple's own menus are always frosted (Appendix G). A clear panel darkens what is behind it so its text can be read; that part is ours.
- 2026-11-24 — A segmented control's track is the standard glass, and **its choice is made on release**, not while it is held.
- 2026-11-24 — A list or a popover grows out of the control that opened it; a select's list opens over its button with the current choice in place; the highlighted row is the accent colour; typed letters jump to rows — all from Apple's documented or illustrated behaviour (Appendix G).
- 2026-11-24 — A dialog blocks the page with egui's modal layer and a scrim that takes every press; a tooltip is drawn on a layer that can never take the pointer.
- 2026-11-24 — Owner's seventh round (§8.4). **Floating panels have their own glass**, `Glass::Panel`: it follows the setting but is never clearer than half-way frosted. A clear panel under a dark wash was legible and looked like a box.
- 2026-11-24 — **A floating panel is placed once, when it opens, relative to the control it belongs to.** It keeps that place until it has gone, moves with its control when the page scrolls, and closes when the control is out of sight. Placing it afresh every frame caused two faults the owner saw.
- 2026-11-24 — A dialog's buttons are glass capsules sharing its width, never bare words.
- 2026-11-24 — Menu rows follow macOS: check mark, icon, words, shortcut; separators; switched-off and destructive rows.
- 2026-11-24 — Owner's eighth round (§8.4). **What pops up arrives fast and leaves faster**: a tenth preset, `pop`, for arriving; `fade_quick` for leaving. `popup::presence` is the one place that says so.
- 2026-11-24 — **Glass fades with the ui it is drawn in** (`Ui::opacity`). Glass is drawn by the GPU outside egui's own fading; without this a fading container showed glass bodies with no labels.
- 2026-11-24 — A toolbar is one piece of glass and what sits on it is plain: `IconButton::plain()`. It draws its glass from the size it measured the frame before, so it has none on its very first frame.
- 2026-11-24 — **The tab bar and the sidebar it opens into are one component and one piece of glass** (§8.4). Two components cross-fading would show two panels at once and could not share the button.
- 2026-11-25 — **The splash is rebuilt from the owner's storyboard** (§8.4): drops of clear glass that divide, bridge and merge, one absorbed for each real loading step, then opening over the app. It has its own shader, `widgets/glass/drops.rs` — inside the glass module, so within ADR-0005's scoped `unsafe` — because the main shader draws one rounded box and cannot join shapes.
- 2026-11-25 — **The splash's loading part follows Google's Material 3 loading indicator** — the owner's reference: one drop, turning steadily, snapping between Google's seven outlines in Google's order. The circling beads are gone; droplets are flung out and fall back at each finished step instead. The zoom ending is kept as it was.
- 2026-11-25 — The splash's outlines are all the same from every side — no pill, no oval (the owner's call). Its droplets go out, one place round the drop against its turning, and back in, on a repeating round of their own, not tied to the loading steps.
- 2026-11-25 — **The splash's loader is sized by the window**, not in fixed points: every length of its glass and words is written for a window 620 points on its shorter side and scaled from there (`tokens::splash::REFERENCE`, `SCALE`). A fixed size was lost on a large window.
- 2026-11-25 — **The splash keeps a small poster cache** (`splash/posters.rs`): saved after the home screen loads, read at the next start off the UI thread, **cleared on signing out**. The splash can only ever show what an earlier run left.
- 2026-11-25 — **The splash's wall is grey and its glass shows the wall in colour.** Clear glass over a busy picture cannot be seen; glass that is the only colour in the window cannot be missed. The glass shader already had a way to show a remembered picture through itself (made for showing the app at the opening); the colour wall is that picture until the app takes its place.
- 2026-11-25 — The splash's ending snaps each droplet to its nearest place instead of sending all of them a fixed lap, and the drop is a circle for it (the owner's calls).
- 2026-11-25 — The splash's background is a wall of poster cards, not coloured lights: a streaming app's library (the owner's call). Plain colours until there is a poster cache to draw from.
- 2026-11-25 — The splash's ending: the droplets go round once more, stop, and go into the drop one after another, before it opens. A row of droplets above the drop was built from a misreading of "align" and removed the same hour.
- 2026-11-25 — The splash's paces are the owner's: drop 0.40×, droplets 0.7×. Its outlines lose the twelve-waved burst and regain the circle and the rounded square.
- 2026-11-25 — The splash has two paces, the drop's and the droplets' (`tokens::splash::DROP_SPEED`, `DROPLETS_SPEED`), each kept as time run so far so that changing one never makes anything jump; a held splash in a dev build has a slider for each. (This replaced, the same day, one pace applied through the motion clock.)
- 2026-11-25 — The splash's droplets are all one size, and their round is slower than the drop (the owner's calls).
- 2026-11-25 — The pointer is a droplet of glass on the splash, and a press pokes the drop (the owner asked for mouse interaction).
- 2026-11-25 — Droplets are circles and do not spin (the owner's call); the drop turns smoothly, without the quarter-turn it used to make at each change.
- 2026-11-25 — In the drops shader a drop's edge can carry waves, two sets, so one outline's waves can fade while the next one's grow.
- 2026-11-25 — (superseded the same day) The splash's drops are shapes that morph and turn, not circles — the owner's call on seeing circles only. The shader's drop is a turned rounded box.
- 2026-11-25 — In the drops shader the band that bends light is capped at the drop's own thickness: a small drop bending light all the way to its centre showed its centre as a mark.
- 2026-11-25 — The splash's glass has no outline and ignores the glass setting: the owner's call. The first version's white rim and faint lift are gone.
- 2026-11-25 — The splash shows the app *through* the opening drop instead of fading to it: the picture is captured once before the splash's dark is drawn and once after, and the glass shows the first through itself.
- 2026-11-25 — The splash's progress is the three real steps of start-up, shown one at a time; no smooth bar is invented.
- 2026-11-25 — **Splash screen, first version** (§8.4, superseded the same day): one piece of clear glass changing shape over drifting light until the app is ready, then opening over the window and fading to the app. Working name **Aurelia**, shown on the splash only.
- 2026-11-25 — The splash's glass opens as the window's shape, not as a circle: a lens bends light in a band half its corner wide, and a circle big enough to cover a window bends most of what it shows.
- 2026-11-25 — The splash is a screen (`crates/app/src/splash.rs`), not a component: it is not in the gallery's registry. F4 shows it and sends it away in a dev build.
- 2026-11-25 — **Glass keeps its texture when its size changes** and takes its storage from the capture; a surface changing size a lot is given room for its largest size while it changes (§8.4, performance pass).
- 2026-11-25 — **Text is laid out without a colour and coloured when painted** (`label::draw`), so one layout serves every colour and every frame of a fade.
- 2026-11-25 — Animations keep stopping within a thousandth of their target (ADR-0008). Loosening it for light amounts is noted in §8.4 and not done: it changes how every control settles and has not been looked at by eye.
- 2026-11-24 — **The tab bar's tabs are one control, chosen from by holding and letting go, like the segmented control** — the owner's call after the first look. Separate pressable tabs could not carry a lens from one to the next.
- 2026-11-24 — **The tab bar draws the caller's page itself**, through a closure, instead of handing back a rectangle. Glass shows what was drawn before it, so the page has to be drawn first, and where the page goes depends on how far open the bar is.
- 2026-11-24 — The tab bar's sidebar moves the page aside instead of lying over it. A screen that wants artwork under the glass draws it over the whole area.
- 2026-11-24 — Clean-up before the merge (§8.4). **Dead code is checked in dev builds**, where the gallery is the foundation's caller, and allowed only in release builds, which have no gallery. Anything kept ahead of its first caller carries its own `allow` with the reason.
- 2026-11-24 — **Sharing one backdrop capture between neighbouring glass is dropped.** A capture is only right if nothing was drawn under the control since it was taken, and a paint callback cannot know that.
- 2026-11-24 — Glass capture textures unused for ten seconds are freed.
- 2026-11-24 — The `perf` profile builds the renderer without debug assertions, as a release build does (docs/13 L-0015).
- 2026-11-23 — ADR numbers 0008 and 0009 taken to match this feature; 0007 left for the harness session.
- 2026-11-23 — This branch was created from `origin/main`, which is eight commits behind local `main` and has none of the current UI. It was fast-forwarded to local `main` (1846b05) before any reading.

## Resume here 👈

The foundation is built and in daily use. What is left for this feature, in order:

1. **Step 9 sweep:** move the player's fades (`animate_bool_with_time` in `crates/app/src/player_screen.rs` and `player_screen/`) onto `ui::motion` presets, then switch on the Clippy ban on egui's `animate_*`.
2. **Gallery in the harness:** scenario steps that open the gallery and pick a section, and headless screenshots of the state grids. Two headless stages exist — `ui::testing::Stage` (`crates/ui/src/ui/testing.rs`, events in, no picture) and `ui_test` (`crates/app/src/ui_test.rs`, found by name, rendered and compared); nobody has decided whether to fold one into the other.
3. **Measure on a quiet machine:** late frames for the Stress section and the tab bar opening and closing; frame pacing while the window is resized (about one frame in five takes two refresh intervals).
4. **Paper:** `docs/15` describing the design system as built; decide whether 0002 / 0004 move to `features/archive/`.
5. **Owner picks still open:** card zoom spring vs. Apple's `.snappy` (gallery A/B switch).

Rules the owner set by looking are in the History note below and in AGENTS.md §4; read them before changing a component.

## History

### Resume note as of 2026-11-25


**The first version is built and the owner has tried it eight times** (§8.4 lists each round of feedback and what was done). The app is run from the optimized dev-tools build for feedback: `cargo build --profile perf`, then `target/perf/koi.exe` (copy `libmpv-2.dll` next to it from `target/debug/` if it is missing), with `KOI_DEV_GALLERY=1`. Next, in this order:

1. **More owner feedback on feel.** The amounts are in `ui/tokens.rs`, the timings in `ui/motion/preset.rs`. Twenty-one components exist — every row of Appendix D.1 that is a single control, and the tab bar that opens into a sidebar (the newest; the owner has not tried it yet). What is left there is assembled from them (collection, poster lockup, player transport) or belongs to a screen (scroll edge fade), so the next step is the migration (§5), starting with a real screen. Not yet tried with a real mouse or keyboard by anyone but the owner: everything from round three on.
1a. **The splash screen** (§8.4; its loading part is now after Google's loading indicator) has not been seen in motion by the owner in this form. Its timings, sizes, colours and the name are first guesses; all are in `tokens::splash`, `splash::STEPS` and `splash::NAME`. Its frame pace while opening is not measured.
2. **Measure the performance pass on a quiet machine** (§8.4): late frames, old build against new, alternately, four or five rounds each, for the Stress section and for the tab bar opening and closing. Only the UI-thread half is measured so far.
2a. **Frame pacing while the window is resized** — about one frame in five takes two refresh intervals; the same before and after this branch (§8.4, clean-up). Not looked into.
3. ~~Merge with the 0007 harness branch.~~ **Done 2026-11-25, on `main`** (features/0007 "Merged with features/0008" says what changed). `dev_automation` and `tools/dev/*.ps1` are gone: drive the app with `cargo run -p koi -- --scenario <name>` and test with `cargo test` ([docs/14 §14.7](../docs/14-DEV-ENVIRONMENT.md)). **Still to do here:** gallery steps for the scenario runner (it can open a card and press Play, but cannot open the gallery or pick a section — `KOI_DEV_GALLERY` still does that), and the first headless screenshots of the state grids. There are now two headless stages: `ui::testing::Stage` (this feature's; events in, no picture) and `ui_test` (0007's; widgets found by name, frames rendered and compared). They do different jobs; nobody has decided whether to fold one into the other.
4. **Step 0** (paper cleanup): delete `design/`, archive features 0002 / 0004, rewrite `docs/15` from Appendix B.
5. **Step 2** onward (§5). Before step 5, move `widgets/glass.rs` to `ui/material/` and finish its hardening (§8.2).

Rules the owner has set by looking, so far: hovering never moves a control; a focus ring sits on the control's own border; text is one plain colour with no outline; a control stays pressed, and keeps answering, for as long as the button is held; Apple's adoption-guide videos are the reference for how the slider and the segmented control look and move; glass is clear unless the setting or the component's job says otherwise; everything works from the keyboard and answers a drag; Inter is the font for text and Segoe UI Regular for control labels; floating panels follow the glass setting but are never fully clear, and stay where they opened; a segmented control chooses on release; Lucide is the icon set; a line of text has one height, whatever is in it; a knob moves along its track only; a disabled control cannot be used and shows the not-allowed cursor. Things to know before changing the foundation: every interaction amount is a token; a component never reads the pointer itself (`Interaction::track`); nothing animates except through `ui::motion`.
