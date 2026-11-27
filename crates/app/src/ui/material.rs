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
//! **One rule for how frosted anything is.** There is one app-wide glass
//! setting ([`set_glassiness`], `0.0` = clear — the default — to `1.0` =
//! frosted; the Settings page has the slider), and every surface has a
//! **floor**: the least frost it ever has. The setting moves each surface
//! between its floor and fully frosted:
//!
//! ```text
//! frost = floor + (1 − floor) × setting
//! ```
//!
//! | Role | Floor | What it is for |
//! | --- | --- | --- |
//! | [`Glass::Standard`] | `0.0` | A control. Seen by its edge and its light, so it can be perfectly clear. |
//! | [`Glass::Panel`] | `0.8` | What floats with words on it: a list, a popover, a dialog, a sidebar. |
//! | [`Glass::Bar`] | `0.8` | The app's chrome, and anything whose words must read over artwork. Also darkened. |
//! | [`Glass::Frosted`] | — | Always fully frosted. |
//! | [`Glass::Clear`] | — | Always clear: a lens. |
//!
//! This is how Apple's own glass behaves under its Clear/Tinted setting:
//! the setting is one dial, but a bar or a menu never becomes as clear as
//! a small control, because each kind of surface keeps what it needs to
//! stay legible. Everything else about the glass — blur, colour
//! adjustment, tint, bleed — follows from the frost through one function
//! (`glass::style_from_intensity`); a role never sets those itself. The
//! floors are `tokens::liquid::{CONTROL,PANEL,BAR}_FROST`.
//!
//! **Hovering never moves anything.** Under the pointer the glass changes
//! its reflection and refraction — the rim nearest the pointer lights up,
//! the lensing deepens — and the body stays exactly where it is. Only a
//! press changes the shape.
//!
//! Components choose a material by role ([`Glass`]); a screen never passes a
//! glass style (ADR-0009).

pub(crate) mod system;

use eframe::egui::{self, Color32, Id, Painter, Rect, Stroke, Vec2};

use super::motion;
use super::state::Interaction;
use super::tokens::{color, liquid};
use crate::widgets::glass::{self, GlassShape, GlassStyle};
use crate::widgets::shapes;

/// A radius larger than any control: gives a capsule.
pub(crate) const CAPSULE: f32 = f32::INFINITY;

/// Room kept around a glass panel for its body to grow and stretch into
/// under a press, and for its shadow to fall in.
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

    /// The least frost this glass ever has, however clear the app's glass
    /// setting — `None` for the two that do not follow the setting at all.
    ///
    /// This is the one rule for how frosted anything is (see the module
    /// doc): the setting moves every surface between its own floor and
    /// fully frosted. A control's floor is clear; what carries words over
    /// other things has a floor high enough to keep them readable.
    #[must_use]
    pub(crate) fn least_frost(self) -> Option<f32> {
        match self {
            Self::Standard => Some(liquid::CONTROL_FROST),
            Self::Panel => Some(liquid::PANEL_FROST),
            Self::Bar => Some(liquid::BAR_FROST),
            Self::Frosted | Self::Clear => None,
        }
    }

    /// How frosted this glass is right now, `0.0` clear to `1.0` frosted.
    #[must_use]
    pub(crate) fn frost(self, ctx: &egui::Context) -> f32 {
        match (self, self.least_frost()) {
            (Self::Clear, _) => 0.0,
            (_, Some(floor)) => floor + (1.0 - floor) * frost(ctx),
            (_, None) => 1.0,
        }
    }

    fn style(self, ctx: &egui::Context) -> GlassStyle {
        glass::style_from_intensity(self.frost(ctx))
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
    /// How far colours part at the edge of glass, in place of
    /// [`liquid::DISPERSION`] — a dev override, for setting it by eye.
    dispersion: Option<f32>,
    /// How much corners are smoothed, in place of
    /// [`liquid::CORNER_SMOOTHING`] — a dev override, for comparing.
    corners: Option<f32>,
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
/// to initialise on this machine or the system is using a contrast theme.
#[must_use]
pub(crate) fn mode(ctx: &egui::Context) -> Mode {
    if glass::init_failed() || system::contrast() {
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

/// How frosted the standard glass is set to be, `0.0..=1.0`.
#[must_use]
pub(crate) fn glassiness(ctx: &egui::Context) -> f32 {
    settings(ctx).glassiness
}

/// How frosted the standard glass is drawn: as set — or fully, if the
/// system has transparency effects switched off.
fn frost(ctx: &egui::Context) -> f32 {
    if system::transparency() {
        glassiness(ctx)
    } else {
        1.0
    }
}

/// Overrides how far colours part at the edge of glass (`None`: the token
/// again). A dev control: the amount is a look, and is set by eye.
#[cfg_attr(
    not(debug_assertions),
    allow(
        dead_code,
        reason = "set from the dev menu, which a release build has not got"
    )
)]
pub(crate) fn set_dispersion(ctx: &egui::Context, dispersion: Option<f32>) {
    update(ctx, |s| {
        s.dispersion = dispersion.map(|d| d.clamp(0.0, 1.0));
    });
}

/// The override set with [`set_dispersion`], if any.
#[cfg_attr(
    not(debug_assertions),
    allow(
        dead_code,
        reason = "read by the dev menu, which a release build has not got"
    )
)]
#[must_use]
pub(crate) fn dispersion_override(ctx: &egui::Context) -> Option<f32> {
    settings(ctx).dispersion
}

