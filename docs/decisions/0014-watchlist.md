# ADR-0014 — A watchlist: a Jellyfin playlist, with Koi Enhanced behaviour on top

- **Status:** Proposed
- **Date:** 2026-11-30
- **Deciders:** the owner, Claude
- **Related:** ADR-0011 (the Koi Enhanced server plugin, on branch `claude/competent-tereshkova-9e1c42`, not yet on `main`), [docs/04](../04-JELLYFIN-API.md) (the API), [features/0014](../../features/0014-home.md) (Home)

## Context

The owner (2026-11-30) wants a watchlist — things to watch later — that is not Favourites, and whose entries go away once they are watched.

Jellyfin has no watchlist of its own. What it has:

- **Favourites** (`IsFavorite` in the user's item data): one per user, the only "keep this" the official apps show. It means "I like this", not "I want to watch this", and nothing leaves it when watched.
- **Playlists:** per user, can be private, can hold films and episodes mixed, and every Jellyfin app shows them (`/Playlists`, `/Playlists/{id}/Items`).
- **Collections:** server-wide groupings everyone sees — not personal.
- **Likes** (`Likes` in the user's item data): stored, shown by no official app.

What "watched" means comes from the server: it marks an item played when playback stops past its resume limit (~90 %), and when someone marks it so, in any app. Koi sees its own playback end, and other apps' changes through the server's live connection (`UserDataChanged`) or when it next loads.

## Decision

We will keep the watchlist as **an ordinary private Jellyfin playlist** named "Watchlist", and give it, in Koi, the behaviour a watchlist needs — with the **Koi Enhanced plugin** (ADR-0011) doing the part only the server can do reliably:

1. **The list is a playlist.** Adding and removing are playlist calls; it syncs to every device and still shows, as a plain playlist, in other Jellyfin apps.
2. **Watched entries leave it.** Koi removes an item from the playlist once it is played — at once when it was watched in Koi (or marked so while Koi is open, via the live connection), otherwise when Koi next loads the list. A notice says so, with **Undo**.
3. **A series stays until it is finished.** A series added whole leaves once every episode is played (the series' own played flag), showing meanwhile the episode to watch next, as Continue watching does; an episode added alone leaves when it is played.
4. **Koi Enhanced, when installed, does the removal on the server** — on the server's own "played" event — so an item watched in another app leaves the list then, not only when Koi next opens. Without the plugin, Koi's own cleanup (2) is the whole of it; nothing else differs.

In Koi: a Watchlist row on Home, and an add/remove button on the detail card and page.

## Alternatives considered

- **Favourites as the watchlist** — nothing to build, but it mixes "I like this" with "I want to watch this", and an entry can't leave when watched without unfavouriting something the user may want kept. Rejected.
- **A list stored only by the plugin** — exact behaviour, but only Koi would ever see it, and it would need the plugin on every server. Rejected: the playlist works on any server today and loses nothing if someone uses another app.
- **A list stored only in Koi (the config)** — one device only, gone with the config. Rejected.
- **Likes as the flag** — per item and synced, but invisible elsewhere and not ordered. Rejected.

## Consequences

- **Positive:** works on any Jellyfin server now; visible in every Jellyfin app; the plugin only makes it better, nothing depends on it.
- **Negative / costs:** removal really removes (hence Undo); without the plugin, an item watched elsewhere stays until Koi next loads the list; Koi has to find its playlist by name (or remember its id) and must not take over a playlist the user made themselves with that name for something else.
- **Follow-ups:** a feature file when it is built; the plugin's part goes into ADR-0011 when that reaches `main`; decide whether a second Koi device on the same account could race the cleanup (removing twice is harmless).
