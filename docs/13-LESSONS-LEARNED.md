# 13 — Lessons Learned (mistakes & course-corrections log)

A running, append-only log of **mistakes, anti-patterns, and reversed decisions** — what went wrong, *why*, how we fixed it, and the guard that stops it recurring. The point is institutional memory: a future session (human or AI) can skim this and **not repeat a known mistake**.

> This is distinct from the [ADRs](decisions/) (which record *decisions* and their rationale) and from [`features/`](../features/) (which track *work in progress*). This log records **errors and their corrections.**

## How this log is used (the policy)

This project is a non-production, vibe-coded experiment that nonetheless holds a **high quality bar** (see the README). Two rules make that work over time:

1. **Fix retroactively.** When we learn that some pattern, assumption, dependency, or API usage was wrong, we don't just do better *going forward* — we **sweep the existing codebase and fix every occurrence**, in the same change or a fast follow-up. A lesson half-applied is a lesson not learned.
2. **Document it here, then encode a guard.** Every lesson gets an entry below *and*, where possible, a **mechanical guard** so it can't silently come back: a Clippy lint, a unit/integration test, a CI check, or a rule added to [doc 06](06-RUST-GUIDELINES.md)/[doc 11](11-CODE-ORGANIZATION.md). Docs alone are weak; a failing build is strong.

**Session checklist hooks** (also in [AGENTS.md](../AGENTS.md)):
- **At session start:** skim this log so you inherit past lessons.
- **When you hit/▲cause a bug or realize a past choice was wrong:** add an entry, apply the retroactive fix, and add the guard.

## Entry format

Copy this block, increment the id (`L-NNNN`), newest at the top of the log.

```markdown
### L-NNNN — <short title>
- **Date:** YYYY-MM-DD · **Type:** bug | anti-pattern | reversed-decision | dependency · **Severity:** low | med | high
- **What happened:** the symptom / what was wrong.
- **Root cause:** *why* it happened (the real reason, not just the surface).
- **Fix:** what we changed. **Applied retroactively?** yes/no — where (files/crates swept).
- **Guard against recurrence:** the lint / test / CI check / guideline added, with a link. (Or "none — accepted risk because …".)
- **Refs:** ADRs, feature files, commits, issues.
```

---

## Log

### L-0004 — RustRover's Cargo run failed to link (`cannot find -lshlwapi`) — wrong MinGW on the IDE's PATH
- **Date:** 2026-06-16 · **Type:** bug (toolchain/config) · **Severity:** med (blocked running from the IDE; the CLI build was fine)
- **What happened:** `cargo build`/`clippy`/`test` from the shell were all green, but launching the app from RustRover's Cargo **run configuration** failed at link time: ``ld: cannot find -lshlwapi`` (a Windows import lib pulled in by `arboard`/`eframe`).
- **Root cause:** the `x86_64-pc-windows-gnu` target drives linking through `x86_64-w64-mingw32-gcc`, resolved from the **invoking process' PATH**. The shell resolves the **WinLibs** gcc (complete — it has `libshlwapi.a`); RustRover's process PATH resolves a *different, incomplete* MinGW that lacks the Windows import libs. Same project, same toolchain target — links from the CLI, not from the IDE.
- **Fix:** pin the linker to the known-good WinLibs gcc in **`.cargo/config.toml`** (`[target.x86_64-pc-windows-gnu] linker = "…/winlibs/mingw64/bin/x86_64-w64-mingw32-gcc.exe"`). cargo reads it on every invocation, so the shell and RustRover now link against the same complete toolchain. **Confirmed:** the app builds and launches from the "Run jellyrs" config. **Applied retroactively?** n/a. Machine-specific (absolute path) ⇒ **gitignored** (like `.mcp.json`).
- **Guard against recurrence:** documented in [docs/14 §14.1](14-DEV-ENVIRONMENT.md); a wrong/missing import lib re-surfaces as an immediate, explicit ``cannot find -l…`` error, so it can't pass silently. Alternative real fix: ensure WinLibs is first on RustRover's PATH (relaunch the IDE from an environment that has it).
- **Refs:** [ADR-0003](decisions/0003-windows-toolchain.md), [docs/14 §14.1](14-DEV-ENVIRONMENT.md).

