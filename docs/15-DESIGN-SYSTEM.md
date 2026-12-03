# 15 — Design System

Koi's design system is the **`koi-ui` crate** (`crates/ui`). Every screen in
`crates/app` is built from it. This doc is a guide for someone building a
screen: what to use for what, and where the details live. It does not repeat
the code — the module docs in `crates/ui/src` are the reference, and they are
kept current.

The look in one line: an Apple-style app (iPadOS / macOS 26) recreated for
Windows — real Liquid Glass over posters and backdrops, Inter for text, Lucide
icons, a dark page, one accent colour used sparingly, continuous corners, and
motion on Apple's published springs. Dark only for now; there is no light
appearance.

| Where the details are | What it covers |
| --- | --- |
| [features/0008](../features/0008-ui-foundation-and-motion.md) | The foundation: why it is built this way, the decisions, the component research (Appendix D), the font choice (Appendix C), and what is built (§8) |
| [ADR-0008](decisions/0008-motion-system.md) | The motion system |
| [ADR-0009](decisions/0009-ui-foundation-and-gallery.md) | Components, tokens and the dev gallery — the rules below |
| [ADR-0010](decisions/0010-shared-glass-backdrop.md), [features/0016](../features/0016-shared-glass-backdrop.md) | How glass shares one picture of the frame; the glass rules |
| [docs/17](17-LIQUID-GLASS-RESEARCH-2026-11-26.md) | The Liquid Glass research: what is Apple's, what is ours, the measured cost |
| [`liquid-glass-ui` skill](../.claude/skills/liquid-glass-ui/SKILL.md) | Apple research per topic (navigation, typography, icons, colour, spacing) and the shader maths |
| [ADR-0012](decisions/0012-crate-layout.md), [docs/02](02-ARCHITECTURE.md) | Where `koi-ui` sits among the crates |

## 15.1 The rules for a screen

From ADR-0009 and the decisions in features/0008:

1. **Build screens from `ui::components`.** No one-off widgets in a screen.
   If a screen needs something new, it becomes a component.
2. **Every number is a token** (`ui::tokens`). A literal colour, size or
   spacing in a screen is a bug.
3. **Every animation goes through `ui::motion` with a named preset.** Never a
   duration or spring constant of your own, never egui's `animate_*`.
4. **A component is not done until it is in the dev gallery** (§15.9). A test
   enforces it.
5. **Hovering never moves a control.** Under the pointer the glass changes its
   light and lensing; only a press changes the shape.
6. **Every control works from the keyboard and answers a drag.**
7. **Every interactive widget names itself** (`response.widget_info(...)` for a
   custom-painted one). The headless tests and scenarios find widgets by that
   name, and a screen reader reads it ([docs/12 §12.10](12-TESTING.md)).
8. **Content inside something that grows or shrinks is laid out once at its
   final size and clipped** — never laid out in the changing rectangle.

## 15.2 Where things are in `crates/ui`

The crate root is `crates/ui/src/lib.rs`. Two modules:

| Module | What it is |
| --- | --- |
| `ui::tokens` | Every colour, size, radius, spacing step and interaction amount |
| `ui::motion` | Springs, the named presets, the full / reduced / off policy |
| `ui::material` | The Liquid Glass material (`Liquid`, `Glass`), how a body answers the pointer, the flat fallback |
| `ui::material::system` | Windows' transparency and contrast settings |
| `ui::fonts` | Installing the typefaces; which one draws what |
| `ui::label` | Drawing and measuring text (one line, cut short with "…", ink-centred glyphs) |
| `ui::state` | What a control knows about the pointer and its neighbours (`Interaction::track`, `Hold`, forced states for the gallery) |
| `ui::popup` | What floats over the page: the panel, where it goes, how it comes and goes, the drop-down list |
| `ui::layout` | Pages, sections, rows, wrapping rows and reflowing grids |
| `ui::components` | The shared components, one file each (§15.8) |
| `ui::debounce`, `ui::grid_keys`, `ui::marks` | Debounced typing, keyboard movement through result rows, the rating sites' marks |
| `ui::testing` | Test builds only: plays pointer and key events at a component |
| `widgets::glass` | The glass shader, the shared backdrop (`backdrop.rs`), the per-frame plan of which panels share a copy (`plan.rs`), and the splash's drops (`drops.rs`) |
| `widgets::shapes` | Continuous ("squircle") corners |
| `widgets::icon` | Lucide icons (`icon::lucide::PLAY`, …) |

