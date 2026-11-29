# Feature 0013 — Detail page, back history, and the quick switcher

- **Status:** In progress — merged into `main` (commit `96950e2`) and used live: the quick switcher, the search page with filters, the detail page, back and forward in the bar, BlurHash placeholders and the F1 dev menu. Open: paging past 60 results, "Enlarge" from the card into the page, Seerr requests (waits for the Koi Enhanced plugin).
- **Milestone:** M1 (item detail view; navigation with back)
- **Owner / last worked by:** Claude, 2026-11-25 to 2026-11-26; status brought up to date 2026-11-29
- **Related docs:** [features/0012](0012-app-shell.md) (the shell), [docs/04 "Search"](../docs/04-JELLYFIN-API.md), [features/0008](0008-ui-foundation-and-motion.md)

## Goal

Search that takes you straight to a thing, and a page for that thing. The quick switcher opens an item's detail page; the page has its own layout; back takes you where you were.

## The model (agreed with the owner, 2026-11-25)

| From | Opens |
|---|---|
| A poster in a grid | the **detail card** (quick look, as today) |
| "Enlarge" on the card (later) | the **detail page** — the card grows into it |
| A search result | the **detail page**, directly |
| A library in search | that library's tab |

Series will get a compact layout on the card (season dropdown, a horizontal row of episodes, the highlighted one's synopsis) and a fuller one on the page. Theme songs (`/Items/{id}/ThemeSongs`) belong with series, need a second, audio-only mpv instance, and follow the user's Jellyfin preference — not built.

## Scope (this step: the owner's "1 and 2")

**In scope:**
- **Back history in the shell** (`shell::nav::Route`): an item's page or Settings, on top of a tab's page. Back: the page's button, Escape (when nothing is being typed into), Alt+Left, the mouse's back button. Choosing a tab clears it.
- **A first detail page for films** (`detail.rs`): the backdrop over the whole window (the poster when there is none) faded in, a scrim down the left and along the bottom, then the logo or title, a line of facts (kind · year · runtime · rating · genres), a progress bar if part-watched, the synopsis, **Play / Resume** and **Trailer**. A series or collection shows the same page without Play.
- **The quick switcher** (`shell/switcher.rs`): the search button grows into a glass panel in the middle of the window over a dimmed page. Libraries match by name at once; the server is asked once typing pauses (0.2 s), and late answers to older queries are dropped. Arrows, Enter, Escape (empties the field first), click outside to close; Ctrl+F and `/` open it.
- **Trailers in the browser.** The yt-dlp trailer preview is **removed** (owner: inefficient, and it kept failing). Trailer opens the item's first `RemoteTrailers` link in the user's browser (`external.rs`: `explorer.exe` on Windows, off the UI thread, `http(s)` only).

**Out of scope:** the card's Enlarge, the card redesign, series layouts, people, the "See all results" search page, recent searches, posters in the switcher's rows, theme songs.

## Design / approach

- `api`: `Client::item(user, id)` (`GET /Items/{id}?userId=`) and `Client::search(user, term, limit)` (`GET /Items?searchTerm=…&includeItemTypes=Movie,Series,Episode,BoxSet&recursive=true`) — docs/04 names the item query as the way to search, so the hints endpoint is not used. Wiremock tests: `crates/api/tests/item_and_search.rs`.
- `app`: `details: HashMap<id, detail::State>` (Loading / Ready / Failed), fetched the first time an item's page shows (`load_item_showing`), images prefetched on arrival. `tasks::load_item`, `tasks::search`; events `AppEvent::Item`, `AppEvent::Search`.
- `shell::Action` is now `Leave(Leave)` or `Search(Request)`; the switcher does no I/O.
- Tokens: `tokens::switcher`. Rows are `ListRow`s (no new component).
- Removed: `trailer.rs`, the trailer resolution and video preview in `library.rs`, `player::load_with_user_agent`, `player::is_loaded`, the user-agent plumbing in `player/control.rs`.
- No new dependencies (eframe's `links` feature would have added `webbrowser`).

## Task checklist

- [x] Remove the yt-dlp trailer preview; Trailer opens in the browser
- [x] API: one item, search (+ tests)
- [x] Shell back history (Route stack; button, Escape, Alt+Left, mouse back)
- [x] Detail page for films (+ test, screenshot `detail_page.png`)
- [x] Quick switcher (+ tests, screenshot `shell_switcher.png`)
- [x] fmt / clippy -D warnings / test green; release build has no warnings
- [x] Tried live against the real server (in daily use since 2026-11-27)
- [ ] Enlarge on the card → page (step 3)

## Decision log

- 2026-11-25 — Search uses `GET /Items?searchTerm=` (docs/04), not `/Search/Hints`: documented, and it answers with the same items as everything else.
- 2026-11-25 — The search button no longer grows in place, so the tab bar only keeps two buttons' room clear at its ends: at 1280 wide all eight preview libraries fit.
- 2026-11-25 — Escape goes back only when nothing has the keyboard, no menu is open, the switcher is closed and no dialog of the app's is up (`Shell::set_quiet`).
- 2026-11-25 — Trailer links come from server metadata: only `http(s)` with no spaces, quotes or control characters is handed to the system.

### Second round (owner's feedback after trying it, 2026-11-25)

- **No glass on glass:** the search field and the results are two separate pieces of glass, the results 10 pt under the field.
- **Results are posters** (new component `PosterCard`, in the gallery): the poster with its title and a second line under it, five to a row, two rows at most. Libraries show their own artwork (`Library::image_tag`); an icon stands in until a picture arrives. The app prefetches the posters when an answer arrives (`switcher::poster_key`).
- **It remembers the last search:** opened again, the same words and results. Escape and a click outside close it and keep the search; the field's clear button empties it.
- **Up and Down** move through the results; Left and Right stay with the text.
- **More contrast:** a new glass kind, `Glass::Bar` — frosted to at least `liquid::BAR_FROST` (0.8) whatever the glass setting, and darkened inside its rim (`liquid::BAR_DIM`). The tab bar (and the sidebar it opens into), the switcher's field and its results use it. The search and avatar buttons beside the bar are still the standard (clear) glass.

### Third round (2026-11-25)

- **Debounce for any input:** `TextField::debounce(seconds)` / `SearchField::debounce`, read with `text_field::settled(ui, &response)` (the frame typing paused) and `text_field::typing`. The timing itself is `ui/debounce.rs` (tested on its own). The switcher uses it (`tokens::switcher::PAUSE`, 0.3 s) instead of its own timer.
- **Searching shows a sweeping bar** along the top of the results: a new `Progress::sweep` (indeterminate, thin; still with motion off). Its slot is always there, so nothing moves when a search starts or ends.
- **Results stay** while a new search runs; they are replaced when the answer comes.
- **Primary and secondary results (the owner's split):** primary — series, films, music albums and artists — as posters, series first, after any library whose name matches; secondary — episodes, collections, songs, other videos — as rows with their picture (new component `MediaRow`, in the gallery). Two server queries run side by side (`PRIMARY_TYPES`, `SECONDARY_TYPES` in `shell/switcher.rs`), so episodes never crowd the primary ones out.
- **Tall results scroll** inside the panel, which stops `tokens::switcher::BOTTOM` above the window's bottom.
- Album and artist art is square but is cropped to the 2:3 poster for now.

### Fourth round (2026-11-25) — quick search vs. full search

The owner's split: **the quick switcher is for jumping to the main things; a full search page (not built yet) is for everything, with filters.** This supersedes the primary/secondary sections of the third round.

- **Rows: Series, Films, Music**, each one line of cards (seven at most), music as square covers (`PosterCard::square`). One server query per row, side by side (`switcher::QUERIES`), so each row fills. Episodes, collections, songs: full search page only. **Libraries are not results** — they are in the tab bar.
- **The loading light sits on the results' top edge** (a trackless `Progress::sweep(..).without_track()` between the corners), not floating inside.
- **No glitch opening and closing:** a Bar-glass capsule travels between the button and the field's place with the magnifier gliding along; the real field fades in at the end (and out first). The field has the keyboard from the first frame, so nothing typed straight after Ctrl+F is lost. (The glitch: the field's minimum width of twice its height stopped it at 88 × 44 pt, then it jumped to the 36 pt button.)
- **Search and avatar buttons are Bar glass**, like the bar beside them (`IconButton::glass`, `AvatarButton::glass`).
- `MediaRow` stays, for the full search page and episode lists; until then only the gallery shows it.

### Fifth round (2026-11-25)

- **Long titles scroll on hover:** a poster card's title that doesn't fit ends in "…"; with the pointer on the card it waits half a second, then scrolls round to show all of it (`tokens::poster::SCROLL_*`; not with motion off).
- **Music is albums only** (`MusicAlbum`).
- **A bigger switcher:** 880 pt wide at most (was 640), a little higher (10% down).
- **Right-click menus:** a new component, `ContextMenu` (in the gallery) — the drop-down list of a `Menu`, opened where the pointer is, attached to any response. It opens a frame after the right-click (on the click's own frame the list took that click for one "elsewhere" and closed). On the switcher's results: **Play** (films), **Details**, **Mark as watched / unwatched** (not albums), **Add to / Remove from favourites**. Marks show on the result at once and are sent to the server in the background (`Client::set_played`, `Client::set_favorite`: Jellyfin 10.9's `/UserPlayedItems/{id}` and `/UserFavoriteItems/{id}`); a cached detail page is dropped so it is fetched afresh. While a result's menu is open the switcher leaves the arrows, Enter and Escape to it.
- **Watchlist:** Jellyfin has none; favourites stand in. Seerr's watchlist can come with Seerr.
- Not yet: the right-click menu on the Home card grid and the detail page (the grid is the old `library.rs`, to be migrated); a keyboard way to open it (Shift+F10 / the menu key).

### Sixth round (2026-11-25)

- **Right-click menus arrive quicker:** a new motion preset, `PopQuick` (spring, 0.16 s, bounce 0.1; `Pop` is 0.26 s), for a menu opening at the pointer (`popup::show_arriving`).
- **No more menus behind the glass:** an open pop-up list keeps itself on top (docs/13 L-0022).
- **The search bar bounces:** it opens on `Bouncy` (the glass-morphing preset) and closes on `Snappy`, and the field itself follows the spring — past its size and back (`morphed`), where before only the travelling capsule moved and was already hidden by the time it overshot. The results stay a quiet `pop` (the owner: they don't need a big animation).
- **Clicks inside the switcher no longer close it** — on the field's padding or the results' empty glass; only a click on the dimmed page does (`clicks_inside_the_switcher_leave_it_open`).

### Seventh round (2026-11-26)

- **Quicker, shorter bounce:** a new motion preset, `Morph` (spring, 0.3 s, bounce 0.22), for the search button growing into its field and back — `Bouncy` (0.5 s, bounce 0.3) was too slow and bounced too long. Used both ways now.
- **The button bounces as it lands back:** the spring's undershoot past the button swells it round its middle (`morphed`, below zero); the plain button only returns once the spring has come to rest (it used to replace the capsule the moment the spring first reached zero, cutting the bounce off).
- **Keyboard (the owner's layout):** from the field, Down or Tab goes into the results; Left/Right move along a row, Down/Up to the row below/above keeping the column (Up from the top row back to the field), Tab/Shift+Tab through them in order (Shift+Tab from the first back to the field). Typing returns the keyboard to the field. The field keeps the focus throughout (a focus-lock filter), so Tab moves through the results, not off the field. Pure and tested: `moved`. Note: a key asked for without Shift matches it with Shift too in egui, so Shift+Tab is checked first.

- **It wobbles in flight (2026-11-26):** the glass travelling between the button and the field stretches with its speed (longer and thinner, `tokens::switcher::STRETCH`), and when it stops swings the other way on the `Wobble` spring and settles round — the slider knob's squash and stretch. The plain button returns only once both the flight and the wobble have come to rest.
- **The one-frame flash on closing (2026-11-26):** measured headless — the plain button and the flying glass took turns for a few frames while the wobble swung through zero (its position near zero, its speed not). The button now waits for the wobble's speed too, and once back stays until the switcher opens again (`landed`). Guarded by `closing_hands_back_to_the_button_once`.

### The full search page (2026-11-26)

- **What it is** (`shell/search_page.rs`, drawn by the shell; `Route::Search`): a back button and a search field (debounced, its own words kept while the app runs), filters under it — All, Series, Films, Albums, Episodes, Collections, Songs (a `Segmented`) — and the results. Under **All**: a section per kind, one row of posters (covers for albums) or up to four rows with a picture (episodes, songs), each with **Show all**, which picks that kind's filter. Under a **kind**: a grid of up to 60. Right-click menus, keyboard as the switcher (Down/Tab into the results, arrows by row and column, Enter, Escape back to the field and from the field back a page); a light runs along the field's bottom while it searches.
- **Getting there:** "See all results" under the switcher's rows (always there once something is typed), Shift+Enter in the switcher, Ctrl+Shift+F anywhere (checked before the switcher's Ctrl+F, which would match it too).
- **Server:** All asks once per kind, six side by side (`tokens::search_page::EACH` each); a kind asks once (`LIMIT`). The request carries its `Scope` (the switcher, or the page with its filter), and so does the answer.
- **Shared now:** `shell/results.rs` (result kinds and items, the right-click menu, filters, scopes, drawing lines of results — posters, covers, rows with a picture) and `ui/grid_keys.rs` (moving the keyboard through rows of results). The switcher and the page both use them; `switcher.rs` went from ~1,050 lines to ~850.
- **Not yet:** paging past 60, sorting, people, Seerr's "Not in your library" with Request.

### The search page, cleaned up, and one click to either search (2026-11-26)

- **The owner:** the page felt messy and unclear, and reaching it took two clicks; most people will use quick search, but both should be easy to reach.
- **A setting, Settings → "The search button opens": Quick search / Search page** (`config::SearchButton`, default quick, kept in the config). **A right-click on the button opens the other one.** Ctrl+F is always quick search, Ctrl+Shift+F always the page. The switcher now only reports the press (`switcher::Press::{Usual, Other}`); the shell decides.
- **Settings is a real page** (`shell/settings.rs`, drawn by the shell like the search page): back in the corner, a title, and rows on the page itself — the choice in them is glass, so no panel under it (no glass on glass).
- **The page's layout:** back alone in the top-left corner; the field centred, as wide as the quick switcher's and in the same Bar glass; the filters one centred row, each with an icon (`Filter::icon`); the results in a centred column (`tokens::search_page::COLUMN`), section headings larger and in full white (`results::Headings::Large`), sections further apart; an empty page is a centred icon and one line (what to do / searching / nothing found).
- **`draw_lines` takes a `Grid`** (card width, gaps, heading size) instead of loose numbers.

### Filters on the search page (2026-11-26)

- **The owner asked** whether Jellyfin can filter by more than kind (year, tags…), and chose a row of filters for the search page.
- **What's there** (`shell/refine.rs`), one centred row under the kinds: **Year** (a decade — Jellyfin's `years`), **Genre** (a chip that opens a popover of genre chips, any number of them — `genres`), **Watched** (watched or not / unwatched / watched / in progress — `isPlayed`, `filters=IsResumable`), **Favourites** (a chip — `isFavorite`), **Sort** (best match / name / newest / recently added / top rated — `sortBy`, `sortOrder`), and **Clear** once anything is set. Every change searches again.
- **Filters alone can search:** with no words but a filter that narrows (not the order alone), the page browses — "all the 1990s dramas". The API sends no `searchTerm` then.
- **What's offered comes from the server:** `GET /Items/Filters` for the kind showing (genres, years → decades), asked once per kind, on a frame with nothing else to ask. If it fails, every decade back to the 1930s is offered and the genre chip is hidden.
- **New:** `api::ItemFilter` / `Sort` / `SortBy` / `FilterOptions` and `Client::filter_options`; `Client::search` takes a filter. A **`Chip`** component (in the gallery): glass on the page, plain inside a popover (no glass on glass).
- **Keys:** while a filter's list or the genre popover is open, Escape and the arrows are theirs — the field doesn't take the keyboard back, the results don't move, and Escape doesn't leave the page (docs/13 L-0023).
- **Not done:** tags, age rating, studios, people (people belong in the results, not a filter); a year range finer than a decade; filters on the library pages (they're placeholders still — the same `Refine` row should serve them).

### Placeholders while pictures load, art dev tools, and the lens (2026-11-26)

- **The owner:** covers are plain grey while they load — show a rough version of them first; build dev tools for it; and the tab bar's lens moves when the current tab is only pressed, where it should move only when dragged to another.
- **Placeholders are each picture's `BlurHash`** — Jellyfin sends one per image (`ImageBlurHashes`, by kind then tag; `BaseItemDto::primary_blur_hash`). Decoded by our own `blurhash.rs` (the published format, ~100 lines — no crate) to 32×32 and stretched over the poster's place: a hash is drawn to any shape. Cached per hash in the `ImageStore` (`ImageStore::placeholder`), at most `tokens::art::BLURS_A_FRAME` (12) decoded a frame; the count resets itself on each new frame (it first relied on the app's `upload_ready` call, which the headless harness doesn't make — the test caught it).
- **Where:** `PosterCard::placeholder` (search results and the switcher: the picture fades in over the likeness on `Preset::Fade` when it arrives while showing; a card first seen with its picture shows it at once), and the Home grid's `texture_for` (the likeness before the generated gradient). Not yet on `MediaRow` (episode stills), the detail page's backdrop, or the splash's poster wall.
- **Dev tools:** the art-loading controls (now in the F1 dev menu, below) — hold art, placeholders on/off, slow fetch, reload art, counts — and `KOI_ART` for runs (docs/14 §14.7). The poster card's gallery entry shows a loading card.
- **The lens:** `state::Hold` now knows where the press began and whether it has become a drag (`tokens::liquid::DRAG_START`, 6 points). A press leaves the pill where it is (it swells into the lens in place); a drag that began on the current tab moves the pill *from where it was grabbed*, without a jump; one begun on another tab brings it under the pointer, as before. Letting go chooses under the pill (or under the pointer for a click). Same in the tab bar and the segmented control (`pressing_the_current_option_leaves_the_pill_where_it_is`).

### Back and forward in the bar; the lens follows a press (2026-11-26)

- **The lens, as the owner put it:** a press on the current tab leaves it where it is; a press on another tab moves it there, lined up with that tab; a drag then moves it with the pointer from there. Letting go chooses under the pill. `state::Hold::pill_centre` / `chosen_at` take "the centre of the option at this position"; tab bar and segmented control alike.
- **Back and forward live in the bar:** two chevron buttons (Bar glass) at the top left, on the bar's line — beside the sidebar when it is open — greyed when there is nowhere to go. The detail, search and settings pages lost their own back buttons (`detail::Action::Back` is gone).
- **The history is a browser's** (`nav::History`, `nav::Location` = a place plus the pages on it): choosing a tab, opening a page or the search page each add a step; back and forward go through all of them; going somewhere new forgets the way forward; 100 steps kept. Keys: Alt+Left / Alt+Right and the mouse's back and forward buttons; Escape still goes back from a page on top of a tab's.

### One dev menu, remembered; maximized at launch (2026-11-26)

- **F1 dev menu** (`dev_menu.rs`) replaces the glass panel (which showed only on Home) and the F5 art window: Glass, Art loading, Frame readout. Everything in it — and whether it is open — is saved to `dev-tools.toml` in the cache folder (on the persist thread, once nothing is being dragged) and read back at launch. A scenario run uses the defaults and saves nothing.
- **The frame readout (F3) can be dragged**; its position and mode are remembered with the rest; "Put it back in the corner" in the menu resets it.
- **The window starts maximized** (not borderless fullscreen: title bar and taskbar stay). A scenario still sets its own size.

## Verification

- `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test --workspace` green (215 app tests, API tests incl. 4 new). `cargo build --release` with no warnings.
- Headless, the search page: Ctrl+Shift+F opens it (not the switcher) and asks for everything; an answer shows a section per kind; a section's Show all picks its filter and asks again for that kind; Escape from the field goes back. Screenshot `search_page.png`.
- Headless (`shell/tests.rs`): the switcher opens from its button and Ctrl+F, asks the server once typing pauses, lists a library match and a film, Enter opens the film's page, Escape goes back, Escape closes an empty switcher; the detail page's Resume asks to play, Trailer asks to open the link, Back goes back.
- Headless, the setting: choosing "Search page" in Settings asks the app to keep it; with it set the button opens the page; a right-click on the button opens the page with the default setting. Screenshots `settings_page.png`, `search_page_empty.png`, `search_page.png` (redone). 251 tests in the workspace.
- Headless, the filters: the page asks what it can filter by; Favourites alone searches with no words; a genre chosen in the popover is sent; Escape closes the popover and stays on the page; Clear takes everything off. API tests check the filters reach the server as its own parameters, and that `/Items/Filters` is read. Screenshot `search_page_genres.png`. 257 tests in the workspace.
- Headless, placeholders: results with a hash show its blurred likeness, one with a broken hash the grey icon (`switcher_placeholders.png`); the decoder against the format's sample hash; the lens test above. 262 tests in the workspace. **Not checked against a real server:** that Jellyfin's list responses carry `ImageBlurHashes` without asking (they did in every version checked by memory, not by a request).
- **`/Items/Filters` not tried against a real server yet** — it is the older of Jellyfin's two filter endpoints (the newer, `/Items/Filters2`, gives no years); if a 10.11 server refuses it, the page falls back as above.
- **Not tried live yet.** The backdrop and logo are only seen with real images from the server.

## Resume here 👈

Merged and in use. Left:
1. Search: paging past 60 results.
2. "Enlarge" on the Home detail card, growing it into the detail page.
3. Seerr's "Not in your library" section with Request — needs the Koi Enhanced server plugin (STATUS "Planned").
4. Home's cards onto `shell/results.rs`'s `draw_lines` / `ui::grid_keys`, so they get right-click menus and keyboard movement (tracked in [features/0014](0014-home.md)).
5. Unchecked from the earlier list: the scrim's faint vertical bands on a black page with no backdrop (`crates/app/tests/snapshots/detail_page.png`).

## History

### Resume note as of 2026-11-26

Built and tested headless. Next:
1. Owner tries it live: search a film, open its page, Resume, Trailer, back; judge the Bar glass's contrast over real artwork (`BAR_FROST`, `BAR_DIM` in `ui/tokens.rs`).
2. The scrim shows faint vertical bands on a black page with no backdrop (`detail_page.png`); check over a real backdrop before tuning.
3. The search page is built and cleaned up, with the search-button setting and filters (above): owner tries it live — check that the genre list and decades come from the server (the log says "couldn't load the search filters" if `/Items/Filters` failed). Then paging past 60, and Seerr's "Not in your library" section with Request.
4. Step 3: "Enlarge" on the detail card, growing it into the detail page.
5. Move the Home grid onto `results::draw_lines` / `grid_keys` when it is migrated (features/0008 §5), so it gets right-click menus and keyboard navigation too.
