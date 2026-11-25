//! Glass loader: a small drop of clear liquid glass that keeps changing its
//! outline and turning, while droplets bud off it, circle it and merge back
//! in — the splash's drop, at any size (features/0011; the owner asked for
//! the loader to be small and reusable, 2026-11-25).
//!
//! The outlines are the splash's: a circle, cookies, a pentagon, a rounded
//! square, a sun, a rounded triangle — the shapes of Google's Material 3
//! loading indicator, in our glass (`ui::tokens::splash::SHAPES`). Every
//! length scales with the radius, so a 10-point loader inline and a 40-point
//! one on a page are the same thing.
//!
//! It is drawn with `widgets::glass::drops`: as clear as glass gets, seen
//! by what it does to whatever is behind it. Like the spinner it keeps the
//! app drawing while it is on screen — show it only while something is
//! really happening. With motion off it is one still, round drop.
//!
//! [`beads`] and [`look`] are the parts the splash uses to draw the same
//! loader growing over the whole window at its end.

use std::f32::consts::TAU;

use eframe::egui::{
    self, Color32, Id, Mesh, Pos2, Rect, Response, Role, Sense, Vec2, Widget, WidgetInfo,
};

use crate::ui::motion::{self, Policy, Preset};
use crate::ui::tokens::{loader, splash};
use crate::widgets::glass::drops::{self, Bead, Look};

/// A glass loader. `ui.add(GlassLoader::new("Loading your library"))`, or
/// `.radius(…)` for another size. The label names it for accessibility and
/// tests; it is not drawn.
#[must_use = "a GlassLoader does nothing until it is added to a Ui"]
pub(crate) struct GlassLoader<'a> {
    label: &'a str,
    radius: f32,
}

impl<'a> GlassLoader<'a> {
    pub(crate) fn new(label: &'a str) -> Self {
        Self {
            label,
            radius: loader::RADIUS,
        }
    }

    /// The drop's radius, in points; everything else follows from it.
    pub(crate) fn radius(mut self, radius: f32) -> Self {
        self.radius = radius.max(loader::SMALLEST);
        self
    }
}

/// How far from the drop's middle the loader reaches — droplets at their
/// furthest, with their own size — for a drop of `radius`.
#[must_use]
pub(crate) fn reach(radius: f32) -> f32 {
    radius * (loader::FLING + loader::DROPLET)
}

impl Widget for GlassLoader<'_> {
    fn ui(self, ui: &mut egui::Ui) -> Response {
        let side = 2.0 * reach(self.radius);
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
        let enabled = ui.is_enabled();
        let label = self.label;
        response.widget_info(|| WidgetInfo::labeled(Role::ProgressIndicator, enabled, label));
        if ui.is_rect_visible(rect) {
            let ctx = ui.ctx().clone();
            let moving = motion::policy(&ctx) == Policy::Full;
            #[allow(
                clippy::cast_possible_truncation,
                reason = "seconds on the motion clock: only a phase"
            )]
            let time = if moving {
                motion::now(&ctx) as f32
            } else {
                0.0
            };
            let (beads, count) = beads(&ctx, response.id, rect.center(), self.radius, time, 0.0);
            let area = rect.expand(self.radius * loader::SHADOW_ROOM);
            backlight(ui.painter(), rect.center(), self.radius, 1.0);
            drops::drops(
                ui,
                area,
                beads.get(..count).unwrap_or(&beads),
                look(self.radius),
            );
            if moving {
                ctx.request_repaint();
            }
        }
        response
    }
}

/// A soft light behind the loader for its glass to bend: clear glass over a
/// dark page has nothing to show, and a small drop there read as a dark blob
/// (seen on the splash, 2026-11-25). The light is brightest under the drop
/// and gone by the furthest droplet, so the drop, its outline changes and
/// its droplets all catch it. Drawn before the glass, at `strength`
/// (`0.0..=1.0`).
pub(crate) fn backlight(painter: &egui::Painter, centre: Pos2, radius: f32, strength: f32) {
    const SPOKES: u32 = 40;
    let light = |amount: f32| Color32::WHITE.gamma_multiply((amount * strength).clamp(0.0, 1.0));
    let mut mesh = Mesh::default();
    mesh.colored_vertex(centre, light(loader::BACKLIGHT));
    let outer = reach(radius) * loader::BACKLIGHT_REACH;
    for spoke in 0..SPOKES {
        #[allow(clippy::cast_precision_loss, reason = "a few dozen spokes")]
        let angle = TAU * spoke as f32 / SPOKES as f32;
        mesh.colored_vertex(centre + Vec2::angled(angle) * outer, Color32::TRANSPARENT);
    }
    for spoke in 0..SPOKES {
        mesh.add_triangle(0, 1 + spoke, 1 + (spoke + 1) % SPOKES);
    }
    painter.add(mesh);
}

/// How the loader's glass looks for a drop of `radius`: the splash's glass,
/// every length in proportion, with a lighter shadow — a small drop's
/// shadow is most of what it is. It shows what is right behind it.
#[must_use]
pub(crate) fn look(radius: f32) -> Look {
    let k = radius / splash::DROP;
    Look {
        reach: splash::REACH * k,
        bevel: splash::BEVEL * k,
        bend: splash::BEND * k,
        dispersion: splash::DISPERSION,
        glint: splash::GLINT,
        caustic: splash::CAUSTIC,
        rim: splash::RIM,
        shadow: loader::SHADOW,
        shadow_blur: splash::SHADOW_BLUR * k,
        strength: 1.0,
        reveal: 0.0,
        zoom: 1.0,
        opacity: 1.0,
    }
}

