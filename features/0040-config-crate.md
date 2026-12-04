# Feature 0040 — The settings files: one crate, safe writes, versions and migrations

- **Status:** Built 2026-12-04, tested in `koi-config` and in the real app.
- **Milestone:** cross-cutting (hardening)
- **Last worked by:** an agent on 2026-12-04
- **Related docs:** [02 §2.1, §2.6](../docs/02-ARCHITECTURE.md), [09 §9.7](../docs/09-PROJECT-RULES.md), [11 §11.5](../docs/11-CODE-ORGANIZATION.md), [16 §16.3](../docs/16-REVIEW-2026-11-25.md)

## Goal

Settings keep growing, and every change to them was handled on its own: a field read once and never written again (`autoplay_seconds`), a value moved the first time it was asked for. Nothing said which format a file was in, a write could be lost to a power cut, and going back from a beta to a release silently dropped the beta's settings. Now every file says its format, is written so it is never half there, and is brought up to date by migrations kept in one place.

## Scope

**In scope:**
- A crate, `koi-config` (`crates/config`), owning what is kept: `Config` (`config.toml`), the accounts (`accounts.toml`), every kind of value a setting takes, `AppPaths`.
- Safe writes for every file Koi keeps settings in (`config.toml`, `accounts.toml`, the dev tools' `dev-tools.toml`).
- `version = N` in `config.toml` and `accounts.toml`; migrations from each version to the next.

**Out of scope:**
- The tokens (the OS credential store, `secrets.rs`): not a file.
- The caches (posters, pictures): they are thrown away and fetched again.

## Design / approach

- **What lives where.** `koi-config` has the schema, the files, `store` (reading and writing) and `migrations`. What a setting *does* stays in `app`: `TextSize` → the type scale, `Appearance` → a theme against Windows', `SubtitleLook` → the player's style, `Prefs` ↔ `Config` (the `ConfigPrefs` trait). Rust lets only a type's own crate add methods to it, so the app's side is free functions or that trait. Two setting types have a twin elsewhere (`api::releases::Channel`, `koi_ui::motion::Setting`). `koi-config` keeps its own (`UpdateChannel`, `Motion`) and `config.rs` converts, so the crate needs neither reqwest nor egui and its tests build in seconds.
- **Writing** (`store::write`): a file named for the process and the write, `sync_all`, renamed over the real one (and the folder synced on Unix). A copy of what was written goes to `<name>.bak`.
- **Reading** (`store::load`): parse to a TOML table, migrate, then read the struct. A file that doesn't parse or doesn't fit is renamed `<name>.unreadable-<time>` (never overwritten) and the `.bak` is used, else the defaults. A file that can't be *read* (locked, no permission) is an error, as before: starting fresh would save over it.
- **Versions** (`migrations.rs`): a file's `version` is the number of migrations run on it; none is 0, Koi 0.0.2's format. Migration `NNNN.rs` is a type implementing `Migration`, whose `operations()` lists what changes (`Rename`, `Remove`, `Run` for code), and it is listed in `ALL`. `CURRENT` is `ALL.len()`. A file runs every migration it hasn't had, in order, each once, so v0 → v3 runs 0001, 0002, 0003. Migrations work on the TOML table, never on structs. A file from another version is copied to `<name>.v<N>.toml` first. A newer file (beta → release) is read for what this build understands, and its copy keeps the rest.
- **Betas.** Betas ship `main` nightly, so a migration is frozen once it is on `main`, not once it is released. A later change is a later migration: a beta file at 0002 runs only 0003, carrying a value the user changed in that beta through the rename. Branches that collide on a number renumber the one merged second. A test checks that every `NNNN.rs` is in `ALL` with no gap.
- **Sections.** Every setting is in a section: `[device]`, `[appearance]`, `[browsing]`, `[playback]`, `[subtitles]`, `[updates]`, `[connection]`, `[seen]`, `[discord]`, `[keys]`, and `[account."<id>"]` for each account (below). Nothing is left at the top but `version`. Each section is its own struct (`schema/sections.rs`) with a hand-written `Default`.
- **Every setting written.** A new file is saved at once with every setting at its default, and a setting is never left out because it equals its default (no `skip_serializing_if` on settings). So a default changed in a later Koi doesn't change what someone already has. The keymap writes every command, the default keys included.
- **An invalid value goes back to its default** (`repair.rs`). If the file doesn't read as a whole, each value is tried on its own on top of the defaults (a setting in a section, an entry in a map, an item in a list). One that doesn't fit is dropped with a warning naming it, the rest are kept, and the next save writes the default in its place.
- **0001:** the move into sections (every 0.0.2 key renamed to its place, `subtitles` → `subtitles.mode`, `appearance` → `appearance.theme`, `glass_intensity` → `appearance.glass.intensity`, `autoplay_next` → `playback.autoplay.enabled`, `subtitle_background` → `subtitles.edge.style`, `bitrate_bps` → `connection.bitrate` and so on), `autoplay_seconds` (0 = not set) becoming `playback.autoplay.countdown` (0 = at once), the keymap's `kebab-case` names becoming `snake_case` (`next-chapter` → `next_chapter`), and the per-server choices going to each account (below).
- **Names.** Every name in the file is `snake_case`, the keymap's too. A name never starts with a group's name: settings that would share a prefix are a table of their own (`[appearance.glass] intensity, ignores_system`, `[playback.autoplay] enabled, countdown`, `[subtitles.edge] style, colour`, `[account."<id>".discord] posters`). `show_ends_at` and `show_rating` stay: "show" says what the setting does, it isn't a group. A test checks every default's name is `snake_case`. With tables inside tables, the repair (`repair.rs`) tries values at any depth, so a bad `intensity` resets only itself. `Rename` takes dotted paths and makes the tables on the way.
- **Each account's choices, in `config.toml`.** `[account."<id>".libraries]` (`hidden`, `order`) and `[account."<id>".discord]` (`posters`): two people on one server see different libraries and choose for themselves. It is singular because `accounts` is the list an older config still carries. `accounts.toml` holds only who the accounts are. Being in `config.toml`, the choices are each window's, as the libraries were before. `Config::account_prefs` and `set_account_prefs` work on the account in this window; signing an account out removes its choices. Settings shows the posters switch and the libraries for that account, on its server's page and (posters) in Settings → Discord. 0001 gives each saved account, from `accounts.toml` and any still in the config, what its server had: `[libraries."<address>"]`, else the older one list (`hidden_libraries`, `nav_order`); `[servers."<address>"] discord_posters` (betas), else 0.0.2's `[discord] posters`. A choice an account already has stays. The lazy move (`Config::libraries_for`) is gone.
- **Both files migrate, each reading the other.** An operation names the file it changes and runs when that file is read, so each file's `version` counts its own steps. A `Run` step gets `Others`: the other file as it is on disk, at whatever version, read only if a migration runs. A config step reads `accounts.toml` (the posters need the saved servers); an accounts step reads the `config.toml` beside it. A step never writes the other file: a second window's older config would run it again on an `accounts.toml` that already had it.
- **A dev build runs on a copy of the installed Koi's settings** (`paths/live_copy.rs`, docs/14 §14.1). At each start the main window empties `%APPDATA%\Koi Dev\<build name>\` (beside Koi Dev's own `config`) and copies the installed Koi's `config.toml` and `accounts.toml` into it: not the copies kept beside them (`.bak`, `.v<N>.toml`), and nothing from the build's earlier starts. So every change, a migration above all, is tried on what someone really has, and the installed files are only read. One copy per `KOI_BUILD_NAME`, so sessions building different branches don't save over each other. The copies sign in as one device of their own (`Koi Dev\device-id`, set over the copied `device.id`): Jellyfin ends a device's other sign-ins when it signs in again, so sharing the installed Koi's id would sign it out. Scenarios keep `Koi Dev`'s own folder: they need the same state every run.
- No new dependencies: `koi-config` uses `serde`, `toml`, `directories`, `uuid`, `thiserror` and `tracing`, all already built.

