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
//! **Glass is clear unless told otherwise.** How frosted the standard glass
//! is, is one app-wide setting ([`set_glassiness`], `0.0` = clear — the
//! default, and what Apple's own controls look like — to `1.0` = frosted).
//! A component uses [`Glass::Standard`] and follows the setting; one that
//! needs a particular glass for its job (a panel of text needs frost to
//! stay readable, a lens must be clear) asks for it by name.
//!
//! **Hovering never moves anything.** Under the pointer the glass changes
//! its reflection and refraction — the rim nearest the pointer lights up,
//! the lensing deepens — and the body stays exactly where it is. Only a
//! press changes the shape.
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

/// Room kept around a glass panel so its body can grow and stretch, and its
/// shadow can fall, without the capture texture behind it being reallocated
/// every frame.
const PANEL_PAD: f32 = 12.0;

/// Which glass a surface is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Glass {
    /// The app's standard glass: as clear or as frosted as the glassiness
    /// setting says. What a component uses unless it has a reason not to.
    Standard,
    /// Frosted whatever the setting: for a surface that must not follow it.
    /// (What floats over the page with text on it is [`Self::Panel`].)
    Frosted,
    /// Clear whatever the setting: a lens, or a large surface over rich
    /// artwork with bold content on it.
    Clear,
    /// What floats over the page with text on it — a list, a popover, a
    /// dialog. It follows the setting, but starts part-way frosted: text
    /// over other text is unreadable on perfectly clear glass.
    Panel,
    /// The app's chrome: the tab bar, the search field and the search
    /// results. Mostly frosted whatever the setting, and darkened, so its
    /// words read over any page.
    Bar,
}

impl Glass {
    pub(crate) const ALL: [Self; 5] = [
        Self::Standard,
        Self::Frosted,
        Self::Clear,
        Self::Panel,
        Self::Bar,
    ];

