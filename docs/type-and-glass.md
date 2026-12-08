# Type and glass

Read this before setting text or choosing glass. Every screen and component
follows it; [design-system](design-system.md) describes the system around it.

## Text is set by role

A screen asks for a role, never a size. The roles are in `tokens::text`; each
takes one step of the scale (`tokens::text::size`).

| Role | Call | Size / line · weight | For |
| --- | --- | --- | --- |
| Display | `text::display()` | 44 / 57 · Bold | Home's featured title without a logo; the Quick Connect code |
| Title | `text::title()` | 28 / 36 · Bold | A page's title; the detail card's and the player's title |
| Heading | `text::heading()` | 19 / 25 · Semibold | A section or shelf; a dialog's title; the player's title in the corner |
| Headline | `text::headline()` | 14.5 / 19 · Semibold | An emphasised row or card name, a tagline |
| Label | `text::label()` | 14.5 / 19 · Medium | A row's label beside its control |
| Body | `text::body()` | 14.5 / 19 · Regular | Running text, list rows, menu items |
| Control | `text::control(size)` | 13 · 14.5 · 16 · Segoe UI | Words on buttons, segmented controls, selects (`Size::text`) |
| Input | `text::input(size)` | the field's size · Regular | What the user types |
| Callout | `text::callout()`, `callout_medium()` | 13 / 17 · Regular, Medium | The sidebar's and tab bar's words; a poster's or episode's title (Medium) |
| Caption | `text::caption()` | 12 / 16 · Regular | Second lines, metadata, tooltips, notes |
| Section | `text::section()` | 12 / 16 · Semibold | The label over a group of rows: secondary colour, sentence case, never capitals |
| Micro | `text::micro()` | 11 / 14 · Semibold | Badges; the word under a segmented control's icon |

- **The scale:** 11, 12, 13, 14.5, 16, 19, 28, 44. Nothing else. A
  component that sizes its own words (`poster::TITLE`, `sidebar::TEXT`)
  names a step. A weight no role has (the gallery) uses
  `text::at(size, family)` with a step of the scale.
- **Line height** is `text::line_height(size)`: 1.3 × the size, rounded.
  Measure a row from it, not from a fixed number, so a row grows with the
  text size.
- **Body is 14.5**, not Apple's 13 on macOS: Inter at 13 reads smaller than
  SF at 13, and Koi is read from across a room. Nothing is smaller than 11,
  the HIG's minimum on iOS ([Typography](https://developer.apple.com/design/human-interface-guidelines/typography)).
- **Hierarchy comes from weight as much as size**, and no light weights
  (the HIG warns they lose legibility at small sizes).
- **Made by hand only where there is a reason:** the tokens, icons, the logo,
  the gallery's typography page, the subtitle previews,
  the splash's landing initial, and the developer performance overlay. A test
  (`crates/app/src/type_guard.rs`) fails on a `FontId::new`,
  `FontId::proportional` or a `RichText::size(12.0)` anywhere else, and on a
  role off the scale.

## Text size

Settings → Appearance → Text size: Smaller, Default, Larger, Even larger,
Largest (config `text_size`). The steps are factors of 0.88, 1, 1.12, 1.24 and
1.35, Apple's Dynamic Type body sizes on iOS (15, 17, 19, 21, 23) as factors
of its default. Every role grows by the factor, rounded to half a point
(`tokens::text::set_scale`, applied in `text::font`); the scale itself does
not change.

- **What holds words grows with them.** A height that holds a line of text
  is `text::grow(height, size)`: the default height, taller by as much as
  the line grew, its padding unchanged. List rows, menu rows
  (`menu::row()`), sidebar rows, the glass preview, and controls with words
  (`Size::worded_height()`: buttons, selects, segmented controls, fields,
  chips, menus) all do. Icon-only controls (`Size::height()`) and chrome
  (the tab bar, the toolbar, the settings section bar) keep their height,
  as Apple's bars do.
- **Words never run under a control.** A list row lays out its trailing
  control first and fits its title and line into the room left, cut short
  with "…" (`label::fit`). Keep a row's second line short, so it fits beside
  its control at the largest step.
