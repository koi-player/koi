# Bundled fonts

JellyRS self-hosts its brand fonts (no runtime CDN — see [docs/15 §15.4](../../../../docs/15-DESIGN-SYSTEM.md)). All three families are licensed under the **SIL Open Font License 1.1 (OFL-1.1)** and are `include_bytes!`'d into the binary by `crates/app/src/theme.rs`.

| File | Family / role | Copyright (OFL-1.1) | Source |
| --- | --- | --- | --- |
| `Sora-ExtraBold.ttf`, `Sora-Bold.ttf` | Sora — display & headings | © The Sora Project Authors | via `@expo-google-fonts/sora` (jsDelivr) |
| `PlusJakartaSans-Regular.ttf`, `PlusJakartaSans-SemiBold.ttf` | Plus Jakarta Sans — UI / body | © The Plus Jakarta Sans Project Authors | <https://github.com/tokotype/PlusJakartaSans> |
| `JetBrainsMono-Medium.ttf` | JetBrains Mono — technical readouts | © 2020 The JetBrains Mono Project Authors | <https://github.com/JetBrains/JetBrainsMono> |

**TODO (M4 packaging):** vendor each family's full `OFL.txt` alongside these files for distribution compliance, and confirm none of the Reserved Font Names are misused.
