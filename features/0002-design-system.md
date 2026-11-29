# Feature 0002 — Design system (egui theme, motion, widgets)

- **Status:** **Dropped (2026-11-23).** The owner rejected the "jelly" grape-violet look. Its code (`theme.rs`, the old `motion.rs`, the Sora / Plus Jakarta Sans fonts) was deleted in the UI reset ([features/0006](0006-ui-reset-and-card-grid.md)), and the vendored `design/` folder was deleted on 2026-11-29. The design system that exists is [features/0008](0008-ui-foundation-and-motion.md) (`crates/ui`), described in [docs/15](../docs/15-DESIGN-SYSTEM.md). Everything below is a historical record — don't use it as guidance.
- **Milestone:** M1 — UI foundation (theme can start before M1 screens; player styling is M2)
- **Owner / last worked by:** assistant on 2026-06-15 (vendored + documented)
- **Related docs:** at the time, docs/15 and the `design/` folder (now deleted) · [02 Architecture](../docs/02-ARCHITECTURE.md)

## Goal

Give Koi a real, branded look that matches the authored design system — dark cool-ink surfaces, grape-jelly violet, generous rounding, soft cool shadows, glass-over-artwork, and the signature springy "jelly" motion — translated faithfully into **egui** (no React at runtime). **Smoothness/motion is an explicit priority.**

## Scope

**In scope (this feature):**
- Vendor the design system as source of truth → done at the time (`design/`, deleted 2026-11-29).
- Bridge doc with the egui translation → **done** ([docs/15](../docs/15-DESIGN-SYSTEM.md)).
- A Rust **`theme`** module: tokens (colors/radii/spacing/type as consts) + an `egui::Style`/`Visuals` builder, applied globally at startup.
- A **`motion`** module: `ease_out` / `ease_jelly` easing + duration consts + a reduced-motion flag + the frame-time interpolation pattern.
- **Self-hosted fonts** (Sora, Plus Jakarta Sans, JetBrains Mono) registered via `egui::FontDefinitions`.
- Restyle the existing M0 login/connect screen with the theme (no layout rewrite).

**Out of scope (later / other features):**
- Full screens (Home/Library/Detail) — M1 features.
- Player chrome (glass auto-hide controls) — M2.
- Reusable widget library (Button/PosterCard/…) — starts the `koi-ui` crate split; track separately as it grows.

## Design / approach

- **Where the code lives:** start as a `theme` + `motion` module in `crates/app` (the MVP shortcut keeps UI in `app`). Promote to a **`koi-ui`** crate when the reusable widget layer appears ([doc 02 §2.2](../docs/02-ARCHITECTURE.md), [doc 11 §11.5](../docs/11-CODE-ORGANIZATION.md)).
- **Tokens → egui:** Color32 / CornerRadius / FontId / Shadow per [doc 15 §15.3](../docs/15-DESIGN-SYSTEM.md). Keep token names identical to `design/tokens/*.css`.
- **Apply globally:** `cc.egui_ctx.set_style(theme::style())` + `theme::install_fonts(&cc.egui_ctx)` in `KoiApp::new()` (one localized change; doesn't touch auth logic or the screen flow — keeps M0 intact).
- **Glass = tinted scrim** (not blur); **icons = rasterized Lucide SVG**; **motion = interpolate vs frame time + `request_repaint`**, snap under reduced-motion ([doc 15 §15.5–15.6](../docs/15-DESIGN-SYSTEM.md)).
- **New dependencies (when implemented):** likely `egui_extras` (image loaders) + `image`/`resvg` for icon rasterization; fonts are `include_bytes!`'d (no crate). All must respect the [dependency budget](../docs/03-TECH-STACK.md#38-dependency-budget--what-each-major-choice-costs).

## Task checklist

- [x] Vendor design system → `design/`.
- [x] Bridge doc → `docs/15-DESIGN-SYSTEM.md`; indexes updated.
- [x] Fetch + vendor OFL fonts (Sora, Plus Jakarta Sans, JetBrains Mono) → `crates/app/assets/fonts/` (+ attribution `README.md`); registered via `FontDefinitions` in `theme::install_fonts`.
- [x] `theme` module (`crates/app/src/theme.rs`): full token palette + `Style`/`Visuals` builder (cool-ink surfaces, brand selection, `r-md` widget rounding, hairlines).
- [x] `motion` module (`crates/app/src/motion.rs`): `ease_out`/`ease_jelly` + duration consts; 3 right-sized unit tests (endpoints, overshoot, clamp). *(Reduced-motion flag + worked hover-lift widget → M1, with the widget layer.)*
- [x] Applied globally in `KoiApp::new()` via `theme::apply` (fonts + `set_global_style`) — restyles the existing M0 connect/connected screens with no layout rewrite.
- [x] **Compile-verified:** `cargo build` / `clippy -D warnings` / `test` (6 pass) / `fmt --check` all green on windows-gnu (2026-06-15).
- [x] Docs updated (docs/15 §15.4/§15.10, feature file, STATUS).
- [ ] **M1:** reusable widgets (Button/PosterCard/…) → `koi-ui` crate split (ADR); the app screens (sidebar/topbar/Home/Library/Detail); first-run visual sign-off by the owner.

## Decision log

- 2026-06-15 — Design system vendored + interpreted. Jelly overshoot mapped to a **back-ease-out** closed form (cheap; swap for a real spring per-interaction if needed). Glass → **tinted scrim** (no blur in immediate mode). Fonts **self-hosted** (DS used a CDN). All recorded in doc 15.
- 2026-06-15 — Theme implemented + compile-verified. **egui 0.34 API notes** (for the widget work): `style()`/`set_style()` are deprecated → use **`global_style()`/`set_global_style()`**; `Color32::from_rgba_unmultiplied` is **not `const`** → added a `const fn rgba()` premultiply helper; `FontData` goes in **`Arc`** in `FontDefinitions`; `CornerRadius`/`WidgetVisuals::corner_radius`/`Margin::same(i8)` are the current names. **Font sourcing:** Google Fonts `download?family=` returns HTML (not a zip), and `slab/Sora` 404s — PJS came from `tokotype/PlusJakartaSans`, JetBrains Mono from its release zip, and **Sora from `@expo-google-fonts/sora` via jsDelivr** (resolve a concrete version; `@latest` is rejected by the data API).

## Verification

Theme foundation: app launches with dark cool-ink surfaces + violet accents + rounded controls; the connect screen looks on-brand; a button visibly lifts on hover and shrinks on press with the jelly feel; reduced-motion snaps. Build + clippy green.

## Resume here 👈

**Dropped; nothing to resume.** The UI is built from [features/0008](0008-ui-foundation-and-motion.md)'s components in `crates/ui`. The note below is the one left when this feature stopped, kept as history.

## History

### Resume note as of 2026-06-15


Theme foundation **done + green** (build/clippy/test/fmt): `design/` vendored, [docs/15](../docs/15-DESIGN-SYSTEM.md) written, `theme`+`motion` modules live, brand fonts self-hosted, applied globally at startup. The existing M0 connect screen now renders in the Koi look (verify visually on first run, alongside M0 sign-off).

**Next (M1):** build the reusable widget layer (Button with jelly hover-lift/press-shrink, PosterCard, RatingStars, PlayProgress, Input/Switch/Slider — specs in `design/components/**/*.prompt.md`) — this is the trigger to split the **`koi-ui`** crate (write an ADR); wire `motion::ease_jelly` into the widgets (removes motion's `dead_code` allow); then the app shell (sidebar/topbar) + Home/Library/Detail screens. egui 0.34 API gotchas are in the decision log above.
