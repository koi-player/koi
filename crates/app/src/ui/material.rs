//! The liquid material: how a control's body is drawn and how it answers
//! the pointer.
//!
//! A component hands over its rectangle and its [`Interaction`]; this module
//! decides the rest — how the light on the glass changes under the pointer,
//! how far the body grows when pressed, how strong the lensing is — and
//! draws it with the Liquid Glass shader (or the flat fallback). It returns
//! the [`Body`] the control ended up with, so the component can place its
//! label on it.
//!
//! **Hovering never moves anything.** Under the pointer the glass changes
//! its reflection and refraction — the rim nearest the pointer lights up,
//! the lensing deepens — and the body stays exactly where it is (owner's
//! feedback, 2026-11-23: a body that shifts under the pointer reads as
//! unstable). Only a press changes the shape.
//!
//! Components choose a material by role ([`Glass`]); a screen never passes a
//! glass style (ADR-0009).

use eframe::egui::{self, Color32, Id, Painter, Rect, Stroke, StrokeKind, Vec2};

use super::motion;
use super::state::Interaction;
use super::tokens::{color, liquid};
use crate::widgets::glass::{self, GlassShape, GlassStyle};

/// A radius larger than any control: gives a capsule.
pub(crate) const CAPSULE: f32 = f32::INFINITY;

/// Room kept around a glass panel so its body can grow and stretch without
/// the capture texture behind it being reallocated every frame.
const PANEL_PAD: f32 = 12.0;

/// Which glass a surface is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Glass {
    /// Near-clear with a strong rim: buttons, chips, fields over artwork.
    Control,
    /// Frosted: menus, dialogs, panels with text on them.
    Regular,
    /// See-through: large surfaces over rich artwork, with bold content.
    Clear,
}

impl Glass {
    pub(crate) const ALL: [Self; 3] = [Self::Control, Self::Regular, Self::Clear];

    #[must_use]
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Control => "control",
            Self::Regular => "regular",
            Self::Clear => "clear",
        }
    }

    fn style(self) -> GlassStyle {
        match self {
            Self::Control => glass::control_style(),
            Self::Regular => glass::regular_style(),
            Self::Clear => glass::clear_style(),
        }
    }
}

/// How glass is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum Mode {
    /// The real shader.
    #[default]
    Glass,
    /// Plain translucent shapes: the fallback when the shader cannot run,
    /// and a dev switch for comparing structure without the material.
    Flat,
}

fn mode_id() -> Id {
    Id::unique("jellyrs.ui.material_mode")
}

/// Chooses how glass is drawn from now on.
pub(crate) fn set_mode(ctx: &egui::Context, mode: Mode) {
    ctx.data_mut(|d| d.insert_temp(mode_id(), mode));
}

/// How glass is being drawn: the chosen mode, or flat if the shader failed
/// to initialise on this machine.
#[must_use]
pub(crate) fn mode(ctx: &egui::Context) -> Mode {
    if glass::init_failed() {
        return Mode::Flat;
    }
    ctx.data(|d| d.get_temp::<Mode>(mode_id()))
        .unwrap_or_default()
}

/// Where a control's body ended up after the material shaped it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Body {
    pub(crate) rect: Rect,
    pub(crate) radius: f32,
}

/// The body of a control occupying `rect`, shaped by its interaction: grown
/// by a press, and — only while pressed and dragged off it — leaning and
/// stretching after the pointer. Hovering changes nothing here.
///
/// `elasticity` is the motion policy's say (`0.0` = no deformation at all).
#[must_use]
pub(crate) fn deform(rect: Rect, ix: &Interaction, elasticity: f32) -> Rect {
    let press = ix.press.clamp(0.0, 1.2);
    if elasticity <= 0.0 || press <= 0.0 {
        return rect;
    }
    let size = rect.size();
    let long = size.x.max(size.y).max(1.0);
    let short = size.x.min(size.y).max(1.0);

    let base = 1.0 + liquid::PRESS_GROW * press / long * elasticity;
    let (mut sx, mut sy) = (base, base);
    let mut lean = Vec2::ZERO;

    if let Some(pointer) = ix.pointer {
        // How far outside the control the pointer has been dragged.
        let outside = Vec2::new(
            (pointer.x.abs() - size.x * 0.5).max(0.0) * pointer.x.signum(),
            (pointer.y.abs() - size.y * 0.5).max(0.0) * pointer.y.signum(),
        );
        let distance = outside.length();
        if distance > 0.5 {
            let dir = outside / distance;
            let held = press.min(1.0) * elasticity;
            // Follows closely at first and levels off.
            let give = short * (0.05 * distance / short).tanh();
            lean = dir * give.min(liquid::LEAN_PRESS) * held;
            let pull = (distance / 120.0).tanh() * liquid::STRETCH * held;
            sx *= 1.0 + pull * (dir.x.abs() - 0.5 * dir.y.abs());
            sy *= 1.0 + pull * (dir.y.abs() - 0.5 * dir.x.abs());
        }
    }

    Rect::from_center_size(rect.center() + lean, Vec2::new(size.x * sx, size.y * sy))
}

