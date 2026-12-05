# 13 — Lessons Learned (mistakes & course-corrections log)

A running, append-only log of **mistakes, anti-patterns, and reversed decisions** — what went wrong, *why*, how we fixed it, and the guard that stops it recurring. The point is institutional memory: a future session (human or AI) can skim this and **not repeat a known mistake**.

> **Paths in older entries:** since 2026-11-29 ([ADR-0012](decisions/0012-crate-layout.md)) the mpv engine (`player.rs`, `player/control.rs`, `player/surface.rs`, `player/fullscreen.rs`) is in `crates/player/src/`, and the design system (`ui/…`, `widgets/glass.rs`, `glass/drops.rs`, `widgets/shapes.rs`) in `crates/ui/src/`. Screens, `dev_perf`, `dev_scenario`, `ui_thread.rs` and `persist.rs` stay in `crates/app/src/`. `library.rs` (the card grid) and `dev_automation.rs` no longer exist.

> This is distinct from the [ADRs](decisions/) (which record *decisions* and their rationale) and from [`features/`](../features/) (which track *work in progress*). This log records **errors and their corrections.**

## How this log is used (the policy)

This project is a non-production, vibe-coded experiment that nonetheless holds a **high quality bar** (see the README). Two rules make that work over time:

1. **Fix retroactively.** When we learn that some pattern, assumption, dependency, or API usage was wrong, we don't just do better *going forward* — we **sweep the existing codebase and fix every occurrence**, in the same change or a fast follow-up. A lesson half-applied is a lesson not learned.
2. **Document it here, then encode a guard.** Every lesson gets an entry below *and*, where possible, a **mechanical guard** so it can't silently come back: a Clippy lint, a unit/integration test, a CI check, or a rule added to [doc 06](06-RUST-GUIDELINES.md)/[doc 11](11-CODE-ORGANIZATION.md). Docs alone are weak; a failing build is strong.

**Session checklist hooks** (also in [AGENTS.md](../AGENTS.md)):
- **At session start:** skim this log so you inherit past lessons.
- **When you hit/▲cause a bug or realize a past choice was wrong:** add an entry, apply the retroactive fix, and add the guard.

## Entry format

Copy this block, increment the id (`L-NNNN`), newest at the top of the log.

```markdown
### L-NNNN — <short title>
- **Date:** YYYY-MM-DD · **Type:** bug | anti-pattern | reversed-decision | dependency · **Severity:** low | med | high
- **What happened:** the symptom / what was wrong.
- **Root cause:** *why* it happened (the real reason, not just the surface).
- **Fix:** what we changed. **Applied retroactively?** yes/no — where (files/crates swept).
- **Guard against recurrence:** the lint / test / CI check / guideline added, with a link. (Or "none — accepted risk because …".)
- **Refs:** ADRs, feature files, commits, issues.
```

---

## Log

### L-0055 — The shared build folder filled the disk, twice
- **Date:** 2026-12-04 · **Type:** anti-pattern · **Severity:** med
- **What happened:** The checkout reached ~89 GB on 2026-11-29 and, after a `cargo clean`, 113 GB five days later. 94 GB of it was `target/shared-build/debug`: 207 builds of `koi` and 447 of `api`, a few hundred MB each.
- **Root cause:** Cargo never deletes a build it no longer needs. Each worktree, branch and feature set compiles our crates under a new hash, so sharing one build folder saves the dependencies but piles up copies of our own crates. `cargo clean` by hand only reset the count.
- **Fix:** `cargo run -p xtask -- clean` (`xtask/src/clean.rs`) keeps the 8 newest builds per crate and removes the `target/` of worktrees idle for 7 days. Its first run removed 1,963 folders, taking `target/` from 95 GB to 14 GB in 32 s. **Applied retroactively?** yes: the main checkout and every worktree.
- **Guard against recurrence:** a SessionStart hook in `.claude/settings.json` runs it in the background at the start of every session. It has a test in `clean.rs`.
- **Refs:** [docs/14 §14.8](14-DEV-ENVIRONMENT.md#148-worktrees-and-the-shared-build-directory).

### L-0054 — Uploading a profile picture moved everything under the header up
- **Date:** 2026-12-03 · **Type:** bug · **Severity:** low (the page jumped for as long as the upload took)
- **What happened:** While a new picture was sent, the devices, password and the rest of Settings → Profile moved up under the header, and came back once it was done.
- **Root cause:** the spinner over the picture was placed with `ui.put`. `put` lays its widget out in a scope and then moves the `ui`'s cursor to just under it. The header had already taken its full height, so the cursor went back up to the middle of the picture, and every row after it was laid out from there.
- **Fix:** the spinner goes in a `ui.new_child` over the picture, as the bin beside it already did; a child leaves the parent's cursor alone. **Applied retroactively?** checked: the other `put`s fill a row already taken (setup, Quick Connect), are the last thing in their `ui` (setup's dots, the tour's dots, the player's loader), or are themselves the allocation (code field, chips laid out by hand).
- **Guard against recurrence:** the comment at the spinner. To draw a widget over space already taken, use `new_child`, not `put`.
- **Refs:** [features/0036](../features/0036-profile.md).

### L-0053 — A new profile picture flashed the initial and shifted the page before it showed
- **Date:** 2026-12-03 · **Type:** bug · **Severity:** low (a moment of the wrong face after every upload)
- **What happened:** After a picture was sent, the avatar showed the initial ("M"), the page moved, then the new picture came.
- **Root cause:** `picture_changed` replaced the avatar with a fresh `Avatar::load` for the new tag. That drops the old texture at once, and the new one arrives only after a fetch from the server, which Koi had just sent the picture to.
- **Fix:** what was sent is shown at once (`Avatar::from_texture` from the cropped square) and saved in the cache under the new tag (`avatar::save`). **Applied retroactively?** yes — the account menu, Settings and the accounts list all take that texture. Removing a picture still goes to the initial, which is right.
- **Guard against recurrence:** the comment on `picture_changed`. Whatever replaces a picture on screen keeps the old one until the new one is there, or uses one already in hand.
- **Refs:** [features/0036](../features/0036-profile.md).

### L-0052 — Settings showed the initial while the toolbar showed the picture
- **Date:** 2026-12-03 · **Type:** bug · **Severity:** low (Settings → Profile and the sidebar's person row had no picture; the toolbar and Jellyfin's web page did)
- **What happened:** A picture set on Jellyfin's web page showed in the toolbar's avatar but not in Settings.
- **Root cause:** two loaders of one picture. The toolbar's (`Shell::set_avatar`) reads the shared cache and, failing that, fetches from the server and saves it. The accounts' loader (`account_pictures`) reads only the cache, once per account, and keeps the answer. With a new tag it read before the toolbar's fetch had saved the file, found nothing, and never looked again.
- **Fix:** the signed-in account's entry in the accounts list (`KoiApp::saved_accounts`) takes the toolbar's picture (`Shell::picture`), so Settings, Servers and Switch account show what the toolbar shows. **Applied retroactively?** yes — every reader of an account's picture goes through that list.
- **Guard against recurrence:** the comment at `saved_accounts` says why. One picture of the signed-in person: anything new that shows it reads `Shell::picture` or the accounts list, never a loader of its own.
- **Refs:** [features/0036](../features/0036-profile.md), [features/0021](../features/0021-accounts-and-windows.md).

