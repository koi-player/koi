# Feature 0034 — Tab bar and toolbars, Apple's way

- **Status:** In progress. The redesign is built except the page going under the bars and the 44-point hit areas (see Resume here).
- **Milestone:** polish (see [docs/07-ROADMAP.md](../docs/07-ROADMAP.md))
- **Last worked by:** an agent on 2026-12-03
- **Related docs:** [docs/15](../docs/15-DESIGN-SYSTEM.md) §15.8 (the usage rules), [docs/19](../docs/19-TYPE-AND-GLASS.md) (Regular glass), the [`liquid-glass-ui` skill](../.claude/skills/liquid-glass-ui/SKILL.md), [0012](0012-app-shell.md) (the shell), [0026](0026-library-pages-and-nav.md) (choosing the libraries on the bar), [0032](0032-typography.md) (type and glass)

## Goal

Bring Koi's tab bar and toolbars in line with what Apple publishes for them: what goes where, how items group, how many tabs, where search goes, and how the bars behave. Then write usage rules so new screens follow them.

## Scope

**In scope:**
- The top row: back and forward, the tab bar (and the sidebar it opens into), search, and the toolbar at the top right.
- The player's bars, checked against the same rules. The audit found nothing to change there.
- Usage rules for tab bars and toolbars (docs/15 §15.8).

**Out of scope:**
- The glass material itself: Regular glass that adapts to the picture came with 0032 (docs/19 §19.4), which covers the sheet's change 6.
- Text sizes and inks (0032).
- The selected tab's pill: 0032 settled it as a grey wash on glass (docs/19 §19.5), so the sheet's change 8 (white at 27 %) is dropped.
- The library page's filter row, which is content on the page, not a bar.

## Design / approach