Bundled assets are in `crates/ui/assets/` (`fonts/`, `ratings/`).

## 15.3 Tokens

`ui::tokens` (`crates/ui/src/ui/tokens.rs`). Each group says where its
numbers come from: "Apple" means read on an Apple page, "ours" means Apple
publishes nothing and the value was tuned by eye in the gallery.

- **`color`** — text in three strengths that follow dark and light mode
  (`primary()`, `secondary()`, `tertiary()`), text on a picture
  (`on_picture::*`, white in both modes), `KNOB` for marks on a coloured
  fill, and fills that follow the mode: `wash(a)`, `page()`, `group()`,
  `prominent()` / `on_prominent()`, `flat_fill()` / `flat_rim()` (the flat
  stand-in for glass), `separator()`, `track()`, `on_glass_track()`; then
  `ACCENT` / `POSITIVE` / `DESTRUCTIVE`, `CAUTION` / `ON_CAUTION` (the
  orange of an Alpha badge), `FOCUS_RING`. Which to use where:
  [docs/19 §19.3 and §19.5](19-TYPE-AND-GLASS.md).
- **`space`** — a 4-point scale (`XS` 4 … `XXL` 32) and `PAGE`, the margin
  around a page.
- **`radius`** — card, panel, field, chip. Controls are capsules.
- **`Size`** — a control's height, label padding, text and icon size.
- **`family`** and **`text`** — font families, the scale (`text::size`),
  the roles (`display` … `micro`) and the text size setting
  (`text::set_scale`). `text::line_height(size)` is one rule for all text:
  1.3 × the size, rounded, so a line never changes height with what is in
  it. The roles and when to use each: [docs/19 §19.1](19-TYPE-AND-GLASS.md).
- **`liquid`** — the glass: Regular's and Clear's frost and the grey each
  is held at (`REGULAR_*`, `CLEAR_*`), corner smoothing, colour fringes
  (`DISPERSION`), drag and press amounts.
- **Per-component and per-screen groups** — `menu`, `list`, `sidebar`,
  `tab_bar`, `toolbar`, `tooltip`, `popover`, `dialog`, `poster`, `home`,
  `switcher`, `search_page`, `splash`, `setup`, and others.

## 15.4 Motion

`ui::motion` (`crates/ui/src/ui/motion.rs` and `motion/`;
[ADR-0008](decisions/0008-motion-system.md)). Springs are solved exactly
(`spring.rs`), so the result is the same at 30, 60 or 144 Hz.

Everything that animates goes through three calls with a named `Preset`:
`motion::animate` (a value towards a target), `motion::presence` (something
appearing and leaving) and `motion::release` (a value let go with a
velocity). The policy is applied there, so no component checks a flag.

The presets (`motion/preset.rs`, each number labelled Apple or ours):

| Preset | For | Source |
| --- | --- | --- |
| `Press` | Press and release; anything following the pointer | Apple `interactiveSpring` |
| `Hover` | Hover highlight, glass waking up | ours |
| `Snappy` | Small state changes: a toggle, a sliding pill; a list coming out of its button and going back | Apple `.snappy` |
| `Smooth` | The default for larger things that must not bounce | Apple `.smooth` |
| `Bouncy` | Glass materialising and morphing, nothing else | Apple `.bouncy` |
| `Wobble` | A dragged knob's squash and stretch | ours |
| `Pop` | A popover or dialog arriving | ours |
| `PopQuick` | A right-click menu opening at the pointer | ours |
| `Morph` | A control changing into another and back (the search button into its field) | ours |
| `Expand` | Card → detail → fullscreen | ours (the original card zoom) |
| `Fade`, `FadeQuick` | Cross-fades; what is dismissed leaves on `FadeQuick` | ours |

