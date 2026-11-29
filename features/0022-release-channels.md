# Feature 0022 — Release channels: stable releases and nightly betas

- **Status:** In progress — built and checked locally (workflows parse; the version logic is tested); the workflows have not run on GitHub yet, and no release or beta exists.
- **Milestone:** M4 (shipping), pulled forward by the owner
- **Owner / last worked by:** Claude on 2026-11-29
- **Related docs:** [docs/09 §9.7](../docs/09-PROJECT-RULES.md) (versioning and releases), [features/0019](0019-releases-installer-updates.md) (the installer and the updater this builds on), ADR-0013 (licence)

## Goal

Two ways to get Koi: **Stable**, the releases, and **Beta**, a build of `main` every night that something changed. The user picks one in Settings → Updates; the updater only ever installs something newer.

## Scope

**In scope:**
- Stable releases from tags `vX.Y.Z` (semantic versioning) on `main`; the first is `v0.0.1`.
- Nightly betas at 00:00 Amsterdam time, and on demand, published as GitHub pre-releases — only when `main` changed since the last beta.
- The Settings choice, and the updater following it.

**Out of scope:**
- macOS / Linux builds; code signing; a changelog file (release notes are generated).
- Going back to an older version from the app (a downgrade might not be compatible: the owner wants it done by hand).

## Design / approach

**Versions.** A release is `X.Y.Z` (major, minor, patch). A beta is the *next* patch after the newest release plus the commit it was built from: after `v0.0.1` comes `0.0.2-a1b2c3d`. Semantic versioning sorts a pre-release below its plain version, so a beta sorts after the release before it and before the one it leads to — a beta user is offered `0.0.2` when it comes. A commit hash has no order, so between two betas of one version the updater goes by when GitHub published them. (A hash that would be all digits with a leading zero isn't a valid version; the build takes a longer hash then.) The workspace version in `Cargo.toml` is `0.0.1`; CI writes the real one in before building.

**Workflows** (`.github/workflows/`):
- `build-windows.yml` — reusable: builds `koi.exe` at a commit and version and makes the installer (`Koi-Setup-<version>.exe`, Inno Setup; `FileVersion` gets the numeric `X.Y.Z`), left as the artifact `installer`.
- `release.yml` — on a pushed tag `vX.Y.Z`: checks the form and that the commit is on `main`, builds, publishes a release marked latest with generated notes. Run by hand, it only builds an installer artifact.
- `nightly.yml` — scheduled at 22:00 and 23:00 UTC (GitHub has no time zones); the run that falls in Amsterdam's first hour after midnight builds, the other stops. Run by hand too (with "force" to build without changes). Skips when `main` is where the last beta was built. Publishes a pre-release `v<version>` with the commits since the last beta as notes, and keeps the newest 10 betas.
- `ci.yml` — unchanged: fmt, clippy, tests on every push and pull request.

**App** (`crates/api/src/releases.rs`, `crates/app/src/update.rs`, `shell/settings.rs`, `config.rs`):
- `api::releases::Version` reads `X.Y.Z` and `X.Y.Z-<commit>`; `Channel` is Stable or Beta; `update(api, repo, channel, current)` lists the releases and returns the one to update to — never anything older (`newer_release`).
- Config `update_channel = "stable" | "beta"`; Settings → Updates switches it and checks again at once.

## Task checklist

- [x] Shared Windows build workflow
- [x] Stable releases from `vX.Y.Z` tags on `main`
- [x] Nightly betas, Amsterdam midnight, only on changes, on demand, pruned to 10
- [x] Versions with commit hashes; the updater picks newer only
- [x] Settings → Updates (Stable / Beta)
- [ ] First run of each workflow on GitHub (the repository is private: Actions minutes count, and Windows minutes count double)
- [ ] Tag `v0.0.1` and check the release and the in-app update end to end
- [ ] The update check only works once the repository (or its releases) is public — GitHub answers "not found" otherwise

## Decision log

- 2026-11-29 (owner) — Stable = tagged releases `vX.Y.Z`; Beta = nightly pre-releases from `main` at 00:00 Amsterdam time, or by hand, only when something changed; start at 0.0.1.
- 2026-11-29 (owner) — Betas are `X.Y.Z-<commit>`. X.Y.Z is the next patch, so the semantic-versioning order holds (a pre-release of the current number would sort below it).
- 2026-11-29 (owner) — Users choose the channel in Settings; upgrading is automatic, downgrading is by hand.

## Resume here

Everything is committed on `main`. Next: push a tag `v0.0.1` to produce the first release, and run "Nightly beta" by hand once; check both runs, the release pages, and an update from the app (with `KOI_UPDATE=check` in a dev build, or from an installed build).
