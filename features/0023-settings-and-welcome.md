# Feature 0023 — A real Settings page, the welcome tour, and the setup

- **Status:** Built 2026-11-29 (third round); Settings reworked 2026-12-01 (fourth round); not yet tried live.
- **Milestone:** polish of what exists (see [docs/07-ROADMAP.md](../docs/07-ROADMAP.md))
- **Last worked by:** agent on 2026-12-01
- **Related docs:** [docs/15](../docs/15-DESIGN-SYSTEM.md), [features/0016](0016-shared-glass-backdrop.md) (Glass), [features/0017](0017-skip-and-episodes.md) (skipping), [features/0020](0020-discord-rich-presence.md) (Discord), [features/0022](0022-release-channels.md) (Updates)

## Goal

From 2026-11-29: a real Settings page, a welcome tour, and a preference setup. After two rounds of feedback:

- The tour and the setup are separate. The tour comes first and guides with highlights; then the setup.
- The setup runs the real player, muted, on Big Buck Bunny, with live examples, and shows its progress with the logo building itself and switching its screen on.
- Settings is one centred column with section tabs along the top; groups are a flat fill, not glass ("too much"); the wording is plain.

## What was built

**Settings** (`shell/settings.rs` + `settings/{rows,sections,storage,updates,preview,reorder}.rs`): a centred column; the sections as a segmented control with icons at its top; under it the chosen section, in groups on a flat fill with a hairline between rows. Every setting is a row of one shape: icon, name, a line saying what the current choice does, and a switch, a plain segmented choice, a drop-down or a button at its end (no option cards: three cards for intros and credits stood out from every other setting).

The section is part of the route (`Route::Settings(Section)`), so choosing one is a step in the back history: Back goes to the section before, then out of the settings; the account menu's Settings opens the section last shown (`Shell::open_settings`).

- Playback: intros and credits (Ask / Skip / Off); autoplay next episode and its countdown; *While you watch*: what's next during credits, show end time, ratings; streaming quality (Original, Auto, each resolution and tier — the player's quality panel's setting, `Prefs::quality`); *Subtitles*: Server / My language / Off, the language, the size with a sample line.
- Browsing (was General, plus the libraries from Jellyfin): open items in Card / Page; the search button Quick / Page; poster size with its example (moved from Appearance); the libraries in the top bar, reordered by dragging and switched on/off.
- Appearance: a live glass preview; the glass slider in five named stops; Motion (Full / Reduced / Off). (The "Match Windows" switch was removed 2026-11-29; the older hidden config key `glass_ignores_system` is untouched.)
- Discord: Rich Presence on/off (live); show for films / shows / music; show when paused; show poster; allow join requests.
- Server (was Jellyfin): the server's name and address, its Jellyfin version with Supported / Older / Unknown, who is signed in with Accounts…, then Koi Enhanced (0025).
- Storage: the total and a bar split by kind with a key (its skeleton while measuring); each kind's size, Clear and a button that opens its folder (`storage::Ask::Open`, `Dirs::folder`); the picture cache's limit (`images::DISK_MOST_BYTES`); Clear all. Downloads shows only once it holds something. Measured again each time the section is shown.
- Updates: this version with what the last check found and when ("checked 3 minutes ago") and Check now; when a release is on offer, its version, channel, date and size, Update now (Get the zip for a portable Koi, nothing for a dev build), a progress bar while it downloads, its notes (`update::notes`: Markdown to plain lines, at most 12) and its page; the channel (Stable / Beta) and Check on start (`Config::check_updates`).
- About: the logo, the version, Welcome tour, Setup; Log files and Koi on GitHub.

**Updates elsewhere:** no dialog pops up when a release is found. The notice at the top says "Koi X is available" once; the avatar gets an accent dot and the account menu an "Update to Koi X" row at the top that opens Settings → Updates (`update::View::nudge`). Check now's notice shows only the answer, not "Checking…" first (the row has the spinner). The download's progress dialog and the failure dialog stay; Cancel or a failure puts the release back on offer (`Updater::offer_again`).