**The policy** (`motion/policy.rs`): *Full*, *Reduced* (movement becomes a
short cross-fade, no bounce) or *Off* (every value jumps; no frames
requested). It follows Windows' animation setting by default; the config key
`motion` and the `KOI_MOTION` environment variable override it.

## 15.5 Liquid Glass

`ui::material` (`crates/ui/src/ui/material.rs`) draws every piece of glass,
with the shader in `widgets::glass`. A component hands over its rectangle and
its `Interaction`; the material decides how the light changes under the
pointer, how far the body grows when pressed and how strong the lensing is,
and returns the `Body` the control ended up with so the label can be placed
on it. All glass panels in a frame share one picture of the window
(`widgets/glass/backdrop.rs`, ADR-0010); `widgets/glass/plan.rs` works out
from the frame's shapes which panels can share a copy — no screen declares
anything.

**Choose glass by what the surface is for:**

| Glass | For |
| --- | --- |
| `Glass::Regular` | Everything with words: bars, menus, popovers, dialogs, the sidebar, fields, buttons, the player's panels |
| `Glass::Clear` | Symbols over a picture or video: the player's controls, a poster's play badge and info button |

Each glass's frost follows the setting, and its dim follows the picture
under it, as [docs/19 §19.4](19-TYPE-AND-GLASS.md) describes.
The setting is the user's (Settings → Glass, config `glass_intensity`);
Windows' transparency (off → frosted) and contrast-theme (on → flat)
settings come on top (`ui/material/system.rs`). Everything has to work in
`Mode::Flat`.

**The glass rules** (features/0016, 0032, [ADR-0010](decisions/0010-shared-glass-backdrop.md)). `material.rs`'s module doc is the reference, and tests in it enforce the first three.

