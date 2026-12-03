# Feature status board

One line or three per feature: what is true today, and what is left. Checked against the code and `git log` on 2026-11-29 (branch `claude/crate-split`, which moves the design system and the video engine into their own crates — `crates/ui`, `crates/player`, `crates/perf`; [ADR-0012](../docs/decisions/0012-crate-layout.md)). Each feature file has the detail and a **Resume here** at its foot. Update this board whenever a feature's status changes ([AGENTS.md §5](../AGENTS.md)).

_Last updated: 2026-12-03._

"Live" below means used against the real Jellyfin server (v12). "Headless" means checked by `cargo test` and scenarios only.

## In progress

Built and merged into `main`, with real work or a live check still open.

| # | Feature | File | State |
| --- | --- | --- | --- |
| 0008 | UI foundation: components, motion, dev gallery | [0008](0008-ui-foundation-and-motion.md) | Built and in use by every screen: 28 components in `crates/ui/src/ui/components/`, `ui::motion`, tokens, the gallery (F2). **Left:** the step 9 sweep (the player still uses egui's own `animate_bool_with_time`), scenario steps for the gallery, the `docs/15` rewrite. |
| 0010 | Watch together (SyncPlay) | [0010](0010-watch-together.md) | Merged 2026-11-29; used live with two windows. Server WebSocket, SyncPlay clock and group machine, Watch together button and popover, members row, notices, Rejoin bar. **Left:** measurement against the targets, next episode in a group, permission handling, Discord joining; starts run ~1.4 s late (inflated ping). |
| 0011 | Setup and sign-in (server first, then password or Quick Connect) | [0011](0011-setup-and-sign-in.md) | Merged; password sign-in used live. **Left:** Quick Connect and its expiry tried live; a scenario step that types. |
| 0012 | App shell: library menu, search, account menu | [0012](0012-app-shell.md) | Merged; used live every day. **Left:** library pages are still placeholders (`shell::placeholder` for `Page::Library`). |
| 0013 | Detail page, back history, quick switcher, search page | [0013](0013-detail-page-and-quick-switcher.md) | Merged; used live. **Left:** search paging past 60 results, "Enlarge" from the card into the page, Seerr requests (needs the server plugin). |
| 0014 | Home | [0014](0014-home.md) | Merged; used live: hero, Continue watching with Next up, a shelf per library, the detail card. **Left:** right-click menus and keyboard movement on Home's cards; tests for `HomeData::build`. |
| 0015 | The player | [0015](0015-player.md) | Merged; used live. Controls on glass, chapters, trickplay, tracks, speed, full screen; playback reported to the server (`playstate.rs`). **Left:** `PlaybackInfo` and transcoding (quality is "Original" only), marking watched past ~90 %, track indices in the reports, media keys. |
| 0017 | Skip intro/credits, Next episode, the player's episode list | [0017](0017-skip-and-episodes.md) | Merged; the episode list and the end-of-file fix tried live. Automatic skips as a segment begins after a 5 s heads-up X, and keeps a season's first intro and last credits. **Left:** real Intro Skipper segments on the test server (times, the season-premiere filter, Automatic). |
| 0019 | Releases, the Windows installer, updates | [0019](0019-releases-installer-updates.md) | Built and tested locally. **Left:** the release workflow has never run on GitHub; no tag exists yet; the update flow is untested end to end. |
| 0020 | Discord Rich Presence, and joining from Discord | [0020](0020-discord-rich-presence.md) | Presence merged (local IPC, no new crates): Watching *title*, poster, time left. **Left:** Playing with a party while in a group, joining from Discord (the Settings switches are in 0023). |
| 0021 | Several accounts, a window per account | [0021](0021-accounts-and-windows.md) | Merged 2026-11-29; two windows as two users used live. **Left:** a recorded live check of the accounts dialog and the shared account list across windows. |
| 0022 | Releases: channels, portable builds, one-command setup | [0022](0022-release-channels.md) | Built 2026-11-29: tags `vX.Y.Z` → releases, nightly betas `X.Y.Z-<commit>`, Settings → Updates; installer + portable zip (x64); `cargo run -p xtask -- setup`; Linux/macOS compile checks in CI. Not run on GitHub yet; ARM64 next. |
| 0023 | Settings, the welcome tour, the setup | [0023](0023-settings-and-welcome.md) | Built 2026-11-29: Settings centred with section tabs and flat groups; a spotlight tour over Home and a film's page; then a full-screen setup on the real player (Big Buck Bunny, muted) with live examples and the logo building as its progress. Reworked 2026-12-01 (headless): one row shape everywhere; Playback, Browsing, Appearance, Discord, Server, Storage, Updates, About; sections and the detail card are steps in the back history; Storage with a usage bar and folders; Updates with notes and Update now, nudged from the avatar instead of a dialog. **Left:** trying it live; Discord invites does nothing until joining from Discord exists. |
| 0024 | What's next, over the credits | [0024](0024-credits-whats-next.md) | Built 2026-11-30: in a marked credits segment the picture shrinks to the top left; a film shows Jellyfin's similar picks (a pick plays at once), an episode the next one with its countdown; Watch credits puts it back. **Left:** not yet tried live. |
| 0026 | Library pages, poster size, navigation choices | [0026](0026-library-pages-and-nav.md) | Built 2026-11-30: a library's page with filters and endless scroll, a poster-size setting, and choosing which libraries the top bar lists. **Left:** trying it live. |
| 0030 | Remote control, device info, honest sessions | [0030](0030-remote-control-and-device-info.md) | Built 2026-11-30 (headless): a cast target (play, transport, volume, streams from another session), a Cast button that sends a film to another device and drives it, the device profile and stream numbers in the reports, the stop reported when the window is closed with its X, watched marked past 90 %. **Left:** trying it live; a queue; recovering from a crash. |
| 0032 | Type and glass: one scale, three text colours, two glasses | [0032](0032-typography.md) | Built 2026-12-03, rules in [docs/19](../docs/19-TYPE-AND-GLASS.md): eleven roles on one scale (`tokens::text`); text at three strengths that follow the appearance (`color::primary()` …, `color::on_picture` on pictures); glass only above the content, Regular and Clear, the setting matched to iPadOS 26's Clear ↔ Tinted slider, with a dim in the shader that follows the picture; a Text size setting after Dynamic Type; a guard test (`type_guard.rs`). Verified: the guard and material tests pass; Settings and menus seen at the largest size. **Left:** checking every screen at Default and Largest text size and the glass over bright pictures. **Open:** the default glass setting. |
| 0033 | Light mode | [0033](0033-light-mode.md) | **Alpha** (marked so in Settings). Built 2026-12-03: Settings → Appearance → Dark or light (Dark by default; Light; Auto follows Windows live), the palette as mode-aware functions, Regular glass lifted toward white in the shader, white knobs with a shadow. Swept screen by screen in the real app in both modes (preview data) and fixed; controls on pictures are drawn as dark mode (`color::drawn_as`); the stress page costs the same in light as in dark and as before the dim. **Left:** the screens that need a server or typing (skip, credits, watch-together, notices, search results) seen live. |
| 0034 | Tab bar and toolbars, Apple's way | [0034](0034-tab-bar-and-toolbars.md) | Built 2026-12-03 from the HIG and WWDC25/26, rules in docs/15 §15.8: at most five tabs and no More; search on a round glass of its own beside the bar (the sidebar's corner when open); a tab kept marked on its item pages; back and forward on one piece of glass; a shadow under every piece; the top row dims while the window is inactive; the sidebar's current row semibold. Search's glass is one piece at rest, pressed and on its way to the field and back. Verified by tests, snapshots and in the real app. **Left:** the page under the bars with a soft edge; 44-point hit areas. |
| 0025 | Watched check, mark watched, Koi Enhanced | [0025](0025-watched-and-enhanced.md) | Built 2026-11-30: a blue check on every watched card, a mark as (un)watched toggle everywhere (optimistic, reverted on failure, server pushes shown), `GET /KoiEnhanced/Info` and Settings → Enhanced. **Left:** not yet tried live; the plugin's real answer. |