    #[must_use]
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Frosted => "frosted",
            Self::Clear => "clear",
            Self::Panel => "panel",
            Self::Bar => "bar",
        }
    }

    fn style(self, ctx: &egui::Context) -> GlassStyle {
        // Clear means clear: no colour of the glass's own. The frosted
        // variant keeps its faint cool tint, and the standard glass takes
        // it on as the setting moves toward frosted.
        match self {
            Self::Standard => {
                let frost = glassiness(ctx);
                let mut style = glass::style_from_intensity(frost);
                style.tint.3 = glass::regular_style().tint.3 * frost;
                style
            }
            Self::Frosted => glass::regular_style(),
            Self::Clear => {
                let mut style = glass::clear_style();
                style.tint.3 = 0.0;
                style
            }
            Self::Panel => {
                let frost = liquid::PANEL_FROST + (1.0 - liquid::PANEL_FROST) * glassiness(ctx);
                glass::style_from_intensity(frost)
            }
            Self::Bar => {
                let frost = liquid::BAR_FROST + (1.0 - liquid::BAR_FROST) * glassiness(ctx);
                glass::style_from_intensity(frost)
            }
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

/// The app-wide material settings, kept in egui's memory.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
struct Settings {
    mode: Mode,
    /// `0.0` clear … `1.0` frosted.
    glassiness: f32,
}

fn settings_id() -> Id {
    Id::unique("jellyrs.ui.material")
}

fn settings(ctx: &egui::Context) -> Settings {
    ctx.data(|d| d.get_temp::<Settings>(settings_id()))
        .unwrap_or_default()
}

fn update(ctx: &egui::Context, change: impl FnOnce(&mut Settings)) {
    let mut current = settings(ctx);
    change(&mut current);
    ctx.data_mut(|d| d.insert_temp(settings_id(), current));
    ctx.request_repaint();
}

/// Chooses how glass is drawn from now on.
pub(crate) fn set_mode(ctx: &egui::Context, mode: Mode) {
    update(ctx, |s| s.mode = mode);
}

/// The mode chosen with [`set_mode`], whatever the shader managed.
#[must_use]
pub(crate) fn chosen_mode(ctx: &egui::Context) -> Mode {
    settings(ctx).mode
}

/// How glass is being drawn: the chosen mode, or flat if the shader failed
/// to initialise on this machine.
#[must_use]
pub(crate) fn mode(ctx: &egui::Context) -> Mode {
    if glass::init_failed() {
        return Mode::Flat;
    }
    settings(ctx).mode
}

/// Sets how frosted the standard glass is: `0.0` clear (the default) to
/// `1.0` frosted. In between is a blend of Apple's two glass variants —
/// this app's own in-between, not a third Apple material.
pub(crate) fn set_glassiness(ctx: &egui::Context, glassiness: f32) {
    update(ctx, |s| s.glassiness = glassiness.clamp(0.0, 1.0));
}

/// How frosted the standard glass is, `0.0..=1.0`.
#[must_use]
pub(crate) fn glassiness(ctx: &egui::Context) -> f32 {
    settings(ctx).glassiness
}

/// Where a control's body ended up after the material shaped it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Body {
    pub(crate) rect: Rect,
    pub(crate) radius: f32,
}

/// How far something held gives when the pointer pulls `offset` points away
/// from it: closely at first, then levelling off, never more than
/// [`liquid::LEAN_PRESS`]. `short` is the thing's shorter side — small
/// things give less.
#[must_use]
pub(crate) fn give(offset: f32, short: f32) -> f32 {
    let short = short.max(1.0);
    let reach = short * (0.05 * offset.abs() / short).tanh();
    reach.min(liquid::LEAN_PRESS) * offset.signum()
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
            lean = dir * give(distance, short).abs() * held;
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
    lens: Option<f32>,
    shadow: f32,
    room: Vec2,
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
            lens: None,
            shadow: 0.0,
            room: Vec2::ZERO,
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

    /// Makes this a lens rather than a pane: it magnifies what is under it
    /// by `magnify` and bends light only near its edge, so what is seen
    /// through its middle stays sharp and undistorted.
    pub(crate) fn lens(mut self, magnify: f32) -> Self {
        self.lens = Some(magnify);
        self
    }

    /// Captures and draws into an area at least `size` big, however small
    /// the surface is on this frame — for one that is changing size a lot,
    /// frame after frame (a bar opening into a panel). The capture texture
    /// is as big as that area, and giving the GPU a new one each time the
    /// surface grows a step costs far more than capturing a little extra
    /// for the length of the change. Pass the largest size it will reach,
    /// and only while it is changing.
    pub(crate) fn room(mut self, size: Vec2) -> Self {
        self.room = size;
        self
    }

    /// A soft shadow under the surface, `0.0..=1.0`.
    pub(crate) fn shadow(mut self, strength: f32) -> Self {
        self.shadow = strength;
        self
    }

    /// The glass itself for a body with corner `radius`: how wide a band
    /// along its edge bends light and how far, how bright its rim is, how
    /// much it lifts, magnifies and shadows — for this interaction.
    fn optics(self, ctx: &egui::Context, radius: f32, appear: f32, ix: &Interaction) -> GlassStyle {
        let mut style = self.glass.style(ctx);
        let press = ix.press.clamp(0.0, 1.2);

        // The band along the edge where the glass bends light: a lens's
        // is a set part of its radius; a pane's is its whole corner, up to
        // a limit, so a small control keeps a flat, clear middle.
        style.bevel_scale = match self.lens {
            Some(_) => liquid::LENS_BEVEL,
            None => (liquid::BEVEL_MAX / radius.max(1.0)).min(1.0),
        };
        let bend = if self.lens.is_some() {
            liquid::LENS_BEND
        } else {
            liquid::BEND_PER_BEVEL
        };
        let most = radius * style.bevel_scale * bend;
        // Refraction and reflection: what hovering changes.
        let lensing = appear
            * (1.0 + liquid::HOVER_REFRACTION * ix.hover + liquid::HOLD_REFRACTION * ix.hold);
        style.inner_refraction_px = style.inner_refraction_px.min(most) * lensing;
        style.outer_refraction_px = style.outer_refraction_px.min(most) * lensing;
        style.spec_intensity *=
            appear * (1.0 + liquid::HOVER_SPECULAR * ix.hover + liquid::PRESS_SPECULAR * press);
        style.bleed_amount *= appear;
        // A lens is seen by its rim and its shadow; a pane needs a faint
        // lift to be seen at all when it is clear.
        let lift = if self.lens.is_some() {
            0.0
        } else {
            liquid::REST_LIFT
        };
        style.flood = appear
            * (lift
                + liquid::HOVER_FLOOD * ix.hover
                + liquid::PRESS_FLOOD * press.min(1.0)
                + liquid::FOCUS_FLOOD * ix.focus);
        if let Some(magnify) = self.lens {
            style.magnify = 1.0 + (magnify - 1.0) * appear.min(1.0);
        }
        style.shadow = self.shadow * appear.min(1.0);
        style.shadow_blur = liquid::SHADOW_BLUR;
        style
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
        // The glass is drawn by the GPU directly, so a ui that is fading
        // (a closing dialog's row of buttons) does not fade it the way it
        // fades text and fills. It is told here — or a button's label
        // would be gone a moment before its body.
        let opacity = (self.opacity * ix.opacity() * ui.opacity()).clamp(0.0, 1.0);
        let appear = self.appear.clamp(0.0, 1.15);
        let panel = panel_for(Rect::from_center_size(
            rect.center(),
            rect.size().max(self.room),
        ));
        if opacity <= 0.003 || appear <= 0.003 || !ui.is_rect_visible(panel) {
            return body;
        }

        if mode(&ctx) == Mode::Flat {
            paint_flat(ui.painter(), body, ix, opacity * appear.min(1.0), self.tint);
            return body;
        }

        let mut style = self.optics(&ctx, radius, appear, ix);
        light(&mut style, rect, body_rect, appear, ix);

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
        if self.glass == Glass::Bar {
            // Darkened inside the rim, so the words on it read.
            ui.painter().rect_filled(
                body.rect.shrink(1.0),
                (body.radius - 1.0).max(0.0),
                Color32::from_black_alpha(to_u8(
                    255.0 * liquid::BAR_DIM * appear.min(1.0) * opacity,
                )),
            );
        }
        if self.lens.is_none() {
            // The hairline of light along the edge.
            ui.painter().rect_stroke(
                body.rect,
                body.radius,
                Stroke::new(
                    1.0,
                    Color32::WHITE.gamma_multiply(liquid::RIM_LINE * appear.min(1.0) * opacity),
                ),
                StrokeKind::Inside,
            );
        }
        body
    }
}

/// Where the light on a piece of glass is, for this interaction: the rim
/// nearest the pointer, the pool under a press, the swing of the reflection.
fn light(style: &mut GlassStyle, rect: Rect, body_rect: Rect, appear: f32, ix: &Interaction) {
    let press = ix.press.clamp(0.0, 1.2);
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
    style.glow_radius =
        short * (liquid::GLOW_RADIUS + (liquid::GLOW_RADIUS_HELD - liquid::GLOW_RADIUS) * ix.hold);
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

/// The solid part of a knob that lifts into glass while held (see
/// [`knob_lens`]): its colour at rest, fading out as it lifts. Draw this
/// first, then whatever should show through the lens, then the lens.
pub(crate) fn knob_fill(
    painter: &Painter,
    rect: Rect,
    radius: f32,
    lifted: f32,
    solid: Color32,
    ix: &Interaction,
) {
    let fill = solid.gamma_multiply((1.0 - lifted.clamp(0.0, 1.0)) * ix.opacity());
    if fill.a() > 0 {
        let radius = radius.min(rect.width().min(rect.height()) * 0.5);
        painter.rect_filled(rect, radius, fill);
    }
}

/// The glass part of a knob that is solid at rest and lifts into a clear
/// lens while it is held — a slider's thumb, a toggle's knob, a segmented
/// control's pill. This is Apple's rule for glass among content: only the
/// moving part, and only during interaction. The lens is clear whatever the
/// app's glass setting says, as Apple's is.
///
/// `rect` is the knob as its caller sized it for this frame (grown,
/// stretched); `lifted` is how far it has turned to glass, `0.0..=1.0`.
/// Whatever was drawn before this shows through the lens — sharp in the
/// middle, slightly magnified, bent at the edge — with a bright rim round
/// it and a soft shadow under it.
pub(crate) fn knob_lens(
    ui: &mut egui::Ui,
    id: Id,
    rect: Rect,
    radius: f32,
    lifted: f32,
    ix: &Interaction,
) -> Body {
    let lifted = lifted.clamp(0.0, 1.0);
    let radius = radius.min(rect.width().min(rect.height()) * 0.5);
    let mut body = Body { rect, radius };
    if lifted <= 0.01 {
        return body;
    }
    // Its caller already grew it for the press: the lens is told where the
    // pointer is, not that it is pressed a second time.
    let lens_ix = Interaction { press: 0.0, ..*ix };
    body = Liquid::new(Glass::Clear)
        .radius(radius)
        .lens(liquid::LENS_MAGNIFY)
        .shadow(liquid::LENS_SHADOW)
        .appear(lifted)
        .paint(ui, id, rect, &lens_ix);
    // The bright edge that makes a clear lens read as glass.
    ui.painter().rect_stroke(
        body.rect,
        body.radius,
        Stroke::new(
            1.0,
            Color32::WHITE.gamma_multiply(liquid::LENS_RIM * lifted * ix.opacity()),
        ),
        StrokeKind::Inside,
    );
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
        // Under the pointer the glass changes its light, never its place,
        // so a control never slides away from the pointer about to click it.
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

    #[test]
    fn something_held_gives_a_little_and_never_more_than_the_limit() {
        assert!(give(0.0, 20.0).abs() < f32::EPSILON);
        assert!(give(10.0, 20.0) > 0.3 && give(10.0, 20.0) < 1.0);
        assert!(give(-10.0, 20.0) < 0.0, "it gives the way it is pulled");
        assert!(give(5000.0, 200.0) <= liquid::LEAN_PRESS + 1e-4);
    }

    #[test]
    fn small_glass_keeps_a_flat_middle_and_never_bends_light_past_its_edge_band() {
        let ctx = egui::Context::default();
        let rest = Interaction::rest();
        // A small capsule button, a large one, a panel.
        for radius in [14.0_f32, 22.0, 40.0] {
            let style = Liquid::new(Glass::Standard).optics(&ctx, radius, 1.0, &rest);
            let band = radius * style.bevel_scale;
            assert!(
                band <= liquid::BEVEL_MAX + 1e-4,
                "radius {radius}: band {band}"
            );
            assert!(band < radius, "radius {radius}: the middle is flat");
            assert!(style.inner_refraction_px <= band * liquid::BEND_PER_BEVEL + 1e-4);
            assert!(
                style.tint.3.abs() < f32::EPSILON,
                "clear glass has no colour"
            );
            assert!(style.flood > 0.0, "but it can be seen");
        }
        // A lens: a set part of its radius, a gentler bend, magnified, shadowed,
        // and no lift of its own.
        let lens = Liquid::new(Glass::Clear)
            .lens(liquid::LENS_MAGNIFY)
            .shadow(liquid::LENS_SHADOW)
            .optics(&ctx, 12.0, 1.0, &rest);
        assert!((lens.bevel_scale - liquid::LENS_BEVEL).abs() < f32::EPSILON);
        assert!(lens.inner_refraction_px <= 12.0 * liquid::LENS_BEVEL * liquid::LENS_BEND + 1e-4);
        assert!(lens.magnify > 1.0 && lens.shadow > 0.0);
        assert!(lens.flood.abs() < f32::EPSILON);
    }

    /// A closing dialog showed its buttons empty for a moment: the fading
    /// ui had faded their labels, and their glass — drawn by the GPU — did
    /// not know. Glass in a ui that has faded out is not drawn at all.
    #[test]
    fn glass_fades_with_the_ui_it_is_in() {
        use crate::ui::components::Button;
        use crate::ui::testing::Stage;
        let mut stage = Stage::new();
        stage.frame(vec![], |ui| {
            let _ = ui.add(Button::new("Seen"));
        });
        assert_eq!(stage.glass.len(), 1);
        stage.frame(vec![], |ui| {
            ui.set_opacity(0.0);
            let _ = ui.add(Button::new("Faded out"));
        });
        assert!(
            stage.glass.is_empty(),
            "no glass left behind its faded label"
        );
    }

    #[test]
    fn glass_is_clear_until_the_setting_says_otherwise() {
        let ctx = egui::Context::default();
        assert!(
            glassiness(&ctx).abs() < f32::EPSILON,
            "clear is the default"
        );
        let clear = Glass::Standard.style(&ctx);
        assert!(
            clear.blur_lod.abs() < f32::EPSILON,
            "clear glass does not blur"
        );
        set_glassiness(&ctx, 1.0);
        let frosted = Glass::Standard.style(&ctx);
        assert!(
            frosted.blur_lod > 1.0,
            "the setting frosts the standard glass"
        );
        // A panel is never perfectly clear, and frosts the rest of the way
        // with the setting.
        set_glassiness(&ctx, 0.0);
        let panel = Glass::Panel.style(&ctx);
        assert!(panel.blur_lod > 0.5 && panel.blur_lod < frosted.blur_lod);
        set_glassiness(&ctx, 1.0);
        assert!((Glass::Panel.style(&ctx).blur_lod - frosted.blur_lod).abs() < 1e-4);
        // The ones that ask for a particular glass keep it.
        assert!(Glass::Clear.style(&ctx).blur_lod.abs() < f32::EPSILON);
        set_glassiness(&ctx, 0.0);
        assert!(Glass::Frosted.style(&ctx).blur_lod > 1.0);
        set_glassiness(&ctx, 7.0);
        assert!((glassiness(&ctx) - 1.0).abs() < f32::EPSILON, "clamped");
    }
}
