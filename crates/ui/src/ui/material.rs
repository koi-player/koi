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
//! **Two glasses, one setting** (Apple's Regular and Clear variants). Glass
//! is only for what floats above the content; content itself sits on the
//! page with plain fills. There is one app-wide glass setting
//! ([`set_glassiness`], `0.0` = Clear — the default — to `1.0` = Tinted;
//! Settings has the slider), matched to iPadOS 26's own slider measured at
//! each step from screenshots:
//!
//! | Glass | Frost | Held at (grey, of 255) | What it is for |
//! | --- | --- | --- | --- |
//! | [`Glass::Regular`] | `0.2 + 0.8 × setting` | `125 − 45 × setting` | Bars, menus, popovers, the sidebar, the player's panels, controls. Carries words. |
//! | [`Glass::Clear`] | `0.5 × setting` | `125` | Controls over a picture or video. Symbols only. |
//!
//! "Held at" is the grey what shows through dark glass levels off at: a
//! dark picture passes, and the brighter it is the more is held back. The
//! shader does it point by point, from the blurred picture it already
//! reads, and adds no light of its own, so dark glass is never brighter
//! than what is behind it and nothing about a pane changes all at once.
//! Never mixed, never glass on glass. A lens (a slider's knob) is clear
//! and undimmed whatever the setting. With the system's transparency
//! effects off, glass is fully frosted (Reduce Transparency).
//!
//! Everything else about the glass — blur, colour adjustment, tint, bleed
//! — follows from the frost through one function
//! (`glass::style_from_intensity`); a role never sets those itself. The
//! numbers are `tokens::liquid::{REGULAR,CLEAR}_*`.
//!
//! **Hovering never moves anything.** Under the pointer the glass changes
//! its reflection and refraction — the rim nearest the pointer lights up,
//! the lensing deepens — and the body stays exactly where it is. Only a
//! press changes the shape.
//!
//! Components choose a material by role ([`Glass`]); a screen never passes a
//! glass style.

pub mod system;

use eframe::egui::{self, Color32, Id, Painter, Rect, Stroke, Vec2};

use super::motion;
use super::state::Interaction;
use super::tokens::{color, liquid};
use crate::widgets::glass::{self, GlassShape, GlassStyle};
use crate::widgets::shapes;

/// A radius larger than any control: gives a capsule.
pub const CAPSULE: f32 = f32::INFINITY;

/// Room kept around a glass panel for its body to grow and stretch into
/// under a press, and for its shadow to fall in.
const PANEL_PAD: f32 = 12.0;

/// Which glass a surface is made of (see the module doc).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glass {
    /// Apple's Regular: what floats above the content and carries words —
    /// bars, menus, popovers, the sidebar, the player's panels, controls.
    Regular,
    /// Apple's Clear: controls over video, with symbols on them, not words.
    Clear,
}

