# Feature 0036 — Profile

- **Status:** Built (headless). Settings opens with the signed-in person at the top of its sidebar. Their page shows their picture (press to change it; a bin on its edge removes it), role and last sign-in. From there they can sign another device in by its Quick Connect code, see the devices signed in as them (and sign one out, as an administrator), change their password in a dialog, and sign out. Linked accounts are a greyed placeholder. Not yet tried against a real server.
- **Milestone:** M3 (see [docs/07-ROADMAP.md](../docs/07-ROADMAP.md))
- **Last worked by:** agent on 2026-12-03
- **Related docs:** [docs/04 §4.1](../docs/04-JELLYFIN-API.md), [docs/15](../docs/15-DESIGN-SYSTEM.md) (`Sidebar`, `Dialog`), [features/0023](0023-settings-and-welcome.md)

## Goal

The person using Koi is the first thing in Settings, with their picture, as System Settings puts the Apple Account. From there they manage what is theirs on the server without opening Jellyfin's web page: picture, password, and devices.

## Scope

**In scope:**
- A person row at the top of Settings' sidebar, and of the narrow window's list: picture, name, "Profile and password".
- The Profile page, top to bottom:
  - **the header:**
    - the picture large. It is a button: pressing it opens the system's Open dialog, then a crop dialog (drag to move, scroll or slide to scale; the circle it will be seen in drawn over it) and Use picture sends the square chosen. Pointed at, it darkens under an upload symbol, and with a picture a round bin sits on its lower edge to remove it;
    - the name, then the server ("Administrator · Server" for an administrator), then "Last signed in …";
  - **Sign in a device:** the row's button opens a dialog of six boxes (`CodeField`) for the code another device shows for Quick Connect. Each digit moves to the next box, and the sixth sends it: nothing to press. The row says so when Quick Connect is off on the server;
  - **Signed in on:** the devices signed in as the person, this one first, then the connected ones, each with its app and "connected now" or when it was last used. Five show; "Show N more" lists the rest ("Show fewer" again). An administrator can sign one out; a note says only administrators can;
  - **Sign out unused devices** (administrators): 30 / 60 / 90 days (60 by default), and "Sign out (N)", which asks first, then signs out every device not used for that long (never this one or one connected now);
  - **Password** (Change password…, a dialog) and **Sign out**;
  - **Linked accounts:** Trakt and Letterboxd with their logos (drawn, `profile/logos.rs`, through `ListRow::mark`), greyed. Hovering says they come with Koi Enhanced.
- The new picture shows at once in the account menu and in Settings, and goes into the shared accounts file for other windows.

**Out of scope:**
- Changing the user name. Only an administrator can rename a user (`POST /Users/{id}` takes the whole policy).
- Rotating or filtering the picture.
- Linking Trakt or Letterboxd for real. That is Koi Enhanced's (its `docs/SPEC.md`).
- Watch statistics. Koi would have to count them itself.

## Design / approach

