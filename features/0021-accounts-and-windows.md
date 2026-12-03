# Feature 0021 — Several accounts, and a window per account

- **Status:** In progress — merged into `main` 2026-11-29 with watch together. Used live: two windows signed in as two users, for testing watch together. The accounts dialog became the account menu's popover and Settings → Servers (2026-12-03). After a first look, a compact menu with Switch account's accounts beside it, sign-out in a dialog, and Back from adding an account keeping the session. Not recorded as tried live: the menu, switching, signing out another account, the shared list across running windows.
- **Milestone:** M1, pulled forward for testing watch together (features/0010)
- **Last worked by:** agent, 2026-12-03 (the compact account menu)
- **Related docs:** [features/0012](0012-app-shell.md) (the account menu), [features/0011](0011-setup-and-sign-in.md) (sign-in), [ADR-0004](../docs/decisions/0004-keyring-crate.md) (tokens in the OS store)

## Goal

Stay signed in to several accounts, on one server or several, and switch between them without signing in again. Open a second Koi window signed in as another account, so one person can test watch together with themselves (2026-11-28).

## Scope

**In scope:**
- **The account menu (features/0012):**
  - every other saved account, by name with its server beside it; a click switches to it;
  - **Add account** (sign in to another user or server, keeping the others);
  - **New window**;
  - Settings;
  - **Sign out**, of this account only.
- **Switching:** no signing in again, because the token is saved per account (ADR-0004). The splash greets the account, and Home loads.
- **Add account:** the sign-in screen. Back from its first step returns to the account you were on.
- **Sign out:** removes this account and its token. You land on another saved account if there is one, otherwise on sign-in.
- **New window:** a second Koi window (a separate process). It signs in as the next saved account, or shows sign-in if there is no other. It has its own settings, cache, log and device id, so the server treats it as a separate device.

**Out of scope:** a settings page for accounts (renaming, reordering). Several accounts in one window at once.

## Design

- **Accounts** were already in the config (`Config::accounts`, `active`), each with its token in the credential store under its own id, with `upsert_account`, `set_active` and `remove_account`. Only the UI was missing.
- **Switching** goes through the same path as a restored session at start-up:
  - drop the client, the live connection, Home and the details;
  - set the account active and save;
  - `tasks::restore` with that account's saved token;
  - the splash greets the account, as at start-up.

  A token the server no longer accepts lands on sign-in for that account, as at start-up.