**The detail card in the back history:** a card opened is a step (`nav::Location::card`), so Back (the mouse's button, Alt+Left, the bar's button) closes it and Forward opens it again; its own Close, Escape or a click outside counts as a step back. The app reports what the card does each frame (`home::zoom::seen` → `Shell::card_seen`) and carries out what the history did (`Shell::take_card_change`); a card on its way to the player or a page, or still loading, is left alone.

**The tour** (`welcome.rs` + `welcome/spotlight.rs`): the first time someone is signed in, once Home has loaded. The window darkens but for a rounded hole round one real part, with an accent ring and a glass card beside it. Steps: welcome; the library bar; Featured; Continue watching; watch together, search and your account (left to right, as on the screen); then a film, opened the way the user's setting opens things: by default its detail card (details, Play, Enlarge), else its page (details, Play, going back); then the player, full screen, on the demo film (`crate::demo`: Big Buck Bunny, muted, its controls kept up) — play and the volume, the timeline, audio and subtitles, Skip intro; last, a card that leads into the setup. The tour always goes on into the setup, also when replayed from Settings (2026-11-29). Home's parts that aren't on the screen are passed by at once (this was the jump to the middle); while the film's page loads, the step before stays up. Skip or Escape ends it.

**The setup** (`first_setup.rs`): after the tour the first time (`Config::setup_seen`), or from Settings → About. On the sign-in screen's grey wall, the card in the middle walks through four steps (intros and credits with autoplay; subtitles with a sample line at the size chosen; glass; Discord with a sample status).

1. Intros and credits, autoplay next: the real Skip button (or the skip itself, on Automatic), on the film behind.
2. Subtitles: mode, language and size, with a sample subtitle line at the chosen size.
3. Glass: the stepped slider; the player's controls and the card change as you drag.
4. Discord: on/off and when paused, with a sample status card.

The logo at the top of the card builds a part per step (`brand::koi_building`: the K, the lens, the I). Done plays the finale: the card fades, the film darkens, the logo flies from the card to the middle and its beam turns the screen on, "You're all set" comes under it; then the setup closes and the logo fades while a circle with a light rim opens from the O onto Home (`FirstSetup::opening`; a giant drop of glass glitched as it grew, 2026-11-30). The tour's player part is two steps: the player's bar, and its tracks. The player's controls work (pause, seek, volume); Close ends the setup.

**Design system:** `OptionCard` (new); `Segmented::plain`, `Select::plain`; `slider::ends`; `tab_bar::last_rect`; tokens `settings::*`, `welcome::*`, `option_card::*`, `segmented::PLAIN_TRACK`.

**Player:** `Command::SetSubScale` / `player::set_sub_scale`; `Extras::autoplay_next`; `tracks::Preference`.

**Config:** `welcome_seen`, `setup_seen`, `autoplay_next` (on by default), `subtitles`, `subtitle_language`, `subtitle_size`; `[discord]` gains `invites`, `movies`, `shows`, `music`, `while_paused`; `check_updates` (on by default, 2026-12-01).

## Task checklist

