---
name: jellyrs-design
description: Use this skill to generate well-branded interfaces and assets for JellyRS (a sleek, dark, animation-rich Jellyfin desktop media client), either for production or throwaway prototypes/mocks/etc. Contains essential design guidelines, colors, type, fonts, assets, and UI kit components for prototyping.
user-invocable: true
---

Read the README.md file within this skill, and explore the other available files.

If creating visual artifacts (slides, mocks, throwaway prototypes, etc), copy assets out and create static HTML files for the user to view. If working on production code, you can copy assets and read the rules here to become an expert in designing with this brand.

If the user invokes this skill without any other guidance, ask them what they want to build or design, ask some questions, and act as an expert designer who outputs HTML artifacts _or_ production code, depending on the need.

## Where things are
- `readme.md` — the full design guide: product context, content/voice, visual foundations, iconography, and a file index. **Start here.**
- `styles.css` — the single global stylesheet to link; it `@import`s all tokens (`tokens/*.css`).
- `components/**` — reusable React components (`Button`, `IconButton`, `Badge`, `Tag`, `Avatar`, `Spinner`, `Input`, `Switch`, `Slider`, `PosterCard`, `RatingStars`, `PlayProgress`). Each has a `.prompt.md` with usage.
- `ui_kits/jellyrs-desktop/` — a full interactive recreation of the client to copy patterns from.
- `assets/` — logo mark & wordmark (SVG).
- `guidelines/*.html` — visual specimen cards.

## Brand in one breath
Dark-first and cinematic. Cool blue-black neutrals, a grape-jelly **violet** brand gradient, raspberry & gold accents (gold = ratings/HDR only). Generously rounded corners, soft cool shadows, translucent **glass** over artwork, and a signature **springy "jelly" overshoot** in motion. Sora (display) + Plus Jakarta Sans (UI) + JetBrains Mono (technical readouts). **Lucide** outline icons. **No emoji.** Title Case for actions/headers, sentence case for body.

## Tech stack — production target (read before writing production code)

JellyRS ships as a **native Rust desktop app**, not a web app. The HTML/CSS/React in this system is a **design source of truth for look, motion, and layout — not the production runtime.** When generating production code, translate the design into the Rust stack below; when generating mocks/prototypes/slides, keep using the HTML artifacts.

- **GUI toolkit: `egui` + `eframe`, `glow` (OpenGL) backend.** Immediate-mode. We draw our own UI every frame.
- **Video: `libmpv`, embedded via its OpenGL render API.** MPV renders into *our* GL framebuffer, drawn **behind/under** the egui UI. This is the hard architectural constraint that dictated the toolkit choice (egui+glow is the only mature pure-Rust toolkit that exposes a usable GL context for this; reference PoC: `mpv-egui`). GTK4/relm4 is the documented fallback if egui's render path fails; iced (wgpu, no GL), Slint (license), and Tauri/Dioxus (webview — defeats "native") were rejected.

### What this means for design → Rust translation
- **Immediate-mode, not retained DOM.** There is no CSS cascade, no DOM, no `transition:`/`@keyframes`. Components are redrawn each frame; **animate by interpolating values against frame time** (`ctx.input().time` / delta), e.g. spring/easing toward a target, and call `ctx.request_repaint()` while animating. Continuous repaint is acceptable here because video is already driving frames.
- **Port tokens to a Rust theme, don't ship CSS.** Map `tokens/*.css` to an egui `Style`/`Visuals` + a small custom token struct: colors → `egui::Color32`, radii → `Rounding`, spacing → `Spacing`/explicit margins, type roles → `FontId`s (register Sora / Plus Jakarta Sans / JetBrains Mono via `egui::FontDefinitions`). Keep the token **names** identical so the design and code stay legible to each other.
- **The signature "jelly" overshoot** (`cubic-bezier(0.34,1.56,0.64,1)`) becomes a spring/overshoot interpolation in Rust (e.g. a critically-driven spring or an overshoot easing fn) applied to hover-lift, press-shrink, poster focus scale, toggle thumbs, slider/scrubber thumbs. Respect a reduced-motion setting by snapping to target.
- **Glass / `backdrop-filter` blur is expensive in immediate mode** — there's no free CSS blur. Over video, prefer a semi-opaque violet-tinted scrim panel (`--glass-2` color at its real alpha) rather than a true gaussian blur; only do real blur if a render pass is already available. The design intent is "controls float over darkened artwork," which the scrim achieves.
- **Icons: Lucide as vector/SVG**, not an icon font — rasterize Lucide SVGs to egui textures (or use a Lucide→`egui_extras`/image pipeline) at the sizes in the readme. ★ ratings can be a glyph or the same SVG pipeline.
- **The React components here are spec, not a dependency.** `Button`, `PlayProgress`, `PosterCard`, etc. document the states, sizing, and motion each Rust widget must reproduce — read the matching `.prompt.md` for the contract, then implement the egui widget to match the look.

When in doubt about a production interaction, mock it as HTML from this system first to lock the visual/motion spec, then port to egui.
