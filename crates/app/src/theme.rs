//! The JellyRS visual theme — design tokens ported to an `egui` `Style`/`Visuals`
//! (docs/15 §15.3). Dark-first "cool ink" surfaces, grape-jelly violet brand, and
//! generous rounding. Token **names mirror `design/tokens/colors.css`** so the
//! design and code stay legible to each other.
//!
//! This is the token *palette* + the global style builder. Not every token is
//! consumed yet — widgets/screens (feature 0002 / M1) draw on the rest.
#![allow(
    dead_code,
    reason = "design-token palette: the full color/radius set is the foundation; \
              widgets and screens consume the remaining tokens as they land (features/0002)."
)]

use eframe::egui::{self, Color32, CornerRadius, FontId, Stroke, TextStyle};

/// Straight (CSS `rgba(...)`) alpha → egui's premultiplied `Color32`, at const time.
/// `Color32::from_rgba_unmultiplied` is not `const`, so we premultiply here.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_lossless,
    reason = "c*a/255 is always ≤ 255, so the u8 cast cannot truncate; const-fn forbids u16::from"
)]
const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    Color32::from_rgba_premultiplied(
        (r as u16 * a as u16 / 255) as u8,
        (g as u16 * a as u16 / 255) as u8,
        (b as u16 * a as u16 / 255) as u8,
        a,
    )
}

/// Linearly blend two (premultiplied) colours; `t` is clamped to `0..=1`. Used by
/// widgets/shell for smooth hover colour glides.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "each channel is a rounded 0..=255 value, so the u8 cast cannot truncate or wrap"
)]
pub(crate) fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let c = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgba_premultiplied(
        c(a.r(), b.r()),
        c(a.g(), b.g()),
        c(a.b(), b.b()),
        c(a.a(), b.a()),
    )
}

// ─── Neutrals — "Cool Ink" (blue-leaning charcoal) ───────────────────────────
pub(crate) const INK_1000: Color32 = Color32::from_rgb(0x05, 0x05, 0x09);
pub(crate) const INK_950: Color32 = Color32::from_rgb(0x0a, 0x0b, 0x12);
pub(crate) const INK_900: Color32 = Color32::from_rgb(0x0f, 0x11, 0x1b);
pub(crate) const INK_850: Color32 = Color32::from_rgb(0x14, 0x16, 0x1f);
pub(crate) const INK_800: Color32 = Color32::from_rgb(0x1a, 0x1d, 0x2a);
pub(crate) const INK_750: Color32 = Color32::from_rgb(0x20, 0x23, 0x2f);
pub(crate) const INK_700: Color32 = Color32::from_rgb(0x28, 0x2c, 0x3b);
pub(crate) const INK_600: Color32 = Color32::from_rgb(0x34, 0x3a, 0x4d);
pub(crate) const INK_500: Color32 = Color32::from_rgb(0x47, 0x50, 0x63);
pub(crate) const INK_400: Color32 = Color32::from_rgb(0x62, 0x6c, 0x84);
pub(crate) const INK_300: Color32 = Color32::from_rgb(0x8a, 0x93, 0xad);
pub(crate) const INK_200: Color32 = Color32::from_rgb(0xb6, 0xbd, 0xd2);
pub(crate) const INK_100: Color32 = Color32::from_rgb(0xd9, 0xde, 0xed);
pub(crate) const INK_50: Color32 = Color32::from_rgb(0xf3, 0xf5, 0xfc);

// ─── Brand — "Grape Jelly Violet" ────────────────────────────────────────────
pub(crate) const VIOLET_200: Color32 = Color32::from_rgb(0xc8, 0xb2, 0xff);
pub(crate) const VIOLET_300: Color32 = Color32::from_rgb(0xa9, 0x88, 0xff);
pub(crate) const VIOLET_400: Color32 = Color32::from_rgb(0x90, 0x69, 0xff);
pub(crate) const VIOLET_500: Color32 = Color32::from_rgb(0x7c, 0x5c, 0xff);
pub(crate) const VIOLET_600: Color32 = Color32::from_rgb(0x6a, 0x45, 0xf0);
pub(crate) const BRAND: Color32 = VIOLET_500;
pub(crate) const BRAND_HOVER: Color32 = VIOLET_400;
pub(crate) const BRAND_PRESS: Color32 = VIOLET_600;
pub(crate) const BRAND_SOFT: Color32 = rgba(0x7c, 0x5c, 0xff, 41); // ~.16
pub(crate) const FOCUS_RING: Color32 = rgba(0x7c, 0x5c, 0xff, 140); // ~.55

