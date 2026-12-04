# Feature 0041 — Reset Koi

- **Status:** Done 2026-12-04: built and tried in the real app.
- **Milestone:** cross-cutting
- **Last worked by:** an agent on 2026-12-04
- **Related docs:** [0040](0040-config-crate.md) (what Koi keeps, `AppPaths`), [02 §2.6](../docs/02-ARCHITECTURE.md)

## Goal

One way back to a Koi as it was on its first start: every sign-in forgotten and everything it keeps erased, for when something is wrong that clearing the cache doesn't fix, or before handing the computer on.

## Scope

**In scope:**
- Settings → About → Reset Koi, at the end of the page, asking through a warning first.
- Forgetting every saved account's sign-in (the system's credential store), and erasing Koi's folders: settings, accounts, every window's folder, pictures, logs, downloads.
- Starting Koi again afterwards, on the first setup.

**Out of scope:**
- Ending the sessions on the servers: Koi closes at once, and a reset never waits on the network. The server forgets them as it does any unused device, or from Settings → Profile → Devices on another one.
- Other Koi windows still open: they keep running on what they had in memory, and may save it again.

## Design / approach

- **Asked for in the window, done after it closes** (`crate::reset`). The About page's row opens a `Dialog` (Cancel / Reset); the go-ahead sends `Action::Reset`, the app notes the saved accounts' ids and closes the window. `main` then, once `run_native` has returned (the settings writer has finished, `Persist`'s drop), forgets each sign-in, closes the log, erases every folder in `AppPaths::roots`, and starts the program again. Doing it while the window was open would leave the log file in use and let a save made as the window closes bring a settings file back.
- **`AppPaths::roots`** (`koi-config`): every folder this Koi keeps things in, the config root and the cache root (every window's folder is under them). A dev build on a copy of the installed Koi's settings (0040) adds Koi Dev's own `config` folder.
- **The Koi started after a reset** gets `KOI_FRESH`: it starts on its own empty folders, not on a dev build's fresh copy of the installed Koi's settings, which would bring every account back.
- Forgetting the sign-ins runs on a thread of its own: the thread that drew the window is still the UI thread to the credential store's `must_not_block` guard.
- No new dependencies.

## Task checklist

- [x] About → Reset Koi row and warning dialog (`shell/settings/reset.rs`)
- [x] `Action::Reset` → `reset::ask`, the window closes
- [x] After the window: sign-ins forgotten, `AppPaths::roots` erased, Koi started again with `KOI_FRESH`
- [x] Tried in the real app: reset, Koi comes back on the first setup, Credential Manager has no "Koi Dev" entries for the accounts

## Decision log

- 2026-12-04 — After the window closes, not in it: the log file is open until then, and the settings writer saves as the window closes.
- 2026-12-04 — No server sign-out: the window closes at once and the runtime stops without waiting, so a sign-out request would mostly not be sent; waiting for it would make a reset hang on a server that is down.

## Verification

`cargo clippy -p koi --all-targets -D warnings` and `cargo fmt --check` clean. No test: the work is deleting folders and the credential store, and the flow is one button.

Real app, 2026-12-04 (release dev build on a copy of the installed Koi's settings): Settings → About → Reset Koi → Reset closed the window and Koi came back on the first setup. Afterwards the build's copy folder was gone, `Koi Dev\config` held only the new start's `config.toml` (no accounts), `Koi Dev\cache` only the new start's `logs`, and the account's "Koi Dev" entry was gone from the credential store. Other builds' copies and `device-id` were left, as designed.

## Resume here 👈

Done. Nothing left for this feature.