### L-0003 — RustRover MCP never connected: the stdio bridge can't open a loopback NIO selector
- **Date:** 2026-06-15 · **Type:** bug (tooling) · **Severity:** med (blocked the IDE/MCP integration; not the build)
- **What happened:** The `rustrover` MCP server (configured in `.mcp.json`) showed as "connecting" at session start but its tools never appeared. The config looked correct — paths valid, RustRover running, the MCP server listening on the configured port 64342.
- **Root cause:** The configured transport was JetBrains' **stdio bridge** (`com.intellij.mcpserver.stdio.McpStdioRunnerKt`, run via RustRover's bundled JBR `java`). Run directly, that bridge dies at startup with `java.io.IOException: Unable to establish loopback connection` in `sun.nio.ch.PipeImpl$Initializer.init` — a freshly-spawned JBR `java` can't create the **loopback self-pipe** its ktor NIO selector needs. The failure is on a worker thread, so the bridge's main thread then hangs "connecting" forever → no tools. Verified the failure is **independent of** the selector provider (`WEPollSelectorImpl` *and* the classic `WindowsSelectorImpl` both fail), `-Djava.net.preferIPv4Stack`, and the Claude Code tool sandbox (reproduced with it disabled). RustRover itself (same JBR, already running) and Rust/.NET loopback all work — so it's specific to newly-spawned JBR `java`, most likely **security/firewall software blocking the JVM's loopback self-connection**.
- **Fix:** Bypass the bridge entirely. RustRover's MCP server also exposes a standard **MCP HTTP+SSE** endpoint, so point Claude Code at it directly: `{"type":"sse","url":"http://127.0.0.1:64342/sse"}`. Verified end-to-end with a manual handshake (GET `/sse` → `event: endpoint`; POST `initialize` → `serverInfo: "RustRover MCP Server" 2026.1.3`, `tools` capability). **Applied retroactively?** yes — `.mcp.json` switched to SSE; [docs/14 §14.3](14-DEV-ENVIRONMENT.md) rewritten (SSE primary; explicit warning against the stdio bridge). *Takes effect on the next Claude Code session (MCP loads at session start).*
- **Guard against recurrence:** [docs/14 §14.3](14-DEV-ENVIRONMENT.md) now documents SSE as the config and warns off the stdio bridge, with a one-line `curl http://127.0.0.1:64342/sse` smoke check. (A stronger mechanical guard isn't possible — `.mcp.json` is gitignored/machine-specific.)
- **Refs:** [docs/14 §14.3](14-DEV-ENVIRONMENT.md).

### L-0002 — `rust-toolchain.toml` `channel = "stable"` selected the linker-less MSVC toolchain
- **Date:** 2026-06-15 · **Type:** bug (config) · **Severity:** med (caught at scaffold, before it broke a build)
- **What happened:** The M0 scaffold called for pinning `channel = "stable"`. On this machine a bare `channel = "stable"` resolved to **`stable-x86_64-pc-windows-msvc`**, *not* the intended GNU toolchain — even though `rustup`'s **default toolchain** was `stable-x86_64-pc-windows-gnu`. The MSVC toolchain has no linker installed here (the entire reason for [ADR-0003](decisions/0003-windows-toolchain.md)), so taking the instruction literally would have failed every build with ``linker `link.exe` not found``.
- **Root cause:** `rustup` tracks two independent settings — the **default toolchain** (set to GNU by the env setup) and the **default host triple** (left at the install default, `…-msvc`). A bare channel name in `rust-toolchain.toml` resolves against the **default host**, not the default toolchain, so it picked MSVC. Verified empirically before writing the file.
- **Fix:** Aligned the host with ADR-0003 via `rustup set default-host x86_64-pc-windows-gnu`, so the portable `channel = "stable"` now resolves to GNU here — and still resolves correctly per-OS for future macOS/Linux contributors and CI, unlike hard-coding `stable-x86_64-pc-windows-gnu` in the committed file. **Applied retroactively?** n/a (first code). Verified: bare `channel = "stable"` → `stable-x86_64-pc-windows-gnu`; the workspace builds, links, and runs its tests with no MSVC tooling (ring TLS included).
- **Guard against recurrence:** documented in [docs/14 §14.1](14-DEV-ENVIRONMENT.md) (the Windows default-host must be GNU); the committed `rust-toolchain.toml` carries a comment pointing here. A wrong host re-surfaces immediately as a hard linker error on the first build — it cannot pass silently.
- **Refs:** [ADR-0003](decisions/0003-windows-toolchain.md), [docs/14](14-DEV-ENVIRONMENT.md), [features/0001](../features/0001-server-connection-and-login.md).

### L-0001 — Initial "no async runtime" choice was reversed
- **Date:** 2026-06-15 · **Type:** reversed-decision · **Severity:** med (caught at planning, before code)
- **What happened:** Planning first chose **no async runtime** (blocking `ureq` + threads); on review it was reversed to **Tokio + `reqwest`**. *The decision and its full rationale live in [ADR-0002](decisions/0002-async-runtime.md) — not repeated here.*
- **Retroactive fix (what this log uniquely records):** the reversal was swept across **all** docs (02, 03, 04, 06, 07, 09, 10, 12, AGENTS.md, features/0001, README) so no stale `ureq`/no-runtime references survive as the current plan — only deliberate rejected-alternative framing.
- **Guard against recurrence:** the [dependency budget](03-TECH-STACK.md#38-dependency-budget--what-each-major-choice-costs) now frames runtime/dep choices on multiple axes.

> **Meta-lesson (the generalizable takeaway — the reason this is a *lesson* and not just an ADR):** weigh a dependency/architecture decision on *all* the axes that will matter later — ecosystem fit, cancellation/lifecycle, future features — not just the one salient today (here, dep count). Pressure-test load-bearing choices against the roadmap before committing.

<!-- Add new entries ABOVE this line, newest first. -->

---

*See also: [ADRs](decisions/) (decisions), [09 — Project Rules §9.12](09-PROJECT-RULES.md) (the retroactive-fix + stay-current policy this log implements), [AGENTS.md](../AGENTS.md) (session hooks).*
