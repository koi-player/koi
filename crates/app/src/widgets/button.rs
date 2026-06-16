//! The signature JellyRS button — custom-face for the jelly hover-lift,
//! press-shrink, smooth colour glide, and focus ring (docs/15 §15.6/§15.8;
//! spec: `design/components/core/Button.prompt.md`).

use eframe::egui::{
    Color32, CornerRadius, CursorIcon, FontFamily, FontId, Rect, Response, Sense, Stroke,
    StrokeKind, Ui, Vec2, Widget, pos2,
};

use super::icon;
use crate::motion;
use crate::theme;

/// Visual weight of a [`Button`]. `Primary` is the dominant action (one per view).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ButtonVariant {
    /// Brand-filled dominant action.
    Primary,
    /// Solid surface — the common secondary action.
    Secondary,
    /// Text-only, fills softly on hover.
    Ghost,
    /// Destructive action.
    Danger,
}

/// Button sizing (`design/components/core/Button.prompt.md`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ButtonSize {
    Sm,
    Md,
    Lg,
}

impl ButtonSize {
    /// `(font size, horizontal padding, fixed height)` in points.
    fn metrics(self) -> (f32, f32, f32) {
        match self {
            ButtonSize::Sm => (13.5, 12.0, 32.0),
            ButtonSize::Md => (15.0, 16.0, 40.0),
            ButtonSize::Lg => (17.0, 22.0, 48.0),
        }
    }
}

/// A branded, animated button. Add it with `ui.add(Button::new("Play").primary())`
/// and read `.clicked()` on the returned [`Response`].
pub(crate) struct Button {
    text: String,
    variant: ButtonVariant,
    size: ButtonSize,
    full_width: bool,
    icon: Option<char>,
}

impl Button {
    pub(crate) fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            variant: ButtonVariant::Secondary,
            size: ButtonSize::Md,
            full_width: false,
            icon: None,
        }
    }

    /// Add a leading Lucide icon glyph (see [`crate::widgets::icon::lucide`]).
    pub(crate) fn icon(mut self, glyph: char) -> Self {
        self.icon = Some(glyph);
        self
    }

    pub(crate) fn primary(mut self) -> Self {
        self.variant = ButtonVariant::Primary;
        self
    }

    pub(crate) fn ghost(mut self) -> Self {
        self.variant = ButtonVariant::Ghost;
        self
    }

    pub(crate) fn danger(mut self) -> Self {
        self.variant = ButtonVariant::Danger;
        self
    }

    pub(crate) fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    pub(crate) fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    pub(crate) fn full_width(mut self, full_width: bool) -> Self {
        self.full_width = full_width;
        self
    }

    /// `(fill, text, border)` for the variant, blended by hover progress `t` (0→1).
    fn colors(&self, t: f32) -> (Color32, Color32, Stroke) {
        match self.variant {
            ButtonVariant::Primary => (
                lerp_color(theme::BRAND, theme::BRAND_HOVER, t),
                Color32::WHITE,
                Stroke::NONE,
            ),
            ButtonVariant::Secondary => (
                lerp_color(theme::SURFACE_1, theme::SURFACE_2, t),
                lerp_color(theme::TEXT_DEFAULT, theme::TEXT_STRONG, t),
                Stroke::new(1.0, theme::BORDER),
            ),
            ButtonVariant::Ghost => (
                lerp_color(Color32::TRANSPARENT, theme::BRAND_SOFT, t),
                lerp_color(theme::TEXT_SECONDARY, theme::TEXT_STRONG, t),
                Stroke::NONE,
            ),
            ButtonVariant::Danger => (
                lerp_color(theme::DANGER, Color32::from_rgb(0xff, 0x76, 0x7a), t),
                Color32::WHITE,
                Stroke::NONE,
            ),
        }
    }
}

impl Widget for Button {
    fn ui(self, ui: &mut Ui) -> Response {
        let (font_size, pad_x, height) = self.size.metrics();
        let font = FontId::new(font_size, FontFamily::Name("sans-semibold".into()));

        // Measure the label to size the button (re-laid with the real colour below).
        let text_w = ui
            .painter()
            .layout_no_wrap(self.text.clone(), font.clone(), Color32::WHITE)
            .size()
            .x;
        let icon_extra = if self.icon.is_some() {
            font_size + 8.0
        } else {
            0.0
        };
        let width = if self.full_width {
            ui.available_width()
        } else {
            (text_w + icon_extra + 2.0 * pad_x).max(height)
        };
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());

        if ui.is_rect_visible(rect) {
            let id = response.id;
            let hovered = response.hovered();
            let down = response.is_pointer_button_down_on();

            // Geometry springs (the "jelly"): lift on hover, shrink on press.
            let lift = motion::spring(ui.ctx(), id.with("lift"), if hovered { 3.0 } else { 0.0 });
            let scale = motion::spring(ui.ctx(), id.with("scale"), if down { 0.96 } else { 1.0 });
            // Smooth (non-springy) colour glide on hover.
            let color_t = motion::ease_out(ui.ctx().animate_bool_with_time(
                id.with("color"),
                hovered,
                motion::DUR_FAST,
            ));

            let face =
                Rect::from_center_size(rect.center() - Vec2::new(0.0, lift), rect.size() * scale);
            let radius = CornerRadius::same(theme::R_MD);
            let (fill, text_color, stroke) = self.colors(color_t);

            let painter = ui.painter();
            painter.rect_filled(face, radius, fill);
            if stroke.width > 0.0 {
                painter.rect_stroke(face, radius, stroke, StrokeKind::Inside);
            }
            if response.has_focus() {
                painter.rect_stroke(
                    face.expand(2.0),
                    radius,
                    Stroke::new(2.0, theme::FOCUS_RING),
                    StrokeKind::Outside,
                );
            }
            // Lay the optional leading icon + label out as one centred group.
            let text_galley = painter.layout_no_wrap(self.text, font, text_color);
            let icon_galley = self.icon.map(|glyph| {
                painter.layout_no_wrap(glyph.to_string(), icon::font(font_size), text_color)
            });
            let gap = if icon_galley.is_some() { 8.0 } else { 0.0 };
            let icon_w = icon_galley.as_ref().map_or(0.0, |g| g.size().x);
            let content_w = icon_w + gap + text_galley.size().x;
            let mut x = face.center().x - content_w / 2.0;
            if let Some(galley) = icon_galley {
                let y = face.center().y - galley.size().y / 2.0;
                painter.galley(pos2(x, y), galley, text_color);
                x += icon_w + gap;
            }
            let ty = face.center().y - text_galley.size().y / 2.0;
            painter.galley(pos2(x, ty), text_galley, text_color);
        }

        response.on_hover_cursor(CursorIcon::PointingHand)
    }
}

/// Linearly blend two (premultiplied) colours; `t` is clamped to `0..=1`.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "each channel is a rounded 0..=255 value, so the u8 cast cannot truncate or wrap"
)]
fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgba_premultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}