impl Glass {
    pub const ALL: [Self; 2] = [Self::Regular, Self::Clear];

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Regular => "regular",
            Self::Clear => "clear",
        }
    }

    /// How frosted this glass is at a glass `setting`, `0.0` clear to
    /// `1.0` frosted.
    #[must_use]
    pub fn frost_at(self, setting: f32) -> f32 {
        let setting = setting.clamp(0.0, 1.0);
        match self {
            Self::Regular => liquid::REGULAR_FROST.0 + liquid::REGULAR_FROST.1 * setting,
            Self::Clear => liquid::CLEAR_FROST * setting,
        }
    }

    /// The grey (of 1) what shows through this glass is held at, at a
    /// glass `setting`, and the most it may be dimmed to get there.
    #[must_use]
    pub fn held_at(self, setting: f32) -> (f32, f32) {
        let setting = setting.clamp(0.0, 1.0);
        match self {
            Self::Regular => (
                (liquid::REGULAR_GREY.0 - liquid::REGULAR_GREY.1 * setting) / 255.0,
                liquid::REGULAR_MOST_DIM,
            ),
            Self::Clear => (liquid::CLEAR_GREY / 255.0, liquid::CLEAR_MOST_DIM),
        }
    }

    /// How frosted this glass is right now, `0.0` clear to `1.0` frosted:
    /// as the setting says, or fully with the system's transparency off.
    #[must_use]
    pub fn frost(self, ctx: &egui::Context) -> f32 {
        if system::transparency() {
            self.frost_at(glassiness(ctx))
        } else {
            1.0
        }
    }

    /// In light mode, the grey (of 1) what shows through Regular glass is
    /// lifted to at least, at a glass `setting`, and the most it may be
    /// lifted to get there. Clear glass is not lifted: it stays dark under
    /// its white symbols in both modes.
    #[must_use]
    pub fn lifted_to(self, setting: f32) -> Option<(f32, f32)> {
        let setting = setting.clamp(0.0, 1.0);
        match self {
            Self::Regular => Some((
                (liquid::REGULAR_LIGHT_GREY.0 + liquid::REGULAR_LIGHT_GREY.1 * setting) / 255.0,
                liquid::REGULAR_MOST_LIFT,
            )),
            Self::Clear => None,
        }
    }

    /// The glass's look now, never clearer than `min_frost` and frosted
    /// further from there by the setting.
    fn style(self, ctx: &egui::Context, min_frost: f32) -> GlassStyle {
        let setting = glassiness(ctx);
        let mut style = glass::style_from_intensity(self.frost_from(ctx, min_frost));
        match self.lifted_to(setting) {
            Some((grey, most)) if color::appearance() == color::Appearance::Light => {
                style.held_at = grey;
                style.most_lift = most;
                // The brightness cap is for white words; under dark ones a
                // white page must show through white, not grey.
                style.max_luma = 1.0;
            }
            _ => {
                let (grey, most) = self.held_at(setting);
                style.held_at = grey;
                style.most_dim = most;
                // Dark glass only ever takes light away. A lifted black
                // point, a gain, or the frost's cool tint mixed in each
                // puts light where the picture behind has none, and a
                // panel over a dark page then glows grey. The hold is the
                // only cap: the face's own turned what it capped milky.
                style.face_white = 1.0;
                style.face_black = 0.0;
                style.max_luma = 1.0;
                style.tint.3 = 0.0;
            }
        }
        style
    }

    /// How frosted a surface of this glass is right now when it is never
    /// clearer than `min_frost` ([`floored`]).
    fn frost_from(self, ctx: &egui::Context, min_frost: f32) -> f32 {
        self.frost(ctx)
            .max(floored(min_frost, glassiness(ctx)))
            .clamp(0.0, 1.0)
    }
}

/// How glass is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mode {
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
    Id::unique("koi.ui.material")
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
pub fn set_mode(ctx: &egui::Context, mode: Mode) {
    update(ctx, |s| s.mode = mode);
}

/// The mode chosen with [`set_mode`], whatever the shader managed.
#[must_use]
pub fn chosen_mode(ctx: &egui::Context) -> Mode {
    settings(ctx).mode
}

/// How glass is being drawn: the chosen mode, or flat if the shader failed
/// to initialise on this machine or the system is using a contrast theme.
#[must_use]
pub fn mode(ctx: &egui::Context) -> Mode {
    if glass::init_failed() || system::contrast() {
        return Mode::Flat;
    }
    settings(ctx).mode
}

/// Sets the glass setting: `0.0` Clear (the default) to `1.0` Tinted,
/// Apple's slider of the same name.
pub fn set_glassiness(ctx: &egui::Context, glassiness: f32) {
    update(ctx, |s| s.glassiness = glassiness.clamp(0.0, 1.0));
}

/// The glass setting, `0.0..=1.0`.
#[must_use]
pub fn glassiness(ctx: &egui::Context) -> f32 {
    settings(ctx).glassiness
}

