# Feature 0017 — Skip intro / credits, and the player's episode list

- **Status:** In progress — merged into `main` (commit `332cd25`). Tried on the test server: the end-of-file fix (L-0032), the episode list's contrast over a real episode, and Automatic in real playback with real segments (the heads-up, "Watch intro" / "Watch credits", the skip as a segment begins, "Next episode in N"'s fill). Not yet confirmed on its own: the season's first intro and last credits being kept.
- **Milestone:** M2 (playback)
- **Last worked by:** 2026-11-27
- **Related:** [features/0015](0015-player.md) (the player), [features/0014](0014-home.md) (the card's episode rows, reused here), [docs/04](../docs/04-JELLYFIN-API.md)

## Goal

Skip an intro, a recap or the credits with one press (or on its own), go on to the next episode from the credits, and switch to any episode of any season without leaving the player.

## How Intro Skipper works (researched 2026-11-27)

Read from `intro-skipper/intro-skipper` branch `12.0` and `jellyfin/jellyfin` master.

- **The plugin's own API is for administrators only.** Every route (`/Episode/{id}/Segments`, `/Intros/*`, `/SkipButtonCss/*`) has `RequiresElevation`. The old per-user `/Episode/{id}/IntroTimestamps` is gone. Its source says playback clients are to read Jellyfin's own media segments.
- **It stores what it finds as Jellyfin media segments** (an `IMediaSegmentProvider`, mirrored into Jellyfin's table). Kinds: Intro, Outro (credits), Recap, Preview, Commercial.
- **Its skip button in Jellyfin Web is a patch:** it rewrites the web client's script as it is served (button timeout, auto-skip). Nothing of that reaches a native client.
- **It hides the intro of a season's first episode** with a filter on the `/MediaSegments` answer, so a client gets that for free.
- **`GET /MediaSegments/{itemId}`** (`[Authorize]`, any user): `{ Items: [{ Id, ItemId, Type, StartTicks, EndTicks }] }`. Optional `includeSegmentTypes`.
- **Telling whether the plugin is installed, as a non-admin** (not used, not needed): an admin-only route that exists answers **403**, one that doesn't **404** — e.g. `GET /Intros/ScanStatus/<any guid>`. Not tried against a real server.

## What was built

- `api::Client::media_segments` + `MediaSegmentDto`/`SegmentKind` (an unknown kind is `Unknown`, not an error; a 404 — a server before 10.10 — is an empty list). Wiremock tests: `crates/api/tests/media_segments.rs`.
- `segments.rs`: what to offer at a moment — the segment playing (until 1 s before its end; marks under 3 s ignored), **Next episode** in credits that run to within 15 s of the end, or in the last 30 s when no credits are marked. Unit-tested.
- **The button** (`player_screen/skip.rs`): bottom right, above the bar while the controls show and in the corner while they don't, so skipping never needs the controls woken. `S` presses it. Hidden while the episode list is open.
- **Settings → Skipping:** Button (default) · Automatic · Never (`config.skip`). Automatic skips each segment once, the moment it begins (seeking back into it plays it). For the 5 s before, a glass "Watch intro" / "Watch credits" button (the skip chevrons struck through, `Button::struck`; named "Cancel skip" for tests) shows with the skip button's draining fill running down to the segment's start (`skip::heads_up`, `segments::coming`); pressed, the segment plays. It counts "Next episode in 5…" down before going on. A season's first episode keeps its intro and its last keeps its credits (`skip::season_keeps`): no automatic skip, and no autoplay countdown during those credits (the end of the file still goes on); the button is still offered.
- **The episode list** (`player_screen/episodes.rs`): a button in the right pill (episodes only) pops out a panel (`Glass::Panel`) above it: the seasons as plain chips, then the season's episodes in the **card's own rows** (`home::zoom::episode_entry`, shared now). Opens on the season playing, scrolled to the episode playing, which is lit and says "Now playing". Closes from its button, Escape, a click outside, or choosing an episode. Mutually exclusive with the chapter strip.
- **Switching episode** (`Act::Episode`, `App::play_episode`): plays in place; the series is loaded when an episode plays (`tasks::load_series`, as for its card). The tracks chosen carry over to the like of them in the next episode (`Streams::like`: same language and sound; subtitles same language and forced-ness; off stays off). Tested.
- Preview data: episodes of the made-up series are real items now (`preview::episode_item`) with made-up segments; scenario `episodes`.

### Round 2 (2026-11-27, feedback)

- **The button pops in** (`motion::presence`, `Pop`, rising a little) and stays **10 s** with a soft fill draining across it; then it goes, and comes back only while the controls are up. It also leaves with the same motion.
- **The episode list is at most half the window** each way, its rows compact (a 128-pt still, the synopsis cut to two lines — `episode_entry(…, compact)`).
- **Seasons are a page of their own**, as a menu: the episodes page has a back button named for its season; the seasons page lists each with its episode count and how much is watched (a bar and a percentage, "Watched" when done, "Not out yet" for a season of upcoming episodes only — `Series::watched`). Escape goes back from the seasons before it closes the list.
- **Bug: jumping to the last two minutes of The Nanny S1 E3 turned the picture black and broke the player** — docs/13 L-0032. The file's video ends ~3.5 min before its header says, and mpv's default `keep-open=no` unloaded it at the end, after which every seek was refused. Now `keep-open=yes` + `keep-open-pause=no`; the end is `eof-reached`, and at the end of an episode the button offers Next episode. Verified on the real file: the jump stays on the last frame with Next episode, and a jump back plays.
- New dev tools: scenario step `seek` (`before_end`, `exact`), and `KOI_DEV_PLAY=<item id>` (dev builds) to play one item from a scenario against the real server (`scenarios/seek-end.toml`).

### Round 3 (2026-11-27)

- **The pages slide** as a menu's do (`Preset::Smooth`, a third of the panel's width, fading): the seasons come in from the left, the episodes go out to the right, and back.
- **Contrast over the film:** the panel's glass is darkened (`Liquid::dim(0.7)`), and the quieter words, bars and empty stills on it are white let through (`color::ON_GLASS_SECONDARY` / `ON_GLASS_TRACK`) instead of fixed greys, which went muddy over colour. Checked over a bright My Hero Academia scene on the real server (`scenarios/episodes-live.toml`, with `KOI_DEV_PLAY`).

## Decision log

- 2026-11-27 — Read Jellyfin's media segments, not Intro Skipper's routes (admin-only), and never detect the plugin: any provider's segments work the same.
- 2026-11-27 — One setting for every kind (Button / Automatic / Never), not one per kind: simpler; split it if someone wants intros skipped but credits not.
- 2026-12-03 — Automatic warns for five seconds *before* a segment ("Watch intro", its fill draining — words saying what pressing it keeps, where a bare X didn't say what it cancelled) and skips the moment it begins, rather than counting down inside it: none of the intro plays, yet it can still be kept. The fill follows the playhead, so pausing pauses it. A draining fill, not a ring, so every timer over the picture looks alike; with autoplay, "Next episode in N"'s fill drains with N (it used to drain over the button's fixed 10 s and disagreed with the number). A segment starting in the first seconds of the file gets a shorter warning, or none at 0:00. A season's first intro and last credits are never skipped automatically: a premiere's intro is often new, and a finale's credits often carry a last scene. "First/last" is by season (the neighbour in the list has another `season_id`), upcoming episodes counted, so the latest aired episode of a running season isn't taken for its finale.
- 2026-11-27 — Season chips, not a drop-down, in the list: a drop-down is glass, and glass doesn't go on the panel's glass.

## Verification

`fmt` / `clippy -D warnings` / `test` green; scenarios `episodes`, `player`, `card` pass. Screenshots seen: the button over the controls, the list on the season playing, season 3 chosen, the next episode playing with its own "Skip recap". 2026-12-03: Automatic used in the real app against the test server's segments — the heads-up and its draining fill, "Watch intro", the skip as the intro begins, and "Next episode in N" — and it worked. **Not yet confirmed on its own:** a season's first intro and last credits being kept.

## Resume here 👈

2026-12-03: Automatic skips a segment as it begins, after a 5 s heads-up before it ("Watch intro" / "Watch credits" with a draining fill); "Next episode in N"'s fill now drains with N, and leaves a season's first intro and last credits alone (`player_screen/skip.rs`, `segments::coming`). The "Marked as watched/unwatched" message is gone (`app.rs`, `mark`). fmt, clippy and tests green; merged into `main` and tried in the real app. Left: confirm the season's first intro and last credits are kept.

2026-11-30: the next episode's countdown can be stopped — "Cancel autoplay" beside the end screen's Play button and over the skip button (`skip::cancel_next`; stays off for that episode until it is played again). Subtitles can be moved in time: Z/X (0.1 s earlier/later) and three "Sync" rows in the subtitles list when a track is on, with a readout at the top (`player::nudge_sub_delay`, mpv's `sub-delay`; reset on each load). Not tried against a real out-of-step track yet.

Later the same day: **Extras** on the right pill (`player_screen/extras.rs`) is a list — Playback speed (a stepped slider; it no longer has a button of its own), Subtitle sync (a ±10 s slider with reset; Z/X stay), Aspect ratio (Original, 16:9, 4:3, 21:9, Fill) and Playback info — and each choice opens its own overlay beside the button. The player's lists open over the bar from their button, not above it. Previous/next episode are in the left pill. "Cancel autoplay" is an X beside the Next button (skip button and end screen). Extras' panels (speed, sync, aspect) are frosted, one wide low row over the player, centred above the toolbar, each with an X (`extras::panel`); Playback info is its own frosted panel at the top right in two columns with an X (`extras::info_hud`), and is technical: container, video codec/size/fps, bit depth/pixel format/colour/bit rate, the decoder mpv uses (`player::decoder`, from `hwdec-current`), the chosen audio's codec/layout/rate/bit rate (`tracks/technical.rs`), and "Direct play" (there is no transcoding). Long values wrap inside the panel. A glass pill between the two pills of the controls shows the IMDb and Rotten Tomatoes scores (the item's community and critic ratings, with their marks) and "Ends at 21:47" (`player_screen/facts.rs`; the clock is `ui::clock`, the OS's local time); each is a switch in Settings → Playback (`show_ends_at`, `show_rating`), both on by default, and the pill is left out below 1100 points wide. The subtitle settings moved from Appearance to Playback. A cancelled countdown is checked in the skip button and the end screen both. Speed has three steps either side of Normal (0.25×–2×). At the end of an episode the next one plays whether or not the countdown was cancelled (autoplay on), and the What's next view goes. The player closes at the end of a file only for a film whose details are here, or the last episode of a known series. Settings → Playback has the countdown length (5–30 s, default 10; `Config::autoplay_secs`). Previous/next episode buttons sit on the right pill for a series. An episode that ends goes on to the next at once with autoplay on, and doesn't close the player unless it is the last (L-0039). Posters and the other server art are now kept on disk (`images/disk.rs`, below `shared_cache_dir/images`, 512 MB, oldest out first): the same image tag is used without asking, no tag is asked with `If-None-Match`/`If-Modified-Since`, and an unreachable server falls back to the kept copy. Still to do: playback info is from the item's streams and mpv's cache, not live decoder numbers (codec, dropped frames).

Try on the test server: an episode with Intro Skipper's segments — the button, Automatic, Next episode from the credits, switching season and episode in the list. Playback reporting now exists (2026-11-29, `crates/app/src/playstate.rs`), so the server gets each episode's stop and resume point; it still does not mark an episode watched past ~90 % (features/0015). Next episode inside a watch-together group is not built (features/0010 phase 6).

## History

### Resume note as of 2026-11-27


Try on the test server: an episode with Intro Skipper's segments, the button, Automatic, Next episode from the credits, switching season and episode in the list. Open: playback reporting (docs/05) still doesn't exist, so switching episode doesn't mark the last one watched on the server.
