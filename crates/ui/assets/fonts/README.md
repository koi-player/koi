# Bundled fonts

Koi self-hosts its UI fonts (no runtime CDN). `Inter` and `JetBrains Mono`
are `include_bytes!`'d into the binary by `crates/app/src/ui/fonts.rs`.

| File | Family / role | License | Source |
| --- | --- | --- | --- |
| `Inter-Regular.ttf`, `Inter-Medium.ttf`, `Inter-SemiBold.ttf`, `Inter-Bold.ttf` | Inter **4.1**, static files — the single UI family, chosen on 2026-11-23 after comparing candidates in the dev gallery. All four come from the same release, so their vertical metrics are identical (2048 units per em, ascender 1984, descender −494) | SIL Open Font License 1.1 (`Inter-OFL.txt`) | The `Inter-4.1.zip` release of the upstream [rsms/inter](https://github.com/rsms/inter) project |
| `Nunito-Bold.ttf` | Nunito Bold (700), the Latin subset — **the logo only**: the K and the I of the KOI wordmark (`src/brand.rs`), chosen on 2026-11-27 for its rounded ends over Inter's sharp ones. Not a UI font | SIL Open Font License 1.1 (`Nunito-OFL.txt`) | [googlefonts/nunito](https://github.com/googlefonts/nunito), via Fontsource's static files |
| `lucide.ttf` | Lucide — icons. Kept on 2026-11-24 after comparing it with Phosphor (features/0008 Appendix F) | ISC | <https://lucide.dev> |
| `Twemoji.Mozilla.ttf` | Twemoji as a colour (COLR) font, release v0.7.0 (Emoji 14): emoji in colour, behind every text family. egui draws it in colour because epaint's `color_fonts` is on (features/0039) | CC-BY 4.0 (graphics © Twitter, Inc. and other contributors); credited in Settings → About → Acknowledgements and in `THIRD-PARTY-NOTICES.txt` | <https://github.com/mozilla/twemoji-colr/releases/tag/v0.7.0> |

**Not in this folder, on purpose:** Segoe UI, which the labels on buttons and other controls are drawn in (chosen on 2026-11-24). It is Microsoft's and may not be redistributed, so `ui/fonts.rs` reads it from the PC's own font folder when the app starts; where it is missing, controls use Inter.
| `JetBrainsMono-Medium.ttf` | JetBrains Mono — technical readouts, and egui's monospace. egui's own fonts (Ubuntu Light, Hack, egui-icons) are not built in: eframe's `default_fonts` is off, because their flat symbols came before Twemoji's | OFL-1.1 | <https://github.com/JetBrains/JetBrainsMono> |

**Why Inter, not SF Pro:** SF Pro (Apple's own system font) is licensed for use
on Apple platforms only and cannot be bundled in a non-Apple app. Inter is the
openly-licensed font most commonly used as SF Pro's visual substitute in
cross-platform UI work — see
`.claude/skills/liquid-glass-ui/references/typography.md` for the full
sourcing and the honest caveat that it's a *shape/spirit* match, not a
byte-for-byte metrics-compatible clone (no such open font exists).

**Why one family, not a separate display face:** per the same research, Apple's
own guidance is to minimize the number of distinct typefaces and build
hierarchy through *weight*, not a second "display" font — this project
previously used Sora for headings + Plus Jakarta Sans for body (both dropped,
2026-11-23, along with the rest of the old "jelly" design language).

OFL 1.1 permits bundling the font file inside a shipped app, royalty-free,
commercial use included; it only requires the license text ship alongside the
font (`Inter-OFL.txt`) and forbids selling the font file on its own — both
satisfied here.