1. **Only the material draws glass.** A surface is `ui::material::Liquid`, usually through a component. Nothing else calls `widgets::glass`, builds a `GlassStyle` or writes a blur. The splash's drops (`widgets::glass::drops`) are the one other glass, used only for the splash, the loader and the logo's lens (`brand.rs`, features/0018).
2. **Choose glass by what the surface is for, never by how you want it to look.** `Glass::Regular` carries words; `Glass::Clear` is only for symbols over a picture or video. Glass is only for what floats above the content; content is on the page.
3. **How frosted and how dim a surface is comes from its glass and the setting** (`Glass::frost_at`, `Glass::held_at`; numbers in `tokens::liquid::{REGULAR,CLEAR}_*`). Blur, tint, colour adjustment, bleed and the adaptive dim all follow from them. Never set any of them for one surface. If something is hard to read, it has the wrong glass.
4. **The user's setting is theirs:** Settings → Glass (config `glass_intensity`, `material::set_glassiness`). The system's settings come on top (`ui/material/system.rs`): transparency effects off makes glass frosted, and a contrast theme makes it flat. Never branch a layout on any of them.
5. **No glass on glass.** What sits on a bar or a panel is plain (`IconButton::plain`, `Button::plain`). The one exception is a held knob lifting into a lens.
6. **Lines along glass follow its edge.** Draw a focus ring, an error line or any other line along a glass body with `material::edge_line` (`focus_ring` uses it), never `rect_stroke`. Glass panels have continuous corners, and a circular stroke leaves the edge at the corners. Nothing is laid over glass in its own shape: darkening is `Liquid::dim`, the hairline is `Liquid::rim`.
7. **Every surface has to work flat** (`Mode::Flat`, the fallback when the shader can't run and the contrast-theme look). Glass is never the only thing that tells two things apart.
8. **Order of drawing is the cost.** Glass panels share one picture of the frame as long as nothing is drawn under them in between. Where there's a choice, draw a page's content first and its glass after.
9. **Every number is a token** (`tokens::liquid`). A number described as Apple's needs a source; most of the glass's numbers are ours ([docs/17 §17.5](17-LIQUID-GLASS-RESEARCH-2026-11-26.md)).
10. **Changing the shader:** measure before and after on the stress page (`KOI_DEV_GALLERY=stress`, `KOI_DEV_VSYNC=off`; [docs/17 Appendix A](17-LIQUID-GLASS-RESEARCH-2026-11-26.md)), and look at enlarged screenshots of a button, a panel, the bar and the held lens. Never read the backdrop texture outside the area copied for the panel.

**Continuous corners.** Glass panels have continuous corners
(`tokens::liquid::CORNER_SMOOTHING`, the corner maths in `widgets::shapes`).
Large non-glass shapes such as card art use `widgets::shapes` too; small
chips and buttons are capsules or plain rounded rectangles.

## 15.6 Fonts and icons

`ui::fonts` (`crates/ui/src/ui/fonts.rs`). Fonts are installed only through
this module — never `Context::add_font`, which cannot change a binding
([docs/13 L-0013](13-LESSONS-LEARNED.md)).

- **Inter** (4.1, four weights, bundled in `crates/ui/assets/fonts/`) for all
  text. Hierarchy comes from weight as much as size. Text is set by role
  on one scale, never at a size of its own ([docs/19](19-TYPE-AND-GLASS.md)).
- **Segoe UI Regular for control labels** (`fonts::use_system_for_controls`):
  read from Windows' font folder at start-up, never bundled — it is
  Microsoft's. Without it, labels fall back to Inter.
- The logo has its own face: Nunito Bold, bundled and registered by
  `ui::fonts` (`LOGO_FAMILY`), drawn by `crates/app/src/brand.rs`
  (features/0018). Nothing else uses it.

**Icons are Lucide** (`crates/ui/assets/fonts/lucide.ttf`, registered as its
own font family so text can never pick up icon glyphs). Use
`widgets::icon::lucide::*` for the glyph and `widgets::icon::font(size)` or
`icon::text` to draw it; components take an icon as an argument
(`Button::prominent("Play").icon(lucide::PLAY)`). Icons are monochrome, like SF
Symbols' default rendering.

## 15.7 Popups

`ui::popup` (`crates/ui/src/ui/popup.rs`, `popup/list.rs`, `popup/item.rs`).
Everything that floats over the page — lists, popovers, tooltips, dialogs —
is built on it, so they all look and move alike.

- **The panel** is `Glass::Regular`: it carries words, so it is never
  perfectly clear, and its dim follows what is under it.
- **Where it goes.** A panel belongs to the control that opened it and grows
  out of it. It is placed once, when it opens, keeps its place relative to
  the control (so it scrolls with the page), and closes when the control is
  out of sight. A menu or popover *beside* its control (`popup::place_beside`)
  opens below it and reaches from it towards the side of the window with more
  room: from a control in the right half, its right edge is the control's.
  A control on a bar of glass (the toolbar, the player's pill) passes the
  bar's height, so the panel clears the glass by `menu::GAP`. Panels keep
  `menu::MARGIN` from the window's edges, the bars' own margin.
- **How it moves.** A popover or dialog pops in (`popup::presence`) and leaves
  quicker. A list that opens from a button is the button changing shape: it
  comes out of the button and goes back into it on `.snappy` both ways
  (`popup::morph`). The player's lists open beside their button; both cases
  go through one `How` in `popup/list.rs`.

## 15.8 Components

`ui::components` (`crates/ui/src/ui/components/`, one file each). Each
file's module doc says when to use it and when to use something else.

| Component | What it is |
| --- | --- |
| `Button` | A label, optionally with an icon, that acts at once. Made by kind, each at its usual size: `Button::glass` (medium), `::prominent` (solid, large), `::tinted` (medium), `::plain` (on glass, small); `.size()` only for an exception. `.named()` names it apart from its words, for one of several alike (a Sign out in each row: "Sign out Living room TV") |
| `IconButton` | A round button that is only an icon: `IconButton::glass`, `::clear` (over a picture or video), `::plain` (on glass) |
| `KeyCombo` | A keyboard shortcut as key caps, one per key held ("Ctrl" "Shift" "F"), each with a lower edge so it reads as a key; `recording` (waiting for keys, accent ring), `clash` (red: another command has it) |
| `AvatarButton` | A round glass button with a person's picture or initial; opens the account menu |
| `Toolbar` | A capsule of glass holding a few controls that belong together (and `GlassGroup`, below) |
| `TabBar` | The app's top-level places as a floating capsule that opens into a sidebar |
| `Sidebar` | Places down the side of the window, in headed groups: Settings' sections in a wide window (a narrow one lists them in `ListRow`s that lead into each). `tiles(true)` puts each icon on a rounded tile in `color::TILE`, as Settings does. `again(true)` lets a click on the current row count, for when it leads back from a page under it (a server's page in Settings). `search(&mut query, hint)` puts a small `SearchField` over the rows, which stays put as they scroll, as System Settings has. What it finds is the caller's to show (Settings lists the matches in place of the page). `plain(true)` draws no glass, only a hairline on its trailing edge. Use it for a split view's middle column beside the app's own sidebar, since two panes of glass side by side read as one muddle. `SidebarEntry::Person` is a taller row with a picture, a name and a line under it: the signed-in person, first, as System Settings puts the account. Following the HIG, icons are in the accent colour and the current row keeps the regular weight; its highlight marks it. Never a `Segmented` for places: it is for a few views of one thing |
| `Surface` | A piece of glass that holds other things: a bar, a panel, a dialog's sheet |
| `TextField` | One line of typed input on glass, with optional debounce |
| `SearchField` | A capsule text field with a magnifying glass and a clear button |
| `Toggle` | An on/off switch for a setting that takes effect at once |
| `Stepper` | A number nudged by a fixed step between a least and a most: the Mac's narrow glass capsule, an up arrow over a down arrow, the value beside it; an end's arrow greys; arrow keys step with focus |
| `CodeField` | A short code of digits, one box a digit (Quick Connect): a hidden text field under the boxes, digits only, a paste fills them; the caller acts when every box is full |
| `Swatches` | A choice of a few colours as discs, the chosen one ringed; each disc a named radio button ("Colour: Yellow") |
| `Checkbox` | An on/off choice in a dense list or a form confirmed afterwards |
| `Radio` | One of a few exclusive options, each needing its own line |
| `OptionCard` | One of a few exclusive options as cards side by side, each with an icon and a line saying what it does (the first-run setup's steps); not glass. Settings uses rows with a plain `Segmented` instead, so every setting has the same shape |
| `Segmented` | One of a few closely related options; the pill becomes a lens while held; `plain()` on glass or in a settings group. `badge(1, "Alpha")` puts a small orange capsule (`color::CAUTION`) astride the top edge of that one option: what is said about an option goes on the option, never in a grey line |
| `Select` | One option from a drop-down list (audio track, sort order); `plain()` on glass or in a settings group |
| `Menu` | A button that drops down three or more related actions |
| `ContextMenu` | What a right-click offers, opening at the pointer |
| `Slider` | A value picked by dragging a thumb that swells into a lens |
| `Chip` | A small capsule filter, on or off; `menu()` adds a chevron |
| `Badge` | A short fact (`4K`, `HDR`, a count); never pressed |
| `Progress` | A bar when the amount is known, a spinner when not, a sweeping line for a list that is loading |
| `GlassLoader` | The splash's drop of liquid glass, at any size, for a wait |
| `StepDots` | A row of dots saying how far along a flow is |
| `Tooltip` | A few words naming a control the pointer rests on. It also shows on a greyed control, so use it there to say why it can't be used (L-0050) |
| `Popover` | A small panel of controls that opens from its control |
| `Dialog` | A centred panel that must be answered first; the page behind is dimmed. `ready(false)` greys the last button, the one that goes ahead, until a sheet has what it needs. `centred(true)` centres its words and content, for a dialog whose content is centred (a code's boxes). It is known by its title; `id_salt` gives one whose title changes while it is open ("Sign out 3 devices?") a fixed identity, so it doesn't arrive again. Content is `dialog::INNER` wide. Its glass is never clearer than `dialog::MIN_FROST` (0.25, `Liquid::min_frost`) whatever the glass setting: it sits over content, and clear glass made its words hard to read |
| `ListRow` | One line of a list or settings form: icon, title, second line, value or control. `list_row::flash(ctx, title)` points one out (a search result chosen): the row with that title is scrolled to and lit in the accent for about a second. `tile(true)` puts the icon on a rounded tile of one colour (`color::TILE`, the accent, white glyph); a tiled row's text starts at `list::tiled_inset()`. `avatar(name, picture)` puts a person's round picture (or initial) there instead, tile-sized, for accounts; `mark(fn)` draws another service's logo there, for linking it. In Settings a row's second line never depends on the setting's value: what changes goes on the control |
| `MediaRow` | A landscape still with a title and a second line (episodes) |
| `PosterCard` | A poster (or a square cover) with its title and a second line; shows the `BlurHash` while loading |

**Groups of controls on one piece of glass answer as a whole.** A `Toolbar`'s
controls are one `GlassGroup` (`components/toolbar.rs`), as Apple's grouped
glass controls are: no button lights up on its own. The glass under them
answers instead — its light follows the pointer along it, and a press on any
of its controls swells all of it. The player's pills are groups too. To make
a group of your own, open it with `GlassGroup::begin` before adding the plain
controls, close it with `end`, and paint the glass with
`GlassGroup::glass_interaction`.

**Tab bars and toolbars** (features/0034, from the HIG's Tab bars, Toolbars
and Search fields pages and WWDC25 219 and 310):

- **The tab bar holds places, at most five** (`tab_bar::MOST_TABS`), never
  an overflow button: the sidebar lists them all, and the button at the
  bar's start opens it. An action goes on a toolbar, not as a tab.
- **One action beside the bar, only for search.** `TabBar::action` keeps
  room for a round piece of Regular glass `tab_bar::ACTION_GAP` after the
  bar, the two centred together; open as a sidebar, the action sits in the
  sidebar's trailing top corner. `tab_bar::action_rect` says where the glass
  and its button go, and the caller draws both: the glass with
  `tab_bar::SHADOW`, lit by its plain white button as one `GlassGroup`.
  Whatever the button turns into (the search field) is that same glass, with
  the same id, shadow and icon size, growing and landing back: one piece of
  glass at rest, pressed and in flight, never two.
- **A tab stays marked on the pages opened from it** (an item's page): the
  bar says which section you are in. Only a page that belongs to no place
  (Settings, the search page) passes `away`.
- **Buttons on the bars' line go in groups, each on one piece of Regular
  glass, plain on it and lit as one `GlassGroup`:** navigation (back,
  forward) at the leading edge, the tab bar in the middle, actions (Watch
  together, the account) at the trailing edge. Three groups at most, and no
  glass button alone on the line.
- **Every piece of glass on the line casts the same shadow**
  (`tab_bar::SHADOW`) and is as tall as the bar (`tab_bar::HEIGHT`), its
  buttons `Size::Medium`.
- **The line dims while the window is not in front:** draw what is on it
  at `tab_bar::window_dim`, as the tab bar does.
- **No title on the line.** The tab says where you are; the page has its own
  large title.

## 15.9 The dev gallery

`crates/app/src/dev_gallery.rs` and `dev_gallery/` (dev builds only).
**F2** toggles it from any screen; it needs no server and no login.
`KOI_DEV_GALLERY=1` starts the app in it and `KOI_DEV_GALLERY=<section>`
scrolls to a section — `stress` is the page of 79 glass panels used to
measure the shader.

It shows every component in every state side by side (states are forced
through `ui::state::force`), every motion preset with a lab to replay and
slow it, a typography page comparing typefaces, and the glass over different
backdrops. The bar at the top acts on the whole app: set motion to
"Reduced, 1/4 speed" there, press F2, and the real screens run that way.
F1 opens the dev menu, with the glass, corner smoothing and colour-fringe
sliders.

**Every file in `ui/components/` has a gallery entry under its own name**
(`dev_gallery/specimens.rs`); the test `every_component_is_in_the_gallery`
fails otherwise. Adding a component means adding its specimen.

## 15.10 Voice and content

Warm and plain; address the user as "you"; action-first verbs (*Play*,
*Resume*); no exclamation marks; errors say what happened without blaming
anyone; no emoji.

---
*See also [03 Tech Stack](03-TECH-STACK.md) (egui/eframe), [05 MPV Integration](05-MPV-INTEGRATION.md) (video behind egui), [12 Testing §12.10](12-TESTING.md) (headless UI tests), [14 Dev Environment §14.7](14-DEV-ENVIRONMENT.md) (dev switches and scenarios).*
