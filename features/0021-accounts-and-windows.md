# Feature 0021 — Several accounts, and a window per account

- **Status:** In progress
- **Milestone:** M1, pulled forward for testing watch together (features/0010)
- **Owner / last worked by:** Claude with the owner, 2026-11-28, branch `claude/watch-together`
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

## Task checklist

- [x] Menu: other accounts (name, with the server beside it), Add account, New window, Settings, Sign out (`shell/account.rs`, `shell.rs`). Built from the saved accounts each frame.
- [x] Switch to a saved account (`app.rs`: `switch_account`, `leave_session`, `restore_active`).
- [x] Add account with Back to the previous account (`Setup::adding`, `setup::Command::Cancel`).
- [x] Sign out of this account only: its token and record go, and the next saved account takes over (otherwise sign-in).
- [x] Windows: `KOI_WINDOW` folders (`Koi/windows/N` under the config and cache folders), `KOI_ACCOUNT`, the accounts copied on the first start (`Config::for_window`), a device id of its own, the title (`Koi (2) — Alex`), no Discord. Started by `external::open_window`.
- [x] Tests: the menu's rows with and without other accounts (`shell/account.rs`), the shell's menu choices (`shell/tests.rs`), and a window's first and later starts (`config.rs`).
- [x] Tried live (2026-11-28) on the owner's server: New window opened window 2 in its own folder with its own device id. With no other saved account, it opened on sign-in (after a fix: it first copied the same user). Signed in there as TestUser, both windows ran at once, each with its own live connection and Home.
- [ ] Not tried live yet: switching accounts from the menu, Add account's Back, Sign out landing on the next account.

## Decision log

- 2026-11-28 — A window per account is a separate process with its own folder, not a second window in one process. The app is built around one window and one session. Two processes sharing one config file would overwrite each other's changes.
- 2026-11-28 — Windows share the main window's tokens through the credential store, so a new window needs no new sign-in.

## Resume here 👈

Working live (2026-11-28): the main window is Martijn, window 2 is TestUser.

Accounts are saved per window. TestUser was added in window 2, so the main window's menu doesn't list it. Add it there too to switch to it from the main window.

Switching, Back and Sign out are built and unit-tested, but not tried live.