- **API** (`crates/api/src/profile.rs`), Jellyfin 10.9+ routes:
  - `POST /UserImage?userId=`, with the picture base64-encoded and the picture's own `Content-Type`, which is how Jellyfin reads it;
  - `DELETE /UserImage?userId=`;
  - `POST /Users/Password?userId=` with `{CurrentPw, NewPw}`. A 403 means the current password is wrong;
  - `POST /QuickConnect/Authorize?code=&userId=`, which returns whether it took. A 404 means no device is waiting with that code;
  - `GET /Devices?userId=` (each device's `DateLastActivity`) and `DELETE /Devices?id=`, administrators only;
  - read as well: `UserDto.LastLoginDate`, and from `GET /Sessions` which devices are connected now.
- **UI** (`shell/settings/profile.rs`, `profile/devices.rs`):
  - `Ask` (`Refresh`, `ChoosePicture`, `UsePicture`, `CancelPicture`, `RemovePicture`, `Password`, `Authorize`, `SignOutDevices`) goes out through `Shown::profile` → `shell::Action::Profile`. `Ask`'s `Debug` hides passwords and codes;
  - `Facts` (`Unknown`, `Asking`, `Known`) comes back in `Seen::profile`. The shell asks again each time the page is gone to, and keeps the last answer on screen meanwhile.
- **App** (`app/profile.rs`):
  - everything runs on the runtime. `Refresh` asks `/Users/Me`, `/QuickConnect/Enabled`, `/Sessions` and `/Devices` at once (`tokio::join!`). The devices come from `/Devices` (an administrator's) with their real last use, marked connected where a session of the person's is open; without it, the person's connected sessions, one per device. This device first. Whatever fails is left out rather than failing the rest;
  - a picture goes through `rfd::AsyncFileDialog` and a file read (at most 20 MB), decoded and kept at most 2048 px on a side (`Done::Picked`). The shell shows it in the crop dialog (`Shell::set_cropping`, `profile/crop.rs` for the square, which is pure and tested). `Ask::UsePicture([left, top, side])` cuts that square, scales it to at most 512 px, sends it as a PNG (transparency kept), then asks `GET /Users/Me` for the new tag. The tag goes into the active account and the accounts file. The square itself becomes the avatar at once (`Avatar::from_texture`) and is saved in the cache under the new tag (`avatar::save`), so nothing is fetched back;
  - answers come back as `AppEvent::Profile(Done)`, with a toast.
- **Sidebar** (`koi-ui`): `SidebarEntry::Person` for the person row, and `plain(true)` for Settings' column when the app's own sidebar is open (see 0023).
- **New dependency:** `rfd` 0.18, for the system's own Open dialog (IFileDialog, NSOpenPanel, the desktop portal). Default features are off and `xdg-portal` is on, so it needs no GTK. On Windows it pulls nothing that wasn't already built.

## Task checklist

- [x] API calls, with a wiremock test of what is sent (picture, password, Quick Connect), and a base64 unit test
- [x] Person row in the sidebar and the list
- [x] Profile page: header, Quick Connect, devices, password dialog, sign out, linked accounts; every control named
- [x] App: facts, picker, upload, removal, password, authorizing, signing a device out, toasts
- [x] Test: the Profile page's snapshot, and that pressing the picture asks for the picker
- [x] Docs: 04 (endpoints), 03 (rfd), 15 (Sidebar, Dialog), 0023, STATUS
- [ ] Tried against a real 10.11 server

## Decision log

- 2026-12-03 — The profile gets its own section, first, rather than living in Servers. System Settings and iPad Settings both lead with the account, and the picture makes Settings recognisably yours.
- 2026-12-03 — Base64 body for `POST /UserImage`. Jellyfin's image controller reads the body as base64 text, not raw bytes.
- 2026-12-03 — Change password is a row whose button opens a dialog. `Dialog::ready` greys the go-ahead button until the new two agree. Three fields on the page took room for something done rarely.
- 2026-12-03 — The picture itself is the button that changes it, with an upload symbol over it while pointed at. The bin sits on its lower edge, apart from the main action, so removing is never a mis-click on uploading.
- 2026-12-03 — Signing a device out is offered only to administrators. Jellyfin's `DELETE /Devices` requires it, and no route lets a user end another of their own sessions.
- 2026-12-03 — The facts are asked once per visit. The shell marks them `Asking` as it passes the request on; the page asked on every frame before the answer came, which a test caught.
- 2026-12-03 — The role is words under the name ("Administrator · Server") rather than a badge beside it, which kept the header's lines centred and simple.
- 2026-12-03 — A device's time comes from `/Devices`, not `/Sessions`. `/Sessions` lists only connected apps, and each app's keep-alive moves its `LastActivityDate` on, so every device read "3 min ago". A connected device now says "connected now"; a time shows only where the server keeps a real one (`/Devices`, administrators only).
- 2026-12-03 — Quick Connect is a dialog of six boxes that sends itself at the sixth digit, as a sign-in code is typed on Apple's devices. A field and an Authorize button on the page asked for a press that added nothing.
- 2026-12-03 — The upload symbol is Lucide's plain `upload`; the bin sits on the circle's lower-right curve (45°), as a badge on an app icon, not under its middle.
- 2026-12-03 — A long-used server collects a device for every browser and app ever signed in, so the list shows five, and an administrator can sign out every device unused for 30, 60 or 90 days at once, after a confirmation. 60 by default: a device used now and then (a holiday laptop, a spare-room TV) is left alone. They are removed one request each, as Jellyfin's route takes one; the toast says how many went.
- 2026-12-03 — The device rows grow open and close (`devices::reveal`, 0.28 s): the rest of the list opens under "Show N more" (plain centred words, not a row with a tile), and a device signed out shrinks away at once, coming back if the server kept it (the shell numbers each answer, `Known::answer`, so a fresh answer ends it). While devices are signed out the inactive row shows a spinner. Messages carry their own symbol (a check, a warning, sign-out), not one speech bubble for all (`KoiApp::tell`).
- 2026-12-03 — The picture shows a spinner on itself while a chosen picture is sent, and only from when a file is picked (`Done::Uploading`): busy while the Open dialog was still up read as stuck. The line under the name no longer changes for it.
- 2026-12-03 — The account menu's header (the person's name and picture) opens the Profile, as the Apple Account at the top of System Settings does.
- 2026-12-03 — Settings shows the toolbar's own picture of the person (`Shell::picture`). The accounts' loader reads only the cache, and missed a picture changed on the web page (docs/13 L-0052).
- 2026-12-03 — A crop step after all (reversing "no crop step"): a wide photo cropped to fit put the wrong part in the circle, with no say in it. A square dialog over the picture, the circle drawn on it, drag and scale, kept in the picture's bounds; one slider and the scroll wheel, nothing more.
- 2026-12-03 — What is sent is the square, at most 512 px, as a PNG, not the file chosen: the crop has to be applied before sending, and it keeps the upload small. A PNG keeps a transparent picture's background.
- 2026-12-03 — The picture just sent shows at once, from the square itself. Loading it back from the server dropped the old picture first, so the initial flashed and the page shifted before the new one came (docs/13 L-0053).
- 2026-12-03 — The shift was a second bug: the spinner shown over the picture while it is sent was placed with `ui.put`, which pulled everything under the header up for as long as the upload took. It is drawn in a child of its own now (docs/13 L-0054).

## Verification

- `crates/api/tests/profile.rs` checks the routes, query, content type and bodies against wiremock.
- `profile/crop.rs`'s tests: the first square is the largest in the middle; dragging and scaling never leave the picture. The page and the crop dialog have no UI test or screenshot of their own (tests cover the core only, AGENTS.md §4); they were looked at in the dev build.
- 2026-12-03 — A picture just sent now shows even when `/Users/Me` returns no tag for it: before, no tag fell back to loading with none, which shows the initial. Only cached when there is a tag. Not reproduced headless, so still to check live.
- Not yet: against a real server.

## Resume here 👈

Built headless. Next: try it against a real server. Check that:
- a picture chosen and cropped appears at once in the account menu, with no flash of the initial, and on Jellyfin's web page as cropped; Remove picture brings back the initial;
- a wrong current password says so;
- a TV's Quick Connect code signs it in;
- the devices list matches the dashboard (as an administrator, with times; as a user, the connected ones), and an administrator's Sign out ends that device.

Linking Trakt and Letterboxd waits for Koi Enhanced.