- [x] Settings: centred, tabs along the top, flat groups, plain wording
- [x] The tour: separate, ends after the film's page, no jump to the middle
- [x] The setup: real player on Big Buck Bunny, muted, with examples; the logo as its progress
- [x] Headless tests: `shell::tests::settings_switch_discord_off_and_show_the_tour_again`, `welcome::tests` (two), `first_setup::tests` (two); screenshots `settings_*`, `welcome_spotlight`, `first_setup_subtitles`, `first_setup_finale`
- [x] Fourth round (2026-12-01): one row shape, sections in the back history, the detail card in the back history, Browsing / Server / Storage / Updates reworked, update nudges instead of a dialog; tests `shell::tests::back_goes_through_the_settings_sections`, `shell::tests::a_detail_card_is_a_step_in_the_history`, `update::tests::release_notes_read_as_plain_lines`; screenshots `settings_storage`, `settings_storage_measuring`, `settings_updates`, `settings_browsing`; `settings::tests::jellyfin_versions_read_as_supported_older_or_unknown`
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
- 2026-12-01 — Settings has no option cards: every setting is a row with its control at the end, its line saying what the current choice does. The setup keeps its cards (one choice per step, with room for them).
- 2026-12-01 — General is gone: its two choices joined the libraries and poster size in Browsing; the server's section is "Server" with the account in it.
- 2026-12-01 — A section is part of the route, and the detail card part of the location, so Back steps through them as a browser does; a card closed by its own Close is a step back, so Forward reopens it.
- 2026-12-01 — A found update no longer opens a dialog over what the user is doing: a notice once, a dot on the avatar, a row in the account menu, and Settings → Updates with Update now. Notices show only the final answer.
- 2026-12-01 — Settings speaks actively: a row's line says what the setting does, starting with a verb ("Choose what the player does", "Show when the video finishes"), and names are short ("Show end time"). Intros and credits is Ask / Skip / Off, in Settings and in the setup's cards alike. Storage draws its bar's skeleton while it measures, so nothing moves when the numbers come.
- 2026-12-01 — The libraries' rows animate their place within the list, not their place on the screen: as screen positions they chased the list with a spring whenever the page scrolled or the section rose in. They move only during a drag and for half a second after the drop.
- 2026-12-01 — The poster-size example draws posters at Home's own size (`home::POSTER_WIDTH` × the scale, Home's gap and corner), using posters already loaded (`ImageStore::loaded_posters`, which fetches nothing), and grows or shrinks to a new size.
- 2026-12-01 — The poster-size example shows only whole posters, centred inside the group: a poster cut at the group's edge spilled out of its box.
- 2026-12-01 — The top bar's libraries (hidden ones, order) are kept per server, by its address (`Config::libraries`, `[libraries."<address>"]`): one list for every server mixed servers that each have libraries of their own. The old `hidden_libraries` / `nav_order` move into every saved server's entry the first time (`Config::libraries_for`), and are not written again. Test: `config::tests::library_choices_are_per_server_and_the_old_ones_move_once`.
- 2026-12-01 — The glass preview's panel is drawn as the player's panels are (a soft shadow, darkened when clear, no rim): its bare rim read as a 1px border no panel in the app has. Its words are plain, as on the app's panels (the caption in `PANEL_SECONDARY`): the dark outline they had read as a black 1px border round the letters.
- 2026-12-01 — Settings → Server shows the server's Jellyfin version (`GET /System/Info/Public`, asked once after signing in) and whether Koi supports it: 10.11 and 12 supported, older "Older than Koi supports", newer or unreadable "Unknown" (`settings::Jellyfin::support`).
- 2026-12-01 — Streaming quality is in Settings too; the player's quality panel changes the same setting (`set_quality` keeps the shell's copy in step).

## Verification

`cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings` and `cargo test --workspace` green; the screenshots looked at (2026-12-01: every section, Storage and Updates with made-up numbers and a release on offer). Not yet tried live.

## Resume here 👈

Built; the fourth round (2026-12-01) is headless only. Left: trying it live — Back and Forward over a detail card with the mouse's buttons (also from a search result, and after Play and Enlarge), Storage's folder buttons, Update now against a real release; wire `discord.invites` into joining from Discord when that is built. Not built: a start-page setting, resume/ask/start over, a preferred audio language.

Done (2026-11-30, [0025](0025-watched-and-enhanced.md)): the Koi Enhanced section — an "Enhanced" tab beside Updates, listing the spec's features with their state on this server; it waits for the plugin to list real features. What was planned:
Future (2026-11-30): a Koi Enhanced section in Settings. Users see what each feature does, such as Trakt or Letterboxd linking they do themselves, and that it needs the plugin on their server. Admins also see how to install it. The states and suggested wording are in Koi Enhanced's spec, §4 (`docs/SPEC.md` in `../koi-enhanced-plugin`). This waits for the plugin.
