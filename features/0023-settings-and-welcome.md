# Feature 0023 — A real Settings page, the welcome tour, and the setup

- **Status:** Built 2026-11-29 (third round); not yet tried live.
- **Milestone:** polish of what exists (see [docs/07-ROADMAP.md](../docs/07-ROADMAP.md))
- **Last worked by:** agent on 2026-11-29
- **Related docs:** [docs/15](../docs/15-DESIGN-SYSTEM.md), [features/0016](0016-shared-glass-backdrop.md) (Glass), [features/0017](0017-skip-and-episodes.md) (skipping), [features/0020](0020-discord-rich-presence.md) (Discord), [features/0022](0022-release-channels.md) (Updates)

## Goal

From 2026-11-29: a real Settings page, a welcome tour, and a preference setup. After two rounds of feedback:

- The tour and the setup are separate. The tour comes first and guides with highlights; then the setup.
- The setup runs the real player, muted, on Big Buck Bunny, with live examples, and shows its progress with the logo building itself and switching its screen on.
- Settings is one centred column with section tabs along the top; groups are a flat fill, not glass ("too much"); the wording is plain.

## What was built

**Settings** (`shell/settings.rs` + `settings/{rows,sections,preview}.rs`): a centred column; the sections as a segmented control with icons at its top (General, Playback, Subtitles, Appearance, Discord, Updates, About); under it the chosen section, in groups on a flat fill with a hairline between rows.

- General: what the search button opens, and what opens when you open something — both option cards.
- Playback: intros and credits (show a button / skip automatically / don't skip); autoplay next episode.
- Subtitles: server default / my language / off; the language; the size (mpv `sub-scale`).
- Appearance: a live glass preview; the glass slider in five named stops; Motion. (The "Match Windows" switch was removed 2026-11-29; the older hidden config key `glass_ignores_system` is untouched.)
- Discord: Rich Presence on/off (live); show for films / shows / music; show when paused; show poster; allow join requests.
- Updates: Stable/Beta; the current version and Check now, which asks GitHub in any build (a dev build never installs) and says so in the notice at the top, as watch together does; the row shows it too (a spinner, then up to date / an update is available / couldn't reach GitHub / dev builds don't update — `update::Status`).
- About: the logo, the version, Welcome tour, Setup, Log files.

**The tour** (`welcome.rs` + `welcome/spotlight.rs`): the first time someone is signed in, once Home has loaded. The window darkens but for a rounded hole round one real part, with an accent ring and a glass card beside it. Steps: welcome; the library bar; Featured; Continue watching; watch together, search and your account (left to right, as on the screen); then a film, opened the way the user's setting opens things: by default its detail card (details, Play, Enlarge), else its page (details, Play, going back); then the player, full screen, on the demo film (`crate::demo`: Big Buck Bunny, muted, its controls kept up) — play and the volume, the timeline, audio and subtitles, Skip intro; last, a card that leads into the setup. The tour always goes on into the setup, also when replayed from Settings (2026-11-29). Home's parts that aren't on the screen are passed by at once (this was the jump to the middle); while the film's page loads, the step before stays up. Skip or Escape ends it.

**The setup** (`first_setup.rs`): after the tour the first time (`Config::setup_seen`), or from Settings → About. On the sign-in screen's grey wall, the card in the middle walks through four steps (intros and credits with autoplay; subtitles with a sample line at the size chosen; glass; Discord with a sample status).

1. Intros and credits, autoplay next: the real Skip button (or the skip itself, on Automatic), on the film behind.
2. Subtitles: mode, language and size, with a sample subtitle line at the chosen size.
3. Glass: the stepped slider; the player's controls and the card change as you drag.
4. Discord: on/off and when paused, with a sample status card.

The logo at the top of the card builds a part per step (`brand::koi_building`: the K, the lens, the I). Done plays the finale: the card fades, the film darkens, the logo flies from the card to the middle and its beam turns the screen on, "You're all set" comes under it; then the setup closes and the logo fades while a circle with a light rim opens from the O onto Home (`FirstSetup::opening`; a giant drop of glass glitched as it grew, 2026-11-30). The tour's player part is two steps: the player's bar, and its tracks. The player's controls work (pause, seek, volume); Close ends the setup.

**Design system:** `OptionCard` (new); `Segmented::plain`, `Select::plain`; `slider::ends`; `tab_bar::last_rect`; tokens `settings::*`, `welcome::*`, `option_card::*`, `segmented::PLAIN_TRACK`.

**Player:** `Command::SetSubScale` / `player::set_sub_scale`; `Extras::autoplay_next`; `tracks::Preference`.

**Config:** `welcome_seen`, `setup_seen`, `autoplay_next` (on by default), `subtitles`, `subtitle_language`, `subtitle_size`; `[discord]` gains `invites`, `movies`, `shows`, `music`, `while_paused`.

## Task checklist

- [x] Settings: centred, tabs along the top, flat groups, plain wording
- [x] The tour: separate, ends after the film's page, no jump to the middle
- [x] The setup: real player on Big Buck Bunny, muted, with examples; the logo as its progress
- [x] Headless tests: `shell::tests::settings_switch_discord_off_and_show_the_tour_again`, `welcome::tests` (two), `first_setup::tests` (two); screenshots `settings_*`, `welcome_spotlight`, `first_setup_subtitles`, `first_setup_finale`
- [ ] Discord invites: stored only until joining from Discord (features/0020) exists
- [ ] Tried live (the setup's film needs the internet)

## Decision log

- 2026-11-29 — Tour first, then setup. Replaying the tour from Settings does not run the setup after it.
- 2026-11-29 — The setup's film: Big Buck Bunny (CC BY) from Wikimedia Commons, 1080p VP9 at ~3.8 Mbit/s (archive.org's 720p at 0.8 Mbit/s was too soft). Blender's own server only offers zips now; Google's sample bucket refuses.
- 2026-11-29 — Secondary text on glass cards uses `color::PANEL_SECONDARY` (lighter); option cards wrap their line to two rows and cut the name short with "…".
- 2026-11-29 — Sections, setup steps and tour steps fade and rise in.
- 2026-11-29 — The setup's tests skip the player screen: with no mpv the video's paint callback leaves the headless frame black.
- 2026-11-29 — Settings' groups are a flat fill, not glass (glass there was too much).
- 2026-11-29 — Autoplay next episode is on by default (before, only Automatic skipping counted down).
- 2026-11-29 — Kind for Discord comes from `Detail::kind`: "Episode" is a show, a song or album music, anything else a film.

## Verification

`cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings` and `cargo test --workspace` green; the screenshots looked at. Not yet tried live.

## Resume here 👈

Built. Left: trying it live; wire `discord.invites` into joining from Discord when that is built. Not built: a start-page setting, resume/ask/start over, a preferred audio language.

Done (2026-11-30, [0025](0025-watched-and-enhanced.md)): the Koi Enhanced section — an "Enhanced" tab beside Updates, listing the spec's features with their state on this server; it waits for the plugin to list real features. What was planned:
Future (2026-11-30): a Koi Enhanced section in Settings. Users see what each feature does, such as Trakt or Letterboxd linking they do themselves, and that it needs the plugin on their server. Admins also see how to install it. The states and suggested wording are in Koi Enhanced's spec, §4 (`docs/SPEC.md` in `../koi-enhanced-plugin`). This waits for the plugin.
