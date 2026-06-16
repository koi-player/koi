# 14 — Development Environment & Editor / MCP Integration

How to set up a machine to build JellyRS, and how the AI assistant works with the editor (**RustRover**) and **MCP** tooling to open files, run builds, and guide the user.

## 14.1 Prerequisites

### All platforms
- **Rust toolchain** via `rustup`, **latest stable** — we ride the newest ([doc 06 §6.1](06-RUST-GUIDELINES.md)). Install from <https://rustup.rs>; keep current with `rustup update`. (Edition 2024 needs ≥ 1.85; `resolver = "3"` needs ≥ 1.84.)
- **Git.**
- **A real Jellyfin 10.11.x server** to develop and verify against — M0+ exit criteria require a live login/session ([doc 07](07-ROADMAP.md)).

### Windows (primary dev OS here) — GNU toolchain, no Visual Studio
We use the **`x86_64-pc-windows-gnu`** (MinGW) toolchain — **no Visual Studio / MSVC build tools** ([ADR-0003](decisions/0003-windows-toolchain.md)). Make it the default **toolchain *and* host**:

```
rustup default stable-x86_64-pc-windows-gnu
rustup set default-host x86_64-pc-windows-gnu
```

> **Set the default *host*, not just the default toolchain.** `rust-toolchain.toml` pins a portable `channel = "stable"` (so it resolves correctly on every OS), and a bare channel resolves against rustup's **default host triple** — which defaults to `…-msvc` even after `rustup default …-gnu`. If the host is left at MSVC, `channel = "stable"` silently selects the linker-less MSVC toolchain and every build fails with ``linker `link.exe` not found``. See [docs/13 L-0002](13-LESSONS-LEARNED.md). *(This machine: aligned to GNU on 2026-06-15.)*

