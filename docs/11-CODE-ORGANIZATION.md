# 11 — Code Organization & Module Architecture

How we keep files small, modules cohesive, and the project scalable as it grows — so we never end up with one 2,000-line file. These are concrete, enforceable conventions, grounded in current (2025–2026) Rust best practice (the Rust Book, the API Guidelines, Effective Rust, and well-known community write-ups).

> The architecture *shape* (layers, crates, ports) is in [doc 02](02-ARCHITECTURE.md). This doc is the *coding-level* "where does this line go" guidance.

## 11.1 The module system — modern style

**Rule: use the `module.rs` + `module/` directory layout. Never create `mod.rs` in new code.**

Since the 2018 edition, a module with children is written as `foo.rs` with a sibling `foo/` directory for its submodules — you do **not** need `foo/mod.rs`. This is the recommended convention because a tree full of identically-named `mod.rs` tabs is hostile to navigation.

- `mod foo;` in a parent loads `foo.rs` (the `mod` declaration is what creates the module; the file just holds its contents).
- A submodule `mod bar;` inside `foo.rs` loads `foo/bar.rs`.

**Splitting a module that grew too big** (pure mechanical refactor, no API change):
1. Say `client.rs` has grown to hold the client struct + auth + request building.
2. Create a `client/` directory **next to** `client.rs` (keep `client.rs` as the module root — do *not* rename it to `client/mod.rs`).
3. In `client.rs`, replace the moved code with `mod auth;` / `mod request;` and re-wire with `use`/`pub use`.
4. Put the extracted code in `client/auth.rs` and `client/request.rs`.

Enforce the style with the Clippy lint `clippy::mod_module_files` (verify the exact lint name with `cargo clippy -W help`).

## 11.2 File granularity — cohesion, not "one type per file"

