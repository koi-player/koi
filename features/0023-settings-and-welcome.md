# Feature 0023 — A real Settings page, and a welcome tour

- **Status:** Built 2026-11-29; waiting for the owner to try it live.
- **Milestone:** polish of what exists (see [docs/07-ROADMAP.md](../docs/07-ROADMAP.md))
- **Owner / last worked by:** agent on 2026-11-29
- **Related docs:** [docs/15](../docs/15-DESIGN-SYSTEM.md), [features/0016](0016-shared-glass-backdrop.md) (Glass), [features/0017](0017-skip-and-episodes.md) (skipping), [features/0020](0020-discord-rich-presence.md) (Discord), [features/0022](0022-release-channels.md) (Updates)

## Goal

The owner (2026-11-29): "let's work on settings (an actual one) and I feel like we should do a welcome tour and then a preference setup." After the first draft: the tour comes first and guides the user with highlights; it tours a film's info page and the player; it goes full screen for a short setup that makes the player theirs; it can be skipped. Settings: sections, toggles and radios/selects, a glass preview and stops on the glass slider, the logo in About. Glass under every group "felt too much": groups are a flat fill.

## What was built

**Settings** (`shell/settings.rs` + `settings/{rows,sections,preview}.rs`): a sidebar of sections (the `Sidebar` component) and the chosen section on the right, its settings in groups on a quiet flat fill, a hairline between rows.

- General: what the search button opens (plain segmented); what opening an item shows (option cards).
- Playback: intros and credits (option cards: show a button / skip them / play them); play the next episode (toggle: the countdown at an episode's end, in any skip mode but Never).
- Subtitles: as the server picks / in my language / off (option cards); the language (plain select, 10 languages); the size (small to larger, mpv `sub-scale`).
- Appearance: a live glass preview (a bright picture under a control, a panel and the bar); the glass slider in five named stops (Clear, Light, Balanced, Strong, Frosted); follow Windows (re-reads the system's settings on a blocking thread); Motion (option cards).
- Discord: Rich Presence on/off (starts and stops at once); show it for films / shows / music; while paused; the poster; invites.
- Updates: Stable/Beta (option cards); the installed version and Check now.
- About: the logo, the version and channel, Show the welcome tour, Open the log folder.

**The tour** (`welcome.rs` + `welcome/{spotlight,player}.rs`): opens the first time someone is signed in, once Home has loaded and the splash is gone (never for a scenario run). The window darkens but for a rounded hole round one real part, with an accent ring and a glass card beside it (title, words, dots for the tour's four parts, Skip / Back / Next). Steps: welcome; the library bar; the hero; Continue watching; search; watch together; the account menu; a film's page (what the film is, Play/Trailer, Back), which the app opens for the tour and leaves after; full screen over a preview of the player (its bar, audio and subtitles, Skip intro) and a setup card (intros and credits, the next episode, subtitles); then, back in the window, the glass and Discord. A part that isn't on the screen is passed by after a short wait (longer on the film's page, which may be loading); with no film the film's steps are passed by. Escape or Skip ends it, and the window goes back to how full screen it was.

Parts say where they are each frame with `welcome::spot`: the shell's controls, `tab_bar::last_rect`, Home's hero and Continue watching, the detail page's column and buttons, the history's back button, the preview's parts.

**Design system:** `OptionCard` (new, in the gallery); `Segmented::plain` and `Select::plain`; `slider::ends`; `tab_bar::last_rect`; tokens `settings::*`, `welcome::*`, `option_card::*`, `segmented::PLAIN_TRACK`.

**Player:** `Command::SetSubScale` / `player::set_sub_scale` (sent with each load and on change); `Extras::autoplay_next`; `tracks::Preference` applies the subtitle choice to an item nothing was chosen for.

**Config:** `welcome_seen`, `autoplay_next` (on by default), `subtitles`, `subtitle_language` (ISO 639-2), `subtitle_size`; `[discord]` gains `invites`, `movies`, `shows`, `music`, `while_paused` (all on by default). `Prefs` carries them; `KoiApp::apply_prefs` applies each change at once.

## Task checklist

- [x] Settings in sections, with the controls above
- [x] Glass preview, stepped slider, the logo in About
- [x] New settings: next episode, subtitles (mode, language, size), follow Windows, Discord's
- [x] The spotlight tour over Home, a film's page, and the player full screen, with its setup
- [x] Headless tests: `shell::tests::settings_switch_discord_off_and_show_the_tour_again`, `welcome::tests` (two); screenshots `settings_*`, `welcome_spotlight`, `welcome_player_setup`
- [ ] Discord invites: stored only; nothing to switch off until joining from Discord (features/0020) is built, and that code must read `config.discord.invites`
- [ ] Tried live by the owner

## Decision log

- 2026-11-29 — The tour shows once to everyone without `welcome_seen`, including people upgrading: it introduces the new settings too. A dev build has its own folder ("Koi Dev"), so it shows there once.
- 2026-11-29 — The player's steps are over a preview drawn from the same pieces, not the real player: the real one needs something playing.
- 2026-11-29 — Settings' groups are a flat fill, not glass (owner: too much); their controls are the plain variants, so the page stays calm.
- 2026-11-29 — "Play the next episode" is on by default (before, only Automatic skipping counted down).
- 2026-11-29 — Kind for Discord comes from the item's details (`Detail::kind`): "Episode" is a show, a song or album music, anything else a film.

## Verification

`cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings` and `cargo test --workspace` green; the screenshots above looked at. Not yet tried live by the owner.

## Resume here 👈

Built. Left: the owner trying it live; wire `discord.invites` into joining from Discord when that is built. Not built: a start-page setting, resume/ask/start over, a preferred audio language.
