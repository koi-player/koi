# Feature 0026 — Library pages, poster size, navigation choices

- **Status:** Built (2026-11-30). Not yet tried live; checked only with headless screenshots, not against a real server.
- **Milestone:** after M5, daily-driver features ([docs/07](../docs/07-ROADMAP.md))
- **Last worked by:** a side session on 2026-11-30
- **Related docs:** [0012](0012-shell.md) (the shell), [0013](0013-search.md) (the filters are its), [0023](0023-settings-and-welcome.md)

## Goal

A library's page shows every poster in it, filtered as in Jellyfin's own client and loading as you scroll; the user chooses how big posters are everywhere and which libraries the top bar lists.

## Design / approach

- **Library page** (`app/src/library.rs`): the name and count, the search page's filter row (`shell::refine`: year, genre, watched, favourites, order), and a virtualised grid (`ScrollArea::show_rows`, so thousands of items stay cheap). The next page of 60 is asked for three rows before the end. The app keeps a `library::State` per library (`library_pages`), drops answers to requests made before the filters changed (`attempt`), and clears them when the server says the library changed. A poster is `home::grid_card`: the same card as in Home's rows (menu, check, detail card).
- **API:** `Client::library_items` (`GET /Items?parentId=&startIndex=&limit=`, default order by name, total count) and `Client::library_filters` (`/Items/Filters?parentId=`), in `api/src/library.rs`.
- **Poster size** (`app/src/poster_size.rs`, Settings → Appearance): small, medium, large, extra large scale a card's width (0.8, 1, 1.25, 1.55). The app puts the choice in the egui context; Home's rows, the library grid and the search results ask for `scaled(ctx, width)`.
- **Navigation:** Settings → General lists every library with a switch; those switched off go in `config.hidden_libraries` and leave the top bar (`Shell::set_hidden`). Home's "See all" for a hidden library opens its page on top (`Route::Library`).

## Second round (2026-11-30)

- **Library page:** full width (a margin each side); posters fade in; the grid's height is the whole library's from the first answer (blank cards for what hasn't arrived); a changed filter scrolls to the top and keeps the old posters up, dimmed, until the new first page replaces them.
- **Filters** (`library/filters.rs`): a **Filters** button opens a panel of titled groups as Jellyfin web has them (Status, Features, Genres, Year, Parental rating, Tags, Video, Series); **Sort by** beside it; under them what is applied, each a chip that takes itself off, or "No filters applied". `api::ItemFilter` gained ratings, tags, features, video kinds, series status, liked/disliked.
- **Appearance** now holds the subtitles (merged), with examples of the poster size and the subtitle size; the glass preview's words have a dark edge; Motion no longer offers "System" (the default is Full; `system` in an old config still works).
- **Server** section: the libraries in the top bar and Koi Enhanced. **Storage** section (`app/src/storage.rs`): pictures, logs, downloads and settings with their sizes, and Clear for the first three. Koi doesn't download media yet, so Downloads is always 0 B.
- The tab selector's pill is clamped to its track, so the spring no longer goes past the first and last tab.

## Third round (2026-11-30)

- Chips: words at full strength, a stronger fill when off (`tokens::chip::REST` 18 → 44); a filter group with more than 12 chips (tags, genres) shows what is on and the first few, with "Show all N".
- The top bar's libraries can be reordered (up and down arrows in Settings → Server; `config.nav_order`). Since 2026-12-03 by dragging, on the server's page in Settings → Servers, kept per server.
- Settings texts rewritten as short, direct lines; Storage rows have their own icons; the Koi Enhanced list says plainly whether the plugin is installed (and its version) before the features.

## Fourth round (2026-11-30)

- The libraries in Settings → Jellyfin (was "Server") are reordered by dragging (`settings/reorder.rs`): a grip at the row's end, a slot showing where it lands, the other rows slide aside. Not tried with a real mouse yet.
- Popovers keep 16 points from the window's edges (`tokens::popover::MARGIN`; menus keep 8). The watch-together popover's top and bottom padding are the panel's own (`popover::PAD`).
- The info card's controls (Play, Start from beginning, the watched button, audio, subtitles) have one gap; Select icons are centred by their ink; "Show all N" is a plain chip; About says Dev for a build that isn't an official release.

## Decision log

- 2026-11-30 — The hidden list is in the config as library ids (not in `Prefs`, which is `Copy`). It is shared by accounts; the ids are unique per server anyway.
- 2026-11-30 — A library starts in name order; the filter row's "Best match" is the search page's word and means name order here.
- 2026-11-30 — The quick switcher and the player's picks keep their own sizes: only Home, libraries and the search page follow the poster size.

## Verification

`cargo fmt --check`, clippy `-D warnings` and `cargo test --workspace` pass. Screenshots looked at: `library_page` (new), `settings_page`, `settings_appearance`. Not verified: scrolling and filtering against a real server, a hidden library's "See all", the largest poster size on a narrow window.

## Resume here 👈

Built. Left: try it live. Possible next: remember each library's filters between runs; a sort direction; letters to jump to in a name-ordered library; the same grid for a collection (box set) and for an artist.