/// Overrides how much corners are smoothed (`None`: the token again). A
/// dev control, for comparing continuous corners with plain ones.
#[cfg_attr(
    not(debug_assertions),
    allow(
        dead_code,
        reason = "set from the dev menu, which a release build has not got"
    )
)]
pub(crate) fn set_corner_smoothing(ctx: &egui::Context, smoothing: Option<f32>) {
    update(ctx, |s| {
        s.corners = smoothing.map(|c| c.clamp(0.0, 1.0));
    });
}

/// The override set with [`set_corner_smoothing`], if any.
#[cfg_attr(
    not(debug_assertions),
    allow(
        dead_code,
        reason = "read by the dev menu, which a release build has not got"
    )
)]
#[must_use]
pub(crate) fn corner_smoothing_override(ctx: &egui::Context) -> Option<f32> {
    settings(ctx).corners
}

/// How much the corners of glass — and of whatever follows a piece of
/// glass's edge — are smoothed into its sides (`widgets::shapes::corner`).
#[must_use]
pub(crate) fn corner_smoothing(ctx: &egui::Context) -> f32 {
    settings(ctx).corners.unwrap_or(liquid::CORNER_SMOOTHING)
}

/// How far colours part at the edge of a pane of glass — or, more, of a
/// lens.
fn dispersion(ctx: &egui::Context, lens: bool) -> f32 {
    let pane = settings(ctx).dispersion.unwrap_or(liquid::DISPERSION);
    if lens {
        (pane * liquid::LENS_DISPERSION / liquid::DISPERSION).min(1.0)
    } else {
        pane
    }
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

/// The area a glass panel draws into for a control at `rect`: the control
/// plus [`PANEL_PAD`].
fn panel_for(rect: Rect) -> Rect {
    rect.expand(PANEL_PAD)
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
    rim: Option<f32>,
    dim: f32,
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
            rim: None,
            dim: 0.0,
        }
    }

    /// Darkens what is seen through the glass by this much more (`0.0` =
    /// not at all), so that words on it read. The light on the glass is
    /// not darkened. (The app's chrome, [`Glass::Bar`], is darkened
    /// already.)
    pub(crate) fn dim(mut self, amount: f32) -> Self {
        self.dim = amount;
        self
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

    /// How bright the hairline of light along the edge is, in place of the
    /// material's own ([`liquid::RIM_LINE`] for a pane, none for a lens).
    pub(crate) fn rim(mut self, strength: f32) -> Self {
        self.rim = Some(strength);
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
        style.refraction_px = style.refraction_px.min(most) * lensing;
        style.dispersion = dispersion(ctx, self.lens.is_some());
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
        // The hairline of light along the edge: what makes clear glass
        // seen at all on a dark page.
        let rim = self.rim.unwrap_or(if self.lens.is_some() {
            0.0
        } else {
            liquid::RIM_LINE
        });
        style.rim_line = rim * appear.min(1.0);
        // The chrome is darkened, so the words on it read.
        let of_its_kind = if self.glass == Glass::Bar {
            liquid::BAR_DIM
        } else {
            0.0
        };
        style.dim = (of_its_kind + self.dim).clamp(0.0, 1.0) * appear.min(1.0);
        style
    }

    /// Draws the surface for the control `id` occupying `rect`, answering
    /// `ix`, and returns where its body is. (`id` named the control's own
    /// capture of what is behind it; glass now shares one picture of the
    /// frame, ADR-0010, and the name is not used.)
    pub(crate) fn paint(self, ui: &mut egui::Ui, _id: Id, rect: Rect, ix: &Interaction) -> Body {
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
        let panel = panel_for(rect);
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

        // The darkening of the chrome and the hairline of light along the
        // edge are the shader's too: nothing is laid over the glass.
        glass::glass_panel(
            ui,
            panel,
            GlassShape {
                half: body_rect.size() * 0.5,
                radius,
                smoothing: corner_smoothing(&ctx),
            },
            style,
        );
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
    let smoothing = corner_smoothing(painter.ctx());
    shapes::fill_smooth_rect(
        painter,
        body.rect,
        body.radius,
        smoothing,
        fill.gamma_multiply(opacity),
    );
    edge_line(
        painter,
        body,
        Stroke::new(1.0, color::FLAT_RIM.gamma_multiply(opacity)),
        Edge::Inside,
    );
}

/// Which side of a body's edge a line along it is drawn on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Edge {
    Inside,
    Outside,
}