/// The area a glass panel captures and draws into for a control at `rect`:
/// the control plus [`PANEL_PAD`], with its size rounded up to a step. The
/// capture texture is as big as this area, so rounding means a control that
/// is growing or stretching a little each frame reallocates it a few times
/// in all rather than every frame.
fn panel_for(rect: Rect) -> Rect {
    const STEP: f32 = 16.0;
    let size = rect.size() + Vec2::splat(2.0 * PANEL_PAD);
    let stepped = Vec2::new((size.x / STEP).ceil() * STEP, (size.y / STEP).ceil() * STEP);
    Rect::from_center_size(rect.center(), stepped)
}

/// A liquid surface to draw. Build one, then [`paint`](Self::paint) it.
#[derive(Clone, Copy, Debug)]
#[must_use = "a Liquid does nothing until it is painted"]
pub(crate) struct Liquid {
    glass: Glass,
    radius: f32,
    appear: f32,
    opacity: f32,
    tint: Option<Color32>,
    lens: f32,
    brighten: f32,
}

impl Liquid {
    /// A capsule of `glass`, fully materialised.
    pub(crate) fn new(glass: Glass) -> Self {
        Self {
            glass,
            radius: CAPSULE,
            appear: 1.0,
            opacity: 1.0,
            tint: None,
            lens: 1.0,
            brighten: 0.0,
        }
    }

    /// Corner radius in points ([`CAPSULE`] for a capsule).
    pub(crate) fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    /// How materialised the glass is: `0.0` not there, `1.0` fully. Apple
    /// describes glass appearing by its lensing coming up, not by fading —
    /// this scales the lensing, the rim and the light. Pass a
    /// `motion::presence(..).progress`.
    pub(crate) fn appear(mut self, amount: f32) -> Self {
        self.appear = amount;
        self
    }

    /// Opacity over what is behind — for cross-fades (a
    /// `motion::presence(..).opacity`).
    pub(crate) fn opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity;
        self
    }

    /// Colours the glass — for a primary action or a status only (Apple:
    /// tint the background, not the label, and not several controls).
    pub(crate) fn tint(mut self, tint: Color32) -> Self {
        self.tint = Some(tint);
        self
    }

    /// Multiplies how strongly the glass bends what is behind it — above
    /// `1.0` for a small bauble that should read as a drop of glass.
    pub(crate) fn lens(mut self, strength: f32) -> Self {
        self.lens = strength;
        self
    }

    /// An even lift over the surface at rest, so a small piece of clear
    /// glass still reads as something to grab over a dark backdrop.
    pub(crate) fn brighten(mut self, amount: f32) -> Self {
        self.brighten = amount;
        self
    }

    /// Draws the surface for the control `id` occupying `rect`, answering
    /// `ix`, and returns where its body is.
    pub(crate) fn paint(self, ui: &mut egui::Ui, id: Id, rect: Rect, ix: &Interaction) -> Body {
        let ctx = ui.ctx().clone();
        let body_rect = deform(rect, ix, motion::elasticity(&ctx));
        let radius = self
            .radius
            .min(body_rect.width().min(body_rect.height()) * 0.5);
        let body = Body {
            rect: body_rect,
            radius,
        };
        let opacity = (self.opacity * ix.opacity()).clamp(0.0, 1.0);
        let appear = self.appear.clamp(0.0, 1.15);
        let panel = panel_for(rect);
        if opacity <= 0.003 || appear <= 0.003 || !ui.is_rect_visible(panel) {
            return body;
        }

        if mode(&ctx) == Mode::Flat {
            paint_flat(ui.painter(), body, ix, opacity * appear.min(1.0), self.tint);
            return body;
        }

        let mut style = self.glass.style();
        let press = ix.press.clamp(0.0, 1.2);

        // Refraction and reflection: what hovering changes.
        let lens = appear
            * self.lens
            * (1.0 + liquid::HOVER_REFRACTION * ix.hover + liquid::HOLD_REFRACTION * ix.hold);
        style.inner_refraction_px *= lens;
        style.outer_refraction_px *= lens;
        style.spec_intensity *=
            appear * (1.0 + liquid::HOVER_SPECULAR * ix.hover + liquid::PRESS_SPECULAR * press);
        style.bleed_amount *= appear;
        style.flood = appear
            * (self.brighten
                + liquid::HOVER_FLOOD * ix.hover
                + liquid::PRESS_FLOOD * press.min(1.0)
                + liquid::FOCUS_FLOOD * ix.focus);

        // Light that follows the border: the rim nearest the pointer (or
        // nearest a pressed neighbour) brightens. Nothing is laid over the
        // face of the control until it is pressed.
        let spilled = ix.spill;
        let (rim, at) = match ix.pointer {
            Some(pointer) if ix.proximity >= spilled => (ix.proximity, pointer),
            _ => (spilled, ix.spill_from),
        };
        let short = body_rect.width().min(body_rect.height());
        style.rim_glow = appear * liquid::RIM_GLOW * rim;
        // Pressed: light pools at the pointer and spreads while held.
        style.glow = appear * liquid::PRESS_GLOW * press.min(1.0);
        style.glow_radius = short
            * (liquid::GLOW_RADIUS + (liquid::GLOW_RADIUS_HELD - liquid::GLOW_RADIUS) * ix.hold);
        style.pointer = (at.x, at.y);

        // The reflection swings toward the pointer.
        if let Some(pointer) = ix.pointer {
            let reach = rect.size() * 0.5 + Vec2::splat(liquid::REACH);
            let swing = Vec2::new(
                (pointer.x / reach.x).clamp(-1.0, 1.0),
                (pointer.y / reach.y).clamp(-1.0, 1.0),
            ) * liquid::LIGHT_SWING
                * ix.proximity;
            style.light_dir = (style.light_dir.0 + swing.x, style.light_dir.1 + swing.y);
        }

        let offset = body_rect.center() - rect.center();
        style.shape_offset = (offset.x, offset.y);
        style.opacity = opacity;
        if let Some(tint) = self.tint {
            let [r, g, b, _] = tint.to_normalized_gamma_f32();
            style.tint = (r, g, b, 0.62);
        }

        glass::glass_panel(
            ui,
            id,
            panel,
            GlassShape {
                half: body_rect.size() * 0.5,
                radius,
            },
            style,
        );
        body
    }
}