## Planned

| # | Feature | File | State |
| --- | --- | --- | --- |
| 0009 | Quality selector (resolution first, then High / Medium / Low) | [0009](0009-quality-selector.md) | Built 2026-11-30 (headless): the server transcodes to HLS (`PlaybackInfo`), a quality panel in the player (Original, Auto, resolution, tier), a speed test whose result is kept and what Auto goes by. **Left:** trying it live (the server's parameter names, subtitles and audio in a transcode, 4K and HDR). |
| 0031 | Casting to Chromecast, AirPlay, DLNA | [0031](0031-casting-to-devices.md) | Planned 2026-11-30; nothing built. Needs transcoding (0009) first for most devices, and a decision on how the device is given the video. The Cast button already lists the user's own Jellyfin sessions (0030). |
| — | Watchlist | none yet | Proposed in [ADR-0014](../docs/decisions/0014-watchlist.md): a private Jellyfin playlist, watched entries leave it (Undo), a series stays until finished; Koi Enhanced removes on the server's played event. |
| — | Library pages | none yet | `GET /Items?ParentId=…` into a poster grid, replacing the placeholder (0012). |
| — | Koi Enhanced server plugin | its own repository | Our own Jellyfin plugin, usable by any client: who is ready or still watching in a group, a watchlist that drops what you watched, Trakt and Letterboxd linking users do themselves, ratings, Seerr/*arr requests, upcoming episodes. **Everything about it is in its repository** (`../koi-enhanced-plugin`): `docs/SPEC.md` (features, endpoints, fallbacks, what clients tell users and admins) and `docs/decisions/`. Skeleton only; nothing designed there is built. Koi's side: a Koi Enhanced section in Settings (features/0023, future). |

## Done

| # | Feature | File | State |
| --- | --- | --- | --- |
| 0001 | Server connection and username/password login | [0001](0001-server-connection-and-login.md) | Done. The `api` sign-in, keychain and session restore are in use; the plain login form was replaced by 0011. |
| 0005 | Minimal playback MVP | [0005](0005-player-mvp.md) | Done; superseded by 0015. The mpv render API on the UI thread is still how video is drawn (`crates/player`). |
| 0006 | UI reset, the card grid and its expand-to-detail | [0006](0006-ui-reset-and-card-grid.md) | Closed. The reset happened; the card grid (`library.rs`) was replaced by Home (0014) and deleted; the trailer preview was removed (0013). What lasts: the mpv lag fix, the control/events threads and ADR-0006. |
| 0007 | Agent test harness (headless tests + scenarios) | [0007](0007-agent-test-harness.md) | Done. `cargo test` and `cargo run -p koi -- --scenario <name>`; no scripts. |
| 0016 | Glass: accuracy fixes and the shared backdrop | [0016](0016-shared-glass-backdrop.md) | Done, merged 2026-11-27 (ADR-0010). One frost rule, the Glass slider in Settings. |
| 0018 | The name Koi, and its logo | [0018](0018-koi-name-and-logo.md) | Done, on `main`. |

## Dropped or superseded

| # | Feature | File | State |
| --- | --- | --- | --- |
| 0002 | Design system ("jelly" theme) | [0002](0002-design-system.md) | Dropped 2026-11-23. Its code and the `design/` folder are deleted. Replaced by 0008. |
| 0003 | Liquid Glass material | [0003](0003-liquid-glass-material.md) | Superseded. The shader survived the 2026-11-23 reset (0006) and lives on as `crates/ui/src/widgets/glass.rs`, reworked by 0008 and 0016; the shell it was wired into is gone. |
| 0004 | Apple-native shell (custom titlebar, tab bar) | [0004](0004-apple-native-shell.md) | Dropped in the 2026-11-23 reset (0006). The shell that exists now is 0012's. |

---

**Legend:** Planned → In progress → Done (or Dropped). See [AGENTS.md §5](../AGENTS.md) for the workflow and [README.md](README.md) for conventions.
