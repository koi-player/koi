# Bundled fonts

JellyRS self-hosts its UI fonts (no runtime CDN). `Inter` and `JetBrains Mono`
are `include_bytes!`'d into the binary by `crates/app/src/ui/fonts.rs`.

| File | Family / role | License | Source |
| --- | --- | --- | --- |
| `Inter-Regular.ttf`, `Inter-Medium.ttf`, `Inter-SemiBold.ttf`, `Inter-Bold.ttf` | Inter **4.1**, static files — the single UI family, chosen by the owner on 2026-11-23 after comparing candidates in the dev gallery. All four come from the same release, so their vertical metrics are identical (2048 units per em, ascender 1984, descender −494) | SIL Open Font License 1.1 (`Inter-OFL.txt`) | The `Inter-4.1.zip` release of the upstream [rsms/inter](https://github.com/rsms/inter) project |
| `lucide.ttf` | Lucide — icons. A replacement is being considered (features/0008 Appendix F) | ISC | <https://lucide.dev> |
| `JetBrainsMono-Medium.ttf` | JetBrains Mono — technical readouts | OFL-1.1 | <https://github.com/JetBrains/JetBrainsMono> |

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