Research is from Apple's own pages, read through the DocC JSON route on 2026-12-03:
- **HIG pages:** Tab bars (changed 2026-06-08), Toolbars (2025-12-16), Search fields (2026-06-08), Sidebars (2026-06-08), Layout, Buttons, Materials.
- **WWDC sessions:** WWDC25 219 (*Meet Liquid Glass*), 284 and 323 (UIKit and SwiftUI with the new design), 310 (*Build an AppKit app with the new design*), 356 (*Get to know the new design system*); WWDC26 269 (*What's new in SwiftUI*) and 289 (*Modernize your AppKit app*).
- **Apple's iOS 27 UI kit**, as read into docs/18.

Apple publishes no macOS sizes for bars, so every measurement here is ours unless a source is named.

Two sheets were drawn by the app and kept as the record: `crates/app/assets/brand/bars-sheet.png` (today against the redesign, ten numbered changes) and `search-vote.png` (where search goes). The code that drew them was removed when main's new glass and colour tokens replaced the ones it used.

### Audit: before against Apple, and what was built

| Before | Apple | Source | Now |
| --- | --- | --- | --- |
| Back and forward were two separate glass circles. | A bar's buttons are grouped on one piece of glass; navigation in its own group at the leading edge. | WWDC25 310; HIG Toolbars, *Item groupings* | One piece of Regular glass, both plain, lit as one `GlassGroup`. |
| As many libraries as fit, then a "More places" (…) button. | "Avoid overflow tabs"; "aim for a default list of five or fewer"; for more, a tab bar that turns into a sidebar. | HIG Tab bars | At most five (`tab_bar::MOST_TABS`), no More; the sidebar lists all. |
| On a film's page, no tab was marked. | Tabs switch sections "while preserving the current navigation state within each section". | HIG Tab bars | The tab stays marked; only Settings and the search page mark none. |
| Search was a button on the toolbar at the top right. | Search at the trailing side of the toolbar, or a search tab. | HIG Search fields | Search is a round piece of glass of its own just after the tab bar, its magnifier white (option 2a of the vote). |
| Toolbar buttons are 36 × 36 inside a 44-pt bar. | "A button needs a hit region of at least 44x44 pt". | HIG Buttons | **Not yet.** |
| The page starts below an empty 68-pt band. | Use a scroll edge effect instead of a band. | HIG Layout; WWDC25 356 | **Not yet.** |
| Only the tab bar cast a shadow. | Every piece of glass casts one. | WWDC25 219 [11:38–11:56] | The toolbar and the history group cast `tab_bar::SHADOW` too. |
| The bars looked the same when the window was inactive. | Icons and text dim when the window is inactive. | WWDC26 269 [2:51] | They dim to `tab_bar::INACTIVE` (0.6, chosen), easing in and out. |
| The sidebar's current row was the same weight as the others. | Sidebar selection is semibold. | WWDC26 289 [14:45] | Semibold at first. Regular since 2026-12-03 (features/0023): the highlight already marks the row, and the change of weight made the sidebar look uneven. The HIG's Sidebars page asks for no weight change. |

**Already Apple's, and kept:**
- A tab bar at the top that opens into a sidebar (iPadOS `sidebarAdaptable`).
- Icon and word side by side in a wide window; monochrome tabs.
- A pill concentric with the bar, and the lens while it is held.
- Watch together and the account on one piece of glass at the top right.
- A chevron for Back, with no "Back" text; buttons on the bars have no bezel.
- No title in the top row.
- The player: Back plus two pills is three groups (the most Apple advises). The title is not on glass (WWDC25 310), and the controls hide.

## Task checklist

- [x] Research: HIG pages and the WWDC sessions above.
- [x] Audit the tab bar, the toolbars and the player's bars.
- [x] The sheets, and the vote on where search goes (2a: a round glass button beside the bar).
- [x] `TabBar`: at most five places, no More, `action()` keeping room for search's round glass beside the bar, the window-inactive dim; the sidebar's current row semibold.
- [x] Shell: search on its glass beside the bar (in the sidebar's corner when open; the glass shrinks away while the search field is open), the toolbar down to Watch together and the account, back and forward on one piece of glass, shadows, the place kept marked on an item's page.
- [x] Usage rules in docs/15 §15.8.
- [x] Tests: the five-place rule in `tab_bar.rs`; the shell's test opens the sidebar from its button now that More is gone; snapshots updated.
- [x] Verified in the real app: the top row, search's glass at rest, pressed and dragged, and its way to the field and back, smooth with no second piece of glass and no jump in the magnifier.
- [ ] The page under the bars, with a soft scroll edge.
- [ ] 44-point hit areas for the buttons on the bars' line.

## Decision log

- 2026-12-03: Search first stayed on the toolbar, as the HIG's Search fields page puts it on iPad and Mac. A vote between the toolbar, a search tab (icon, or icon and word), a separate round button beside the bar (2a), and the bar's trailing end (2b) chose 2a: search reads as its own thing next to the places, as iOS 26's tab bar sets its search apart. 2b was built first by mistake and replaced the same day.
- 2026-12-03: The bar keeps room for search's glass and says where it goes (it knows where the bar ends and how it morphs into the sidebar: `TabBar::action`, `action_rect`); the switcher draws the glass and the button, because the switcher it opens is the app's and koi-ui knows nothing of it. Two earlier versions had the bar draw the circle and the switcher only the button and the flying capsule. They read as two elements: a press or drag lit only the 36-point button inside a circle that did not react, and at the end of the way back the capsule (no shadow, a smaller icon, another layer) was swapped for the bar's circle. Now one owner draws one glass with one id, one shadow (`tab_bar::SHADOW`) and one icon size at rest and in flight, lit by its button as a `GlassGroup`. While the button is away the group's last touch is forgotten (`GlassGroup::forget`): it still held the press that opened search, and the glass came back swollen and lit for one frame. The flying magnifier starts at exactly the button's symbol (`IconButton` draws it two points over its size's icon) and ends at exactly the field's (a worded icon, secondary, from its padding), so neither end jumps in size.
- 2026-12-03: The shell draws search and the toolbar before a page's answer can end its frame early. Before, a frame on which the settings page asked the app for something (Storage measuring) drew neither: they blinked out for that frame.
- 2026-12-03: The avatar stays on the toolbar's glass: alone it was as big as the glass pieces but had no glass, so it looked out of place.
- 2026-12-03: The search page marks no tab, like Settings: it belongs to no place, and search is a button, not a tab.
- 2026-12-03: The narrow-window question is settled as before, minus More: the bar shows as many of the five as fit, the current place always among them.
- 2026-12-03: Filled tab icons are not done: Lucide has only outlines, and drawing a set is a change of its own.

## Verification

- `cargo test`, `cargo clippy --all-targets --all-features -- -D warnings` and `cargo fmt --check` pass.
- The snapshots show the new top row: `shell_home`, `shell_sidebar` (search in the sidebar's corner, the current row semibold), `detail_page` (Home kept marked), `shell_switcher_menu` (the field open, search's glass gone), `shell_account_menu`, and the settings pages (no tab marked).

## Resume here 👈

Built, tested and merged; search's glass checked in the real app. Next:
- The page under the bars with a soft edge: every page now starts below a 68-point band (`top` in `shell.rs` `show`). Pages need a top inset of their own first, so a page's first row still starts below the bars.
- 44-point hit areas: `IconButton` takes clicks only on its 36 points; a toolbar button should take them over the bar's height.