- **Pure Rust links with zero external tooling** — rustup's gnu toolchain bundles the MinGW linker. *Verified 2026-06-15:* a hello-world built with **no `gcc`/`cc` on PATH**. So **M0/M1 (egui + reqwest, rustls + ring) build as-is.**
- **TLS:** use the rustls **`ring`** provider so no cmake/NASM is needed (the `aws-lc-rs` default would require them) — [doc 03 §3.5](03-TECH-STACK.md).
- **WinLibs — installed** (the full GCC/MinGW-w64 toolchain, [winlibs.com](https://winlibs.com/)) for crates that compile C and for **M2** libmpv linking (`dlltool`). Set up proactively 2026-06-15: **GCC 16.1.0, UCRT, x86_64** at `%LOCALAPPDATA%\Programs\winlibs\mingw64\bin` (on user PATH); `gcc`/`g++`/`dlltool` verified. *(A new shell/session picks up the PATH automatically; an already-open RustRover needs a restart to see it.)*
  - **CRT note:** WinLibs here is **UCRT** (the latest WinLibs release is UCRT-only); the Rust target is classic `windows-gnu` (**MSVCRT**). This is safe because **(a)** pure-Rust links via rustup's *self-contained* MSVCRT MinGW (WinLibs isn't invoked), and **(b)** libmpv loads as a **DLL via its CRT-safe C API** (CRT-agnostic — we just need `dlltool`/linker). The only residual risk is *statically* linking C (a `cc`-rs crate) compiled UCRT into the MSVCRT binary; if that ever bites, switch the Rust target to **`x86_64-pc-windows-gnullvm`** (UCRT) to match. See [ADR-0003](decisions/0003-windows-toolchain.md).
  - **RustRover link error (``cannot find -lshlwapi``)?** A build launched from the IDE can resolve a *different* `x86_64-w64-mingw32-gcc` than your shell (whatever is first on the IDE process' PATH) — an incomplete MinGW missing the Windows import libs, so the project links from the CLI but not from RustRover. Fix: pin the linker to WinLibs in a **gitignored `.cargo/config.toml`** — `[target.x86_64-pc-windows-gnu]` `linker = "…/winlibs/mingw64/bin/x86_64-w64-mingw32-gcc.exe"` (cargo reads it for every launcher). See [docs/13 L-0004](13-LESSONS-LEARNED.md).

### macOS / Linux (for cross-platform later)
- macOS: Xcode Command Line Tools (`xcode-select --install`).
- Linux: a C toolchain (`build-essential` / `gcc`) + `pkg-config`.

### M2+ only — libmpv (NOT needed for M0/M1)
Required once video work begins ([doc 05 §5.7](05-MPV-INTEGRATION.md)):
- Windows: `libmpv-2.dll` from official mpv shared/dev builds, placed beside the exe.
- macOS: `brew install mpv` for dev; bundle `libmpv.2.dylib` for release.
- Linux: `libmpv-dev` (or distro equivalent).

## 14.2 Preferred editor — RustRover (JetBrains)

**RustRover is the preferred IDE for this project** (first-class Rust analysis, integrated debugger, and an MCP/automation surface the assistant can drive).

By default the assistant should:
- **Open the file (and line) under discussion in RustRover** so the user sees exactly what's referenced or changed.
- **Run builds/tests through the editor or terminal** and surface the diagnostics.
- Treat RustRover's inspections + the compiler as the source of truth for "does it build."

*(VS Code + rust-analyzer is an acceptable fallback, but these instructions assume RustRover.)*

## 14.3 MCP integration — RustRover (JetBrains IDE)

The assistant drives the **running RustRover instance** through JetBrains' built-in MCP server (`com.intellij.mcpserver`), so it can open files, read diagnostics, and run actions in the IDE rather than editing blind.

**Server:** `rustrover`, configured in **`.mcp.json`** at the repo root. RustRover's built-in MCP server exposes a standard **MCP HTTP+SSE** endpoint, and Claude Code connects to it **directly by URL** — no helper process:
```json
{
  "mcpServers": {
    "rustrover": {
      "type": "sse",
      "url": "http://127.0.0.1:64342/sse"
    }
  }
}
```

**Prerequisites to use it:**
- RustRover is **running with this project open**, and the **MCP Server plugin/setting is enabled** (Settings → Tools → **MCP Server**).
- The port in the URL (**64342**) **matches** RustRover's MCP Server port (Settings → Tools → MCP Server) — re-check that setting if it won't connect. Verify quickly with `curl http://127.0.0.1:64342/sse` → it should stream `event: endpoint`.
- Claude Code loads MCP servers at **session start** and asks to **approve** new ones once. So `rustrover` becomes available in a **fresh session** after approval — **not** the session that just edited `.mcp.json`. Restart Claude Code after changing it.

**`.mcp.json` is gitignored** (machine-specific port). Recreate it from the snippet above.

> **⚠️ Do not use the `McpStdioRunnerKt` stdio-bridge config** (the older approach: launch the bundled JBR `java` against the `mcpserver-frontend` classpath with `IJ_MCP_SERVER_PORT`). On this machine that bridge dies at startup with `java.io.IOException: Unable to establish loopback connection` — a freshly-spawned JBR `java` can't create the loopback self-pipe its NIO selector needs (independent of the selector provider, IPv4/IPv6, and the Claude Code sandbox; security/firewall software blocking the JVM's loopback self-connection is the likely cause). The bridge then hangs "connecting" forever and no tools appear. The SSE URL above sidesteps the JVM entirely. See [docs/13 L-0003](13-LESSONS-LEARNED.md).

**Once connected, the assistant uses it to:** open files/lines in the IDE so the user follows along; read the IDE's diagnostics/inspections; run build/run/test actions; and navigate the project — mapping results back to concrete fixes (see [§14.5](#145-how-the-assistant-should-work-with-the-editor-conventions)). Exact tool names appear under the `rustrover` server once it's loaded.

## 14.4 Standard commands

From the workspace root:
```
cargo build                                  # debug build
cargo run -p jellyrs                         # run the app binary (crates/app) — once it exists
cargo test                                   # unit + integration tests
cargo clippy --all-targets --all-features -- -D warnings
cargo fmt --all
```
Use `cargo build --release` for any performance impression — debug builds of egui/video are misleadingly slow ([doc 06 §6.11](06-RUST-GUIDELINES.md)).

## 14.5 How the assistant should work with the editor (conventions)

- **Show, don't just tell.** When explaining or changing code, open the file/line in RustRover via MCP so the user follows along.
- **Verify by building.** After a change, run `build` + `clippy` + the relevant `test` (via MCP/terminal) and report the *actual* result — never claim it compiles without checking ([Definition of Done, doc 09 §9.6](09-PROJECT-RULES.md)).
- **Surface errors verbatim.** Paste the compiler/clippy output that matters, then map it to the fix.
- **Respect the workflow.** Keep the active [`features/`](../features/) file current; if a mistake surfaces, log it in [docs/13](13-LESSONS-LEARNED.md) ([AGENTS.md](../AGENTS.md)).

## 14.6 Verifying the toolchain (run once on a new machine)

A minimal end-to-end build proves Rust **and** the native linker are present:
```
rustup show          # confirm latest stable is active
cargo new --bin _toolchain_check && cd _toolchain_check && cargo build
# success ⇒ rustc + the (MSVC/clang/gcc) linker work. Then delete the throwaway.
```
If linking fails on Windows, ensure the **gnu** toolchain is the default (`rustup default stable-x86_64-pc-windows-gnu`); for C-compiling crates / libmpv add **WinLibs** (§14.1). *This machine is verified* (2026-06-15: gnu default, hello-world links with no external tooling) — see [features/0001](../features/0001-server-connection-and-login.md) pre-flight.

---
*See also: [03 Tech Stack](03-TECH-STACK.md) (deps & TLS), [05 §5.7](05-MPV-INTEGRATION.md) (libmpv per OS), [AGENTS.md](../AGENTS.md) (workflow).*
