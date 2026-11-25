# ADR-0006 — The UI thread never waits

- **Status:** Accepted
- **Date:** 2026-11-23
- **Deciders:** Project owner ("make the entire app multithreaded by default, keep stuff off the UI thread and make clear rules about this"), via the AI agent that did the playback-lag work
- **Related:** [02 Architecture §2.4, §2.7](../02-ARCHITECTURE.md), [06 Rust Guidelines §6.4](../06-RUST-GUIDELINES.md), [14 Dev Environment §14.7](../14-DEV-ENVIRONMENT.md), [13 Lessons Learned L-0009, L-0010, L-0011](../13-LESSONS-LEARNED.md), [ADR-0002](0002-async-runtime.md), [features/0006](../../features/0006-ui-reset-and-card-grid.md) Rounds 6–10

## Context

"Never block the UI thread" has been in this project's rules from the start ([AGENTS.md §4](../../AGENTS.md), doc 06 §6.4). It did not hold. In one day's work on the player it was found broken three separate ways, none of them noticed when written:

- mpv's `render()` blocked ~40ms a call waiting for each frame's display time (L-0009);
- `loadfile` and a property read, called from the UI thread, each froze the window ~0.2s whenever the player was closed (L-0010);
- the testing tool itself called into the player every frame.

Two things were wrong with the rule as it stood. It was a slogan, with nothing to tell a contributor *which* calls count, and nothing mechanical to catch a breach. And the obvious reading of it — "put it on a thread" — is not right either: the first attempt at the playback lag did exactly that (features/0006 "Round 6"), moved rendering to a background thread with its own GL context, and made things worse, because the cost being moved was a wait nobody had understood. Some work *must* stay on the UI thread (egui's layout, every GL call, mpv's render call); what matters is that none of it waits.

The owner's ask is the right one, with that correction: off the UI thread by default, and rules clear enough to follow and to check.

## Decision

**The UI thread never waits on anything.** Stated as three lists and a budget:

**1. What the UI thread may do**
- Build the egui frame from state it already holds.
- Make GL calls, including mpv's `render()` — these are tied to the thread that owns the GL context. They must be *work*, not waiting (`video-timing-offset=0` is what makes that true for mpv; see `player.rs`).
- Poll: `try_recv` on a channel, read an atomic, take a lock that no other thread ever holds while it works.
- Start things: send a command down a channel, spawn a task.

**2. What it may not do** — anything whose duration depends on something else:
- network, disk, or OS services (the credential store, the clipboard if it can block, a file dialog);
- a subprocess;
- another library's synchronous API when that library has threads of its own (mpv's client API: `loadfile`, `stop`, properties);
- `sleep`, `join`, a blocking `recv`, `block_on`;
- a lock that a background thread may hold across any of the above.

**3. How work leaves the UI thread** — pick by the kind of work, in this order:

| The work | Where it goes | Example |
| --- | --- | --- |
| Async I/O | a task on the Tokio runtime ([ADR-0002](0002-async-runtime.md)) | Jellyfin API calls, image downloads (`tasks.rs`, `images.rs`) |
| Blocking or CPU-bound, one-shot | `tokio::task::spawn_blocking` | image decode, `yt-dlp`, reading a token on session restore |
| A stateful thing whose calls must stay in order | **one owner thread + a channel** | mpv control (`player/control.rs`), saving config and tokens (`persist.rs`), the dev tools' file watcher |

Results come back as messages or atomics plus `egui::Context::request_repaint()`. The UI keeps its own record of *what it asked for* and shows that immediately (the player says an item "is loaded" the moment `load` is called, not when mpv catches up); it never asks a background thing a question and waits for the answer.

Work that genuinely has to happen on the UI thread and scales with data — handing decoded images to egui for upload is the one case so far — is **metered per frame** (`images::UPLOAD_BUDGET_BYTES`), not done all at once.