## Task checklist

- [x] `crates/config`: schema, settings, quality, accounts, paths, store, migrations (`0001.rs`)
- [x] The app uses it: `config.rs` keeps `Prefs` and the conversions; `accounts.rs` is the `must_not_block` guards
- [x] `dev-tools.toml` and other `Persist::write_file` writes go through `store::write`
- [x] Tests: 0.0.2's files migrate and read; a file runs only the migrations it hasn't had; every migration file is listed; broken file → `.bak`; unreadable → error; newer → copied aside
- [x] Docs: 02, 03, 09 §9.7 (a release adds its files to `fixtures/`), 11, 12, README, AGENTS.md
- [x] Sections, every setting written with its default, invalid values back to their default
- [x] The real app: a 0.0.2-format dev config migrates, `config.v0.toml` is kept, settings survive
- [x] Choices per account (`[account."<id>"]`), not per server; 0001 moves the old ones, reading `accounts.toml` for which accounts are on which server
- [x] The real app on the 0.0.2-format dev config with per-account choices and the new names
- [x] A dev build runs on a fresh copy of the installed Koi's settings (real app: copied to `Koi Dev\<name>`, migrated, `config.v0.toml` kept, `device.id` its own)
- [ ] Signing each copied account in once, in the real app

## Decision log

