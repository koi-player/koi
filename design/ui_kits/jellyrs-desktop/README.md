# JellyRS Desktop — UI Kit

An interactive, high-fidelity recreation of the JellyRS desktop client, composed entirely from the design system's own components and tokens.

## Run it

Open `index.html`. It loads React + Babel + Lucide (CDN), the design-system bundle (`../../_ds_bundle.js`), then the screens and shell.

## Flow

- **Home** — featured hero (`Dune: Part Two`), Continue Watching (wide cards w/ progress), Recently Added Movies, Trending Shows. Click a poster to open its detail; click a Continue-Watching card or any **Play** to open the player.
- **Library** — click *Movies / TV Shows / Films / …* in the sidebar for a filterable poster grid. Filter by genre with the `Tag` chips.
- **Search** — type in the top-bar search to filter the whole catalog live.
- **Detail** — backdrop, poster, metadata, `RatingStars`, genres, cast, and "More Like This". Back arrow (top bar) returns.
- **Player** — full-bleed surface with the glass transport bar: scrubbable `PlayProgress`, transport cluster, volume `Slider`, subtitle/audio/settings/fullscreen. Play/pause advances the simulated timeline. Chevron-down closes.

## Files

| File | Role |
|------|------|
| `index.html` | Loads everything; mounts the app. |
| `kit.css` | Layout & chrome (sidebar, top bar, hero, rows, detail, library, player). Uses design-system tokens only. |
| `data.js` | Mock library data (fictional sample titles). |
| `Sidebar.js` | Navigation rail + profile. |
| `TopBar.js` | Frameless window chrome: nav, search, window controls. |
| `Home.js` | Hero + horizontal media rows. |
| `LibraryScreen.js` | Filterable poster grid (also search results). |
| `DetailScreen.js` | Title page. |
| `PlayerScreen.js` | Video player surface. |
| `app.js` | Navigation state machine + Player overlay. |

Screens are plain-JS files containing JSX, loaded via `<script type="text/babel" src>` and exposed on `window.JRS_*`. They read design-system components from `window.JellyRSDesignSystem_4503c1`. Artwork is represented by deterministic gradient placeholders — drop real backdrop/poster URLs into `data.js` (and pass `src` to `PosterCard`) to use actual images.
