# Feature 0022 — Releases: channels, portable builds, one-command setup

- **Status:** In progress — built and checked locally (workflows parse; the version logic is tested; `xtask setup` downloaded and unpacked libmpv; the app plays with it); the workflows have not run on GitHub yet, no release or beta exists, ARM64 is not built yet.
- **Milestone:** M4 (shipping), pulled forward
- **Last worked by:** Claude on 2026-11-29
- **Related docs:** [docs/09 §9.7](../docs/09-PROJECT-RULES.md) (versioning and releases), [features/0019](0019-releases-installer-updates.md) (the installer and the updater this builds on), ADR-0013 (licence)

## Goal

Two ways to get Koi: **Stable**, the releases, and **Beta**, a build of `main` every night that something changed. The user picks one in Settings → Updates; the updater only ever installs something newer.

## Scope

**In scope:**
- Stable releases from tags `vX.Y.Z` (semantic versioning) on `main`; the first is `v0.0.1`.
- Every release: the Windows installer and a portable zip, for x64 (ARM64 next).
- Portable mode: a `portable` file beside `koi.exe` keeps settings, cache and logs in `data\` beside it; sign-ins stay in the system's credential store.
- One command to set up a machine for building: `cargo run -p xtask -- setup`; libmpv found per system; no machine-specific config.
- CI checks that Koi compiles on Linux and macOS (not required to pass yet).
- Nightly betas at 00:00 Amsterdam time, and on demand, published as GitHub pre-releases — only when `main` changed since the last beta.
- The Settings choice, and the updater following it.

**Out of scope:**
- 32-bit Windows (Windows 11 has none; ARM64 instead).
- macOS / Linux packages (wanted later); code signing; a changelog file (release notes are generated).
- Going back to an older version from the app (a downgrade might not be compatible, so it is done by hand).

## Design / approach

**Versions.** A release is `X.Y.Z` (major, minor, patch). A beta is the *next* patch after the newest release plus the commit it was built from: after `v0.0.1` comes `0.0.2-a1b2c3d`. Semantic versioning sorts a pre-release below its plain version, so a beta sorts after the release before it and before the one it leads to — a beta user is offered `0.0.2` when it comes. A commit hash has no order, so between two betas of one version the updater goes by when GitHub published them. (A hash that would be all digits with a leading zero isn't a valid version; the build takes a longer hash then.) The workspace version in `Cargo.toml` is `0.0.1`; CI writes the real one in before building.

**Workflows** (`.github/workflows/`):
- `build-windows.yml` — reusable: builds `koi.exe` at a commit and version and makes the installer (`Koi-Setup-<version>.exe`, Inno Setup; `FileVersion` gets the numeric `X.Y.Z`), left as the artifact `installer`.
- `release.yml` — on a pushed tag `vX.Y.Z`: checks the form and that the commit is on `main`, builds, publishes a release marked latest with generated notes. Run by hand, it only builds an installer artifact.
- `nightly.yml` — scheduled at 22:00 and 23:00 UTC (GitHub has no time zones); the run that falls in Amsterdam's first hour after midnight builds, the other stops. Run by hand too (with "force" to build without changes). Skips when `main` is where the last beta was built. Publishes a pre-release `v<version>` with the commits since the last beta as notes, and keeps the newest 10 betas.
- `ci.yml` — unchanged: fmt, clippy, tests on every push and pull request.

**Release files:** `Koi-Setup-<version>-x64.exe` and `Koi-<version>-windows-x64-portable.zip` (koi.exe, libmpv-2.dll, LICENSE.txt, THIRD-PARTY-NOTICES.txt, `portable`). The updater picks the installer for its own architecture (`-x64`/`-arm64`; an older name without one is x64); a portable Koi points to the release page instead of installing.

**Building:** `xtask/` (`cargo run -p xtask -- setup`) holds the libmpv pin (URL + SHA-256) — CI runs it too, replacing `.github/actions/libmpv`. On Windows it fills `vendor/mpv/<arch>/` and checks `gcc`, `windres` and the GNU host; on Linux/macOS it checks `pkg-config mpv` and a C compiler. `crates/player/build.rs` (`links = "koi-mpv"`) finds libmpv per system and copies the DLL where cargo runs tests; the app's build puts it beside the program. `.cargo/config.toml` needs nothing any more (its linker pin and shared build-dir are optional).

**App** (`crates/api/src/releases.rs`, `crates/app/src/update.rs`, `shell/settings.rs`, `config.rs`):
- `api::releases::Version` reads `X.Y.Z` and `X.Y.Z-<commit>`; `Channel` is Stable or Beta; `update(api, repo, channel, current)` lists the releases and returns the one to update to — never anything older (`newer_release`).
- Config `update_channel = "stable" | "beta"`; Settings → Updates switches it and checks again at once.

## Task checklist

- [x] Shared Windows build workflow
- [x] Stable releases from `vX.Y.Z` tags on `main`
- [x] Nightly betas, Amsterdam midnight, only on changes, on demand, pruned to 10
- [x] Versions with commit hashes; the updater picks newer only
- [x] Settings → Updates (Stable / Beta)
- [x] Portable mode and the portable zip
- [x] `cargo run -p xtask -- setup`; libmpv per system; CI uses it
- [x] Linux/macOS compile checks in CI (allowed to fail for now)
- [ ] First run of each workflow on GitHub (the repository is public: Actions minutes are free)
- [x] Tag `v0.0.1`: tagged 2026-11-30 on `750bc66`; the release workflow published the installer and the portable zip ([v0.0.1](https://github.com/koi-player/koi/releases/tag/v0.0.1))
- [ ] Check the in-app update end to end from `v0.0.1` to the next release
- [ ] ARM64: `aarch64-pc-windows-gnullvm` with llvm-mingw, shinchiro's aarch64 libmpv pinned in xtask, a matrix in `build-windows.yml`, `/DArch=arm64`
- [ ] Make the Linux/macOS checks pass, then package (AppImage, `.app`) — the code still has Windows-only parts

## Decision log

- 2026-11-29 — Stable = tagged releases `vX.Y.Z`; Beta = nightly pre-releases from `main` at 00:00 Amsterdam time, or by hand, only when something changed; start at 0.0.1.
- 2026-11-29 — Betas are `X.Y.Z-<commit>`. X.Y.Z is the next patch, so the semantic-versioning order holds (a pre-release of the current number would sort below it).
- 2026-11-29 — Users choose the channel in Settings; upgrading is automatic, downgrading is by hand.
- 2026-11-29 — Windows builds for x64 and ARM64, not 32-bit; every release also has a portable zip, keeping its data beside it (tokens stay in the credential store).
- 2026-11-29 — Simplify building: one setup command, libmpv per system, GNU toolchain kept on Windows; CI builds toward macOS and Linux.
- 2026-11-29 — Local builds must not interfere with the installed Koi: only CI's builds (`KOI_OFFICIAL`) are "Koi"; every other build is "Koi Dev", with its own folders and credential entries and no update check. The doubled `Koi\Koi` folder became `Koi` (moved on first start of a release).
- 2026-11-29 — No `v0.0.1` yet: Koi isn't stable enough. Betas come first (with no release, a beta is `0.0.1-<commit>`); the tag waits until Koi is stable.
- 2026-11-29 — The libmpv in the main checkout's `vendor/mpv` was an older build than the one CI and the installer ship; `xtask setup` replaced it with the pinned one, so development and releases use the same libmpv.

## Resume here

`v0.0.1` is released (2026-11-30). Next:
1. **CI is red**, as it has been since 2026-11-29, and the release workflow doesn't run these checks:
   - The Windows test job fails, because the screenshot tests need OpenGL 2.0+ and GitHub's Windows runners have none (`egui_glow requires opengl 2.0+`). Either give the job a software OpenGL (Mesa's llvmpipe) or skip the GL tests there.
   - The Ubuntu compile check stops in `winit` (`platform_impl/mod.rs:78`, no platform chosen), and macOS was cancelled with it.
2. Check the in-app update from `v0.0.1` to the next beta or release.
3. Then ARM64 (task above).