- 2026-12-04 — The typed `Config` is in `koi-config`, not only the machinery: the schema, its migrations and the test that a released file still reads belong together, in a crate whose tests don't build the whole app.
- 2026-12-04 — A newer file is read for what this build knows and copied aside, rather than left unwritten: Koi keeps working after going back from a beta, and nothing is lost.
- 2026-12-04 — One version number for both files; each operation says which file it is for.
- 2026-12-04 — A migration per change to `main`, frozen there, rather than one per release that keeps growing until the release. The per-release version had to rerun its step on beta files, so every change had to be safe to run twice and list every name a value had in the betas. A value a user changed in a beta (`renamed = false`) could only be carried through that way. Re-migrating from a copy of the last stable file loses it.
- 2026-12-04 — Migrations as Rust (`NNNN.rs`, a type returning its operations), not a data format: TOML has no language for changes the way SQL does, and the first real migration already needs code.
- 2026-12-04 — The old library lists and 0.0.2's `discord.posters` are moved by 0001, which reads `accounts.toml`, rather than lazily the first time they are asked for: a migration is where a format change belongs, and it runs once. Each file still changes only itself, so neither runs a step twice.
- 2026-12-04 — One convention for names, `snake_case` (what serde gives Rust's field names, so no renaming attributes), and no group prefixes: a prefix is a table. The keymap's `kebab-case` names were the odd ones out.
- 2026-12-04 — The libraries and Discord's posters are each account's, not each server's: two accounts on one server see different libraries and are different people. They are in `config.toml`, with the rest of the settings, not in `accounts.toml`, which says only who the accounts are.

- 2026-12-04 — Every setting written, sections only: a file that leaves defaults out follows every later change of default, so what someone is used to shifts under them; and a flat file with 40 keys is hard to read or edit by hand.
- 2026-12-04 — An invalid value resets alone, rather than the whole file going aside: a typo in one setting shouldn't cost every other one.
- 2026-12-04 — Dev builds copy the installed Koi's settings at every start rather than once: a dev build then always runs on today's real file, and a change it made, a migration's above all, can't hide the next one's effect. Per build name, not one shared copy: several sessions run builds of different branches at once.

## Verification

`cargo test -p koi-config` (17 tests) and `cargo test -p koi`; fmt and clippy `-D warnings` clean on both.

Real app, 2026-12-04 (release build, the `Koi Dev` folder, whose files had no `version`): it started, signed in from `accounts.toml` and loaded Home. Copies of the old files were kept beside them, as the log says, and both files were saved with a version line. That was with the earlier per-release numbering, which wrote `version = 2`. Under the current numbering that dev folder reads as newer than the build (format 1): it is copied to `.v2.toml`, read, and saved as `version = 1`. Only that one dev folder has it, since none of this has shipped. Run again on the current build: it copied `config.v2.toml` and `accounts.v2.toml` aside, signed in and loaded Home. That is the newer-file path (beta → release) working in the real app.

Sections, run again on the dev folder's original file (flat, no `version`): it copied `config.v0.toml` aside, signed in, loaded Home, and wrote `config.toml` in sections with every setting. Each value matched the old file (device and account, `skip = "auto"`, `credits_view = false`, `autoplay_countdown = 30`, the subtitles, the libraries' order), and `[keys]` listed all 18 commands. Two keys in that file, `cast_ways` and `cast_prefer`, come from a branch that isn't on `main` yet; they were dropped. That branch puts them in a section, with a migration if they were ever on `main`.

Names and per-account choices, run once more on that original file: it copied `config.v0.toml` aside, signed in, loaded Home, and wrote `[appearance.glass]`, `[playback.autoplay]` (`countdown = 30` kept), `[subtitles.edge]`, `connection.bitrate` and `snake_case` shortcut names. Both saved accounts on the dev server got `[account."<id>".libraries]` with that server's order, which the migration read from `accounts.toml`, and `[account."<id>".discord] posters = false`, since that file had no `posters` key.

Every real-app run above was started from inside a Windows app package, whose writes Windows keeps in the package's private copy of `%APPDATA%`. So it ran on that copy of `Koi Dev`, an older dev config, and not on the files Explorer shows. The migration and the files it wrote are as described, in that copy.

## Resume here 👈

Built, tested headless and in the real app. A release dev build made its copy of the installed Koi's settings in the real app, migrated it and set its own device id. Left: confirm each copied account signs in once and stays signed in at the next start. Other feature files (0020, 0023, 0026) say "per server" in their dated history; that was so until this change. At the next release, follow docs/09 §9.7: add `fixtures/<release>/`.
