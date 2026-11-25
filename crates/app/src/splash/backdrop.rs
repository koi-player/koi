//! What is behind the splash's glass: the dark, and the lights drifting in
//! it. Clear glass can only be seen by what it bends, so this is as much a
//! part of the glass as the glass is.

use eframe::egui::{Color32, Mesh, Painter, Pos2, Rect, Vec2};

use crate::ui::tokens::splash;

/// The dark behind the splash, and the soft lights drifting in it — what
/// the glass has to bend.
pub(super) fn backdrop(painter: &Painter, screen: Rect, elapsed: f32) {
    painter.rect_filled(screen, 0.0, splash::BACKGROUND);
    let reach = screen.width().min(screen.height());
    for light in &splash::LIGHTS {
        let angle = elapsed * light.speed + light.phase;
        let centre = screen.center()
            + Vec2::new(
                angle.cos() * light.orbit.0 * reach,
                (angle * 0.8).sin() * light.orbit.1 * reach,
            );
        glow(painter, centre, light.radius * reach, light.colour, 48);
    }
    // The small ones: spread by the golden angle so they never line up,
    // each at its own distance, size and pace.
    for mote in 0..splash::MOTES {
        let n = f32::from(mote);
        let part = |salt: f32| (n * salt).fract();
        let (near, far) = splash::MOTE_REACH;
        let (small, large) = splash::MOTE_RADIUS;
        let angle = n * 2.399_963 + elapsed * splash::MOTE_SPEED * (0.6 + part(0.37));
        let away = (near + (far - near) * part(0.618_034)) * reach;
        let centre = screen.center() + Vec2::new(angle.cos() * away * 1.5, angle.sin() * away);
        let radius = (small + (large - small) * part(0.754_877)) * reach;
        glow(painter, centre, radius, splash::MOTE_COLOUR, 20);
    }
}

/// One soft light: brightest at `centre`, gone at `radius`.
fn glow(painter: &Painter, centre: Pos2, radius: f32, colour: Color32, spokes: u32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(centre, colour);
    // Two rings: a straight fade from the middle to the edge shows as a
    // cone with a point; a bend half-way out makes it a soft falloff.
    let half = colour.gamma_multiply(splash::LIGHT_HALFWAY);
    for spoke in 0..spokes {
        #[allow(clippy::cast_precision_loss, reason = "a few dozen spokes")]
        let angle = std::f32::consts::TAU * spoke as f32 / spokes as f32;
        let out = Vec2::new(angle.cos(), angle.sin()) * radius;
        mesh.colored_vertex(centre + out * 0.5, half);
        mesh.colored_vertex(centre + out, Color32::TRANSPARENT);
    }
    for spoke in 0..spokes {
        let next = (spoke + 1) % spokes;
        let (inner, outer) = (1 + 2 * spoke, 2 + 2 * spoke);
        let (next_inner, next_outer) = (1 + 2 * next, 2 + 2 * next);
        mesh.add_triangle(0, inner, next_inner);
        mesh.add_triangle(inner, outer, next_outer);
        mesh.add_triangle(inner, next_outer, next_inner);
    }
    painter.add(mesh);
}