// ─── Accents & semantic (desaturated for dark) ───────────────────────────────
pub(crate) const BERRY: Color32 = Color32::from_rgb(0xff, 0x4d, 0x83); // live / likes / hot
pub(crate) const GOLD: Color32 = Color32::from_rgb(0xf5, 0xc5, 0x18); // ratings / HDR only
pub(crate) const SUCCESS: Color32 = Color32::from_rgb(0x2e, 0xd4, 0x7f);
pub(crate) const WARNING: Color32 = Color32::from_rgb(0xff, 0xb0, 0x20);
pub(crate) const DANGER: Color32 = Color32::from_rgb(0xff, 0x5a, 0x5f);
pub(crate) const INFO: Color32 = Color32::from_rgb(0x38, 0xbd, 0xf8);

// ─── Surfaces ────────────────────────────────────────────────────────────────
pub(crate) const BG_APP: Color32 = INK_950;
pub(crate) const BG_CHROME: Color32 = INK_900; // sidebar / topbar
pub(crate) const BG_WELL: Color32 = INK_850;
pub(crate) const SURFACE_1: Color32 = INK_800; // cards
pub(crate) const SURFACE_2: Color32 = INK_750;
pub(crate) const SURFACE_HOVER: Color32 = INK_750;

// ─── Text on dark ────────────────────────────────────────────────────────────
pub(crate) const TEXT_STRONG: Color32 = INK_50;
pub(crate) const TEXT_DEFAULT: Color32 = INK_100;
pub(crate) const TEXT_SECONDARY: Color32 = INK_200;
pub(crate) const TEXT_MUTED: Color32 = INK_300;
pub(crate) const TEXT_FAINT: Color32 = INK_400;

// ─── Borders (separation is mostly elevation, not lines) ─────────────────────
pub(crate) const BORDER: Color32 = INK_600; // interactive
pub(crate) const BORDER_SOFT: Color32 = INK_700; // hairlines
pub(crate) const BORDER_STRONG: Color32 = INK_500;

// ─── Glass / scrim (translucent — keep the alpha) ────────────────────────────
pub(crate) const GLASS_1: Color32 = rgba(20, 22, 31, 158); // .62
pub(crate) const GLASS_2: Color32 = rgba(26, 29, 42, 199); // .78
pub(crate) const GLASS_EDGE: Color32 = rgba(255, 255, 255, 20); // .08
pub(crate) const SCRIM: Color32 = rgba(5, 5, 9, 184); // .72
pub(crate) const SCRIM_SOFT: Color32 = rgba(5, 5, 9, 97); // .38

// ─── Corner radii (`design/tokens/spacing.css`) ──────────────────────────────
pub(crate) const R_XS: u8 = 6;
pub(crate) const R_SM: u8 = 10;
pub(crate) const R_MD: u8 = 14; // controls
pub(crate) const R_LG: u8 = 18; // posters / cards
pub(crate) const R_XL: u8 = 24; // panels / dialogs
pub(crate) const R_2XL: u8 = 32;

// ─── Spacing scale (4px base) ────────────────────────────────────────────────
pub(crate) const SPACE_1: f32 = 4.0;
pub(crate) const SPACE_2: f32 = 8.0;
pub(crate) const SPACE_3: f32 = 12.0;
pub(crate) const SPACE_4: f32 = 16.0;
pub(crate) const SPACE_6: f32 = 24.0; // page gutter
pub(crate) const SPACE_7: f32 = 32.0;
pub(crate) const GUTTER: f32 = 24.0;

/// Named font families (egui `FontFamily::Name`) for the type roles that aren't
/// the default proportional/monospace faces.
const DISPLAY: &str = "display"; // Sora — display & headings
const UI_SEMIBOLD: &str = "sans-semibold"; // Plus Jakarta Sans SemiBold — buttons/labels

/// Apply the full JellyRS look — brand fonts **and** the dark cool-ink style — to
/// `ctx`. Call once at startup ([docs/15](../../docs/15-DESIGN-SYSTEM.md)).
pub(crate) fn apply(ctx: &egui::Context) {
    install_fonts(ctx);
    apply_style(ctx);
}

