# ADR-0003 — Windows toolchain: `x86_64-pc-windows-gnu` (MinGW), no Visual Studio

- **Status:** Accepted
- **Date:** 2026-06-15
- **Deciders:** Project author
- **Related:** [14 Dev Environment §14.1](../14-DEV-ENVIRONMENT.md), [05 MPV Integration §5.7](../05-MPV-INTEGRATION.md), [features/0001](../../features/0001-server-connection-and-login.md)

## Context

Development is on Windows. The default Rust host was `x86_64-pc-windows-msvc`, which links with the **MSVC** linker — and the MSVC C++ build tools were **not installed** (no `vswhere`, no MSVC `link.exe` on PATH, no cmake/nasm). The owner explicitly does **not** want to install the (multi-GB) Visual Studio Build Tools. We need a lightweight, VS-free compiler/linker.

## Decision

Use the **GNU (MinGW-w64) Rust target `x86_64-pc-windows-gnu`** as the default host toolchain on Windows.

**Verified (2026-06-15):** after `rustup default stable-x86_64-pc-windows-gnu` (rustc 1.96.0), a `cargo new` + `cargo build` hello-world **compiled and linked successfully with no `gcc`/`cc` on PATH** — i.e. rustup's gnu toolchain bundles the MinGW linker, so **pure-Rust crates build with zero external tooling, no Visual Studio**. This covers M0/M1 (egui + reqwest, pure Rust with rustls+ring).

For work that compiles C (any `cc-rs` crate, e.g. `ring`) and for **M2 libmpv linking** (the `.dll.a` import lib via `dlltool`), we use **WinLibs** — a portable GCC/MinGW-w64 distribution ([winlibs.com](https://winlibs.com/)): a zip, no installer/admin, no Microsoft tooling. **Installed proactively 2026-06-15:** GCC **16.1.0, UCRT, x86_64** at `%LOCALAPPDATA%\Programs\winlibs\mingw64\bin` (on user PATH; `gcc`/`g++`/`dlltool` verified).

## Alternatives considered

- **Full / minimal MSVC Build Tools** — the canonical Windows target, but the owner rejects the install; heavy. Not chosen.
- **`xwin` / `msvc-kit`** (portable MSVC CRT + Windows SDK without Visual Studio) — keeps the `windows-msvc` target without VS. Viable **fallback** if the gnu path proves painful for libmpv at M2, but still pulls Microsoft SDK/CRT. Not chosen now.
- **`x86_64-pc-windows-gnullvm`** (LLVM MinGW, UCRT; tier-2 since 1.79) — a cleaner, modern MinGW. A live option to reconsider at M2 paired with a UCRT WinLibs. Classic `windows-gnu` chosen now for being the most battle-tested gnu target.

## Consequences

- **Positive:** lightweight, VS-free, no Microsoft download; M0/M1 build immediately; matches the owner's preference and the "ride the newest Rust" stance (1.96).
- **Negative / costs:** `windows-gnu` is not Windows' "native" target; a few `-sys` crates are less tested on it. **M2 libmpv** needs a `dlltool`-generated import lib (WinLibs provides `dlltool`). **CRT note:** Rust classic `windows-gnu` is **MSVCRT**, the installed WinLibs is **UCRT** — but this is fine in practice: pure-Rust links via rustup's self-contained MSVCRT MinGW, libmpv is a CRT-safe DLL, and **`ring` (our TLS C dependency) was validated** (below). If a future statically-linked C dep ever hits a CRT conflict, switch the Rust target to **`x86_64-pc-windows-gnullvm`** (UCRT). `xwin`/`msvc-kit` remain the escape hatch to the MSVC target.
- **Validated 2026-06-15:** hello-world (pure Rust) builds with zero external tooling; and **`ring` v0.17.14** — its C compiled by **WinLibs gcc 16.1.0**, linked into a `windows-gnu` binary, and **executed** (SHA256 OK). The M0 TLS path (rustls → ring) therefore builds on this toolchain.
- **Follow-ups:** WinLibs is already installed. At M2, verify `libmpv` links via `dlltool` and re-decide `windows-gnu` vs `gnullvm` only if a CRT conflict surfaces. Record the outcome here or in a follow-up ADR.