/// The drop and its droplets, `time` seconds into the motion clock, round
/// `centre`, for a drop of `radius`. `gather` (`0.0..=1.0`) draws the
/// droplets into the drop and makes it a plain circle — how the splash ends
/// before the drop grows over the window. `id` keeps its morphing apart
/// from any other loader's.
pub(crate) fn beads(
    ctx: &egui::Context,
    id: Id,
    centre: Pos2,
    radius: f32,
    time: f32,
    gather: f32,
) -> ([Bead; drops::MAX], usize) {
    let gather = gather.clamp(0.0, 1.0);
    let mut beads = [Bead::round(centre, 0.0); drops::MAX];
    let turned = time * splash::DROP_SPEED;
    if let Some(first) = beads.first_mut() {
        *first = drop(ctx, id.with("drop"), centre, radius, turned, gather <= 0.0);
    }
    let mut count = 1;

    // Each droplet buds out, swings round and goes back in on its own
    // beat; all of them drift round the drop the other way from its turn.
    let rounded = time * splash::DROPLETS_SPEED;
    let around = -rounded * loader::ORBIT;
    for index in 0..loader::DROPLETS {
        let nth = f32::from(index);
        let share = nth / f32::from(loader::DROPLETS);
        let beat = (rounded / loader::BEAT + share) * TAU;
        // Out and back, easing at both ends; never quite all the way in,
        // so a droplet always shows as a bud on the drop.
        let out = ease(0.5 - 0.5 * beat.cos()) * (1.0 - gather);
        let distance = radius * (loader::RESTING + (loader::FLING - loader::RESTING) * out);
        let size = radius * loader::DROPLET * (0.55 + 0.45 * out) * (1.0 - gather);
        if size <= 0.2 {
            continue;
        }
        if let Some(bead) = beads.get_mut(count) {
            *bead = Bead::round(centre + Vec2::angled(around + share * TAU) * distance, size);
            count += 1;
        }
    }
    (beads, count)
}

/// Smoothstep: eases in and out.
fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The drop in the middle, of this `radius`. While `changing` it snaps from
/// one outline to the next — quickly, and past the mark and back, as liquid
/// does — and all the while it turns, steadily. Otherwise it settles into a
/// plain circle.
fn drop(
    ctx: &egui::Context,
    id: Id,
    centre: Pos2,
    radius: f32,
    turned: f32,
    changing: bool,
) -> Bead {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "floored and not below 0.0; a count of steps"
    )]
    let step = (turned.max(0.0) / splash::SHAPE_STEP).floor() as usize;
    let outline = |step: usize| &splash::SHAPES[step % splash::SHAPES.len()];
    let preset = if changing {
        Preset::Wobble
    } else {
        Preset::Smooth
    };
    // Two sets of waves, taking turns: the set this outline does not use
    // ebbs away as the other rises, so nine waves becoming five is nine
    // fading while five grow — never a jump.
    let mut waves = [(0.0, 0.0); 2];
    for (set, slot) in waves.iter_mut().enumerate() {
        let mine = step % 2 == set;
        let owner = if mine { step } else { step.saturating_sub(1) };
        let depth = motion::animate(
            ctx,
            id.with(("waves", set)),
            if changing && mine {
                outline(step).depth
            } else {
                0.0
            },
            preset,
        );
        *slot = (outline(owner).waves, depth * radius);
    }
    let shape = if changing {
        outline(step)
    } else {
        &splash::ROUND
    };
    let size = motion::animate(ctx, id.with("size"), shape.size, preset);
    let corner = motion::animate(ctx, id.with("corner"), shape.corner, preset);
    Bead {
        centre,
        half: Vec2::splat(size.max(0.0) * radius),
        corner: corner.max(0.0) * radius,
        turn: turned * splash::TURN_SPEED,
        waves,
    }
}

/// The square a loader of `radius` round `centre` is drawn in, its shadow
/// included.
#[must_use]
pub(crate) fn area(centre: Pos2, radius: f32) -> Rect {
    Rect::from_center_size(centre, Vec2::splat(2.0 * reach(radius)))
        .expand(radius * loader::SHADOW_ROOM)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::testing::Stage;

    /// The droplets come and go but never leave the loader's own square,
    /// at any size.
    #[test]
    fn the_droplets_stay_inside_the_loader() {
        let stage = Stage::new();
        for radius in [8.0_f32, 16.0, 40.0] {
            let centre = egui::pos2(100.0, 100.0);
            let room = Rect::from_center_size(centre, Vec2::splat(2.0 * reach(radius) + 0.01));
            for tenth in 0..50 {
                #[allow(clippy::cast_precision_loss, reason = "a small count")]
                let time = tenth as f32 * 0.1;
                let (beads, count) = beads(&stage.ctx, Id::unique("t"), centre, radius, time, 0.0);
                for bead in &beads[1..count] {
                    let edge = (bead.centre - centre).length() + bead.half.x;
                    assert!(edge <= reach(radius) + 0.01, "{radius} at {time}: {edge}");
                    assert!(room.contains(bead.centre));
                }
            }
        }
    }

    /// Gathered, the droplets are gone into the drop.
    #[test]
    fn gathered_there_is_only_the_drop() {
        let stage = Stage::new();
        let (_, count) = beads(
            &stage.ctx,
            Id::unique("g"),
            egui::pos2(0.0, 0.0),
            20.0,
            3.0,
            1.0,
        );
        assert_eq!(count, 1);
    }

    /// One frame of it on screen draws glass and names itself.
    #[test]
    fn it_draws_glass_and_says_what_it_is() {
        let mut stage = Stage::new();
        let response = stage.frame(vec![], |ui| {
            ui.add(GlassLoader::new("Loading").radius(12.0))
        });
        assert_ne!(stage.glass, Vec::<Rect>::new());
        assert!((response.rect.width() - 2.0 * reach(12.0)).abs() < 0.01);
    }
}