**Rule: group related items by cohesion. "One type per file" (Java/C# style) is NOT idiomatic Rust.** Keep a type together with its primary `impl` block and closely-related free functions. Split by *responsibility*, not by counting types.

**When to split a file (heuristics, adopt verbatim):**
- Split when the file has **more than one reason to change** (Single Responsibility). E.g. DTO definitions vs. the HTTP transport that fetches them vs. the auth flow → three files.
- **~300–500 lines is a *smell*, not a law.** Treat it as a prompt to ask "are two concerns hiding here?" — never as a hard limit to mechanically obey. There is no community-agreed hard line count; readability decides.
- Split when you can no longer hold the file in your head, or when navigating it means lots of scrolling past unrelated code.

**Don't** split so finely that you get dozens of 15-line files and have to chase a single behavior across ten tabs. Cohesion cuts both ways.

## 11.3 Taming a large `impl`

Rust allows **multiple `impl` blocks for the same type, in different files** of the same module tree. Use this to partition a god-`impl` by feature area instead of writing one enormous block:

```
// client.rs
pub struct Client { /* fields */ }
mod client_auth;       // more impls live here
mod client_library;

// client/client_auth.rs
impl super::Client {
    pub fn login(&self) -> Result<Session> { /* ... */ }
}

// client/client_library.rs
impl super::Client {
    pub fn items(&self) -> Result<Vec<Item>> { /* ... */ }
}
```

Prefer this over a single 1,500-line `impl Client`. (The snippet above is an illustration of the *layout pattern*, not project code.)

## 11.4 Visibility & the public-API facade

**Rule: default to the most private thing that compiles, then widen deliberately.**

- **private** (no keyword) — the default; most items. Visible to the module and descendants.
- **`pub(crate)`** — visible across the whole crate but never exported. Your primary tool for "internal but cross-module."
- **`pub`** — exported from the crate; in a workspace, what *other crates* can see. Use sparingly and on purpose.

**Curate each library crate's public API in one place — its `lib.rs` — via explicit `pub use`.** Keep submodules private; re-export the curated surface:

```
// crates/api/src/lib.rs
mod client;
mod auth;
mod models;

pub use client::Client;
pub use auth::{Credentials, Session};
pub use models::{Item, MediaSource, PlaybackInfo};
```

Consumers write `api::Client`, not `api::client::Client`. This **decouples the public API from the internal file layout**, so files can be reorganized freely without breaking callers.

- Enable **`#![warn(unreachable_pub)]`** in the library crates (`core`, `api`, `player`) to catch items marked `pub` that can't actually escape — it nudges you toward honest `pub(crate)`. (If you ever adopt the "everything `pub`, parent re-exports" style instead, this lint produces false positives — pick one model per crate; we use `pub(crate)` discipline.)
- The **prelude pattern** (`crate::prelude::*`) is for a stable cluster of always-co-imported items. For an internal workspace it's usually overkill — a flat curated `pub use` at the crate root is enough. Use sparingly.
- Keep struct fields private (API Guidelines C-STRUCT-PRIVATE); expose newtypes that hide representation (C-NEWTYPE-HIDE).

## 11.5 Crate & workspace structure for scalability

**Rule: layer with *crates*, not just modules — because crate boundaries are compiler-enforced.** Module-level layering is a convention you can accidentally violate; a crate simply can't depend on something not in its `Cargo.toml`. This is the single biggest structural defense against a "big ball of mud."

The shape (full detail in [doc 02 §2.1–2.2](02-ARCHITECTURE.md)) is **ports-and-adapters / hexagonal**:

- **`core`** — domain types + pure logic + **port traits** (`Server`, `Player`). Depends on **none** of our crates and on no egui/MPV/HTTP crate. Its `Cargo.toml` not listing those is what makes a UI-dependency-in-core a *compile error*.
- **`api`, `player`** — adapters that depend on `core` and implement its ports.
- **`ui`, `app`** — on top.
- **Dependency arrows point inward.** Lower crates never depend on `ui`/`app`. Cycles between crates are impossible (which is a feature — it forces shared types down into `core`).

**When to split a module into its own crate** (don't pre-split speculatively):
- It must not depend on higher layers and you want that *enforced*.
- It has a stable, well-defined API surface.
- It could be reused or tested in isolation.
- It has heavy/unique compile deps you don't want recompiling with everything else (e.g. the MPV FFI).

The five crates are justified on day one because they have genuinely different dependency sets (pure logic vs HTTP vs FFI vs GUI). But per "start simple," we still *introduce them across milestones* ([doc 02 §2.2 MVP shortcut](02-ARCHITECTURE.md)) rather than scaffolding empty crates up front.

**Layered across crates; feature-sliced *within* the `ui` crate.** The top-level split is by layer (the FFI/HTTP/GUI boundaries are real and worth enforcing). *Inside* `ui`, organize by **feature/vertical slice** — a `library/` module, a `player/` module, a `settings/` module, each owning its views and view-state — because that's where features grow and co-location pays off.

## 11.6 Separation of concerns in the egui UI

egui is immediate-mode: `update()` runs every frame, so heavy work there tanks the framerate. Keep the UI thin.

**Rules:**
- **Business logic and I/O live in `core`/`api`/`player`, never in egui render code.** `update()` only *displays state and dispatches commands*.
- **Single owned app-state struct**, not a god-object stuffed with logic. View functions *borrow* the slice of state they need.
- **UI talks to the network/MPV only through the command/event channel** ([doc 02 §2.4](02-ARCHITECTURE.md)); never block the UI thread.
- **Split views by feature into functions/modules**, each taking `&mut Ui` plus the state it needs (`fn library_view(ui, &mut state)`, `fn player_controls(ui, &mut state)`) — this is how you avoid a thousand-line `update()`.

## 11.7 Naming (API Guidelines)

`snake_case` for modules/functions/vars, `UpperCamelCase` for types/traits, `SCREAMING_SNAKE_CASE` for consts. Conversions follow `as_`/`to_`/`into_` conventions (C-CONV). Consistent word order across the API (C-WORD-ORDER). Newtypes over primitive obsession (`ItemId`, `Ticks`, `ServerUrl`).

## 11.8 The rules, condensed (for quick reference / PR review)

1. New modules use `module.rs` + `module/` dir. **Never** create `mod.rs`. (Enforce via `clippy::mod_module_files`.)
2. Group related items by cohesion; **not** one-type-per-file. Keep a type with its primary `impl`.
3. ~300–500 lines in a file is a *smell* prompting a split, never a hard rule. Split when a file has more than one reason to change.
4. Tame a large `impl` by partitioning methods into multiple `impl super::T` blocks across feature files in the same module dir.
5. Default everything private; widen to `pub(crate)` across modules; `pub` only for the real crate API.
6. Curate each library crate's public API in one place at `lib.rs` via explicit `pub use`. Keep submodules private; consumers never reference deep paths.
7. `#![warn(unreachable_pub)]` on in `core`/`api`/`player`; prefer `pub(crate)`.
8. Dependency direction points **inward**: `core` depends on none of our crates; `ui`/`app` may depend downward; lower crates never depend on `ui`/`app`.
9. Logic and I/O live in `core`/`api`/`player`, never in egui render code. `update()` only displays state and dispatches commands.
10. UI ↔ network/FFI only through the command/event channel; never block the UI thread.
11. Layered across crates; feature-sliced within the `ui` crate. Don't pre-split crates speculatively — introduce them as milestones need them.

---

*See also: [02 — Architecture](02-ARCHITECTURE.md), [06 — Rust Guidelines](06-RUST-GUIDELINES.md), [12 — Testing](12-TESTING.md).*
