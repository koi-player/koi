# Feature 0039 — Colour emoji, and acknowledgements

- **Status:** Done (headless): emoji in colour everywhere text is drawn; Settings → About lists every piece of third-party software with its licence
- **Milestone:** M6 (see [docs/07-ROADMAP.md](../docs/07-ROADMAP.md))
- **Last worked by:** Claude on 2026-12-03
- **Related docs:** [docs/03 §3.8](../docs/03-TECH-STACK.md), [crates/ui/assets/fonts/README.md](../crates/ui/assets/fonts/README.md)

## Goal

Emoji in titles, names and server messages show as Twemoji in colour, not as empty boxes. Koi credits the software it is built from, with each piece's licence, in About and in the notices beside the installed app.

## Scope

**In scope:**
- Twemoji (Mozilla's colour font, v0.7.0) behind every text family, egui's own included. Sequences work: skin tones, flags, families, the rainbow flag.
- Settings → About → Acknowledgements (Show and Hide): the fonts, icons and libmpv, then all 461 Rust crates inside Koi, each with its licence and a link.
- `cargo run -p xtask -- licenses` writes that list into `crates/app/assets/third-party.tsv` and `packaging/windows/THIRD-PARTY-NOTICES.txt`.

**Out of scope:**
- Other scripts. Chinese, Japanese, Korean, Arabic, Hebrew, Thai, Indic and similar still show as boxes: Inter stays the only text font.
- Emoji newer than Emoji 14 (2021). The Twemoji font's last release is from 2022.
- Each crate's full licence text. The list names the licence and links to the crate.

## Design / approach

- egui 0.37 draws colour glyphs (COLR, sbix, CBDT) when epaint's `color_fonts` feature is on. `epaint` is named in the workspace only to switch it on: no new crates.
- `ui::fonts` puts `Twemoji.Mozilla.ttf` straight after Inter in every text family. egui's own fonts are gone: eframe's `default_fonts` is off, so egui's families are Inter then Twemoji, and JetBrains Mono, Inter, Twemoji for monospace.
- Symbols such as © ♥ ★ ✓ stay Inter's, because Inter has them, unless U+FE0F marks them as emoji (❤️). `label::job` then lays them out in a Twemoji-first family, because egui picks a font per character and ignores U+FE0F. Every `label` function goes through it, and so does the server message.
- The acknowledgements list (`shell/settings/acknowledgements.rs`) reads the TSV embedded at build time. What isn't a crate (libmpv and the fonts) is a short list in that file.
- The xtask walks `cargo metadata`'s resolved graph from `koi` through normal dependencies only, on every platform: build and dev tools don't ship.
- New dependencies: none. The font is 1.4 MB.

## Task checklist

- [x] Colour fonts on; Twemoji behind every text family
- [x] `xtask licenses`; TSV and notices written
- [x] About → Acknowledgements; findable in Settings search
- [x] Notices: Twemoji and egui's fonts added
- [x] Docs: fonts README, docs/03, docs/14, STATUS

## Decision log

- 2026-12-03 — A colour font, not pictures painted over the text. egui 0.37 draws colour fonts itself and shapes sequences, so every label gets colour emoji with no widget changes.
  - Rejected: `egui-twemoji`, which needs egui 0.33 and `egui_extras` with an SVG renderer.
  - Rejected: `twemoji-assets` PNGs drawn over placeholder spaces. About 3.5 MB, and it would have needed a custom label.
- 2026-12-03 — egui's own fonts (Ubuntu Light, Hack, egui-icons) were removed. Inter covers all Ubuntu Light did, and as fallbacks they drew flat symbols before Twemoji. Monospace, used only in the dev overlays, is the bundled JetBrains Mono.
- 2026-12-03 — Inter stays the only text font. Bundling Noto for other scripts costs up to about 60 MB with Chinese, Japanese and Korean, and loading system fonts differs on every platform.
- 2026-12-03 — The crate list is generated and checked in, not built at compile time, so a build needs no `cargo metadata` and a dependency change shows in review.

## Verification

- `label::tests::a_marked_emoji_is_found_whole`.
- Headless pictures (throwaway, deleted):
  - emoji in colour, including 👨‍👩‍👧, 🏳️‍🌈, 👍🏽, 🇳🇱 and 🇯🇵;
  - marked ❤️ ☀️ ⚠️ ↩️ ©️ ™️ and 🐧 in colour;
  - unmarked © ® ™ ♥ ★ ✓ still drawn as text;
  - Cyrillic unchanged;
  - About with the list open.
- Not yet: in the real app, a server message with emoji.

## Resume here 👈

Done headless. Next: send the test message again from the Jellyfin dashboard and check the emoji in the real app. After changing dependencies, run `cargo run -p xtask -- licenses`.
