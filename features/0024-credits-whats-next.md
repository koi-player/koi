# Feature 0024 — What's next, over the credits

- **Status:** Built 2026-11-30; waiting for the owner to try it live.
- **Milestone:** polish of what exists (see [docs/07-ROADMAP.md](../docs/07-ROADMAP.md))
- **Owner / last worked by:** agent on 2026-11-30
- **Related docs:** [features/0015](0015-player.md) (the player), [features/0017](0017-skip-and-episodes.md) (segments, next episode), [docs/04](../docs/04-JELLYFIN-API.md)

## Goal

The owner (2026-11-30): "when credits are playing of a movie I want the player to shrink and then show some recommend next things to watch like Disney+ does."

## Scope

**In scope:** a film's and an episode's credits, when the server marks them (a credits segment, e.g. Intro Skipper's outro). The picture shrinks to the top left and keeps playing; beside it the main pick (its backdrop, name, year · runtime · genre, two lines of story, Play, Watch credits) and under it a row of more picks — for a film. For an episode: the next episode with "Starts in N" while autoplay counts down, and Play now. A pick plays at once (owner). Watch credits, Escape or a click on the small picture puts the picture back, for the rest of that item.

**Out of scope:** films without a credits segment (owner, 2026-11-30: only with a marker — a guess would shrink the film during its last scene); "More info" from a pick.

**Since (owner, 2026-11-30):** large art behind it all (the main pick's, or the show's for an episode), rounded corners on the picture, words on the art; the next episode's length, air date, story and still; every pick in a row that scrolls sideways (24 asked for); Watch together stays at the top right; a film played to the end with nothing next closes the player by itself (not in a group, not in the tour's demo); Settings → Playback → What's next during credits turns it off (`config.credits_view`).

**Since (owner, 2026-11-30, later):** credits are also found without a segment, from the last chapter — at most 10 minutes long and named like the credits ("End titles", "Credits", "Closing", "Outro", "Ending", "ED"; `segments::credits_from_chapters`) — or, named only by number or time ("Chapter 12"), guessed when the file has 3+ chapters and the last is 45 s to 8 % of the runtime. A series has its own end screen: the next episode's still large behind it, its number, length, air date and story, a "Play in N" button that fills as an 8-second countdown runs (while autoplay is on; the skip button's own countdown stays quiet meanwhile), and the season's later episodes in a row underneath.

**Since (owner, 2026-11-30, "still not screen filling", "no way to get back"):** the row's posters (and the episodes' stills) are as tall as the room under the picture (`tokens::credits::{POSTER,STILL}_{LEAST,MOST}`). Put away (Watch credits, Escape, a click on the small picture, which shows a pointer), the view leaves a "What's next" button over the picture, in the skip button's column: up for 5 s, then with the controls; it brings the view back (`credits::reopen`).

## Design / approach

- `api::Client::similar` — `GET /Items/{id}/Similar` (9, the user's played ones dropped in `tasks::load_similar`).
- The app loads a film's picks once its details say it is a film and its segments have a credits segment (`load_player_extras`), keeps them in `similar`, fetches the first's backdrop and the rest's posters; `Extras::picks` hands them to the player.
- `player_screen/credits.rs`: `place` says how far in the view is (a spring) and where the picture goes; `show` draws the picks or the next episode. The player screen paints the video into that place, hides its controls by as much, and keeps the next episode's countdown running with the skip button quiet (`skip::show(.., quiet)`, `skip::countdown`). `Act::Play(id, title)` plays a pick (`play_here`).
- Tokens: `tokens::credits`.

## Task checklist

- [x] API: similar items (+ wiremock test)
- [x] The credits view: shrink, picks, row, next episode, Watch credits
- [x] Headless test `player_screen::tests::the_credits_show_what_to_watch_next` + screenshot `player_credits`
- [ ] Tried live by the owner (needs a film with a credits segment on the server)

## Decision log

- 2026-11-30 — Only with a credits segment; picks from Jellyfin's similar items; a pick plays at once (owner's choices).
- 2026-11-30 — In the headless tests the player screen doesn't paint the video (its paint callback leaves the frame black without mpv), as the setup's tests already found.

## Verification

`cargo clippy -D warnings` and `cargo test --workspace` green; the screenshot looked at. Not yet tried live.

## Resume here 👈

Built. Left: the owner trying it on a film with credits marked; tune the shrink size and the pick's layout from what they see.
