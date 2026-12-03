# Feature 0025 — Watched check, mark watched, Koi Enhanced detection

- **Status:** Built (2026-11-30). Not yet tried live; no server has the plugin, so its real answer is untested.
- **Milestone:** after M5, daily-driver features ([docs/07](../docs/07-ROADMAP.md))
- **Last worked by:** a side session on 2026-11-30
- **Related docs:** the plugin's `docs/SPEC.md` §2 and §4 (`../koi-enhanced-plugin`), [0023](0023-settings-and-welcome.md), [docs/15 §15.5](../docs/15-DESIGN-SYSTEM.md) (glass rules)

## Goal

Every card says when something is watched, one click marks it either way on any item, and Settings says what the Koi Enhanced plugin adds on this server.

## Scope

**In scope:** the watched check on poster and wide cards (Home shelves, search results, the quick switcher, episode stills) and the hero; "Mark as watched / unwatched" in every card's right-click menu and as a button on the detail card and page; `GET /KoiEnhanced/Info` and Settings → Koi Enhanced (its own section under *Koi* since 2026-12-03, features/0023).

**Out of scope:** any Koi Enhanced feature itself (none exists in the plugin yet). Rows with a small picture (episodes and songs in search results) have no check yet.

## Design / approach

- **One check:** `koi_ui::ui::watched_check` (a solid accent disc with a white check, a darkened hairline for pale art; sizes in `tokens::poster::WATCHED*`). Not glass, so it reads the same flat. `PosterCard::watched(bool)` draws it; the episode still and the hero's "Watched" line use the same function.
- **One truth:** `app/src/watched.rs`. A card carries `MediaCard::played` (the item's `UserData.Played`; a series' own flag). What is shown is `watched::is(ctx, id, carried)`: a mark made since loading wins. Stored in the egui context, so any widget can ask without being handed state.
- **Toggling:** `watched::toggle` shows the change at once and queues an ask; the app sends the queue each frame (`send_watched_asks` → `mark` → `set_played` on a Tokio task). A failure arrives as `AppEvent::MarkFailed`, the mark is reverted and a notice shows. Search's menu (`Act::Watched`) takes the same path.
- **Server pushes:** `Event::UserDataChanged` now carries `(id, played)`; each is `watched::set`. All marks are forgotten on reconnect and on leaving a session.
- **Koi Enhanced:** `api::koi_enhanced` (`Client::koi_enhanced() → Option<Info>`, `404` = none; unknown ids, states and fields ignored; a missing id is `Off`). The app asks once in `enter_account` (with `GET /Users/Me` for `Policy.IsAdministrator`, new `UserDto::policy`), keeps `enhanced::Enhanced`, and `Enhanced::is_on(id)` is the helper for features. Settings gets an eighth section, "Enhanced", with the spec's §3 features, a state beside each, and the §4 wording once per state in use.
- No new dependencies.

## Task checklist

- [x] `api`: Info + wiremock tests
- [x] Shared check in `koi-ui`; `PosterCard::watched`
- [x] `MediaCard::played`; Home shelves, hero, search, episode stills
- [x] Toggle: right-click on Home and search, detail card, detail page
- [x] Optimistic change, revert with a notice, server pushes
- [x] Detection per account; Settings → Enhanced
- [x] Tests: Info parsing (2), the toggle's optimistic revert (1), the feature's states (1)
- [x] Docs: this file, STATUS, 0023

## Decision log

- 2026-11-30 — The marks live in the egui context, not in the app, so the many draw functions (Home, search, zoom, detail) need no new parameter.
- 2026-11-30 — A detail card opened from an episode shows its series but knows only the episode's state; its toggle then acts on the series and starts from "not watched" until a mark or push says otherwise.
- 2026-11-30 — The admin block says "coming soon" and gives no install steps: the plugin's repository is not published (spec §4: until then, no steps).
- 2026-11-30 — The check is `ui/watched_check.rs`, not under `components/`: the gallery test requires an entry for each component file, and it is a mark, not a control.

## Verification

`cargo test --workspace` green; snapshots `detail_page`, `settings_*` updated and looked at (the new eye button, the new "Enhanced" tab), `settings_enhanced` added. `cargo clippy -D warnings` reports one error, in `home/zoom.rs` (`show` is 103 lines), caused by the search-card zoom edit that was already uncommitted in the tree, not by this feature. Not verified: a real server with the plugin; the check and toggle on a live library.

## Resume here 👈

Built. Left: try it live; give episode/song rows in search a check; once the plugin answers with features, show real states (and the Link buttons for Trakt and Letterboxd). When the plugin's repository is published, show the §4 install steps to admins.