### L-0051 — A Settings row's line changed with its value, against the rule
- **Date:** 2026-12-03 · **Type:** process · **Severity:** low (the Countdown row's line flipped to "It starts at once" at 0 s)
- **What happened:** The countdown became a stepper, and its row's line was made to say what 0 means. The rule (features/0023, decision of 2026-12-03) is that every row's line stays the same whatever is chosen, so rows don't shift and the page reads evenly.
- **Root cause:** the rule lives in a feature's decision log and a doc comment on `rows::titled`, not where a new row is written.
- **Fix:** the line is fixed again ("Wait before it starts"); the new "Sign out unused devices" row keeps a fixed line too, with the count on its button. **Applied retroactively?** yes — the other rows were checked; the device rows' lines are each device's own facts, not a setting's value.
- **Guard against recurrence:** none automated. The rule is now in docs/15's `ListRow` row: a setting's line never depends on its value; what changes goes on the control.
- **Refs:** [features/0023](../features/0023-settings-and-welcome.md).

### L-0050 — A greyed button's tooltip, saying why it was greyed, never showed
- **Date:** 2026-12-03 · **Type:** bug · **Severity:** low (Settings → Storage's greyed buttons gave no reason on hover)
- **What happened:** Storage greys its clear and folder buttons where they can't be used and gives the reason in a `Tooltip`. Hovering showed nothing.
- **Root cause:** `Tooltip` waited for `Response::hovered()`, and egui's `hovered()` is always false for a disabled widget. A greyed control is exactly where a tooltip saying why is wanted.
- **Fix:** `Tooltip` also counts a disabled widget with the pointer over it (`contains_pointer()`). **Applied retroactively?** yes — the fix is in the component, so every tooltip on a greyed control now shows.
- **Guard against recurrence:** none automated: it needs a resting pointer and time to pass in a headless test. The rule is in docs/15's `Tooltip` row: it works on greyed controls, so use it there for the reason.
- **Refs:** [features/0023](../features/0023-settings-and-welcome.md).

### L-0048 — A worktree behind main built against main's `koi-ui` from the shared build folder
- **Date:** 2026-12-03 · **Type:** bug (environment) · **Severity:** med (about 300 false compile errors; an hour lost to a build that was never broken)
- **What happened:** In a worktree still on the commit before main's type-and-glass change, `cargo test -p koi` failed with `color::TEXT` and `Glass::Standard` missing, though both were in that worktree's own `crates/ui`. The `koi-ui` it linked came from another checkout's build in the shared `build-dir` (`target/shared-build`, docs/14).
- **Root cause:** Every worktree shares one `build-dir`. Cargo's intermediate artifacts for the workspace's own crates can be reused across checkouts that are on different commits, so a crate built from one checkout's source stood in for another's. Exactly when cargo reuses them was not pinned down.
- **Fix:** That worktree built into a folder of its own: `CARGO_BUILD_BUILD_DIR` and `CARGO_TARGET_DIR` set to its own `target/`. **Applied retroactively?** no — the shared folder still saves disk for worktrees on the same commit.
- **Guard against recurrence:** docs/14's disk-use note says to do the same when the errors name items that the worktree's own source has.
- **Refs:** [features/0034](../features/0034-tab-bar-and-toolbars.md), [docs/14](14-DEV-ENVIRONMENT.md).

### L-0049 — A fresh worktree's `koi.exe` couldn't find libmpv: the DLL went into another worktree
- **Date:** 2026-12-03 · **Type:** bug · **Severity:** med (`cargo run --release` in a new worktree died at once with STATUS_DLL_NOT_FOUND; every build in a worktree recompiled the player and the app)
- **What happened:** In a worktree, `koi.exe` failed to start (0xc0000135). Its `target/release` had no `libmpv-2.dll`, while four other worktrees each had one. Every build in any worktree also rebuilt `koi-player` and `koi`, with cargo saying ``vendor\mpv`` (of another worktree) was missing.
- **Root cause:** The build dir is shared by every worktree (docs/14 §14.8), and cargo hashes our crates by their place in the workspace, so all worktrees share one compiled build script and one record of its last run. Both build scripts read `env!("CARGO_MANIFEST_DIR")`, which is fixed when the script is compiled: they kept the worktree that compiled them, so the app's script copied the DLL into *that* worktree's `target/`. And nothing made the script run again for a worktree whose copy was missing. The player's script watched `vendor/mpv`, which a worktree never has, and a missing watched path counts as changed on every build.
- **Fix:** Both scripts read `CARGO_MANIFEST_DIR` from the environment when they run. The app's script watches the DLL it copies next to the program (cargo keeps a watched path inside the workspace relative to it, so each worktree checks its own copy). The player's script watches only the `vendor` folders that exist, and the missing DLL only until setup has been run. **Applied retroactively?** yes — `crates/app/build.rs` and `crates/player/build.rs`, the only build scripts that use the checkout's own path.
- **Guard against recurrence:** none automated: a build script runs outside the tests. The rule, in the scripts and in [docs/14 §14.8](14-DEV-ENVIRONMENT.md#148-worktrees-and-the-shared-build-directory): a build script never uses `env!` for a path of the checkout, and never watches a path that may be missing.
- **Refs:** [docs/14 §14.8](14-DEV-ENVIRONMENT.md#148-worktrees-and-the-shared-build-directory).

### L-0047 — Ten text sizes and six text colours grew one patch at a time
- **Date:** 2026-12-03 · **Type:** design debt · **Severity:** med (text looked uneven; white on menus over bright pictures reached only about 3.5:1)
- **What happened:** Text was sized at ten values, some half a point apart (11.5 next to 12, 13.5 next to 13, 46 next to 44), with four styles of group label. Text colours were opaque greys, and two more (`PANEL_SECONDARY`, `ON_GLASS_SECONDARY`) were added only to patch them on glass. Five kinds of glass kept a frost floor of 0.8 under panels, so the glass setting barely changed a menu, and a fixed dim faded out as it rose.
- **Root cause:** No written rule for type or for which glass goes where, and no check. Each screen picked a size and a colour that looked right where it was; greys only read on the surface they were chosen for.
- **Fix:** One scale and eleven roles (`tokens::text`), three text strengths that follow dark and light mode (`color::primary()` and the rest, `color::on_picture::*` on a picture), two glasses (Regular for words, Clear for symbols over a picture) with the setting matched to iPadOS 26 and a dim that follows the picture. A text size setting on top. **Applied retroactively?** yes — every screen and component moved over.
- **Guard against recurrence:** [docs/19](19-TYPE-AND-GLASS.md) is the rule; `crates/app/src/type_guard.rs` fails on a font made by hand outside a short allow-list, on a size in points, and on a role off the scale; `material.rs` keeps the shader to the material.
- **Refs:** [features/0032](../features/0032-typography.md), [docs/19](19-TYPE-AND-GLASS.md).

### L-0046 — The server refused Koi's capabilities, and the log only said "HTTP 400"; the log was mostly one warning
- **Date:** 2026-12-01 · **Type:** bug · **Severity:** medium
- **What happened:** every connection logged "couldn't report what Koi can do: unexpected HTTP status 400", so the server never listed Koi as remote-controllable and its dashboard's commands never came. Separately, `koi.log` was 87 % one line, "render_ctx.render took unusually long this frame", plus `dev_perf`'s twice-a-second `fps` line, and it was appended to forever (8.6 MB).
- **Root cause:** `SupportedCommands` listed `"GoBack"`; Jellyfin's `GeneralCommandType` calls it `"Back"`, and one unknown name makes ASP.NET reject the whole body. The error kept only the status, dropping the server's answer that named `$[7]`. The render warning fired once per slow frame, and the log file had no rotation.
- **Fix:** `"Back"` in `server_events::COMMANDS` and in `app/remote.rs`. Every failed request to the server is logged where the `api` crate sees it (`client::check` / `client::failure`, used by every endpoint): the path (never the query), the status and the start of the answer — `debug` for an expected 401 or 404, a warning otherwise. GitHub's update check and download log theirs the same way (`github: request failed`). The slow renders are tallied and logged once a minute — a warning only when at least 5 % were slow; `fps` is `debug`; `jank:` lines are capped at 12 a minute; group speed nudges are `debug`; each run starts a fresh log and keeps the last as `koi.previous.log`. **Applied retroactively?** yes: every endpoint goes through `check`, which is now async and logs.
- **Guard against recurrence:** a command name must be one of `GeneralCommandType`'s. A new endpoint turns a failed response into an error only through `client::check` (or `read_json`, which uses it), never by hand from the status, so its failures are logged with the server's reason.
- **Refs:** features/0030.

### L-0045 — Short labels sat a little off the middle of their chips and buttons
- **Date:** 2026-12-01 · **Type:** bug · **Severity:** low
- **What happened:** the "4K" badge on the player's pill, and short words in chips, switchers and buttons, looked a little off centre, up or down and across.
- **Root cause:** words were centred by their line box, which keeps room for ascenders and descenders a capital doesn't use, and by the width of their advance rather than where their ink is ("4K" has other side room than "Low").
- **Fix:** `label::draw_centred_caps` centres across by the text's own ink and up and down by the height of a capital (the same for every label of a font, so neighbours share a baseline); used by `Chip`, `Segmented` and `Button` when they have words only. Five snapshots moved by a pixel or so and were accepted. **Applied retroactively?** yes: those three components. Labels with an icon, and other text, still use the line box.
- **Guard against recurrence:** none beyond the snapshots.

### L-0044 — Changing quality while the server was still starting a transcode closed the player
- **Date:** 2026-12-01 · **Type:** bug · **Severity:** high
- **What happened:** a quality change made while an earlier transcode was still starting closed the player; and the bar went blank while the new stream loaded.
- **Root cause:** (1) any mpv "end of file" event counted as the film's end, including the end of a file that was replaced, stopped or could not be opened (a transcode the server was not ready with); `keep-open` already reports a real end as `eof-reached`. (2) A film counted as "seen playing" as soon as it was loaded, not when a picture was there, so a stream that never started could still "end". (3) Two askings for a transcode could answer out of order: the older stream loaded last. (4) Loading reset the position to 0.
- **Fix:** only the end reason `Eof` ends a film (`control.rs`); seen playing needs a picture (`video_ready`); each asking has a serial and an answer to an older one is dropped and its encoding stopped (`transcode_serial`); a load shows its start position at once (`assume_position`). **Applied retroactively?** yes: every load.
- **Guard against recurrence:** none beyond this note: the checks are on the live player.

### L-0043 — A jump to the end of a film in a group made everyone seek over and over
- **Date:** 2026-12-01 · **Type:** bug · **Severity:** high
- **What happened:** in a watch-together session of four, one person jumped to a few seconds before the end. Everyone's player then jumped again every 50–80 ms for the rest of the session (about 100 seeks in a minute), and the picture and sound glitched.
- **Root cause:** found in the stable build's log (`koi.log`, 2026-11-30 23:06:48 on). The film ended a few seconds after the jump. The player's position then stands still at the end while the group's goes on, so the group machine saw us more than 2 s behind (`DRIFT_JUMP`) and ordered a jump to the group's position, past the end; mpv ended again, and each landed seek started the next, a few frames later. The driver also called a film at its end "playing" (it is not paused). Separately the log shows the speed correction changing the speed every frame (1.0375 to 1.05 and back) for minutes.
- **Fix:** a film at its end is not "playing" to the machine (`driver::watch_player`), so no drift is judged; a jump to catch up is not repeated within 4 s (`DRIFT_SEEK_EVERY`), whatever the cause; the speed is changed at most every half second (`SPEED_EVERY`). **Applied retroactively?** yes: all three are in the one drift rule.
- **Guard against recurrence:** `a_jump_to_catch_up_is_not_repeated_every_frame` in `together/machine/tests.rs`.

### L-0042 — Choosing another quality closed the player
- **Date:** 2026-11-30 · **Type:** bug · **Severity:** high
- **What happened:** picking a quality in the player closed it, as if the film had ended.
- **Root cause:** two ends of a file looked like the film's: mpv reports the end of the stream it replaces after a new one is loaded, and Koi stopped the server's encoding of the old stream before the new one was loaded, which ended the file under the player. The "seen playing" guard (L-0040) was already set for that film, so the stale "ended" went through and, for a film, closed the player.
- **Fix:** the old encoding is stopped only after the new stream is loaded, and each load forgets that the film was seen playing (`player_screen::forget_playing`), so an "ended" counts only once the new stream has been seen playing. **Applied retroactively?** yes: every load, direct or transcoded, goes through `after_load`.
- **Guard against recurrence:** none beyond this note: a load of the same film again is a new stream to the "ended" logic.

### L-0041 — The server went on showing a film as playing after the window was closed
- **Date:** 2026-11-30 · **Type:** bug · **Severity:** med
- **What happened:** the dashboard listed a film as playing on Koi long after Koi was closed; the resume point of the last film was not saved either.
- **Root cause:** playback reports go through a queue to one task on the runtime. Closing the window ended the process before the last "stopped" left the queue, and `leave_session` cleared the client before it was sent.
- **Fix:** `Sender::flush` waits (3 s at most) in `on_exit`, which runs when the window is closed however it is closed; `leave_session` sends the stop first; pending settings are saved in `on_exit` too. **Applied retroactively?** yes: every way out of a session.
- **Guard against recurrence:** none beyond this note. A crash or a kill still leaves a session behind (features/0030).

### L-0040 — The next episode ended the moment it was chosen, and so on down the series
- **Date:** 2026-11-30 · **Type:** bug · **Severity:** high
- **What happened:** after an episode ended, the player skipped through episode after episode at once. (Also: a popover opened by a menu row closed in the same frame, so Extras' options showed nothing.)
- **Root cause:** mpv keeps saying "ended" for the previous file until the next one is loaded, so the new item saw `ended` on its first frame and went on again. A popover treats the click that chose a menu row as a press elsewhere.
- **Fix:** an item only counts as ended once it has been seen playing (`player_screen::show`, `player-seen-playing`); Extras opens its overlay the frame after the pick. **Applied retroactively?** yes: the end-of-file close, the advance and the Next offer all read the same `now.ended`.
- **Guard against recurrence:** none beyond this note — read a player-wide flag only through the per-item `Now`.

### L-0039 — Jumping to the last seconds of an episode lost the credits view and "Next episode"
- **Date:** 2026-11-30 · **Type:** bug · **Severity:** med
- **What happened:** with the credits view or the Next countdown up, a jump (or just playing on) into the last second or so of the credits made the picture grow back and the countdown vanish; an episode that ended before the countdown did either closed the player or sat on its last picture.
- **Root cause:** `segments::at` lets go of a segment `NEARLY_OVER` early, so a skip doesn't land back in it, and the credits view and the Next offer both asked `at`. And the player closed at the end of any file with no `next` — including an episode whose series hadn't loaded.
- **Fix:** `segments::credits_running` holds to the segment's end and is what the credits view and the Next offer use for credits that run to the end. At the end of an episode with a next one and autoplay on, the player goes on at once. A file only closes by itself when it is not an episode, or its series is known and it is the last. **Applied retroactively?** yes: both users of `at` for credits.
- **Guard against recurrence:** the "very end" asserts in `segments::tests::it_offers_the_right_thing_at_each_moment`.

### L-0038 — The player's controls stayed up after the tour until a click
- **Date:** 2026-11-30 · **Type:** bug · **Severity:** low
- **What happened:** after the welcome tour, the next film's bar and buttons did not fade; the first click made them go.
- **Root cause:** `player_screen::visibility` read the last time the pointer stirred with `unwrap_or(now)` and never stored it. With no stir since the film opened (and the controls kept up while it loaded, as in the tour's demo), "last" was "now" on every frame, so the controls were always within the linger time. A click only helped by storing a real time.
- **Fix:** the first frame stores its time; the key is per item, so the demo film's stir can't carry over. **Applied retroactively?** yes: the only user of the pattern.
- **Guard against recurrence:** none beyond this note — a time "since" is stored when first seen, never defaulted to now each frame.

### L-0037 — Menus and popovers from controls at the right were pinned to the window's edge, and tucked under the toolbar
- **Date:** 2026-11-30 · **Type:** bug · **Severity:** low
- **What happened:** the Watch together popover sat almost against the window's right edge and only a couple of points under its button; the account menu hugged the edge; a library's Filters popover went the same way.
- **Root cause:** two parts of `crates/ui/src/ui/popup.rs`. (1) A list beside its button lined up its *left* edge with the button, and a popover centred itself on it; from a control near the right edge both overflowed and were clamped back against the window's edge, so they no longer seemed to come from their control. (2) They were placed from the button, which on the toolbar is 4 points inside the toolbar's glass, so a 6-point gap left the panel 2 points under the glass's edge. The window margin (8) was also tighter than the bars' own (12).
- **Fix:** `popup::place_beside` reaches from the control towards the side with more room: a control in the right half has the panel's right edge on its own. Lists beside a button and every popover use it; right-click menus and tooltips keep their own placement. Toolbar buttons hand their menu and popover the toolbar's full height (`shell::on_toolbar`), the player's pill hands Watch together the pill's. `menu::GAP` is 8, `menu::MARGIN` 12 (the bars' margin). **Applied retroactively?** yes: the account menu, both Watch together buttons, the library and search Filters popovers, the player's lists.
- **Guard against recurrence:** `a_panel_beside_its_control_reaches_from_it_towards_the_room` in `popup.rs`; the `shell_account_menu` and `together_popover` snapshots. A control sitting on a bar of glass passes the bar's extent, not its own, as what its panel opens beside.

### L-0036 — Frosted glass made vivid content behind it louder, not calmer
- **Date:** 2026-11-30 · **Type:** bug · **Severity:** medium
- **What happened:** behind a frosted panel (the filters popover over anime posters), bright pinks and greens turned neon, worse than the posters themselves.
- **Root cause:** three parts of the frosted colour step in `faceColorMatrix` (`crates/ui/src/widgets/glass.rs`). (1) Frosted glass raised saturation by 30% (`face_sat: 1.3`), about 24% at a panel's frost, though docs/17 §17.5 had already found the number wasn't Apple's. (2) The saturation change wasn't clamped: a strong colour went past 1 in one channel and below 0 in the others, and the screen showed it as a pure primary. (3) The brightness cap scaled the channels down together, which keeps each channel's share, so a bright pastel became a deep colour of the same hue. That reads as more saturated.
- **A second cause, found after the colour fix was live and the popover still looked wrong:** the blur. Fully frosted glass blurred about 9 points (`blur_lod: 3.2`), and a panel at its 0.8 floor about 6. That number came from a 50-point control (docs/17 §17.5), and it left a poster's detail readable through a popover, mottled and high-contrast. The Posters backdrop that the colour fix was checked on is flat blocks of colour, so it couldn't show this.
- **Fix:** frosted saturation is 1.0. The saturation change is clamped to the colour range, and the cap mixes towards grey at the capped brightness, so what is dimmed by k keeps k² of its colour. Frosted blur is `blur_lod: 5.0`: 32 points fully frosted, 16 at a panel's floor. Measured on the stress page (`KOI_DEV_GALLERY=stress`, moving backdrop, vsync off): GPU median 1.10 ms before, 1.05 ms after; the slowest 5% of frames rose from about 1.4 to 2.0–2.7 ms, for the wider area the bigger blur reads. **Applied retroactively?** yes: every frosted role goes through the one colour step and the one blur.
- **Guard against recurrence:** frosted glass calms what is behind it and never boosts it. A face number above neutral (saturation above 1) needs a measured reason in docs/17. Check glass over vivid content on the stress page's Posters backdrop, and over detailed content on its Busy backdrop (`KOI_GALLERY_BACKDROP=busy`): at a panel's floor no single square of it may read through.

### L-0035 — The setup's logo flashed between steps, at Done, and as it opened onto Home
- **Date:** 2026-11-30 · **Type:** bug · **Severity:** low
- **What happened:** the logo animation still flashed, and between steps the logo flashed too.
- **Root cause:** three things, found by rendering the setup frame by frame in a throwaway headless probe and measuring the logo's brightness. (1) The card's logo sat inside the step's content, which fades in from nothing at each step, so the logo vanished for a few frames. (2) The finale and the opening were new egui `Area`s: a new area fades itself in (and its first frame only measures), so the finale's logo went from the card's white to grey and back, and when the setup closed the opening's dark started from nothing, letting Home show bright for a moment. (3) The click on Done raised the card's area above the finale, so the flying logo showed through the fading glass.
- **Fix:** the logo is drawn on the card, not with the step's words. The finale and the opening draw on their own `Ui` on a `Tooltip` layer (`first_setup::over_all`), not an `Area`. The closing frame draws only the opening. The setup's animations take a per-open id (`FirstSetup::run`), so replaying it from Settings starts from nothing. **Applied retroactively?** yes in the setup; the other `Area`s (popovers, dialogs, the zoom card, the tour) appear from nothing on their own animation, so egui's fade-in doesn't break them.
- **Guard against recurrence:** anything that *carries on* something already on screen (an animation handing over from one layer to another) is not a new `Area`: a layer `Ui`, or an `Area` with `.fade_in(false)` that already existed. `first_setup::tests` runs the setup in the app's order (screen, then opening).

### L-0034 — A single click on the video felt like it didn't pause
- **Date:** 2026-11-29 · **Type:** bug · **Severity:** med
- **What happened:** sometimes a single click did not pause properly, and it seemed to need two clicks when the window wasn't focused.
- **Root cause:** a click on the picture paused only once egui's double-click time had passed (~0.3 s), so a double click could go full screen without pausing first. The delay, plus mpv's own, read as a click that hadn't landed; a second click inside that time made it a double click, so the window went full screen and the pause was dropped. (Ruled out with a headless probe: a click with no hover before it, after the controls had hidden, with a 5 px move, or held 0.6 s, all registered.)
- **Fix:** a click pauses at once; a double click goes full screen and undoes its first click's pause (`player_screen::video_click`), as YouTube does. **Applied retroactively?** yes — the video is the only place a click waits for a possible double click.
- **Guard against recurrence:** `player_screen::tests::a_click_pauses_at_once_and_a_double_click_goes_full_screen`.

### L-0033 — The release build didn't compile, and nothing built one

- **Date:** 2026-11-29 · **Type:** bug · **Severity:** high (every release and beta would have failed to build)
- **What happened:** `cargo run --release -p koi` failed: `main.rs` handed the frame profiler (`dev_perf`, a debug-only module) to `koi_perf` in every build. With that fixed, `clippy --release` found `dev_art` unused (its only users are debug-only).
- **Root cause:** the crate split (ADR-0012) moved the timing sink into `koi-perf` and wired it in `main` without the `cfg(debug_assertions)` its module has. CI only ever built the dev profile; the perf profile keeps debug assertions, so it hid it too.
- **Fix:** the sink is set in dev builds only; `dev_art` is `#![cfg(debug_assertions)]` like the other dev tools. **Applied retroactively?** yes — `clippy --release` is clean.
- **Guard against recurrence:** CI's Windows job also runs `cargo clippy --release -p koi -- -D warnings`.
- **Refs:** features/0022.

### L-0032 — Jumping near the end of an episode turned the picture black and broke the player

- **Date:** 2026-11-27 · **Type:** bug · **Severity:** high (playback dead until the player was closed)
- **What happened:** in The Nanny S1 E3, a jump to the last two minutes left a black screen; every seek after it failed with mpv's error -12 ("command error") in the log.
- **Root cause:** two things together. That file's header says 1611 s but its video ends at about 1398 s, and its index sends a seek to 1491 s to the file's last bytes — so the jump reached the end at once. And mpv's default `keep-open=no` unloads a file at its end: nothing was loaded any more, so the picture went black and mpv refused every command for it. Reproduced with the new scenario step `seek` and `KOI_DEV_PLAY=<item id>` (dev builds), with `KOI_MPV_LOG` showing `EOF code: 1` straight after the seek.
- **Fix:** `keep-open=yes` with `keep-open-pause=no` (`player.rs`): at the end mpv stays on the last picture, the file loaded, and a seek back plays on. The end is now `eof-reached` (`Playback::ended`), and at the end of an episode the player offers "Next episode". **Applied retroactively?** yes — the one place mpv is set up.
- **Guard against recurrence:** the comment on the option, and `scenarios/seek-end.toml` (run with `KOI_DEV_PLAY` set to an item), which fails visibly if seeks are refused again. Not a CI test: it needs the real server.
- **Refs:** features/0017.

### L-0031 — The app froze on its first frame: egui was asked something from inside a write to its own memory

- **Date:** 2026-11-27 · **Type:** deadlock · **Severity:** high (the shell never drew; caught by a scenario before anyone saw it)
- **What happened:** `shell/account.rs` remembered how much of the account menu was showing with `ui.data_mut(|d| d.insert_temp(key, popup::shown(&ctx, id)))`. `popup::shown` reads egui's memory (`ctx.data`, through the motion driver). The read ran while `data_mut` held the memory for writing, on the same thread: it waits for ever. egui's debug build says "Failed to acquire RwLock read after 10s. Deadlock?"; a release build just hangs.
- **Fix:** ask first, write after — `let shown = popup::shown(&ctx, id); ui.data_mut(|d| d.insert_temp(key, shown));`.
- **Guard:** **inside a closure given to `ctx.data`, `data_mut`, `input`, `memory` or `memory_mut`, call nothing that takes the context** — no `ctx.…`, no `ui.…`, and no helper of ours that might (motion, popup, material all do). Work out every value before the closure; the closure only stores or reads plain values. Looked for in everything features/0016 touched; one instance.

### L-0030 — Glass was slow where nobody was looking: not the shader, the 79 pictures it took

- **Date:** 2026-11-27 · **Type:** performance / method · **Severity:** medium (frosted glass could not hold the display's rate on a strong graphics card once a screen had many controls)
- **What happened:** the shader's maths were to be optimised. They were — one distance evaluation in place of five, one texture read in place of two — and the frame rate did not move. The measurement taken before any of that had already said why: the shader was 0.3 ms of a 7 ms frame. Each panel copied its piece of the frame into a texture of its own and built blur levels from it, about 45 µs each *per call*, whatever the size: the graphics card being made to stop and hand over, 79 times a frame.
- **Fix:** one picture of the frame shared by every panel that has nothing drawn under it since the picture was taken ([ADR-0010](decisions/0010-shared-glass-backdrop.md)): 79 copies became 4, 7 ms became 1.
- **Two things that went wrong on the way, both worth knowing:**
  - *The first version shared nothing when the glass was frosted.* A panel was given a new picture if anything had been drawn within reach of its blur — and a row of buttons 8 points apart is within reach of each other's. 79 panels, 64 groups. What has to match the screen is the glass's own area; what a blur's far edge reads may be a group old.
  - *The physically right blur made the app worse.* Averaging colours as light keeps bright things bright, so the page's text showed through frosted panels more. Right for a photograph; wrong for a surface whose job is to hide what is behind it.
- **Guard:** **measure where the time goes before optimising, and split the cost by switching parts off** (docs/17 §17.6 did it with a temporary switch; `KOI_DEV_VSYNC=off` and `KOI_GLASS_MODE=flat` are now permanent). A frame rate held at the display's cannot show an improvement — take the limit off to compare. And for anything drawn many times a frame, count the *calls that read back or switch target* first: they cost per call, not per pixel.
### L-0029 — An episode played from its series' card started at 0:00 with no subtitles, chapters or trickplay

- **Date:** 2026-11-27 · **Type:** data flow · **Severity:** high (series playback was broken in four ways at once)
- **What happened:** playing Glee from its series card started at the beginning (and at S1 E1), showed no subtitles though the file has them, and had no chapters or trickplay. Films were fine.
- **Root cause:** two. (1) An item's full details (resume point, the server's subtitle pick, chapters, trickplay) were fetched only by `load_item_showing`, which ran only inside the signed-in pages — never while the player was open — and `play` handed mpv whatever details happened to be there. A film's card had loaded the film's; a series card loads the series', not the episode's. (2) The series card's next episode came only from `/Shows/NextUp`, which leaves out a show not watched within the user's "max days in Next Up" (a year), so it fell back to the first episode.
- **Fix:** `play` opens the player at once but starts mpv only once the item's details are here (`waiting_to_play`, `start_when_ready`; a loader shows meanwhile); details are fetched every frame while the player is open. Next Up is asked with `nextUpDateCutoff` far back and `enableResumable`, and without an answer the next episode is where the user's own watching left off (`series::left_off`, tested).
- **Guard:** the doc of `KoiApp::play`. The rule: **whatever plays an item must have that item's own details first — never the details of the card it was started from.** A "player: starting" log line now says what mpv was given (details, start, audio, subtitle).

### L-0028 — Going full screen during playback froze the app for six seconds, then crashed it

- **Date:** 2026-11-27 · **Type:** platform / GL · **Severity:** high (a crash on a main control)
- **What happened:** double-clicking the video to go full screen (`ViewportCommand::Fullscreen`) during playback stalled one frame for 5.9 s (3.9 s inside mpv's `render()`, 2 s in the glass) and the process died ~0.25 s later with exit code `0xcfffffff`, nothing logged.
- **Root cause (likely, not yet proven):** winit's full screen is a borderless window exactly the monitor's size, and Windows hands such a window to the display directly (independent flip, effectively exclusive full screen). The switch into that mode stalls the GL driver, and mpv's hardware-decode interop is a likely casualty of it.
- **Fix:** `player/fullscreen.rs` does it by hand on Windows: frame off, the monitor's size **plus one pixel** in height (no longer an exact match, so no independent flip), style and placement restored on the way out.
- **Guard:** the module doc of `player/fullscreen.rs`. The rule: **on Windows, never size a GL window to exactly the monitor; full screen is the monitor plus a pixel.** Re-verify with real playback after any change to it.

### L-0027 — The profiler's GPU timer made the driver round-trips it was there to measure

- **Date:** 2026-11-26 · **Type:** performance / measurement · **Severity:** medium (it perturbed the numbers L-0025 was read from)
- **What happened:** a review of `dev_perf/gpu.rs` found up to four synchronous driver calls a frame: `glGetInteger64v(GL_TIMESTAMP)` every frame, plus `QUERY_RESULT_AVAILABLE` and two `QUERY_RESULT` reads per answered frame — the same class of stall as L-0020's `glGetError`, in the tool used to measure it (37–120 ms of GPU wait beside a game).
- **Root cause:** "never waits on a query that isn't ready" was taken to mean "costs nothing". Any `glGet*` is a round-trip to the driver (and on a threaded driver, a sync with its thread), ready or not.
- **Fix:** the processor's clock stamps the frame's hand-over; the GPU clock is lined up with it by one `GL_TIMESTAMP` read at start and then every 5 s. Answers are read once every 4 frames, for frames at least 3 frames old: one availability check, then results that are already in. Most frames read nothing. The timer also turns itself off where timer queries don't exist (GL < 3.3 without `ARB_timer_query`, or ES) instead of calling an unloaded function, which panics in `glow`. Also from the same review: the glass shader's setup (`widgets/glass.rs`, `glass/drops.rs`) no longer retries every frame after a failure and deletes what it made on the way to one.
- **Guard:** the module doc of `dev_perf/gpu.rs` and ADR-0005's addendum say exactly which reads happen and how often. The rule: **in per-frame GL code, a `glGet*` is a stall even when it can't block — count them; read back in batches, rarely, and never to learn something the processor's clock can tell you.**

### L-0026 — Taking out a needless repaint took a needed one with it: the detail card stopped animating closed

- **Date:** 2026-11-26 · **Type:** UI / frame scheduling · **Severity:** medium (closing did not animate back to the poster)
- **What happened:** after L-0025's fix, Close, Play and Enlarge on the detail card did nothing visible until the mouse moved.
- **Root cause:** the card asked for a frame every frame; L-0025 removed that, reasoning that its springs ask for their own frames while they move. True — but a button press changes the springs' *target* after they have been read for this frame, so they don't learn of it until the next frame, and nothing asked for one.
- **Fix:** the card asks for one frame when where it is going changes (open/close/onward), and none while it rests (`home::zoom::show`).
- **Guard:** the rule beside L-0025's: **a state change that an animation reads on the next frame must ask for that frame.** Removing a blanket `request_repaint()` means finding every change it was covering.

### L-0025 — Home redrew the whole window non-stop, and lagged beside a game

- **Date:** 2026-11-26 · **Type:** performance · **Severity:** high (the app lagged when running Outlast Trials)
- **What happened:** with a heavy game running, frames came every ~16 ms instead of the display's 6.8 ms. The app's own work was ~1 ms a frame (p90 1.5 ms): it was waiting on a graphics card the game was keeping busy.
- **Root cause (ours):** the hero's progress dot called `request_repaint()` every frame, so Home redrew the whole window — glass included — at full refresh rate all the time, even in the background behind the game: competing with it for the GPU, and making every one of our frames queue. An open detail card did the same. Before these, the app went quiet when nothing moved.
- **Fix:** the hero's clock — and the dot's redraws, at the display's rate while the window is in use (a 20 Hz cap looked stepped; it has to be as smooth as the glass) — stops while the window isn't focused; the detail card asks for no frames of its own (its springs ask while they move).
- **Guard:** the rule, for any animation or clock: **ask for the next frame only while something visibly changes, and no faster than it changes; `request_repaint()` every frame is for real motion, never for a slow progress or a resting state; stop when the window isn't in use.** The profiler's readout shows "idle" when the app is quiet: Home at rest should read idle.

### L-0024 — Home's rows jumped about: arrows that show on hover took room in the page's layout

- **Date:** 2026-11-26 · **Type:** UI layout · **Severity:** high (the rows jumped all over the place)
- **What happened:** moving the pointer over Home made the rows below shift up and down.
- **Root cause:** the arrows at a row's ends (and the hero's) show only while the pointer is on it, and were placed with `Ui::put` — which, besides placing the widget, takes its rect in the parent's layout. In a page laid out top to bottom, that pushed everything under it down while the arrows showed; the pointer then sat on something else, the arrows went, and the page moved back.
- **Fix:** an overlay goes in a child `Ui` of its own (`ui.new_child(UiBuilder::new().max_rect(place))`), which takes no room in its parent (`home::shelf::arrow`).
- **Guard:** the comment at that function. The rule: **`Ui::put` only for something that is always there; anything that comes and goes over other content goes in a child Ui.** The other `put` calls (setup screen, genre chips) were checked: always shown.

### L-0023 — Escape closed the genre popover and went back a page: "is something open?" was asked after the popover had already closed

- **Date:** 2026-11-26 · **Type:** UI input order · **Severity:** low (caught by a headless test before anyone saw it)
- **What happened:** on the search page, Escape with the genre popover open closed the popover *and* left the page.
- **Root cause:** within one frame the page is drawn first — the popover sees Escape and closes — and the shell's back-on-Escape check runs after it. That check asked "does the page hold the keys?" and got the answer for *after* the close: no. The one Escape was used twice.
- **Fix:** the shell reads whether the page holds the keys **before** drawing it (`page_had_keys` in `Shell::show`). The page's own key handling already used last frame's state, which was right.
- **Guard:** `the_search_pages_filters_ask_the_server_to_narrow_it` presses Escape with the popover open and checks the page stays. The rule: **when a later handler should stand down because an earlier widget took a key, decide that from state read before the widget ran, not after.**
- **Also this round:** `SearchField`'s response is the text inside the capsule, not the capsule; the search page drew its "searching" light along that, under the hint text. Anything laid along a field's edge uses the field's own place.

### L-0022 — A pop-up on the same layer as the window it came from went behind that window when the window was clicked

- **Date:** 2026-11-25 · **Type:** UI layering · **Severity:** low (a menu hidden under glass, still open)
- **What happened:** right-clicking a search result twice put its menu behind the quick switcher's glass.
- **Root cause:** pop-up lists, the quick switcher and dialogs are all egui `Area`s on `Order::Foreground`. Within one order, egui draws the most recently clicked area on top — so a click on the switcher raised it over the list it had opened. Nothing kept the list above.
- **Fix:** an open list moves its own layer to the top every frame (`ctx.move_to_top` in `popup::list::show_arriving`). Every list gets it: Select, Menu, the account menu, context menus — inside a dialog too.
- **Guard:** the comment at the call. The rule: **anything that floats over the window it came from keeps itself on top while it is open; never rely on the order areas were first shown in.**
- **Also this round:** a full-window "click to close" area (the switcher's dimmed page) took clicks on the switcher's own non-control parts — the field's padding, the results' empty glass — and closed it. Such an area must check that the click is outside everything it surrounds.

### L-0021 — Closing the window hung on background work, and the release build flashed console windows: two things only a release build shows

- **Date:** 2026-11-25 · **Type:** shutdown / platform behaviour · **Severity:** med (every close could freeze, which looked like a crash)
- **What happened:** the first release build kept opening command windows, and closing it "crashed" it. Windows logged an `AppHangTransient` for `koi.exe` at the moment of closing, while yt-dlp runs for trailers were still going.
- **Root cause:** (1) `main` moved the tokio runtime into the app, so closing the window dropped it on the UI thread — and dropping a runtime waits for every `spawn_blocking` task. A trailer lookup is a blocking `yt-dlp` run of seconds, tried for several URLs in a row. (2) A release build is a GUI-subsystem program with no console (`windows_subsystem = "windows"`), so every console child — yt-dlp and the `deno` it starts — got a console window of its own. A debug build has a console its children share, so neither showed while developing.
- **Fix:** the runtime stays in `main`; the app holds a `Handle`; after `run_native` returns, `main` calls `Runtime::shutdown_background()`. yt-dlp is started with `CREATE_NO_WINDOW`.
- **Guard:** the comments at both places. The rule: **any child process is started with `CREATE_NO_WINDOW` on Windows, and nothing on the way out of the app waits for background work.** Try a change that starts processes or touches shutdown in a release build too (`cargo run --release`), not only the debug one.

### L-0020 — L-0015's fix was applied to the measuring build only; the everyday build kept waiting on the graphics card

- **Date:** 2026-11-25 · **Type:** fix applied in one place, not everywhere · **Severity:** med (the build that is actually run lagged badly whenever a game shared the GPU)
- **What happened:** with a game running, the app (started with `cargo run`) felt "super laggy". The profiler's log had over ten thousand late frames, every one with about 1 ms of the app's own work, arriving 11–21 ms apart on a 144 Hz display. Per-process GPU counters showed the app itself at 10–35% of the 3D engine while drawing.
- **Root cause:** L-0015 found that with debug assertions, egui_glow calls `glGetError` after every mesh and every paint callback, and each call makes the driver finish everything queued first. The fix (`debug-assertions = false` for egui_glow) went into `[profile.perf]` only, because the question then was measurement. The `dev` profile — what `cargo run` builds and what is used day to day — kept the calls. With another program's work in the same GPU queue, each of those dozens of waits per frame also waited for the game.
- **Fix:** `[profile.dev.package.egui_glow] debug-assertions = false` in the workspace `Cargo.toml`. The app's own GL code (the glass) is unchanged.
- **Guard:** the two profile sections sit side by side in `Cargo.toml`, each naming the other. The rule: **a fix for how a build talks to the GPU goes into every profile that gets run, not just the one it was found in.** Not yet measured after the fix with the game running (the old build was still open).

### L-0019 — A text field's glass body stole the keyboard: Tab stopped on it, and a click on its edge was undone the same frame
- **Date:** 2026-11-25 · **Type:** bug · **Severity:** med (every text field in the app; found on the new setup screen)
- **What happened:** Tab from the username field to the password field did nothing, and clicking a field near its edge (its padding, off the line of text) did not put the cursor in it.
- **Root cause:** two separate egui behaviours. (1) The field's body was allocated with `Sense::click()`, which in egui 0.37 also means *focusable*, so Tab's focus order had a stop on the body, where typing goes nowhere. (2) A click on the body called `request_focus` for the editable line on the click's own frame — but egui ends a widget's focus on any click that is not over it (`InputOptions::surrender_focus_on`, `context.rs` around line 1844), and the click was over the padding, not the line, so the focus was taken back at once. The clear button had the same flaw.
- **Fix:** the body is `Sense::CLICK` (pressed, never focused), and a click on the body or the clear button asks for the line's focus on the **next** frame. **Applied retroactively?** yes — swept every `request_focus` in the app; only `text_field.rs` forwarded focus from one widget to another.
- **Guard against recurrence:** tests in `ui/components/text_field.rs`: `tab_goes_from_one_field_to_the_next`, `a_click_anywhere_on_the_field_puts_the_keyboard_in_it`, `clearing_a_field_keeps_the_keyboard_in_it`. Rule of thumb: a container that hands focus to something inside it must not be focusable itself, and must not hand focus over on the frame of a click.
- **Refs:** [features/0011](../features/0011-setup-and-sign-in.md).

### L-0018 — "Synthetic input doesn't work for this app" was one failed attempt, written down as a fact
- **Date:** 2026-11-23 · **Type:** reversed-decision + debugging methodology · **Severity:** med (shaped the test tooling for a week of work, and left the click path untested)
- **What happened:** the first dev automation tried to click by appending `PointerMoved`/`PointerButton` events with `ctx.input_mut()` from inside `App::ui`. Nothing reacted — not even hover. The module doc recorded the conclusion as "synthetic egui/OS input events were confirmed *not* to work for this app", [AGENTS.md §7](../AGENTS.md) repeated it, and every command from then on changed application state directly (`open_card` set the selected card) instead of clicking. So nothing ever exercised hit-testing, a widget's own `clicked()`, or the catcher that closes a card — and the tool needed a script outside the app to feed it.
- **Root cause:** the attempt put the events in *after* egui had processed the frame's input. Pointer and hover state are worked out in `Context::begin_pass`, before `App::ui` runs; events appended later are never looked at. That was understood at the time and written in the same paragraph — but the conclusion drawn was "input injection does not work", not "this is the wrong place to inject". eframe has had the right place all along: `App::raw_input_hook`, called with the frame's `RawInput` before `begin_pass`, documented as usable to "inject custom keyboard or mouse events". Nobody read the trait. (The same paragraph's second claim — that egui gates pointer input on OS focus — was a guess; it does not.)
- **Fix:** `dev_scenario/input.rs` injects through `raw_input_hook`; clicks are aimed at widgets found by name in the accessibility tree; the state-poking commands and their hook in `library.rs` are deleted. Verified live: a click opens a card, Play starts playback, the video toggles pause and both close buttons work, in a window that never had focus (the `smoke` and `perf-standard` scenarios), and headless in `library/tests.rs` (deleted later with the card grid; Home's card is now driven by the same scenario steps). **Applied retroactively?** yes — `dev_automation.rs` and `library::debug_apply_automation` are gone; no state-poking path remains.
- **Guard against recurrence:** the reason is recorded where the next person will look — `dev_scenario/input.rs`'s module doc says why the hook and not `App::ui`. Method, for the next "X doesn't work": write down *what was tried and where*, and keep "this attempt failed" apart from "this cannot be done" until the library's own documentation for the thing has been read (the same lesson as L-0009, one layer up).
- **Refs:** [features/0007](../features/0007-agent-test-harness.md) "Spike 2"; [ADR-0007](decisions/0007-headless-ui-tests.md); `eframe::App::raw_input_hook`.

### L-0017 — Frame timings are only as good as the machine's mood: unpaced frames, and late frames nobody caused
- **Date:** 2026-11-23 · **Type:** debugging methodology · **Severity:** med (would have produced a performance gate that passes and fails at random)
- **What happened:** two things, on the first evening the scenario runner measured anything. (1) Three launches in a row drew **~1,400 frames a second** in a visible, unobscured window on a 144Hz display — vsync was simply not pacing the app; the profiler reported "display ~2652 Hz" and counted a thousand "late" frames against a 0.6ms interval. Minutes later, with nothing of ours changed, three launches ran at 144.0. (2) Once paced, three runs of the same build of the standard scenario gave 1, 19 and 31 late frames in "steady playback" and 5, 7 and 146 in "close and reopen" — one run had a 657ms stall with 0.3ms of app work in the frame.
- **Root cause:** the machine is a workstation in use, not a lab: someone is working on the other monitor, other agents are compiling, and the compositor and GPU serve all of it. Whether the compositor paces a window, and whether a frame arrives on time, depend on things outside the app. The old script measured the same way and was simply run at quiet moments; its numbers (and the "known hitches" derived from them) carried that luck silently. A late-frame *count* cannot tell "the app was slow" from "the app was not scheduled".
- **Fix:** the profiler records each frame's measured UI-thread work (`work_ms`: `App::ui` plus the paint callbacks) and a late frame counts as the app's own only when that exceeds the 4ms budget of [ADR-0006](decisions/0006-ui-thread-never-waits.md) — which is, word for word, what that ADR asked for ("no late frames caused by a named slice of our own code"). Scenario limits apply to those; the others are shown beside them. A sustained rate above 400Hz is reported as `NOT PACED BY THE DISPLAY`, and a scenario with limits then fails as "cannot be judged" rather than pass or fail on noise. The summary has a `disturbed:` line for input and focus. **Applied retroactively?** partly — the profiler, report and scenario runner all use the new accounting; the numbers in features/0006 "Rounds 7–10" and older log entries were not re-measured and should be read as best-case.
- **Guard against recurrence:** [docs/14 §14.7](14-DEV-ENVIRONMENT.md) "Frame pacing" and step 6 of "Working a lag report" (check the run was a fair one; two runs that agree beat one that is explained); the summary's own legend; `dev_perf::UNPACED_ABOVE_HZ` and `WORK_BUDGET` carry the reasoning at the constants. Still a weakness: a busy machine also inflates the app's *own* slices (mpv's init took 136ms, 294ms and 355ms across three runs), so limits need headroom, and a real performance sign-off wants a quiet machine.
- **Refs:** [features/0007](../features/0007-agent-test-harness.md) "What the first live runs showed"; `crates/app/src/dev_perf.rs`, `dev_perf/report.rs`.

### L-0016 — A change that looked like a regression: a game had been started between the two measurements

- **Date:** 2026-11-25
- **What happened:** After a set of performance changes the steady-animation benchmark went from 0–1 late frames in 1,440 to about 150, and from 144 to about 120 frames a second. The UI thread's time per frame had not changed. The first suspect was one of the changes (the capture texture's format), and one build-and-measure round went into it.
- **Root cause:** Nothing in the app. The baseline was measured on a quiet machine; before the second measurement a game was started on the same graphics card and was using about 40% of it. The app was simply getting fewer frames.
- **Fix:** Measured again once the game was closed.
- **Guard:** at the time, `Test-JellyGpuQuiet` in `tools/dev/koi-dev.ps1`: it read Windows' per-process GPU counters and warned, naming the program, when anything else was using a tenth or more of the card. **That script is gone** (2026-11-25: `tools/dev/` was replaced by the in-app scenario runner, features/0007) **and the check was not rebuilt.** What stands in for it: a scenario's summary splits late frames into the app's own and the rest (L-0017), which shows *that* the machine was busy but not *what* with. The rule itself: **a before/after comparison is only one if both sides were measured on the same, quiet machine — check what else is on the GPU before believing a regression, and before bisecting one.** (The same shape of mistake as L-0015: the difference was in the measuring, not in the change.)

### L-0015 — A faster build that looked slower: the measuring build paced the GPU differently from a release build

- **Date:** 2026-11-24
- **What happened:** A change that cut the UI thread's time per frame by 13% appeared to make frames *later*: in the resize benchmark the new build missed four to nine frames per run where the old one missed none to six. Three hours went into bisecting a regression that was not in the change.
- **Root cause:** The `perf` profile turned on debug assertions for every crate. With them, egui_glow calls `glGetError` after every mesh and every paint callback. That call forces the graphics driver to finish everything queued so far, so the app was being paced by dozens of forced stops per frame — which a release build never makes. How long those stops took depended on how fast the app issued its other calls, so making the app's own work cheaper moved time around rather than removing it, and the driver changed mode from run to run. Two further mistakes made it worse: comparing one baseline run against several new ones, and using a benchmark (resizing the window) whose late frames come mostly from the resize itself.
- **Fix:** `[profile.perf.package.egui_glow] debug-assertions = false`. Measured that way, old and new pace identically. A second benchmark was added for judging pace: steady animation, nothing resized.
- **Guard:** docs/14 §14.7 says what the `perf` profile does and does not share with a release build, and that with the renderer built this way the profiler's `glass` slice shows only the time to *issue* GL calls — the driver does the work later — so glass is judged by time per frame and by late frames, not by that slice. The rules that would have saved the afternoon: **compare the same number of runs on each side; measure pace with a benchmark that does nothing but draw; and before bisecting a regression, check that the build you measure with behaves like the build you ship.**

### L-0014 — Glass drawn in the wrong place at the window's edge: a paint callback's viewport is not always the rectangle you asked for

- **Date:** 2026-11-24
- **What happened:** A screenshot showed a glass button, partly off the right edge of the window, drawn wrongly. Every glass control that hung off any edge of the window had been drawn like that since the material was written.
- **Root cause:** The shader treated the viewport egui hands a paint callback as the control's whole rectangle and put the glass shape at its centre. egui clamps that viewport to the window (`ViewportInPixels::from_points`), so for a control hanging off an edge it is only the part on screen — and the shape was centred in that part. Nothing in the gallery or the screenshots ever put glass at the window's edge, so it was never seen.
- **Fix:** The callback computes where the control's centre really is, from its unclamped rectangle, and passes it to the shader (`u_panelCenter`). Wrapping rows also stop at the visible edge now (`layout::wrap`), which is what had pushed the button there.
- **Guard:** `a_panel_hanging_off_the_window_keeps_its_centre_where_it_is` covers the arithmetic. The general rule: **when a framework hands back a rectangle, read how it derives it before assuming it is the one passed in** — clamping to the screen is common. And look at the edges: narrow the window when taking screenshots of a page, not only the comfortable size.

### L-0013 — A switch that did nothing for a day: `Context::add_font` ignores a font it already knows

- **Date:** 2026-11-24
- **What happened:** The dev gallery's Typography page had a "UI font" switch that was meant to make any candidate typeface the font of the whole app. It never did anything. Fonts were compared with that page and one was chosen. The side-by-side samples on the page were real (each candidate under its own family name), so the choice stands — but the switch, and the claim that "every component switches at once", were false from the day they were written.
- **Root cause:** `egui::Context::add_font` returns early when a font with the same *name* is already installed, without looking at the families asked for. Every candidate was registered up front for the samples, so asking again with the UI families added was silently dropped. The only test covered a pure function that listed the intended bindings; nothing asked egui what it had actually bound, and nobody clicked the switch and looked.
- **Fix:** `ui/fonts.rs` keeps its own record of what is installed and gives egui a complete `FontDefinitions` through `Context::set_fonts` on every change. Control labels got their own family the same way.
- **Guard:** `switching_the_ui_font_works_after_the_first_frame` switches on a context that has already drawn a frame — the condition under which it failed — and reads the result back from egui's live definitions, not from our own intent. The general rule: **test a setting by reading back what it changed, from the thing it changes**; a test of the request is not a test of the effect. And a UI control is not done until it has been clicked and its effect seen.

### L-0012 — The text renderer silently dropped kerning: check what the renderer supports before judging (or blaming) a font

- **Date:** 2026-11-23
- **What happened:** While choosing a UI font, research into egui 0.34.3's text code found it reads only the legacy `kern` table and has no code for `GPOS`, where every modern font keeps its kerning. The bundled Inter has `GPOS` only, so it had been drawn with no kerning at all since it was added. Nobody had noticed; a font comparison done on that version would have compared spacing bugs, not typefaces.
- **Root cause:** A font was chosen from how it looks elsewhere, without checking what our renderer actually does with it. Dependencies were also three minor versions behind — egui 0.37 shapes text properly.
- **Fix:** Upgraded egui / eframe / egui_glow 0.34.3 → 0.37.0 (features/0008 Appendix C). Still missing in 0.37: any way to switch OpenType features on, so tabular numerals need a font that has them by default.
- **Guard:** Before picking or judging a font, read the renderer's own code for kerning, hinting and feature support (features/0008 Appendix C.1 is the checklist). And keep dependencies current, as [doc 06 §6.1](06-RUST-GUIDELINES.md) already says — this one cost visible quality for months.

### L-0011 — "Images lag the UI" was mostly the debug build: measure optimized before designing a fix
- **Date:** 2026-11-23 · **Type:** debugging methodology · **Severity:** med (nearly built machinery for a problem that wasn't there)
- **What happened:** image loading felt like it lagged the UI. The logs agreed: 45–75ms frames as posters arrived, with almost no time in our own UI code. I wrote that up as "likely texture uploads on the UI thread" and proposed a per-frame upload queue as the fix.
- **What measurement showed:** every number so far in this investigation had come from a plain debug build. In an optimized build with the same tools, uploads cost about a millisecond per megabyte, browsing cards ran at 144fps with 99.5% of frames on time, and "opening a card takes 85ms" was 7ms. The 45–75ms was the *dependencies* — egui's tessellation and layout, font rasterization — compiled unoptimized. [docs/14 §14.4](14-DEV-ENVIRONMENT.md) had said "debug builds of egui/video are misleadingly slow" all along; nothing made it easy to act on, because the profiler only existed in debug builds.
- **Root cause:** two gaps. No optimized build carried the dev tools, so the only measurable build was the misleading one. And the everyday build *was* that build — so the lag was real even though it was not real in the product.
- **Fix:** `[profile.perf]` (release + debug assertions) so the profiler runs optimized; `[profile.dev.package."*"] opt-level = 3` so everyday `cargo run` gets optimized dependencies (after which the everyday build also browses at ~144fps, 99.7% on time). The profiler gained an `egui_pre_paint` slice and a per-frame count of texture bytes, so "is it the uploads?" is answered by a number. The upload queue was still built, smaller than planned (1MB a frame), because one measured frame did spend 8ms on a 2MB burst — but as a bound on a real, modest cost, not as the cure for a 75ms stall that did not exist. **Applied retroactively?** partly — the *fixed* behaviour from Rounds 7–9 was re-measured on the `perf` build and holds (Round 10's table). Their "before" numbers were never re-measured optimized; they were waits on a timer (mpv's 40ms and 200ms), which optimization does not shorten, but that is an argument, not a measurement.
- **Guard against recurrence:** [docs/14 §14.7](14-DEV-ENVIRONMENT.md) opens with the two builds and says which one counts; the standard scenario (then `tools/dev/perf-run.ps1`; since features/0007 `--scenario perf-standard`) states the build it measured; the Definition of Done ([doc 09 §9.6](09-PROJECT-RULES.md)) names the `perf` profile.
- **Refs:** [features/0006](../features/0006-ui-reset-and-card-grid.md) "Round 10"; root `Cargo.toml` profiles; [ADR-0006](decisions/0006-ui-thread-never-waits.md).

### L-0010 — A blocking call into mpv from the UI thread waited on the UI thread itself
- **Date:** 2026-11-23 · **Type:** bug (threading) + debugging methodology · **Severity:** med
- **What happened:** the window froze for 210–235ms every time the fullscreen player was closed or a detail card reopened, and for ~250ms the first time any card with a trailer was opened. Found by the frame profiler on its first run ([docs/14 §14.7](14-DEV-ENVIRONMENT.md)), which attributed the time to `player::load` (`loadfile`), `player::video_ready` (a `width` property read) and player creation — not to rendering.
- **Root cause:** mpv's client API calls are synchronous: they wait for mpv's core. When mpv has handed the render API a frame, its video thread waits for that frame to be *rendered* — which only our UI thread does — giving up after 200ms. So a client API call made from the UI thread at that moment waits on the core, which waits on the video thread, which waits on the caller; the "stall" is mpv's own 200ms timeout plus change. The first guess ("mpv is slow while it tears a stream down") was wrong, and the measurement that showed it: made from another thread, the *same* calls never took 50ms in any run. The 250ms was separate and simpler — creating mpv (its hardware-decode interop) lazily, inside the first paint that needed it.
- **Fix:** the UI thread no longer calls mpv's client API at all (`player/control.rs`): commands are queued to a control thread; "is there a picture yet" comes from an events thread (`PlaybackRestart`) rather than a property read; loads are numbered so a queued command for a stream the user has already left is dropped instead of applied to the wrong one. `player::service` runs every frame to create the player on the app's first frame and to keep answering mpv when no video surface is on screen, and mpv's update callback wakes a sleeping UI. **Applied retroactively?** yes — every `mpv.command`/`set_property`/`get_property` call site in `player.rs` (seven) moved; none remain on the UI thread.
- **Measured** (standard scenario, before → after): worst frame while closing/reopening 237ms → 51–63ms; first card open no longer carries the 250ms; steady playback 143.9–144.0fps with 0–1 late frames in 10s either way. What is left in those 51–63ms is mpv rendering the *first frame* of a newly loaded stream (28–59ms, once per load) — real work on the UI thread, not a wait.
- **Also learned:** (1) a test run can be contaminated by a person. One run showed playback "stopping" on its own; the log showed a card opened with no automation command beside it — a person had clicked in the test window. Check for that before explaining an anomaly (`trailer: card opened` lines without a matching `automation: opened card`). (2) An A/B can refute your own fix's story: the per-frame `service` pump was added on the theory that it removed the wait; turning it off changed nothing measurable, so its doc comment now says it is there for API correctness, not because a number demanded it.
- **Guard against recurrence:** `player.rs`'s module doc states both rules (render must not block; no client API from the UI thread) and why; `control.rs`'s module doc gives the wait chain; a unit test pins the stale-command rule; and the profiler's `ui_screen` slice makes any blocking call that creeps back into a frame show up by name in the standard scenario (then `tools/dev/perf-run.ps1`; since features/0007 `--scenario perf-standard`).
- **Refs:** [features/0006](../features/0006-ui-reset-and-card-grid.md) "Round 9"; `crates/player/src/player.rs`, `crates/player/src/player/control.rs` (in `crates/app/src/` at the time); mpv `render.h` (`MPV_RENDER_PARAM_ADVANCED_CONTROL`, `mpv_render_context_update`).

### L-0009 — mpv's `render()` wasn't slow, it was waiting: read the API's own docs before engineering around a number (corrected 2026-11-23)
- **Date:** 2026-11-23 · **Type:** bug + debugging methodology + reversed-decision · **Severity:** high
- **What happened:** During playback the whole app ran at the video's frame rate (~24fps on a 143Hz monitor), and resizing the window while a film played was badly laggy. `render_ctx.render()` (libmpv's render API, called from `player::paint`'s GL callback on the UI thread) measured 38-40ms per call, every call.
- **What this entry originally said (wrong):** that `render()` has a *fixed ~35-40ms cost* that "belongs on its own thread". On that belief the render calls were moved to a background thread with a second, object-sharing WGL context, and this entry declared the lag fixed on the strength of one measurement: `app_fps` ~34-42 against `mpv_fps` ~24. Testing contradicted it the same day: still locked to 24fps, and resizing while watching lagged hard.
- **Root cause (corrected):** the 38-40ms was never work. By default mpv hands each frame to the render API up to 50ms early (`video-timing-offset`) and then **blocks inside `render()` until that frame's display time** — at 24fps, almost exactly one frame interval. mpv's header says so in as many words, and so does the doc comment on `libmpv2`'s own `render()`: *"This will limit your rendering to video FPS. You can prevent this by setting the "video-timing-offset" global option to 0."* Nobody read it; the number was treated as a cost to be moved rather than a behavior to be understood. Everything else followed from that:
  - The background thread still held `PLAYER`'s mutex for the whole wait, and the UI thread took that same mutex every frame — via `is_loaded`/`video_ready`, and via `dev_automation::pump` calling `player::force_mute` **every frame**. So the measuring tool was itself part of what was being measured, and the UI stayed tied to the video's rate.
  - The UI thread sampled a texture the other context was still drawing into, with nothing synchronizing the two — the "flashing black → video frame" that was then reported.
  - mpv's render context was created with one GL context current and used with another, outside what its API allows, and textures were deleted on one thread while possibly bound on the other (a `GL_INVALID_OPERATION` seen once in the log and never run down).
- **Evidence:** A/B on one binary, toggling only that option, same automated scenario ("Alien: Covenant", RTX 3080, `nvdec`, 143Hz): steady fullscreen playback `app_fps` 40.9 → 144.0; resizing during playback 25.1 → 142.2; `render()` calls over 8ms in 12s of steady playback 288 → 0. With no video at all, resizing ran at ~142fps — window resizing never had a cost of its own.
- **Fix:** `video-timing-offset=0` (`PlayerState::new`), and the background thread, second WGL context, shared-texture handoff and deferred-delete machinery all **deleted** — `render()` is back on the UI thread, in egui's own context, where it now costs ~1ms (max 3.3ms in steady playback). `force_mute` is remembered by the player instead of re-sent every frame. **Applied retroactively?** yes — `player.rs` rewritten and split (`player/surface.rs`); `dev_automation.rs`; the `Win32_Graphics_Gdi` feature that only the second context needed is gone. Verified on the final code, measured phases only: steady fullscreen 143.7-144.4fps for 12s (worst gap between frames 9.1ms); continuous resize during playback 137-145fps (avg 143.6) for 8s, each resize step answered in 18ms on average against 90ms before; no GL errors in the log; 12 screenshots taken mid-resize over bright content (7 playing, 5 paused) with no black frame among them.
- **Not perfect — what's left:** a render at a size mpv hasn't rendered before costs ~9-12ms here (it rebuilds its scaler passes), so the first sweep of a resize and the preview→fullscreen zoom each drop the odd frame (worst gap seen 32ms once, typically ≤22ms; ~126fps during the zoom). `player::RESIZE_REDRAW_INTERVAL` bounds how often that can happen. On a much weaker GPU, or with software decoding, `render()` on the UI thread could cost more than this; a render thread done properly (context created on that thread, double-buffered handoff with a sync fence) is the fallback if that ever shows up in `render_ms_max`. The ~0.2s freezes on closing the player turned out to be a different problem — see L-0010. Also found and **not** fixed (separate, older bug): the first trailer load after launch gets HTTP 403 from the resolved stream URL and never shows; later loads of the same URL work.
- **Guard against recurrence:**
  - The option carries a comment at its one call site quoting mpv's documentation and the before/after numbers, and the module doc of `player.rs` leads with it.
  - The frame profiler that replaced `dev_fps` (`dev_perf`, [docs/14 §14.7](14-DEV-ENVIRONMENT.md)) records every frame's gap and what the UI thread spent it on, separates frames the app was trying to draw from idle ones, logs a `jank:` line naming the cause of each late frame, and has a one-command scenario (then `tools/dev/perf-run.ps1`; since features/0007 `--scenario perf-standard`) that includes resize-while-playing. An averaged frame rate hid both the stall and its cause; a steady stream of ~40ms `mpv_render` slices means the blocking is back.
  - Method, for any performance claim from now on: (1) read the library's documentation for the call that is slow before measuring around it; (2) say what "fixed" would look like before measuring — 34-42fps on a 143Hz display was never it; (3) check the measuring tool isn't on the path being measured; (4) measure the scenario the report describes (resize while playing), not only the easy control; (5) prefer an A/B that changes one thing.
- **Refs:** [features/0006](../features/0006-ui-reset-and-card-grid.md) "Round 6" (superseded) and "Round 7"; `crates/player/src/player.rs`, `crates/player/src/player/surface.rs` (in `crates/app/src/` at the time); mpv `render.h` (`mpv_render_context_render`, `MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME`).

### L-0008 — A blank-screen rendering regression turned out to be the environment, not the code
- **Date:** 2026-11-23 · **Type:** debugging methodology · **Severity:** low (cost real time chasing the wrong cause, not a shipped bug)
- **What happened:** While adding the libmpv player integration (features/0005), self-captured screenshots of the real app started coming back solid black — on both the real-server path and the already-working dev-preview path. The natural suspicion was the new `libmpv2`/`windows-sys` linkage (a 121MB vendored `libmpv-2.dll` is an unusually large, "fat" build, and DLL-load-time symbol collisions with OpenGL loading are a real category of bug).
- **What actually happened:** Removing the entire mpv integration (module, dependencies, vendored lib) as an isolation test did **not** fix the black screen — it persisted with zero mpv code present. Launching a completely unrelated, previously-confirmed-working binary (`koi-egui-spike`'s own exe, untouched this session) on the same monitor **also** failed to render — one went solid black, the other solid white. Confirmed with two independent capture methods (`PrintWindow` and a raw `BitBlt` screen-region grab) to rule out the capture technique itself being broken.
- **Root cause (corrected):** originally written up as "an environment/
  display/GPU-state issue" — that diagnosis was itself wrong. The actual
  cause, confirmed later the same session: **the user's PC was locked**
  (Windows blanks every monitor on lock, which is indistinguishable from a
  GPU/driver fault from screenshots alone — a plain Notepad window and an
  unrelated binary both went blank too, exactly as a real hardware issue
  would look). Not a defect in any of the day's code changes either way, but
  the specific "GPU/environment" diagnosis was a misdiagnosis, not just an
  unresolved unknown.
- **Guard against recurrence:** when a previously-working visual verification
  suddenly goes blank/black mid-session, **first rule out the simplest cause
  — the screen being locked or the monitor asleep** (ask the user, or check
  session-lock state if possible) before escalating to "test a known-good,
  unrelated binary" or any deeper GPU/driver investigation. A locked screen
  and a genuine rendering fault produce identical blank screenshots, so the
  cheap check must come first, not after an isolation test.
- **Refs:** [features/0005](../features/0005-player-mvp.md) (its Decision log has the full blow-by-blow), [features/0006](../features/0006-ui-reset-and-card-grid.md).

### L-0007 — New GL texture memory left uninitialized shows through as stray colors at edges
- **Date:** 2026-11-22 · **Type:** bug (rendering) · **Severity:** low (cosmetic, but easy to misdiagnose as a math bug)
- **What happened:** A stray color seam appeared right at a glass panel's exact right edge, only at the window's true boundary. Looked like a shape/math bug at first.
- **Root cause:** the capture texture was allocated with `PixelUnpackData::Slice(None)` (no initial data), leaving its GPU memory as whatever garbage was already there. Wherever a panel's capture region didn't *exactly* cover the allocated size (e.g. a 1px viewport/framebuffer rounding at a window's true edge from DPI scaling), that uninitialized memory showed through directly.
- **Fix:** always allocate capture textures with a defined fill (`vec![0u8; w*h*4]`, opaque black), never `Slice(None)`. Also inset capture rects 1–2px from a window's true edges as a second, independent guard against the rounding itself.
- **Guard against recurrence:** `widgets::glass::ensure_texture`'s doc comment states this explicitly; any future capture-texture code in the crate should follow the same rule.
- **Refs:** [features/0003](../features/0003-liquid-glass-material.md), [ADR-0005](decisions/0005-liquid-glass-unsafe-scope.md).

### L-0006 — A profile term left non-zero outside its valid domain silently dominated the whole shape
- **Date:** 2026-11-22 · **Type:** bug (shader logic) · **Severity:** high (the material looked flat/wrong by design, not by a visible glitch — easy to mistake for "this is just how it looks")
- **What happened:** The Liquid Glass material's "looks flat" / "I can see the center clearly" symptom — full-strength bending and specular highlight visible even at a shape's dead center, when it should fade to near-zero there.
- **Root cause:** the outer-refraction-band weight was computed as `quarterCircleProfile(clamp(outsideDist / bevel, 0, 1))`, where `outsideDist = max(sdEdge, 0.0)`. That expression is `0.0` for **every** point inside the shape — not just points "near" the boundary — so `outerT` was always `0`, and `quarterCircleProfile(0) == 1.0` (the profile's value *at* the rim, not "no effect"). The outer term was therefore evaluating to full strength across the *entire* interior and dominating `max(innerProf, outerProf)` everywhere, including dead center.
- **Fix:** gate the term explicitly on actually being outside: `outerProf = sdEdge > 0.0 ? quarterCircleProfile(outerT) : 0.0`. A distance clamped to a boundary (here, `max(x, 0.0)`) reading as `0` does not mean "at the boundary" — it means "anywhere on the clamped side," which is a much larger set than intended.
- **Diagnosed via:** a dedicated debug-visualization shader mode (`u_debugMode` uniform, toggled via an env var read at startup rather than a keypress, specifically to avoid stealing window focus from whatever else was on screen) that rendered the raw profile term as grayscale — made the "full white across the whole interior" bug immediately visible instead of guessing from the composited result.
- **Guard against recurrence:** any future SDF-derived profile term must be reviewed for what its driving distance actually equals away from the boundary it's meant to gate, not just at the boundary itself. `widgets::glass`'s shader comment calls this out at the exact line.
- **Refs:** [features/0003](../features/0003-liquid-glass-material.md), [ADR-0005](decisions/0005-liquid-glass-unsafe-scope.md).

### L-0005 — Two independently-singular gradient fields don't cancel each other's singularity by blending
- **Date:** 2026-11-22 · **Type:** bug (shader logic) · **Severity:** med (visible crease/triangle artifact, several fix attempts before the real cause was found)
- **What happened:** A visible crease/triangle artifact at a rounded shape's medial axis (both diagonals for a square, the exact center for a circle) survived two separate attempted fixes (blending the exact analytic SDF gradient with a radial gradient at increasing weights).
- **Root cause (two compounding bugs, found in sequence):** (1) the *exact* analytic gradient of a rounded-box SDF has a genuine mathematical discontinuity along the medial axis — blending it with a second field that is *also* singular at the same point doesn't remove the discontinuity, since both vanish/flip at the same location. (2) Separately, the specular term's `pow(dot(normal, light), specPower)` amplified any tiny residual direction jitter in that gradient far more than the (linear) refraction offset did, turning a barely-visible wobble into a sharp visible triangle — confirmed by disabling specular entirely and observing clean rendering.
- **Fix:** (1) replace the exact analytic gradient with a *finite difference* of the SDF using a step size scaled to the shape's own size (matching Apple's documented "smoothness: 8" parameter) — this is the real documented technique, not a workaround; a finite-difference step naturally averages over the sharp transition instead of reporting it exactly. (2) decouple the specular term's normal to use a separate, purely-radial gradient (singular only at the exact center, where the profile weight is already ~0) instead of the box-SDF gradient used for refraction.
- **Guard against recurrence:** when two fields each have their own singularity, suspect that blending them won't fix either; isolate each shader term independently (toggle it off) before concluding a visible artifact comes from "the gradient" generically — it narrowed this from "the gradient is wrong" to "specifically the specular term's coupling to it is wrong."
- **Refs:** [features/0003](../features/0003-liquid-glass-material.md), [ADR-0005](decisions/0005-liquid-glass-unsafe-scope.md).

### L-0004 — RustRover's Cargo run failed to link (`cannot find -lshlwapi`) — wrong MinGW on the IDE's PATH
- **Date:** 2026-06-16 · **Type:** bug (toolchain/config) · **Severity:** med (blocked running from the IDE; the CLI build was fine)
- **What happened:** `cargo build`/`clippy`/`test` from the shell were all green, but launching the app from RustRover's Cargo **run configuration** failed at link time: ``ld: cannot find -lshlwapi`` (a Windows import lib pulled in by `arboard`/`eframe`).
- **Root cause:** the `x86_64-pc-windows-gnu` target drives linking through `x86_64-w64-mingw32-gcc`, resolved from the **invoking process' PATH**. The shell resolves the **WinLibs** gcc (complete — it has `libshlwapi.a`); RustRover's process PATH resolves a *different, incomplete* MinGW that lacks the Windows import libs. Same project, same toolchain target — links from the CLI, not from the IDE.
- **Fix:** pin the linker to the known-good WinLibs gcc in **`.cargo/config.toml`** (`[target.x86_64-pc-windows-gnu] linker = "…/winlibs/mingw64/bin/x86_64-w64-mingw32-gcc.exe"`). cargo reads it on every invocation, so the shell and RustRover now link against the same complete toolchain. **Confirmed:** the app builds and launches from the "Run koi" config. **Applied retroactively?** n/a. Machine-specific (absolute path) ⇒ **gitignored** (like `.mcp.json`).
- **Guard against recurrence:** documented in [docs/14 §14.1](14-DEV-ENVIRONMENT.md); a wrong/missing import lib re-surfaces as an immediate, explicit ``cannot find -l…`` error, so it can't pass silently. Alternative real fix: ensure WinLibs is first on RustRover's PATH (relaunch the IDE from an environment that has it).
- **Refs:** [ADR-0003](decisions/0003-windows-toolchain.md), [docs/14 §14.1](14-DEV-ENVIRONMENT.md).

### L-0003 — RustRover MCP never connected: the stdio bridge can't open a loopback NIO selector
- **Date:** 2026-06-15 · **Type:** bug (tooling) · **Severity:** med (blocked the IDE/MCP integration; not the build)
- **What happened:** The `rustrover` MCP server (configured in `.mcp.json`) showed as "connecting" at session start but its tools never appeared. The config looked correct — paths valid, RustRover running, the MCP server listening on the configured port 64342.
- **Root cause:** The configured transport was JetBrains' **stdio bridge** (`com.intellij.mcpserver.stdio.McpStdioRunnerKt`, run via RustRover's bundled JBR `java`). Run directly, that bridge dies at startup with `java.io.IOException: Unable to establish loopback connection` in `sun.nio.ch.PipeImpl$Initializer.init` — a freshly-spawned JBR `java` can't create the **loopback self-pipe** its ktor NIO selector needs. The failure is on a worker thread, so the bridge's main thread then hangs "connecting" forever → no tools. Verified the failure is **independent of** the selector provider (`WEPollSelectorImpl` *and* the classic `WindowsSelectorImpl` both fail), `-Djava.net.preferIPv4Stack`, and the Claude Code tool sandbox (reproduced with it disabled). RustRover itself (same JBR, already running) and Rust/.NET loopback all work — so it's specific to newly-spawned JBR `java`, most likely **security/firewall software blocking the JVM's loopback self-connection**.
- **Fix:** Bypass the bridge entirely. RustRover's MCP server also exposes a standard **MCP HTTP+SSE** endpoint, so point Claude Code at it directly: `{"type":"sse","url":"http://127.0.0.1:64342/sse"}`. Verified end-to-end with a manual handshake (GET `/sse` → `event: endpoint`; POST `initialize` → `serverInfo: "RustRover MCP Server" 2026.1.3`, `tools` capability). **Applied retroactively?** yes — `.mcp.json` switched to SSE; [docs/14 §14.3](14-DEV-ENVIRONMENT.md) rewritten (SSE primary; explicit warning against the stdio bridge). *Takes effect on the next Claude Code session (MCP loads at session start).*
- **Guard against recurrence:** [docs/14 §14.3](14-DEV-ENVIRONMENT.md) now documents SSE as the config and warns off the stdio bridge, with a one-line `curl http://127.0.0.1:64342/sse` smoke check. (A stronger mechanical guard isn't possible — `.mcp.json` is gitignored/machine-specific.)
- **Refs:** [docs/14 §14.3](14-DEV-ENVIRONMENT.md).

### L-0002 — `rust-toolchain.toml` `channel = "stable"` selected the linker-less MSVC toolchain
- **Date:** 2026-06-15 · **Type:** bug (config) · **Severity:** med (caught at scaffold, before it broke a build)
- **What happened:** The M0 scaffold called for pinning `channel = "stable"`. On this machine a bare `channel = "stable"` resolved to **`stable-x86_64-pc-windows-msvc`**, *not* the intended GNU toolchain — even though `rustup`'s **default toolchain** was `stable-x86_64-pc-windows-gnu`. The MSVC toolchain has no linker installed here (the entire reason for [ADR-0003](decisions/0003-windows-toolchain.md)), so taking the instruction literally would have failed every build with ``linker `link.exe` not found``.
- **Root cause:** `rustup` tracks two independent settings — the **default toolchain** (set to GNU by the env setup) and the **default host triple** (left at the install default, `…-msvc`). A bare channel name in `rust-toolchain.toml` resolves against the **default host**, not the default toolchain, so it picked MSVC. Verified empirically before writing the file.
- **Fix:** Aligned the host with ADR-0003 via `rustup set default-host x86_64-pc-windows-gnu`, so the portable `channel = "stable"` now resolves to GNU here — and still resolves correctly per-OS for future macOS/Linux contributors and CI, unlike hard-coding `stable-x86_64-pc-windows-gnu` in the committed file. **Applied retroactively?** n/a (first code). Verified: bare `channel = "stable"` → `stable-x86_64-pc-windows-gnu`; the workspace builds, links, and runs its tests with no MSVC tooling (ring TLS included).
- **Guard against recurrence:** documented in [docs/14 §14.1](14-DEV-ENVIRONMENT.md) (the Windows default-host must be GNU); the committed `rust-toolchain.toml` carries a comment pointing here. A wrong host re-surfaces immediately as a hard linker error on the first build — it cannot pass silently.
- **Refs:** [ADR-0003](decisions/0003-windows-toolchain.md), [docs/14](14-DEV-ENVIRONMENT.md), [features/0001](../features/0001-server-connection-and-login.md).

### L-0001 — Initial "no async runtime" choice was reversed
- **Date:** 2026-06-15 · **Type:** reversed-decision · **Severity:** med (caught at planning, before code)
- **What happened:** Planning first chose **no async runtime** (blocking `ureq` + threads); on review it was reversed to **Tokio + `reqwest`**. *The decision and its full rationale live in [ADR-0002](decisions/0002-async-runtime.md) — not repeated here.*
- **Retroactive fix (what this log uniquely records):** the reversal was swept across **all** docs (02, 03, 04, 06, 07, 09, 10, 12, AGENTS.md, features/0001, README) so no stale `ureq`/no-runtime references survive as the current plan — only deliberate rejected-alternative framing.
- **Guard against recurrence:** the [dependency budget](03-TECH-STACK.md#38-dependency-budget--what-each-major-choice-costs) now frames runtime/dep choices on multiple axes.

> **Meta-lesson (the generalizable takeaway — the reason this is a *lesson* and not just an ADR):** weigh a dependency/architecture decision on *all* the axes that will matter later — ecosystem fit, cancellation/lifecycle, future features — not just the one salient today (here, dep count). Pressure-test load-bearing choices against the roadmap before committing.

<!-- Add new entries ABOVE this line, newest first. -->

---

*See also: [ADRs](decisions/) (decisions), [09 — Project Rules §9.12](09-PROJECT-RULES.md) (the retroactive-fix + stay-current policy this log implements), [AGENTS.md](../AGENTS.md) (session hooks).*