- **Icons beside words grow with them.** An icon next to text is drawn at
  `text::symbol(size)` (a control's: `Size::worded_icon()`), centred on its
  line, so it keeps its size against the words at every step. An icon with
  no words (an icon button, a bar's symbol) keeps its size.

## Text colour

One colour at three strengths, the same on the page, on glass and on a
picture: never a grey, because text let through by glass stays lighter (in
light mode, darker) than whatever it is on.

| | Dark mode | Light mode | Call |
| --- | --- | --- | --- |
| Primary | white | black | `color::primary()` |
| Secondary | white 70 % | black 70 % | `color::secondary()` |
| Tertiary | white 45 % | black 45 % | `color::tertiary()` |

- The calls read the appearance (`color::appearance()`): dark by default,
  light or Windows' mode as a setting (see Dark and light). So do the fills: `wash(a)`
  for a hover, a pressed row or a resting fill (black at half the strength
  in light mode), `page()`, `group()`, `separator()`, `track()`,
  `on_glass_track()`, `flat_fill()`, `flat_rim()`, `prominent()`. Never
  `Color32::from_white_alpha` for a fill on the page or on Regular glass; it
  vanishes in light mode.
- **Tertiary only for what can be missed**: a placeholder, a hint, a
  disabled row.
- **On a picture or video, white in both modes:** `color::on_picture::*`.
  The hero, the splash and setup walls, the credits, and the player's
  title, times and Clear controls. The picture is the same in both modes, so
  what is on it does not change.
- **On a coloured fill, white in both modes:** `color::KNOB` for a toggle's
  or a slider's knob, a checkbox's tick, a radio's dot and the watched
  check. A prominent button is near-white with dark words in dark mode and
  near-black with white words in light (`prominent()`, `on_prominent()`).
- **A hover over a picture** (a poster's, a still's) stays a white lift in
  both modes, and so does a track over video (`on_picture::TRACK`).

## Glass

Glass is for what floats above the content: bars, menus, popovers, the
sidebar, dialogs, the player's controls and panels. Content (shelves,
posters, an item's page, Settings' rows) is on the page, with plain fills
(the HIG's [Materials](https://developer.apple.com/design/human-interface-guidelines/materials);
WWDC25 219).

| Glass | For | Frost at setting s | Held at (grey under words) | Most dim |
| --- | --- | --- | --- | --- |
| `Glass::Regular` | Everything with words: bars, menus, popovers, the sidebar, fields, buttons, the player's panels | 0.2 + 0.8 s | 125 − 45 s | 0.75 |
| `Glass::Clear` | Symbols over a picture or video: the player's controls, the play badge and info button on a poster, the zoomed card's corner buttons | 0.5 s | 125 | 0.6 |

- **Floating panels are thicker.** A list, a popover, a tooltip
  (`popup::panel`) and a dialog (`Dialog`, and the cards that stand alone
  over a scrim: the first setup, What's new) start from 0.75 frost
  (`menu::MIN_FROST`, `dialog::MIN_FROST`), and the setting moves them on from there:
  0.75 + 0.25 s (`material::floored`), as Apple's slider moves each kind of
  surface from its own start. They lie over other words, and at the clear
  end those read as sharply as the panel's own. 0.25 and 0.5 were tried
  over a page of selects and still let the words behind compete.
- **Never mixed, never glass on glass.** What sits on glass is plain.
- **The setting is Apple's Clear ↔ Tinted** (Settings → Glass, config
  `glass_intensity`), matched to iPadOS 26's slider measured from
  screenshots: at Clear (0, the default) the
  glass is clear and the words lean on the dim; at Tinted (1) it is frosted
  and darker.
- **Dark glass only takes light away.** Each point of it shows the blurred
  picture behind that point along one curve (`held` in koi-glass's
  `common.glsl`): a dark picture passes, a brighter one is held back more,
  levelling off at the "held at" grey, with its brightest channel as the
  measure so a vivid colour cannot shine through. Nothing is added: no
  lifted black point, no tint mixed in, and a pane's faint resting lift
  goes as its frost comes. Nothing is decided for the pane as a whole
  either, so it does not flicker as things move under it or flash as it
  opens. The more frosted a pane is, the less it lets through
  (`lets_through`), because its blur spreads bright things into the dark
  beside them.
- **Light mode lifts instead**, the same way turned round (`lifted`): each
  point is lifted toward white along the same curve, a light picture
  passing and a dark one levelling off at the light grey, never by more
  than the most lift.
- **A held knob's lens** is clear and undimmed.
- **Reduce Transparency** (Windows' transparency effects off) makes every
  glass fully frosted; a contrast theme makes it flat. The app never branches
  a layout on either.
- **Words on a bare picture** (the hero, the player's title and time) sit on
  a soft dark layer on the picture, not on glass. The HIG: "If the
  underlying content is bright, consider adding a dark dimming layer of 35%
  opacity."
- **Light mode:** Regular glass is lifted toward white instead of dimmed,
  until the darkest of its five reads is at least grey 175 + 39 s (iPadOS
  26: 175 at Clear, 214 at Tinted), by at most 0.75, and without the
  brightness cap that keeps a white page grey under white words. Clear glass
  and everything on a picture stay as they are, so the player's controls
  keep white symbols.

## Dark and light

Light mode is in alpha (the Settings row says so) until every screen has
been seen in it.

Settings → Appearance → Dark or light: Dark (the default), Light, or Auto,
which follows Windows' app mode and changes when it does (config
`appearance`: `"dark"`, `"light"`, `"system"`; `crates/app/src/appearance.rs`).
Dark is the default because Koi is for watching films: a dark page keeps the
posters and the picture in front. Light mode is Apple's grouped look: the
page #F2F2F7, groups of rows in white, black text at the three strengths,
light Regular glass. The window is cleared to `color::page()`, and egui's own
colours follow (`appearance::set_visuals`). Not light in either mode: the
splash and setup walls, the hero, the film and what is drawn on it.

- **Controls on a picture keep dark mode's ink:** a shared component draws
  with `primary()`, so one that sits on Clear glass over the film or on the
  dark credits is drawn inside `color::drawn_as(Appearance::Dark, …)`,
  Apple's `overrideUserInterfaceStyle` for part of a screen (the player's
  `parts::on_clear`). A popup it opens (a menu, a popover, a tooltip) is
  Regular glass above everything and draws in the app's mode on its own
  (`color::as_the_app`); the splash and setup walls are the exception only
  for what is on them, not for their menus.
- A dev-tools build started with `KOI_APPEARANCE=light` (or `dark`) draws in
  that mode whatever the config says, for scenarios and benchmarks.
- **Knobs on white** (a slider's thumb, a toggle's knob, a segmented
  control's pill, solid white in light mode) carry a small shadow, as
  Apple's light ones do. A tab bar's pill on glass is a grey wash instead.

## Sources

- HIG [Typography](https://developer.apple.com/design/human-interface-guidelines/typography):
  sizes, minimums, weights, Dynamic Type.
- HIG [Materials](https://developer.apple.com/design/human-interface-guidelines/materials):
  Regular and Clear, the dimming layer.
- HIG [Dark Mode](https://developer.apple.com/design/human-interface-guidelines/dark-mode):
  follow the system appearance.
- WWDC25 219, *Meet Liquid Glass*: glass for the layer above the content.