/// The flat stand-in for glass: a translucent fill and a rim, drawn with
/// ordinary shapes.
fn paint_flat(
    painter: &Painter,
    body: Body,
    ix: &Interaction,
    opacity: f32,
    tint: Option<Color32>,
) {
    let lift = 16.0 * ix.hover + 22.0 * ix.press.clamp(0.0, 1.0) + 10.0 * ix.focus;
    let fill = if let Some(tint) = tint {
        tint.gamma_multiply(0.85 + 0.15 * ix.hover)
    } else {
        Color32::from_white_alpha(to_u8(f32::from(color::FLAT_FILL.a()) + lift))
    };
    painter.rect_filled(body.rect, body.radius, fill.gamma_multiply(opacity));
    painter.rect_stroke(
        body.rect,
        body.radius,
        Stroke::new(1.0, color::FLAT_RIM.gamma_multiply(opacity)),
        StrokeKind::Inside,
    );
}

/// A solid (non-glass) body that grows on a press like the glass ones — for
/// a prominent button.
pub(crate) fn solid(
    ui: &egui::Ui,
    rect: Rect,
    radius: f32,
    fill: Color32,
    ix: &Interaction,
) -> Body {
    let body_rect = deform(rect, ix, motion::elasticity(ui.ctx()));
    let radius = radius.min(body_rect.width().min(body_rect.height()) * 0.5);
    let body = Body {
        rect: body_rect,
        radius,
    };
    if ui.is_rect_visible(rect.expand(PANEL_PAD)) {
        // Pressed dims a touch; hovering lifts toward white.
        let shade = 1.0 - 0.10 * ix.press.clamp(0.0, 1.0);
        let fill = fill
            .lerp_to_gamma(Color32::WHITE, 0.25 * ix.hover)
            .gamma_multiply_u8(to_u8(255.0 * shade))
            .gamma_multiply(ix.opacity());
        ui.painter().rect_filled(body.rect, body.radius, fill);
    }
    body
}

