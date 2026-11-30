# ADR-0011 — A Koi server plugin that shows each watch-together member's state

- **Status:** Moved (2026-11-30)
- **Date:** 2026-11-28

Everything about Koi Enhanced now lives in its own repository, so that another Jellyfin client can build on it without reading Koi's docs. That repository is `koi-enhanced-plugin`, checked out beside this one at `../koi-enhanced-plugin`.

- **What the plugin does, for any client:** `docs/SPEC.md` there. It covers every feature, its endpoints, the fallback without the plugin, and what clients tell users and admins.
- **This decision, in full:** `docs/decisions/0001-syncplay-member-state.md` there. Its endpoint is now `/KoiEnhanced/SyncPlay/Members`; it was `/Koi/SyncPlay/Members` here.

Koi's own side stays in this repository: [features/0010](../../features/0010-watch-together.md) for watch together, and [ADR-0014](0014-watchlist.md) for the watchlist.