/// How frosted glass with a least frost of `floor` is at a glass `setting`:
/// the setting moves it from its own floor to fully frosted, as Apple's
/// Clear ↔ Tinted moves every surface from where that kind of surface
/// starts. With the floor as a plain minimum instead, the slider did
/// nothing to a thick panel until ordinary glass caught up with it.
#[must_use]
pub fn floored(floor: f32, setting: f32) -> f32 {
    let floor = floor.clamp(0.0, 1.0);
    floor + (1.0 - floor) * setting.clamp(0.0, 1.0)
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
pub fn set_dispersion(ctx: &egui::Context, dispersion: Option<f32>) {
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
pub fn dispersion_override(ctx: &egui::Context) -> Option<f32> {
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
pub fn set_corner_smoothing(ctx: &egui::Context, smoothing: Option<f32>) {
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
pub fn corner_smoothing_override(ctx: &egui::Context) -> Option<f32> {
    settings(ctx).corners
}

/// How much the corners of glass — and of whatever follows a piece of
/// glass's edge — are smoothed into its sides (`widgets::shapes::corner`).
#[must_use]
pub fn corner_smoothing(ctx: &egui::Context) -> f32 {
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
pub struct Body {
    pub rect: Rect,
    pub radius: f32,
}

/// How far something held gives when the pointer pulls `offset` points away
/// from it: closely at first, then levelling off, never more than
/// [`liquid::LEAN_PRESS`]. `short` is the thing's shorter side — small
/// things give less.
#[must_use]
pub fn give(offset: f32, short: f32) -> f32 {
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
pub fn deform(rect: Rect, ix: &Interaction, elasticity: f32) -> Rect {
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
pub struct Liquid {
    glass: Glass,
    radius: f32,
    appear: f32,
    opacity: f32,
    tint: Option<Color32>,
    lens: Option<f32>,
    shadow: f32,
    rim: Option<f32>,
    dim: f32,
    min_frost: f32,
}

impl Liquid {
    /// A capsule of `glass`, fully materialised.
    pub fn new(glass: Glass) -> Self {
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
            min_frost: 0.0,
        }
    }

    /// Frosts the glass at least this much (`0.0..=1.0`) at the clear end
    /// of the glass setting, and more as the setting rises ([`floored`]):
    /// for a panel over content whose words must read, such as a dialog
    /// over a busy page.
    pub fn min_frost(mut self, frost: f32) -> Self {
        self.min_frost = frost;
        self
    }

    /// Darkens what is seen through the glass by at least this much (`0.0`
    /// = no more than the glass's own adaptive dim). The light on the glass
    /// is not darkened. For a surface whose own content needs a darker
    /// ground than the glass holds (the player's episode list over a
    /// film); not for making words read, which the adaptive dim does.
    pub fn dim(mut self, amount: f32) -> Self {
        self.dim = amount;
        self
    }

    /// Corner radius in points ([`CAPSULE`] for a capsule).
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    /// How materialised the glass is: `0.0` not there, `1.0` fully. Apple
    /// describes glass appearing by its lensing coming up, not by fading —
    /// this scales the lensing, the rim and the light. Pass a
    /// `motion::presence(..).progress`.
    pub fn appear(mut self, amount: f32) -> Self {
        self.appear = amount;
        self
    }

    /// Opacity over what is behind — for cross-fades (a
    /// `motion::presence(..).opacity`).
    pub fn opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity;
        self
    }

    /// Colours the glass — for a primary action or a status only (Apple:
    /// tint the background, not the label, and not several controls).
    pub fn tint(mut self, tint: Color32) -> Self {
        self.tint = Some(tint);
        self
    }

    /// Makes this a lens rather than a pane: it magnifies what is under it
    /// by `magnify` and bends light only near its edge, so what is seen
    /// through its middle stays sharp and undistorted.
    pub fn lens(mut self, magnify: f32) -> Self {
        self.lens = Some(magnify);
        self
    }

    /// How bright the hairline of light along the edge is, in place of the
    /// material's own ([`liquid::RIM_LINE`] for a pane, none for a lens).
    pub fn rim(mut self, strength: f32) -> Self {
        self.rim = Some(strength);
        self
    }

    /// A soft shadow under the surface, `0.0..=1.0`.
    pub fn shadow(mut self, strength: f32) -> Self {
        self.shadow = strength;
        self
    }

    /// The glass itself for a body with corner `radius`: how wide a band
    /// along its edge bends light and how far, how bright its rim is, how
    /// much it lifts, magnifies and shadows — for this interaction.
    fn optics(self, ctx: &egui::Context, radius: f32, appear: f32, ix: &Interaction) -> GlassStyle {
        let mut style = if self.lens.is_some() {
            glass::style_from_intensity(0.0)
        } else {
            self.glass.style(ctx, self.min_frost)
        };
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
        // lift to be seen at all when it is clear. A frosted one is seen
        // by its blur, and the lift would only be light added to a dark
        // page, so it goes as the frost comes.
        let lift = if self.lens.is_some() {
            0.0
        } else {
            liquid::REST_LIFT * (1.0 - self.glass.frost_from(ctx, self.min_frost))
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
        // The adaptive dim comes up with the glass. A lens is seen through,
        // undimmed: it is clear whatever the setting.
        style.dim = self.dim.clamp(0.0, 1.0) * appear.min(1.0);
        if self.lens.is_some() {
            style.most_dim = 0.0;
            style.most_lift = 0.0;
        } else {
            style.most_dim *= appear.min(1.0);
            style.most_lift *= appear.min(1.0);
        }
        style
    }

    /// Draws the surface for the control `id` occupying `rect`, answering
    /// `ix`, and returns where its body is. (`id` is unused: all glass
    /// shares one picture of the frame.)
    pub fn paint(self, ui: &mut egui::Ui, _id: Id, rect: Rect, ix: &Interaction) -> Body {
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
        color::flat_fill(lift)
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
        Stroke::new(1.0, color::flat_rim().gamma_multiply(opacity)),
        Edge::Inside,
    );
}

/// Which side of a body's edge a line along it is drawn on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Inside,
    Outside,
}

/// Draws a line along a body's edge — its own edge, corners and all, as
/// the glass has them. Whatever outlines a piece of glass (the focus ring,
/// an error's red line, the flat stand-in's rim) is drawn with this, so it
/// sits on the glass's edge at the corners too.
pub fn edge_line(painter: &Painter, body: Body, stroke: Stroke, side: Edge) {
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
pub fn solid(ui: &egui::Ui, rect: Rect, radius: f32, fill: Color32, ix: &Interaction) -> Body {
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
pub fn knob_fill(
    painter: &Painter,
    rect: Rect,
    radius: f32,
    lifted: f32,
    solid: Color32,
    ix: &Interaction,
) {
    let shown = (1.0 - lifted.clamp(0.0, 1.0)) * ix.opacity();
    let fill = solid.gamma_multiply(shown);
    if fill.a() > 0 {
        let radius = radius.min(rect.width().min(rect.height()) * 0.5);
        // In light mode a white knob sits on white: a small shadow under it
        // keeps it seen, as Apple's light knobs have. Only under a solid
        // one: through a translucent fill it would show as grey.
        if color::appearance() == color::Appearance::Light && solid.a() == 255 {
            let shadow = egui::epaint::Shadow {
                offset: [0, 1],
                blur: 4,
                spread: 0,
                color: Color32::from_black_alpha(to_u8(60.0 * shown)),
            };
            painter.add(shadow.as_shape(rect, radius));
        }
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
pub fn knob_lens(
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
pub fn focus_ring(painter: &Painter, body: Body, focus: f32) {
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
pub fn to_u8(value: f32) -> u8 {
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
    fn a_floor_is_where_the_setting_starts_from() {
        assert!((floored(0.75, 0.0) - 0.75).abs() < 1e-6);
        assert!((floored(0.75, 0.5) - 0.875).abs() < 1e-6);
        assert!((floored(0.75, 1.0) - 1.0).abs() < 1e-6);
        // A floor never makes glass clearer than its own kind would be.
        for s in [0.0, 0.3, 0.7, 1.0] {
            assert!(floored(0.75, s) >= Glass::Regular.frost_at(s));
        }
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

    /// The glass setting as iPadOS 26 measured it: Regular
    /// is part-frosted at Clear and frosted at Tinted, held at grey 125
    /// then 80; Clear glass frosts half way and stays at 125. Nothing about
    /// a surface's glass is set anywhere but from that.
    #[test]
    fn the_setting_moves_both_glasses_as_ipados_does() {
        let near = |a: f32, b: f32| (a - b).abs() < 1e-5;
        assert!(near(Glass::Regular.frost_at(0.0), 0.2));
        assert!(near(Glass::Regular.frost_at(1.0), 1.0));
        assert!(near(Glass::Clear.frost_at(0.0), 0.0));
        assert!(near(Glass::Clear.frost_at(1.0), 0.5));
        assert!(near(Glass::Regular.held_at(0.0).0 * 255.0, 125.0));
        assert!(near(Glass::Regular.held_at(1.0).0 * 255.0, 80.0));
        assert!(near(Glass::Clear.held_at(1.0).0 * 255.0, 125.0));
        // What carries words is never clearer than what carries symbols.
        for setting in [0.0, 0.5, 1.0] {
            assert!(Glass::Regular.frost_at(setting) > Glass::Clear.frost_at(setting));
        }
        let ctx = egui::Context::default();
        set_glassiness(&ctx, 0.5);
        let style = Glass::Regular.style(&ctx, 0.0);
        let same = glass::style_from_intensity(Glass::Regular.frost_at(0.5));
        assert!(near(style.blur_lod, same.blur_lod));
        assert!(near(style.lets_through, same.lets_through));
    }

    /// Dark glass adds no light of its own to what is behind it: over a
    /// black page it stays black.
    #[test]
    fn dark_glass_only_takes_light_away() {
        let ctx = egui::Context::default();
        for glass in Glass::ALL {
            for setting in [0.0, 0.5, 1.0] {
                set_glassiness(&ctx, setting);
                let style = glass.style(&ctx, 0.75);
                assert!(style.most_dim > 0.0, "{glass:?} is held");
                assert!(style.face_black <= 0.0 && style.face_white <= 1.0);
                assert!(style.tint.3 <= 0.0 && style.lets_through <= 1.0);
            }
        }
    }

    /// The rule for anyone adding a component: glass is
    /// drawn by the material, by role. Nothing else calls the shader or
    /// makes up a glass style.
    #[test]
    fn only_the_material_draws_glass() {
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
            // The shader itself is the `koi-glass` crate, outside this tree.
            if name != "ui/material.rs" {
                for shader_only in ["glass_panel(", "GlassStyle", "style_from_intensity("] {
                    assert!(
                        !text.contains(shader_only),
                        "{name} uses `{shader_only}`: draw glass with `ui::material::Liquid`"
                    );
                }
            }
        }
    }

    #[test]
    fn the_setting_starts_at_clear_and_is_kept_in_range() {
        let ctx = egui::Context::default();
        assert!(
            glassiness(&ctx).abs() < f32::EPSILON,
            "Clear is the default"
        );
        assert!(Glass::Clear.style(&ctx, 0.0).blur_lod.abs() < f32::EPSILON);
        set_glassiness(&ctx, 7.0);
        assert!((glassiness(&ctx) - 1.0).abs() < f32::EPSILON, "clamped");
    }
}
