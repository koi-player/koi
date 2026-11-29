# 0019 — Releases, the Windows installer, and updates

**Status:** In progress. Built and tested locally (unit and mock-server
tests) and merged into `main` (commit `42c8ec6`). The release workflow has
never run on GitHub, no version tag exists, and the update flow has not been
tried end to end.
**Milestone:** M4 packaging, pulled forward by the owner.

## Goal

Pushing a version tag builds Koi and publishes a GitHub release with a
Windows installer that holds everything Koi needs (libmpv included). The
installer installs for the current user and adds a Start menu shortcut, plus
a desktop one if chosen. An installed Koi notices a newer release, asks, and
updates itself.

## Decisions (owner, 2026-11-27)

- **Per-user install**, no admin: `%LOCALAPPDATA%\Programs\Koi`. Updates run
  without a UAC prompt.
- **Ask, then install:** a dialog offers the update; "Update" downloads,
  installs quietly and restarts Koi.
- **The repository stays private for now.** GitHub answers a private repo's
  release API with 404, which Koi reads as "no update", so nothing shows and
  nothing is logged as an error. Updates work as soon as the repo is public.

## What was built

- `.github/workflows/release.yml`:
  - A tag `v0.1.0`, `v0.1` or `0.1` becomes version `0.1.0`, written into
    Cargo's `[workspace.package]` before the build (the app compares that
    version with the latest release's).
  - The job builds release, makes the installer with Inno Setup, and creates
    the release with `Koi-Setup-<version>.exe` and generated notes.
  - Run by hand, it builds the installer for a given version and keeps it as
    an artifact. Nothing is released.
- libmpv: `cargo run -p xtask -- setup` (features/0022) fetches the pinned shinchiro build; the old `.github/actions/libmpv` is gone.
  (the build the app is developed against), pinned by SHA-256, unpacked into
  `vendor/mpv/`. CI uses it too: without libmpv nothing linked there, and CI
  had failed on every push.
- `packaging/windows/koi.iss`:
  - Installs `koi.exe`, `libmpv-2.dll` and `THIRD-PARTY-NOTICES.txt`;
    everything else is built into the exe.
  - Fixed `AppId`, so a newer installer updates in place.
  - `/RELAUNCH=1` starts Koi after a quiet install.
  - Uninstalling keeps the settings and the sign-in, which live in AppData.
- `api::releases`: the latest release (draft, pre-release and 404 read as
  none), the `Koi-Setup-*.exe` asset with GitHub's SHA-256, a download with
  progress that checks size and checksum. It has its own error type. `ring`
  is now a direct dependency, but rustls already builds it.
- `crates/app/src/update.rs`:
  - CI's builds check on start (features/0022: `KOI_OFFICIAL`), any other build only with `KOI_UPDATE=check`,
    and `KOI_UPDATE=off` turns the check off.
  - `KOI_UPDATE_API` (dev builds) points it at another server.
  - Three dialogs: "Update available", "Updating Koi" with a progress bar
    and Cancel, and "Update failed" with a link to the release page.
  - The installer is saved to `%TEMP%\Koi-update\` and started with
    `/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /RELAUNCH=1`, then the window
    closes.
  - Shown only on the signed-in pages, never over playing video.

## Not done / known gaps

- Not signed: Windows SmartScreen will warn on first run of the installer.
- Windows only. The release has no macOS/Linux builds.
- The tag's version is not checked against `Cargo.toml`: the tag wins.

## Verified

- fmt, clippy and the tests: 252 in the app, plus the release tests in
  `api` (version parsing, the latest release, 404, checksum).

## Resume here 👈

Unchanged since 2026-11-27 — none of these steps has been done yet:

1. Run **Actions → Release → Run workflow** with version `0.1.1` on
   `koi-player/koi`. Check the build, the libmpv step and Inno Setup, then
   try the artifact: install it, check the shortcuts, start Koi and uninstall.
2. Check that CI passes now that it has libmpv. The headless UI tests need
   OpenGL on the runner, which may be the next thing to fail.
3. Try the update flow end to end against a local server
   (`KOI_UPDATE=check`, `KOI_UPDATE_API=http://127.0.0.1:<port>`).
4. Tag `v0.1.0` when the owner says so.
5. Since 2026-11-29 the workspace has more crates (`crates/ui`,
   `crates/player`, `crates/perf`); check the workflows still build the
   right package (`-p koi`) and copy libmpv next to the exe.