- **Windows:** the main window's settings stay where they are.
  - A window Koi opens is window `N` (2, 3, …), with its own folder: `…\Koi\windows\N\` for the config, cache and log.
  - Koi starts it as a new process, with `KOI_WINDOW=N` and `KOI_ACCOUNT=<account id>` set in its environment. Release builds take no command-line arguments, so the environment it is.
  - On its first start, window `N` copies the saved accounts (not the tokens, which are shared through the credential store under the same ids) from the main window's config. It makes `KOI_ACCOUNT` active, and makes a **new device id**: one device id signed in twice as the same user would be one session on the server.
  - After that, its config is its own. The main window and window 2 never write the same file.
  - Its title says which account it is, and **Discord presence is off** in it. Two windows would fight over one Discord status.
- **The menu** (`shell/account.rs`) is built from the saved accounts each frame, instead of a fixed list.

## Changes after the first try (2026-11-28)

- **The sign-in "didn't save".** TestUser was saved, but only in window 2's own config. The main window didn't know about it, and reopening window 2 cleared its choice. Fix: one **shared account list**, `accounts.toml` beside the main config (`accounts.rs`).
  - Every window keeps it in memory and reloads it when its account menu opens (its accounts dialog, until 2026-12-03).
  - Each change (sign-in, sign-out) is read, merged and written back on the persist thread, so two running windows never undo each other.
  - A window's own config keeps only its device id, settings and its choice of account. Older configs' accounts move to the shared file once, merged.
- **New window only in dev builds** (`perf` included), not in release.
- **The faint server name in the menu** is gone with the account rows. The menu is now: **Accounts…**, New window (dev), Settings, Sign out.
- **The accounts dialog** (`accounts_dialog.rs`) lists every saved account: its picture (from the shared avatar cache), its name, its server and "last used" (`Account::last_used`, set on each sign-in). Each row has:
  - **Switch** (or "Current");
  - **sign out**, without switching to it: press once, then confirm. Its token and its place in the list go, and its session on the server ends (`tasks::end_session`).

  At the bottom: Add account, Done.

## The account menu as a popover (2026-12-03)

The dialog is gone (`accounts_dialog.rs` deleted). The avatar opens a glass popover (`shell/account.rs`):
- who is signed in, with their picture and server;
- every other saved account with its picture, server and "last used": one click switches to it;
- Add an account;
- Check for updates (with what the last check found beside it; "Update to Koi X" instead when one is on offer), Servers and accounts (Settings → Servers), Settings, New window (dev builds);
- Sign out.

Opening it reads the shared `accounts.toml` again (`Action::RefreshAccounts`), as opening the dialog did. Signing out an account without switching to it, and adding one, are on each server's page in Settings → Servers (features/0023). The pictures come from `account_pictures.rs`, loaded from the shared cache for every saved account.

### After the first look (2026-12-03)

- **A compact menu.** The popover's tall settings rows and wide padding made it large, and it grew with each account. Now its rows are a menu's (`tokens::menu`: 30-point rows, 6-point inset, the soft highlight), drawn by `shell/account/row.rs`, and the popover takes `Popover::pad`. Top to bottom: who is signed in (a button to their profile); **Switch account ›**; Check for updates, Server settings, Settings, New window (dev); **Sign out** in red.
- **Switch account opens a menu of its own** beside it (`shell/account/switch.rs`), as a macOS submenu: the other accounts with their pictures and servers, then Add an account. It opens when the pointer comes onto the row (or it is clicked) and closes when the pointer moves onto another row. It is drawn before the menu, from where its row was last frame, so a click in it counts before the menu closes on a click outside itself.
- **Signing out asks in a dialog** ("Sign out?", Cancel / Sign out; `App::ask_leave` with `Leave { account }`), from the menu and from a server's page alike. The page's button no longer turns into a confirm button in place.
- **Back from adding an account returns to the session as it was.** Adding one no longer lets go of the session first: the signed-in screen is set aside (`App::parked`) and comes back on Back, with no empty shell and no reload. Only a sign-in to the new account lets it go (`on_connected`).
- **Servers and accounts opens the current server's page** (Settings → Servers → this window's server), not the list: that is the server the user is thinking of.
- **The header opens the profile; "Server settings"; Settings at Playback** (2026-12-03). Pressing the name and picture at the top goes to Settings → Profile (features/0036), as the Apple Account at the top of System Settings does. "Servers and accounts" is now "Server settings": the accounts are on the server's page, and the row is about the server. Settings always opens at Playback in a wide window, as the profile and the servers have their own ways in.
- **Add an account from a server's page starts on that server's sign-in.** The server's address is filled in and checked at once (`Setup::adding_to`, `Ask::AddTo`), so only the user name and password are left to type. The menu's own Add an account still asks for the server.

## Task checklist

- [x] Menu: Accounts…, New window (dev builds), Settings, Sign out.
- [x] Accounts dialog: picture, name, server, last used; switch, sign out without switching, add.
- [x] Shared account list for all windows (`accounts.rs`), with older configs merged in.
- [x] Switch, Add account with Back, Sign out of this account landing on the next one (`app.rs`).
- [x] Windows: `KOI_WINDOW` folders, `KOI_ACCOUNT`, a device id of their own, the title, no Discord.
- [x] Tests: the menu rows, the dialog's "last used", two windows' changes both landing in the shared file, the move from older configs, and a window's account choice.
- [x] Tried live: two windows as two users (before the shared list).
- [x] The account menu as a popover with the accounts in it, Check for updates, Servers and accounts (2026-12-03); test `shell::tests::the_account_menu_switches_accounts_and_opens_settings`; screenshot `account_menu`. The dialog and its screenshot are gone. The server pages' own test and screenshots were later removed to keep UI tests to one key flow (AGENTS.md §4).
- [x] The compact menu with Switch account's own menu, sign-out in a dialog, Back from adding an account keeping the session (2026-12-03); screenshot `account_menu` shows the accounts menu open.
- [x] Servers and accounts opens the current server's page; Add an account from a server's page is filled in with that server (2026-12-03).
- [ ] Try live: the menu and its accounts menu, switching, signing out another account from its server's page, adding one and going Back, the shared list across windows.

## Decision log

- 2026-11-28 — A window per account is a separate process with its own folder, not a second window in one process. The app is built around one window and one session. Two processes sharing one config file would overwrite each other's changes.
- 2026-11-28 — Windows share the main window's tokens through the credential store, so a new window needs no new sign-in.
- 2026-12-03 — The accounts go straight into the account menu, as a popover with their pictures; the dialog is gone. Switching took two steps through a dialog that covered the page, for the thing the menu is most often opened for. Managing accounts (signing one out, adding one) moved to Settings → Servers, grouped by the server they are on.
- 2026-12-03 — The accounts move out of the menu into a menu of their own beside Switch account, and the menu's rows become a menu's. A popover of settings rows was too big for a menu opened many times a day.
- 2026-12-03 — Adding an account keeps the session until the new one has signed in. Letting it go first left an empty shell to reload on Back.

## Resume here 👈

Built; the menu is headless-tested only. To finish, try live in a dev or `perf` build (New window isn't in release builds):
- open the account menu and point at Switch account: the saved accounts (the main one and a test user), with pictures where cached;
- switch between them from it (the splash flips like a coin); sign out from the menu (a dialog asks); in Settings → Servers, sign one out without switching; add one and go Back (Home as it was, no reload); add one from a server's page (the server already filled in);
- open New window as the other account, sign in or out in one window and reopen the menu in the other: the shared `accounts.toml` should agree.

Then set the status to Done.

## History

### Resume note as of 2026-11-28

Built with the changes after the first try (2026-11-28). To try:
- run a dev or `perf` build (New window isn't in release);
- open **Accounts…**: you see the main account and TestUser, with pictures where cached;
- switch, sign one out from the dialog, and open New window.
