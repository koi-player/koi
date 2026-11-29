# ADR-0013 — Koi is licensed GPL-3.0-or-later

- **Status:** Accepted
- **Date:** 2026-11-29
- **Deciders:** the owner, Claude
- **Related:** [docs/10 §10.3](../10-CONSIDERATIONS-AND-DECISIONS.md) (the question this settles), [features/0019](../../features/0019-releases-installer-updates.md) (the installer), `packaging/windows/THIRD-PARTY-NOTICES.txt`

## Context

The repository was public on GitHub (`koi-player/koi`) without a licence, which means nobody may use, copy or change the code. The choice is constrained by what Koi ships:

- **libmpv.** The installer ships a prebuilt `libmpv-2.dll` from shinchiro's mpv-winbuild-cmake. That build is **GPL-2.0-or-later** (mpv built with its GPL parts; some components LGPL), as the third-party notices already state. Whatever licence Koi's own code has, the program Koi distributes — `koi.exe` plus that DLL — has to be distributable under the GPL.
- **Everything else is permissive:** egui and the Rust crates (MIT / Apache-2.0), the fonts (Inter, Nunito, JetBrains Mono: OFL-1.1), the Lucide icons (ISC). All are compatible with the GPL.
- **The ecosystem:** Jellyfin itself and its official clients are GPL; the Koi Enhanced server plugin builds on Jellyfin's GPL code.

## Decision

**Koi's own code is licensed under the GNU General Public License, version 3 or any later version (`GPL-3.0-or-later`).**

- `LICENSE` at the root holds the licence text, unchanged from gnu.org.
- Every crate's manifest says `license = "GPL-3.0-or-later"` (through `[workspace.package]`).
- The installer ships `LICENSE` and `THIRD-PARTY-NOTICES.txt` beside `koi.exe`. The notices say where the source of Koi and of the shipped libmpv build is.
- The Koi Enhanced plugin repository uses the same licence.

## Consequences

- Anyone may use, study, change and share Koi. Anything distributed that is built on Koi's code must be shared under the GPL too.
- It holds whatever libmpv build is shipped: a GPL build (today's) or an LGPL-only one.
- Contributions are accepted under the same licence (inbound = outbound); no contributor agreement.
- A release must keep offering the corresponding source: Koi's is the public repository at the released tag; libmpv's is mpv's source plus the pinned shinchiro build scripts, named in the notices.
- Dependencies must stay GPL-3.0-compatible. `cargo deny` with a licence allow-list is the guard to add to CI ([docs/09 §9.10](../09-PROJECT-RULES.md)).

## Alternatives considered

- **MIT + Apache-2.0** (the Rust convention): permissive for Koi's code, but the shipped program would still be bound by libmpv's GPL; permissive would only mean something with a self-built LGPL-only libmpv, which drops codecs.
- **MPL-2.0:** file-level copyleft; same libmpv caveat.
- **No licence:** not usable by anyone, and at odds with a public repository.
