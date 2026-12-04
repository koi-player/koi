# 0018 — The name Koi, and its logo

**Status:** Done (2026-11-27), on `main`. Since 2026-11-29 the repository is `koi-player/koi` on GitHub and the local folder is `koi`, so the last `jellyrs` names below are gone too.
**Milestone:** brand (no roadmap milestone)

## Goal

Rename the app from JellyRS to **Koi** everywhere, and give it a logo that
is simple, about films, and made of the app's own Liquid Glass.

## What was built

- **The rename.** Every `JellyRS`/`jellyrs`/`JELLYRS_` became
  `Koi`/`koi`/`KOI_` (the crate is `koi`, the binary `koi.exe`, dev switches
  `KOI_*`). GitHub URLs and local checkout paths kept `jellyrs` at the time (both renamed since). Existing
  installs move over on first start: `config::move_old_dirs` moves the old
  config/cache folders, `secrets::read_old` reads a sign-in saved under the
  old credential-store name (`OLD_SERVICE`). Checked live: the sign-in
  carried over and Home loaded. Both were removed later: the first official
  build (v0.0.1) came after the rename and after dev builds moved to
  "Koi Dev", so no install could still have the old folders or entries.
- **The logo** (`crates/app/src/brand.rs`): **KOI**. The K is a projector,
  its lamp 42% into its arms. The O is a lens of the splash's clear drop
  glass (`widgets::glass::drops`), with a 35% rim of light, stronger optics
  (×1.6), a deeper shadow (×1.8) and an optically centred play. The I is the
  screen: the beam's edges curve into it over 12% of the letter height.
  Letters in **Nunito Bold** (bundled, OFL, `assets/fonts/`; registered as
  `fonts::LOGO_FAMILY`, the logo alone uses it). Colours: night `#0B0D13`,
  beam amber `#FF8A3D` → magenta `#E3407E` → indigo `#5A45E0`, lamp
  `#FFECD6`. It is painted at any size; nothing is a stored picture except
  the exports below.
- **Where it shows:** the splash (above the avatar badge, 300×100 pt,
  `tokens::splash::LOGO`; the greeting has the row under the badge), the
  window and taskbar icon (`main.rs::window_icon`, from `icon-256.png`), the
  `.exe` icon (`build.rs` runs `windres` on Windows GNU builds to link in
  `koi.ico`; it warns rather than fails without `windres`).
- **Exports** (`crates/app/assets/brand/`), made by the app:
  - `cargo test -p koi export_logo -- --ignored`: `icon-1024.png` (rendered at
    4×, see-through rounded corners), 512–16 px scaled from it (Lanczos3),
    `koi.ico` (16–256), `wordmark-2560.png` / `wordmark-1280.png`.
  - `cargo test -p koi export_brand_sheet -- --ignored` (after
    `export_logo`): `brand-sheet.png`. It shows the colours, anatomy, clear
    space, type, the logo in use, and the icon at real pixels.

## Decisions

- The logo is drawn by the app, not an SVG: the lens is real glass, and the
  renders should come from the app itself.
- The lens is the drop glass, not `ui::material::Liquid` — it is a mark, not
  a surface (AGENTS §4 glass rule 1 lists it as the exception).
- egui meshes are not anti-aliased: the beam gets a one-pixel fading fringe,
  and exports render at 4× and scale down.
- Usage rules (on the sheet): keep half the O's width clear on every side;
  letters at least 16 px tall, below that use the icon; on light backgrounds
  use the tile, never bare white letters.

## Verified

fmt/clippy/tests green (251). The splash was screenshotted live through a
scenario with `KOI_SPLASH=hold`. **Not looked at yet:** the taskbar and
`.exe` icons in Explorer.

## Resume here 👈

Done; nothing left open. Possible further places for the logo: the setup (sign-in) screen's header, an About section in Settings.
