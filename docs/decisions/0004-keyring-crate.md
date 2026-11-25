# ADR-0004 — Secret storage: `keyring` (batteries-included), not `keyring-core` directly

- **Status:** Accepted — revised 2026-11-25: now `keyring` 4.2 (see "Revision" at the end)
- **Date:** 2026-06-15
- **Deciders:** Project author (via the AI agent building M0)
- **Related:** [03 Tech Stack §3.4](../03-TECH-STACK.md), [10 Considerations §10.7](../10-CONSIDERATIONS-AND-DECISIONS.md), [02 Architecture §2.6](../02-ARCHITECTURE.md), [features/0001](../../features/0001-server-connection-and-login.md)

## Context

The Jellyfin access token is a secret and must live in the OS keychain, never in the config file or logs ([doc 02 §2.6](../02-ARCHITECTURE.md), [doc 06 §6.8](../06-RUST-GUIDELINES.md)). Planning ([doc 03 §3.4](../03-TECH-STACK.md)) flagged the **`keyring` v4 split** as an unresolved dependency detail to confirm at implementation time.

Confirmed on crates.io (2026-06-15):
- **`keyring` 4.0.1** is now *"Sample code and CLI for the Rust Keyring"* — no longer a batteries-included library.
- **`keyring-core` 1.0.0** is the new API crate; its only feature is an in-memory `sample` store. Real use requires a **separate, per-OS store crate**, and that store ecosystem is brand-new (just split out).
- **`keyring` 3.6.3** is the mature, still-maintained, batteries-included release with target features `windows-native` (`= windows-sys + byteorder`), `apple-native`, `linux-native`, `sync-secret-service`, etc.

Forces: token storage is **load-bearing and security-sensitive**, so maturity matters ([doc 06 §6.7](../06-RUST-GUIDELINES.md): no unmaintained crates for load-bearing roles). The project also values "ride the newest" — but the *newest usable library* path is not `keyring` 4 (sample-only); it's either `keyring-core` + a young store, or the proven `keyring` 3.x. M0 is Windows-primary, and the windows-gnu toolchain must build it without cmake/C tooling (ADR-0003).

## Decision

We will use **`keyring` 3.6.3** with per-OS target features — `windows-native` for M0 — for OS-keychain token storage. We will **not** adopt `keyring-core` + a separate store crate at this time.

## Alternatives considered

- **`keyring-core` 1.0 + a per-OS store crate** (the project's planning lean) — the architecture the ecosystem is migrating toward. Rejected *for now*: requires selecting and vetting a freshly-split, unproven store crate per OS for a security-critical path, with more moving parts and no functional benefit for M0. Revisit if `keyring` 3.x is ever abandoned or the store ecosystem matures.
- **`keyring` 3.6.3, batteries-included** *(chosen)* — mature, single dependency, cross-platform features ready, and `windows-native` is pure FFI (`windows-sys` + `byteorder`, no cmake). Verified to build and link on `x86_64-pc-windows-gnu`.
- **Plaintext / config-file storage** — rejected outright; the token is a secret.
- **Hand-rolled per-OS FFI** (CredRead/CredWrite, Keychain, Secret Service) — rejected; that is exactly what `keyring` already provides, maintained.

## Consequences

- **Positive:** mature and proven for a security path; one dependency; no cmake/C build (windows-gnu-friendly); `apple-native` / `linux-native` features are available to switch on at M4 for cross-platform.
- **Negative / costs:** we are a major version behind the "latest" (4.x) — but 4.x is sample-only, so this is the current real library, not technical debt. Keychain access is synchronous/blocking; M0 calls it on one-shot user actions (login/logout), acceptable; move to `spawn_blocking` if it ever janks. The keychain-unavailable / locked case is handled gracefully (a missing token just means "log in again"), satisfying [doc 10 §10.7](../10-CONSIDERATIONS-AND-DECISIONS.md).
- **Follow-ups:** **M0 verified Windows only.** macOS (`apple-native`) and Linux (`linux-native-sync-persistent`, which pulls `dbus-secret-service`) store features + their builds are an **M4** (cross-platform packaging) task. The `secrets` module is a thin wrapper (`store`/`load`/`delete`), so a future migration to `keyring-core` — or a backend swap — is cheap and isolated.

## Revision — 2026-11-25: `keyring` 4.2

The reason for staying on 3.x no longer holds. `keyring` 4.2 is "All-in-One" again: its `v1` feature is the familiar `Entry` API (`new`, `get_password`, `set_password`, `delete_credential`, `Error::NoEntry`) over `keyring-core`, and it sets up the platform's store itself — Windows Credential Manager, macOS Keychain, the Linux Secret Service — each store crate compiled only on its own OS.

- **Compatibility checked in the source:** `windows-native-keyring-store` 1.1 names a credential `{user}.{service}` by default (`Store::new` with delimiters `["", ".", ""]`), exactly as `keyring` 3.6 did, so tokens saved by 3.x are read by 4.2 and nobody is signed out by the upgrade.
- **Code change:** none in `secrets.rs`; only the dependency (`features = ["v1"]`).
- **Bonus:** the macOS and Linux stores now come with the same feature — one of the cross-platform blockers in docs/16 §16.5 (keyring was Windows-only) is gone.