/// A knob that is solid at rest and lifts into a clear glass lens while it
/// is held — a slider's thumb, a toggle's knob, a segmented control's pill.
/// This is Apple's rule for glass in the content layer: only the moving
/// part, and only during interaction.
///
/// `rect` is the knob as its caller sized it for this frame (grown,
/// stretched); `lifted` is how far it has turned to glass, `0.0..=1.0`;
/// `solid` is its colour at rest. What is behind the knob shows through the
/// lens bent, so draw that first.
pub(crate) fn knob(
    ui: &mut egui::Ui,
    id: Id,
    rect: Rect,
    lifted: f32,
    solid: Color32,
    ix: &Interaction,
) -> Body {
    let lifted = lifted.clamp(0.0, 1.0);
    let radius = rect.width().min(rect.height()) * 0.5;
    let mut body = Body { rect, radius };
    if lifted > 0.01 {
        // Its caller already grew it for the press: the lens is told where
        // the pointer is, not that it is pressed a second time.
        let lens_ix = Interaction { press: 0.0, ..*ix };
        body = Liquid::new(Glass::Clear)
            .lens(liquid::BAUBLE_LENS)
            .appear(lifted)
            .brighten(liquid::LENS_LIFT * lifted)
            .paint(ui, id, rect, &lens_ix);
    }
    let painter = ui.painter();
    let fill = solid.gamma_multiply((1.0 - lifted) * ix.opacity());
    if fill.a() > 0 {
        painter.rect_filled(body.rect, body.radius, fill);
    }
    if lifted > 0.01 {
        // The bright edge that makes a clear lens read as glass.
        painter.rect_stroke(
            body.rect,
            body.radius,
            Stroke::new(
                1.0,
                Color32::WHITE.gamma_multiply(liquid::LENS_RIM * lifted * ix.opacity()),
            ),
            StrokeKind::Inside,
        );
    }
    body
}

/// The keyboard-focus ring: a line that follows the body's own border — the
/// same shape and corner, hugging the edge — rather than a separate box
/// floating around it.
pub(crate) fn focus_ring(painter: &Painter, body: Body, focus: f32) {
    if focus <= 0.01 {
        return;
    }
    painter.rect_stroke(
        body.rect,
        body.radius,
        Stroke::new(
            liquid::FOCUS_RING_WIDTH,
            color::FOCUS_RING.gamma_multiply(focus.clamp(0.0, 1.0)),
        ),
        StrokeKind::Outside,
    );
}

/// `value` rounded into a colour channel.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to 0.0..=255.0 first"
)]
#[must_use]
pub(crate) fn to_u8(value: f32) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{pos2, vec2};

    fn rect() -> Rect {
        Rect::from_center_size(pos2(200.0, 100.0), vec2(120.0, 44.0))
    }

    #[test]
    fn nothing_deforms_without_elasticity() {
        let ix = Interaction {
            press: 1.0,
            hover: 1.0,
            proximity: 1.0,
            pointer: Some(vec2(300.0, 0.0)),
            ..Interaction::rest()
        };
        assert_eq!(deform(rect(), &ix, 0.0), rect());
    }

    #[test]
    fn hovering_moves_nothing_wherever_the_pointer_is() {
        // The owner's rule: under the pointer the glass changes its light,
        // never its place.
        for pointer in [
            vec2(0.0, 0.0),
            vec2(50.0, 10.0),
            vec2(-58.0, -20.0),
            vec2(140.0, 60.0),
        ] {
            let ix = Interaction {
                hover: 1.0,
                proximity: 1.0,
                pointer: Some(pointer),
                ..Interaction::rest()
            };
            assert_eq!(deform(rect(), &ix, 1.0), rect(), "pointer at {pointer:?}");
        }
    }

    #[test]
    fn pressing_grows_in_place_by_the_token_amount() {
        // Pressed off-centre, pointer still inside: bigger, not shifted.
        let ix = Interaction {
            press: 1.0,
            proximity: 1.0,
            pointer: Some(vec2(40.0, -12.0)),
            ..Interaction::rest()
        };
        let body = deform(rect(), &ix, 1.0);
        assert!((body.width() - (120.0 + liquid::PRESS_GROW)).abs() < 1e-3);
        assert_eq!(body.center(), rect().center());
    }

    #[test]
    fn dragging_a_pressed_control_off_itself_leans_and_stretches_it() {
        let pressed = Interaction {
            press: 1.0,
            proximity: 1.0,
            pointer: Some(vec2(0.0, 0.0)),
            ..Interaction::rest()
        };
        let dragged = Interaction {
            pointer: Some(vec2(260.0, 0.0)),
            ..pressed
        };
        let still = deform(rect(), &pressed, 1.0);
        let body = deform(rect(), &dragged, 1.0);
        let lean = body.center() - rect().center();
        assert!(
            lean.x > 0.5 && lean.x <= liquid::LEAN_PRESS + 1e-3,
            "{lean:?}"
        );
        assert!(body.width() > still.width(), "wider along the pull");
        assert!(body.height() < still.height(), "thinner across it");
        assert!(body.width() < still.width() * (1.0 + liquid::STRETCH) + 1e-3);
    }
}
