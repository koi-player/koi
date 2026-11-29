# Feature 0012 — App shell: library menu, search, account menu

- **Status:** In progress — merged into `main` and used live every day. Changed since: search grows into the quick switcher and a search page ([features/0013](0013-detail-page-and-quick-switcher.md)); back and forward live in the bar; the account menu is now Accounts…, New window (dev builds), Settings, Sign out ([features/0021](0021-accounts-and-windows.md)); a Watch together button sits beside search ([features/0010](0010-watch-together.md)). **Library pages are still placeholders.**
- **Milestone:** M1 (navigation — "basic in-app navigation/router", [docs/07](../docs/07-ROADMAP.md#m1--browse-read-only-with-artwork))
- **Owner / last worked by:** Claude, 2026-11-25; status brought up to date 2026-11-29
- **Related docs:** [features/0008](0008-ui-foundation-and-motion.md) (components, rules), [docs/04](../docs/04-JELLYFIN-API.md) (`/UserViews`)

## Goal

The frame most browsable pages live in: a menu built from the user's own Jellyfin libraries, a search control, and the signed-in user's menu. Pages slot into it.

## Scope

**In scope (the owner's answers, 2026-11-25):**
- **Menu:** the existing tab bar that opens into a sidebar (`ui::components::TabBar`). The bar shows Home and as many libraries as fit, then a "More" button; the sidebar lists Home and, under a "Libraries" heading, every library. Built from `GET /UserViews`, one icon per library kind.
- **Search:** a button at the top right that **grows in place into a search field** (Ctrl+F or `/` too; Escape or leaving it empty closes it). The quick-switcher results are a later feature.
- **Account menu:** a round avatar button (the user's picture, or their initial) dropping down Settings, Switch server or user, and Sign out.
- **Pages: shell only.** Home keeps today's card grid; a library page and the Settings page are placeholders.

**Out of scope:** library contents (`/Items?ParentId`, paging, sorting), search results / the quick switcher, a real settings page, multi-account switching without signing out (parked).

## Design / approach

- `shell.rs` — the shell's state (`Shell`) and drawing; what it asks the app for (`shell::Action`). Pages are drawn by the caller in a closure, like `TabBar::show`.
- `shell/nav.rs` — pure: libraries from `/UserViews` (`Library`, `Kind` from `CollectionType`), the menu's entries, which page is current.
- `shell/search.rs` — the search control's grow/shrink and its keys.
- `crates/ui/src/ui/components/avatar_button.rs` — new component (gallery entry): a round glass button with a picture or an initial.
- `crates/ui/src/ui/components/tab_bar.rs` — two additions: `reserve(width)` keeps the bar clear of controls at the window's edges; places that don't fit the bar are left to the sidebar, with a "More" button that opens it (the current place is always on the bar).
- `media::HomeData` carries the libraries (the home load already asks `/UserViews`; no second request).
- "Switch server or user" signs out — the only honest thing while multi-account is parked — but lands on the server step with the address kept.
- No new dependencies.

## Task checklist

- [x] Libraries from `/UserViews` into the shell (kind → icon) — `shell/nav.rs`, carried in `HomeData::views`
- [x] Tab bar: `reserve`, overflow into the sidebar with "More" (`tab_bar::fit`)
- [x] Avatar button component + gallery entry (`ui/components/avatar_button.rs`)
- [x] Shell: menu, search grow/shrink, account menu, placeholder pages (`shell.rs`, `shell/search.rs`, `shell/account.rs`)
- [x] Wired into the app: Settings page, Switch server or user, Sign out (the confirmation is now the `Dialog` component; the card grid's old "Log out" button is gone)
- [x] Tests: nav building, overflow, search keys, account menu, shell actions; headless screenshots `shell_home`, `shell_sidebar`, `shell_search`
- [x] fmt / clippy / test green; docs updated
- [x] Seen live by the owner against the real server (in daily use since 2026-11-27)

## Decision log

- 2026-11-25 — Settings is a page reached from the account menu, not a tab: Apple keeps settings out of the tab bar.
- 2026-11-25 — The bar keeps the search field's *grown* width (plus the avatar) clear at both ends, always — so opening search moves nothing (the owner's no-layout-shift rule). The cost: fewer tabs fit; at 1280 wide, Home + 5 libraries + More.
- 2026-11-25 — When the current place is a library that doesn't fit on the bar, it takes the last visible tab's spot, so the bar always shows where you are.
- 2026-11-25 — The card grid's detail overlay now draws on its own `Order::Middle` layer: the shell's glass is drawn after the page and would otherwise sit on top of the open card. Pop-ups and dialogs stay above it (`Foreground`).
- 2026-11-25 — Nothing goes under the row of controls at the top, sidebar open or not: the page starts below it in both states.

## Verification

- `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test --workspace` green (196 app tests).
- Headless (`shell/tests.rs`): the bar shows what fits plus More; More opens the sidebar listing every library; a sidebar row is the page; search grows from the button, takes the keyboard (Ctrl+F, `/`), and goes back into the button when emptied; the account menu opens Settings (Back returns) and asks Switch / Sign out; in a narrow window the current place stays on the bar. Screenshots in `crates/app/tests/snapshots/shell_*.png`.
- **Not done:** run against the real server (real libraries, real avatar), and the `smoke` scenario was not run this session.

> **Changed by [features/0013](0013-detail-page-and-quick-switcher.md):** the search button now grows into the centred quick switcher, not a field in place (`shell/search.rs` is gone, `shell/switcher.rs` replaces it), and Settings is a page on the back history.

## Resume here 👈

The shell is done apart from its pages. Left:
1. **Library pages:** `GET /Items?ParentId=…` into a poster grid with paging, sorting and the search page's filters, replacing `shell::placeholder` for `Page::Library` (`crates/app/src/app.rs`). No feature file yet.
2. **Stale file:** `crates/app/src/shell/search.rs` (the grow-in-place field) is still on disk but no longer declared as a module in `shell.rs`, so it is not compiled. Delete it.
3. The "Switch server or user" entry described above is history: see the status line.

## History

### Resume note as of 2026-11-25

Shell built and tested headless; the owner has not tried it. Next:
1. Owner tries it live: library names and icons from their server, avatar, the bar's overflow at their window size, sign-out and switch.
2. Library pages: `GET /Items?ParentId=…` into the poster grid (M1), replacing `shell::placeholder` for `Page::Library`.
3. The quick switcher under the search field (results as you type).
4. Home still has its old "Recently Added Movies" heading in egui's default font — part of migrating `library.rs` (features/0008 §5).