/// Draws a line along a body's edge — its own edge, corners and all, as
/// the glass has them. Whatever outlines a piece of glass (the focus ring,
/// an error's red line, the flat stand-in's rim) is drawn with this, so it
/// sits on the glass's edge at the corners too.
pub(crate) fn edge_line(painter: &Painter, body: Body, stroke: Stroke, side: Edge) {
    if stroke.width <= 0.0 || stroke.color == Color32::TRANSPARENT {
        return;
    }
    // The line is centred on an outline half its width in or out.
    let grow = match side {
        Edge::Inside => -stroke.width * 0.5,
        Edge::Outside => stroke.width * 0.5,
    };
    shapes::stroke_smooth_rect(
        painter,
        body.rect.expand(grow),
        (body.radius + grow).max(0.0),
        corner_smoothing(painter.ctx()),
        stroke,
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
    // The bright edge is what makes a clear lens read as glass.
    body = Liquid::new(Glass::Clear)
        .radius(radius)
        .lens(liquid::LENS_MAGNIFY)
        .shadow(liquid::LENS_SHADOW)
        .rim(liquid::LENS_RIM)
        .appear(lifted)
        .paint(ui, id, rect, &lens_ix);
    body
}

/// The keyboard-focus ring: a line that follows the body's own border — the
/// same shape and corner, hugging the edge — rather than a separate box
/// floating around it.
pub(crate) fn focus_ring(painter: &Painter, body: Body, focus: f32) {
    if focus <= 0.01 {
        return;
    }
    edge_line(
        painter,
        body,
        Stroke::new(
            liquid::FOCUS_RING_WIDTH,
            color::FOCUS_RING.gamma_multiply(focus.clamp(0.0, 1.0)),
        ),
        Edge::Outside,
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
            assert!(style.refraction_px <= band * liquid::BEND_PER_BEVEL + 1e-4);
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
        assert!(lens.refraction_px <= 12.0 * liquid::LENS_BEVEL * liquid::LENS_BEND + 1e-4);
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

    /// The one rule (the module doc): the setting moves every surface
    /// between its own floor and fully frosted, and nothing about a
    /// surface's glass is set anywhere but from that.
    #[test]
    fn every_surface_goes_from_its_own_floor_to_frosted_with_the_setting() {
        let ctx = egui::Context::default();
        for glass in Glass::ALL {
            set_glassiness(&ctx, 0.0);
            let least = glass.frost(&ctx);
            set_glassiness(&ctx, 0.5);
            let half = glass.frost(&ctx);
            set_glassiness(&ctx, 1.0);
            let most = glass.frost(&ctx);
            match glass.least_frost() {
                Some(floor) => {
                    assert!(
                        (least - floor).abs() < 1e-6,
                        "{glass:?} starts at its floor"
                    );
                    assert!((most - 1.0).abs() < 1e-6, "{glass:?} ends frosted");
                    assert!(
                        (half - (floor + (1.0 - floor) * 0.5)).abs() < 1e-6,
                        "{glass:?} in between"
                    );
                }
                None => assert!(
                    (least - most).abs() < f32::EPSILON,
                    "{glass:?} does not follow the setting"
                ),
            }
            // Its glass is that amount of frost and nothing else.
            let style = glass.style(&ctx);
            let same = glass::style_from_intensity(most);
            assert!((style.blur_lod - same.blur_lod).abs() < 1e-6);
            assert!((style.tint.3 - same.tint.3).abs() < 1e-6);
        }
        // What carries words is never as clear as a control.
        assert!(Glass::Standard.least_frost() < Glass::Panel.least_frost());
        assert!(Glass::Panel.least_frost() <= Glass::Bar.least_frost());
    }

    /// The rule for anyone adding a screen (AGENTS.md §4): glass is drawn
    /// by the material, by role. Nothing else calls the shader or makes up
    /// a glass style, and a screen does not pick the two fixed glasses.
    #[test]
    fn only_the_material_draws_glass_and_screens_name_roles_that_follow_the_setting() {
        fn sources(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(dir).expect("a source directory") {
                let path = entry.expect("a directory entry").path();
                if path.is_dir() {
                    sources(&path, out);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    out.push(path);
                }
            }
        }
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        sources(&src, &mut files);
        assert!(files.len() > 50, "the app's sources were found");
        for path in files {
            let name = path
                .strip_prefix(&src)
                .expect("under src")
                .to_string_lossy()
                .replace('\\', "/");
            let text = std::fs::read_to_string(&path).expect("a readable source file");
            let the_glass_itself = name.starts_with("widgets/glass") || name == "ui/material.rs";
            if !the_glass_itself {
                for shader_only in ["glass_panel(", "GlassStyle", "style_from_intensity("] {
                    assert!(
                        !text.contains(shader_only),
                        "{name} uses `{shader_only}`: draw glass with `ui::material::Liquid`"
                    );
                }
            }
            let a_screen = !name.starts_with("ui/")
                && !name.starts_with("widgets/")
                && !name.starts_with("dev_");
            if a_screen {
                for fixed in ["Glass::Frosted", "Glass::Clear"] {
                    assert!(
                        !text.contains(fixed),
                        "{name} names `{fixed}`: a screen uses Standard, Panel or Bar, \
                         which follow the user's glass setting"
                    );
                }
            }
        }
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