**4. The budget.** Our own UI-thread work in a frame stays under about **4ms** on the reference machine (half a frame at 144Hz). It is measured, not estimated: the standard scenario (`cargo run -p jellyrs --profile perf -- --scenario perf-standard` — until 2026-11-23 the script `tools/dev/perf-run.ps1`, replaced by [ADR-0007](0007-headless-ui-tests.md)) must show no late frames caused by a named slice of our own code, and **zero** UI-thread rule violations.

**Enforcement** — three layers, because one already failed:
- **Run time:** every function of ours that can wait starts with `ui_thread::must_not_block("what it does")`. Reached from the UI thread, it logs an error naming the function and its caller (debug builds; once per function). Every scenario counts them (`ui_thread::violations`) and fails — exit code 1 — on any.
- **Compile time:** Clippy's `disallowed_methods` ([`clippy.toml`](../../clippy.toml)) flags the standard-library calls that wait (`thread::sleep`, `JoinHandle::join`, `mpsc::Receiver::recv`, `Command::output`/`status`, `fs::read`/`read_to_string`/`write`/`copy`). They are not forbidden — a background thread is where they belong — but each use needs `#[expect(clippy::disallowed_methods, reason = "runs on <thread>: …")]`, so nobody adds one without deciding where it runs.
- **Measurement:** the frame profiler ([doc 14 §14.7](../14-DEV-ENVIRONMENT.md)) attributes every late frame to named slices of UI-thread time.

## Alternatives considered

- **Keep the one-line rule.** Rejected: it is the status quo, and the status quo was broken three times in one subsystem without anyone noticing.
- **"Multithread everything" — move rendering and/or egui off the main thread.** Rejected. egui and the GL context are single-threaded by design; mpv's render context must be used with the context it was created on. The one attempt in this direction (a render thread sharing GL objects across contexts) produced half-drawn frames, a cross-thread GL error, and no speed-up. A dedicated render thread remains the documented fallback *only* if real render cost ever exceeds the frame budget on weak hardware ([doc 05 §5.2](../05-MPV-INTEGRATION.md)).
- **Panic when blocking work runs on the UI thread.** Rejected for now: a frozen frame is a bug, not a reason to take the app down mid-session, and the project bans `panic!` in non-test code. The error line plus the scenario's count gives the same signal without the crash.
- **An always-on render loop** ("always draw at the display rate"). Rejected: drawing on demand, paced by vsync, already runs at the display rate whenever anything moves — the `requestAnimationFrame` model — and costs nothing when idle.

## Consequences

- **Positive:** the rule can be followed (three lists, one table) and checked (a log line, a lint, a measurement). After applying it everywhere, none of these is left on the UI thread once the first frame has been drawn: client calls into mpv, config and credential-store writes, the dev tools' file polling, screenshot encoding, report writing, and log output (which goes through a writer thread). The standard scenario shows zero violations.
- **Negative / costs:** more moving parts — two small owner threads (mpv control + events, persistence) besides the Tokio runtime, and state that is "what was asked for" rather than "what is true right now", which code has to be written to tolerate (the player's generation numbers exist for this). Saves and log lines are now asynchronous: both flush on a normal exit, but a hard kill can lose the last write or the last few log lines, where before it could not. A handful of `#[expect]` annotations to maintain.
- **Not covered:** one-time setup before the first frame (reading the config in `main`, migrating a legacy account) still runs on what becomes the UI thread — nobody is waiting on a frame yet. The runtime check only sees functions that call `must_not_block`; a blocking call inside a dependency, reached from UI code, is caught only by the profiler. And `disallowed_methods` knows nothing about threads — an `#[expect]` with a wrong reason is still a breach.
- **Follow-ups:** every new feature that touches the network, disk, a subprocess or mpv states in its feature file which row of the table it uses. When M2's progress reporting lands, mpv's position/pause/EOF come from the events thread via property observation, not from per-frame property reads ([doc 05 §5.3–5.4](../05-MPV-INTEGRATION.md)). Revisit the 4ms budget when a second reference machine exists.