/// Register the self-hosted brand fonts (Sora / Plus Jakarta Sans / `JetBrains` Mono)
/// from `crates/app/assets/fonts/` and map them to families (docs/15 §15.4).
fn install_fonts(ctx: &egui::Context) {
    use std::sync::Arc;

    use egui::{FontData, FontFamily};

    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "PlusJakartaSans".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/PlusJakartaSans-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        "PlusJakartaSansSemiBold".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/PlusJakartaSans-SemiBold.ttf"
        ))),
    );
    fonts.font_data.insert(
        "Sora".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/Sora-ExtraBold.ttf"
        ))),
    );
    fonts.font_data.insert(
        "JetBrainsMono".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/JetBrainsMono-Medium.ttf"
        ))),
    );
    fonts.font_data.insert(
        "Lucide".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/lucide.ttf"
        ))),
    );

    // Plus Jakarta Sans = default UI/body face; JetBrains Mono = monospace.
    // Insert at the front so they win over egui's bundled defaults (which remain
    // as fallbacks for any missing glyphs).
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "PlusJakartaSans".to_owned());
    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .insert(0, "JetBrainsMono".to_owned());
    // Named families: Sora for headings/display, PJS SemiBold for buttons/labels.
    fonts.families.insert(
        FontFamily::Name(DISPLAY.into()),
        vec!["Sora".to_owned(), "PlusJakartaSans".to_owned()],
    );
    fonts.families.insert(
        FontFamily::Name(UI_SEMIBOLD.into()),
        vec![
            "PlusJakartaSansSemiBold".to_owned(),
            "PlusJakartaSans".to_owned(),
        ],
    );
    // Lucide icon font — its own family, never a text fallback, so normal strings
    // can't accidentally pull icon glyphs (widgets::icon, docs/15 §15.5).
    fonts
        .families
        .insert(FontFamily::Name("icons".into()), vec!["Lucide".to_owned()]);

    ctx.set_fonts(fonts);
}

/// Apply the dark cool-ink style (no fonts — see [`install_fonts`]).
fn apply_style(ctx: &egui::Context) {
    let mut style = (*ctx.global_style()).clone();
    style.visuals = visuals();
    install_text_styles(&mut style);
    style.spacing.button_padding = egui::vec2(SPACE_3, SPACE_2);
    style.spacing.item_spacing = egui::vec2(SPACE_2, SPACE_2);
    style.spacing.window_margin = egui::Margin::same(16); // SPACE_4
    ctx.set_global_style(style);
}

fn visuals() -> egui::Visuals {
    let mut v = egui::Visuals::dark();
    v.dark_mode = true;
    v.panel_fill = BG_APP;
    v.window_fill = BG_CHROME;
    v.extreme_bg_color = BG_WELL; // text-edit "well" background
    v.faint_bg_color = SURFACE_1;
    v.override_text_color = Some(TEXT_DEFAULT);
    v.hyperlink_color = BRAND_HOVER;
    v.error_fg_color = DANGER;
    v.warn_fg_color = WARNING;
    v.window_corner_radius = CornerRadius::same(R_LG);
    v.window_stroke = Stroke::new(1.0, BORDER_SOFT);
    v.selection.bg_fill = BRAND_SOFT;
    v.selection.stroke = Stroke::new(1.0, BRAND);

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = BG_CHROME;
    w.noninteractive.weak_bg_fill = BG_CHROME;
    w.noninteractive.bg_stroke = Stroke::new(1.0, BORDER_SOFT);
    w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_SECONDARY);
    w.noninteractive.corner_radius = CornerRadius::same(R_MD);

    w.inactive.bg_fill = SURFACE_1;
    w.inactive.weak_bg_fill = SURFACE_1;
    w.inactive.bg_stroke = Stroke::new(1.0, BORDER);
    w.inactive.fg_stroke = Stroke::new(1.0, TEXT_DEFAULT);
    w.inactive.corner_radius = CornerRadius::same(R_MD);

    w.hovered.bg_fill = SURFACE_HOVER;
    w.hovered.weak_bg_fill = SURFACE_HOVER;
    w.hovered.bg_stroke = Stroke::new(1.0, BORDER_STRONG);
    w.hovered.fg_stroke = Stroke::new(1.5, TEXT_STRONG);
    w.hovered.corner_radius = CornerRadius::same(R_MD);

    w.active.bg_fill = BRAND;
    w.active.weak_bg_fill = BRAND;
    w.active.bg_stroke = Stroke::new(1.0, BRAND);
    w.active.fg_stroke = Stroke::new(1.5, Color32::WHITE);
    w.active.corner_radius = CornerRadius::same(R_MD);

    w.open.bg_fill = SURFACE_1;
    w.open.bg_stroke = Stroke::new(1.0, BORDER);
    w.open.fg_stroke = Stroke::new(1.0, TEXT_DEFAULT);
    w.open.corner_radius = CornerRadius::same(R_MD);

    v
}

/// Map egui's text roles onto our type scale. Families are wired to the real
/// faces by [`install_fonts`]; until then these sizes apply to the default face.
fn install_text_styles(style: &mut egui::Style) {
    use egui::FontFamily::{Monospace, Name, Proportional};
    style.text_styles = [
        (TextStyle::Heading, FontId::new(24.0, Name(DISPLAY.into()))), // Sora
        (TextStyle::Body, FontId::new(15.0, Proportional)),            // Plus Jakarta Sans
        (
            TextStyle::Button,
            FontId::new(15.0, Name(UI_SEMIBOLD.into())),
        ), // PJS SemiBold
        (TextStyle::Small, FontId::new(12.0, Proportional)),
        (TextStyle::Monospace, FontId::new(12.0, Monospace)), // JetBrains Mono
    ]
    .into();
}
