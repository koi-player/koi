# Feature 0021 — Several accounts, and a window per account

- **Status:** In progress — merged into `main` 2026-11-29 with watch together. Used live: two windows signed in as two users, for testing watch together. Not recorded as tried live: the accounts dialog, switching, signing out another account, the shared list across running windows.
- **Milestone:** M1, pulled forward for testing watch together (features/0010)
- **Owner / last worked by:** Claude with the owner, 2026-11-28 (branch `claude/watch-together`, merged); status brought up to date 2026-11-29
- **Related docs:** [features/0012](0012-app-shell.md) (the account menu), [features/0011](0011-setup-and-sign-in.md) (sign-in), [ADR-0004](../docs/decisions/0004-keyring-crate.md) (tokens in the OS store)

## Goal

Stay signed in to several accounts, on one server or several, and switch between them without signing in again. Open a second Koi window signed in as another account, so one person can test watch together with themselves (owner, 2026-11-28).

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

## Changes after the first try (2026-11-28, owner)

- **The sign-in "didn't save".** TestUser was saved, but only in window 2's own config. The main window didn't know about it, and reopening window 2 cleared its choice. Fix: one **shared account list**, `accounts.toml` beside the main config (`accounts.rs`).
  - Every window keeps it in memory and reloads it when its accounts dialog opens.
  - Each change (sign-in, sign-out) is read, merged and written back on the persist thread, so two running windows never undo each other.
  - A window's own config keeps only its device id, settings and its choice of account. Older configs' accounts move to the shared file once, merged.
- **New window only in dev builds** (`perf` included), not in release.
- **The faint server name in the menu** is gone with the account rows. The menu is now: **Accounts…**, New window (dev), Settings, Sign out.
- **The accounts dialog** (`accounts_dialog.rs`) lists every saved account: its picture (from the shared avatar cache), its name, its server and "last used" (`Account::last_used`, set on each sign-in). Each row has:
  - **Switch** (or "Current");
  - **sign out**, without switching to it: press once, then confirm. Its token and its place in the list go, and its session on the server ends (`tasks::end_session`).

  At the bottom: Add account, Done.

## Task checklist

- [x] Menu: Accounts…, New window (dev builds), Settings, Sign out.
- [x] Accounts dialog: picture, name, server, last used; switch, sign out without switching, add.
- [x] Shared account list for all windows (`accounts.rs`), with older configs merged in.
- [x] Switch, Add account with Back, Sign out of this account landing on the next one (`app.rs`).
- [x] Windows: `KOI_WINDOW` folders, `KOI_ACCOUNT`, a device id of their own, the title, no Discord.
- [x] Tests: the menu rows, the dialog's "last used", two windows' changes both landing in the shared file, the move from older configs, and a window's account choice.
- [x] Tried live: two windows as two users (before the shared list).
- [ ] Try live: the dialog, switching, signing out another account, the shared list across windows.

## Decision log

- 2026-11-28 — A window per account is a separate process with its own folder, not a second window in one process. The app is built around one window and one session. Two processes sharing one config file would overwrite each other's changes.
- 2026-11-28 — Windows share the main window's tokens through the credential store, so a new window needs no new sign-in.

## Resume here 👈

Built and merged. To finish, try live in a dev or `perf` build (New window isn't in release builds):
- open **Accounts…**: the saved accounts (the owner's and a test user), with pictures where cached;
- switch between them (the splash flips like a coin), sign one out from the dialog without switching, add one and go Back;
- open New window as the other account, sign in or out in one window and reopen the dialog in the other: the shared `accounts.toml` should agree.

Then set the status to Done.

## History

### Resume note as of 2026-11-28

Built with the owner's changes (2026-11-28). To try:
- run a dev or `perf` build (New window isn't in release);
- open **Accounts…**: you see the owner's account and TestUser, with pictures where cached;
- switch, sign one out from the dialog, and open New window.
