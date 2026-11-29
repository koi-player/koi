//! Continuous ("squircle"/superellipse) corner rendering.
//!
//! egui's built-in rounding (`egui::CornerRadius`) draws true circular-arc
//! corners only — there's no "continuous" mode in `epaint`'s tessellator.
//! Apple's own continuous corners (`SwiftUI.RoundedCornerStyle::continuous`,
//! used throughout macOS/iOS "for a smoother appearance" per Apple's own
//! docs) blend the straight edge into the arc with curvature that changes
//! smoothly instead of jumping instantly at the tangent point — visible
//! mainly on large, prominent shapes (card art, a hero backdrop), not small
//! chips/buttons where the difference is imperceptible. See
//! `.claude/skills/liquid-glass-ui/references/spacing-layout.md` §5 for the
//! full math/sourcing — the exact exponent Apple's own implementation uses
//! is unpublished; this follows the commonly-reconstructed 4–5 range.

use eframe::egui::epaint::{Mesh, Vertex};
use eframe::egui::{self, Color32, Painter, Pos2, Rect, Shape, Stroke, TextureId, pos2};

/// Superellipse exponent — unpublished by Apple; third-party reconstructions
/// (Figma's "corner smoothing," various squircle writeups) converge in the
/// 4–5 range. 4.5 is a deliberate middle ground, not a citation.
const EXPONENT: f32 = 4.5;
/// Points sampled per corner — enough to read as smooth at typical card sizes
/// without materially increasing tessellation cost.
const POINTS_PER_CORNER: usize = 10;

/// The outline of a rectangle with continuous (superellipse) corners of
/// `radius`, traced clockwise in screen space (y increases downward) — feed
/// directly to `Shape::convex_polygon`/`Shape::closed_line`. `radius` is
/// clamped to at most half the shorter side, same as a normal rounded rect;
/// below ~0.5px it degenerates to a plain rectangle (no point in curving
/// nothing).
fn continuous_rect_points(rect: Rect, radius: f32) -> Vec<Pos2> {
    let r = radius.max(0.0).min(rect.width().min(rect.height()) / 2.0);
    corner_rect_points(rect, r, EXPONENT)
}

/// A continuous corner as glass has it (features/0016): where it starts
/// along the edge, and how it curves.
///
/// A plain rounded corner is a straight edge that turns into a circle all
/// at once. A continuous one starts turning earlier and more gently: its
/// curve takes up `1 + smoothing` times the radius of each edge, and is a
/// superellipse whose power is chosen so that it passes through the same
/// point on the diagonal as the circle would — the corner is as round as
/// its radius says, only softer where it meets the edges. `smoothing` of
/// `0.6` is close to Apple's own corners (Figma's measurement of them).
///
/// There is only so much edge: on a shape whose shorter half-side is
/// `least_half` the curve never takes more than that. So a capsule, whose
/// radius already is its half-height, stays the circle it is, and a bar
/// growing into a panel goes from one to the other without a jump.
///
/// Returns the curve's extent along each edge, and its power (`2.0` is a
/// circle).
#[must_use]
pub fn corner(radius: f32, smoothing: f32, least_half: f32) -> (f32, f32) {
    let radius = radius.max(0.0).min(least_half.max(0.0));
    if radius < 0.5 || smoothing <= 0.0 {
        return (radius, 2.0);
    }
    let extent = (radius * (1.0 + smoothing.min(1.0))).min(least_half);
    if extent <= radius * 1.001 {
        return (radius, 2.0);
    }
    // The circle's point on the diagonal is `radius * (1 - 1/sqrt 2)` in
    // from each edge; the superellipse's is `extent * (1 - 2^(-1/power))`.
    let inset = (1.0 - std::f32::consts::FRAC_1_SQRT_2) * radius / extent;
    let power = -std::f32::consts::LN_2 / (1.0 - inset).ln();
    (extent, power)
}

/// The outline of `rect` with corners of `radius`, smoothed as [`corner`]
/// says — the shape the glass shader draws, for what has to follow a
/// piece of glass's edge exactly.
fn smooth_rect_points(rect: Rect, radius: f32, smoothing: f32) -> Vec<Pos2> {
    let least_half = rect.width().min(rect.height()) / 2.0;
    let (extent, power) = corner(radius, smoothing, least_half);
    corner_rect_points(rect, extent, power)
}

/// Fills `rect` with corners as glass has them.
pub fn fill_smooth_rect(painter: &Painter, rect: Rect, radius: f32, smoothing: f32, fill: Color32) {
    let pts = smooth_rect_points(rect, radius, smoothing);
    painter.add(Shape::convex_polygon(pts, fill, Stroke::NONE));
}

/// Draws a line along the edge of `rect`, with corners as glass has them.
/// The line is centred on the edge.
pub fn stroke_smooth_rect(
    painter: &Painter,
    rect: Rect,
    radius: f32,
    smoothing: f32,
    stroke: Stroke,
) {
    let pts = smooth_rect_points(rect, radius, smoothing);
    painter.add(Shape::closed_line(pts, stroke));
}

/// The outline of `rect` with corners that take up `r` of each edge and
/// curve as a superellipse of power `exponent`.
fn corner_rect_points(rect: Rect, r: f32, exponent: f32) -> Vec<Pos2> {
    if r < 0.5 {
        return vec![
            rect.left_top(),
            rect.right_top(),
            rect.right_bottom(),
            rect.left_bottom(),
        ];
    }

    let base = |t: f32| -> (f32, f32) {
        let e = 2.0 / exponent;
        (t.cos().abs().powf(e) * r, t.sin().abs().powf(e) * r)
    };
    #[allow(
        clippy::cast_precision_loss,
        reason = "POINTS_PER_CORNER is a fixed tiny constant (10)"
    )]
    let step = std::f32::consts::FRAC_PI_2 / POINTS_PER_CORNER as f32;
    let sweep = |center: Pos2, map: fn(f32, f32) -> (f32, f32)| -> Vec<Pos2> {
        (0..=POINTS_PER_CORNER)
            .map(|i| {
                #[allow(
                    clippy::cast_precision_loss,
                    reason = "i is at most POINTS_PER_CORNER (10)"
                )]
                let (bx, by) = base(i as f32 * step);
                let (dx, dy) = map(bx, by);
                pos2(center.x + dx, center.y + dy)
            })
            .collect()
    };

    let mut pts = Vec::with_capacity(POINTS_PER_CORNER * 4 + 4);
    // Top-right: sweeps from the top edge's tangent point to the right edge's.
    pts.extend(sweep(pos2(rect.right() - r, rect.top() + r), |bx, by| {
        (by, -bx)
    }));
    // Bottom-right: right edge's tangent point to the bottom edge's.
    pts.extend(sweep(
        pos2(rect.right() - r, rect.bottom() - r),
        |bx, by| (bx, by),
    ));
    // Bottom-left: bottom edge's tangent point to the left edge's.
    pts.extend(sweep(pos2(rect.left() + r, rect.bottom() - r), |bx, by| {
        (-by, bx)
    }));
    // Top-left: left edge's tangent point to the top edge's.
    pts.extend(sweep(pos2(rect.left() + r, rect.top() + r), |bx, by| {
        (-bx, -by)
    }));
    pts
}

/// Paint a filled rect with continuous corners (no stroke). The cheap,
/// common case — most card art is a filled shape, not an outlined one.
pub fn fill_continuous_rect(painter: &Painter, rect: Rect, radius: f32, fill: Color32) {
    let pts = continuous_rect_points(rect, radius);
    painter.add(Shape::convex_polygon(pts, fill, Stroke::NONE));
}

/// A vertical color fade filled into a continuous-corner rect — unlike
/// stacking plain rects/[`fill_smooth_vertical_fade`] over a card's bottom
/// portion (which always has square corners, breaking the card's rounded
/// silhouette right where the fade covers it), this mesh's own boundary
/// *is* `rect`'s exact rounded shape, with each boundary vertex colored by
/// its own Y position — so the fade is naturally clipped to (and follows)
/// the rounded corners, top and bottom, with no separate clip path needed.
///
/// `fade_top`/`fade_bottom` (absolute Y, independent of `rect`'s own edges)
/// are where the interpolation itself runs: above `fade_top` is flat
/// `top_color`, below `fade_bottom` is flat `bottom_color`, so a fade can
/// start partway down `rect` while the mesh shape — and so the corner
/// rounding — still matches `rect` exactly at both ends.
pub fn fill_continuous_rect_vertical_fade(
    painter: &Painter,
    rect: Rect,
    radius: f32,
    top_color: Color32,
    bottom_color: Color32,
    fade_top: f32,
    fade_bottom: f32,
) {
    let pts = continuous_rect_points(rect, radius);
    if pts.len() < 3 {
        return;
    }
    let mut mesh = Mesh::default();
    let span = (fade_bottom - fade_top).max(1.0);
    for p in &pts {
        let frac = ((p.y - fade_top) / span).clamp(0.0, 1.0);
        mesh.colored_vertex(*p, lerp_color(top_color, bottom_color, frac));
    }
    #[allow(
        clippy::cast_possible_truncation,
        reason = "pts.len() is at most POINTS_PER_CORNER * 4 + 4 (44), never near u32::MAX"
    )]
    let point_count = pts.len() as u32;
    for i in 1..point_count - 1 {
        mesh.indices.extend_from_slice(&[0, i, i + 1]);
    }
    painter.add(Shape::mesh(mesh));
}

/// Paint `texture` clipped to a continuous-corner rect — a textured
/// counterpart to [`fill_continuous_rect`] for actual poster/backdrop art
/// (not just the no-art placeholder fill). Built as a fan-triangulated mesh
/// (the outline is convex, so this is always valid) with UVs mapped linearly
/// across `rect`, since `egui::Image`'s own `corner_radius` only supports
/// circular rounding.
pub fn paint_continuous_texture(painter: &Painter, rect: Rect, radius: f32, texture: TextureId) {
    paint_continuous_texture_tinted(painter, rect, radius, texture, Color32::WHITE);
}

/// Like [`paint_continuous_texture`], but with a vertex-color tint — pass
/// `Color32::from_white_alpha(alpha)` to fade a texture in/out (the texture
/// sample is multiplied by this color), e.g. for crossfading one piece of
/// art over another at the same rect.
pub fn paint_continuous_texture_tinted(
    painter: &Painter,
    rect: Rect,
    radius: f32,
    texture: TextureId,
    tint: Color32,
) {
    paint_continuous_texture_uv(
        painter,
        rect,
        radius,
        texture,
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        tint,
    );
}

/// Like [`paint_continuous_texture_cover`], with the same tint behavior as
/// [`paint_continuous_texture_tinted`].
pub fn paint_continuous_texture_cover_tinted(
    painter: &Painter,
    rect: Rect,
    radius: f32,
    texture: TextureId,
    texture_aspect: f32,
    tint: Color32,
) {
    let target_aspect = rect.width() / rect.height().max(1.0);
    let uv_rect = if texture_aspect > target_aspect {
        let uv_w = target_aspect / texture_aspect;
        let u0 = (1.0 - uv_w) * 0.5;
        Rect::from_min_max(pos2(u0, 0.0), pos2(u0 + uv_w, 1.0))
    } else {
        let uv_h = texture_aspect / target_aspect.max(1e-4);
        let v0 = (1.0 - uv_h) * 0.5;
        Rect::from_min_max(pos2(0.0, v0), pos2(1.0, v0 + uv_h))
    };
    paint_continuous_texture_uv(painter, rect, radius, texture, uv_rect, tint);
}

fn paint_continuous_texture_uv(
    painter: &Painter,
    rect: Rect,
    radius: f32,
    texture: TextureId,
    uv_rect: Rect,
    tint: Color32,
) {
    let pts = continuous_rect_points(rect, radius);
    if pts.len() < 3 {
        return;
    }
    let uv_of = |p: Pos2| {
        let tx = ((p.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
        let ty = ((p.y - rect.top()) / rect.height()).clamp(0.0, 1.0);
        pos2(
            uv_rect.left() + tx * uv_rect.width(),
            uv_rect.top() + ty * uv_rect.height(),
        )
    };
    let mut mesh = Mesh::with_texture(texture);
    for p in &pts {
        mesh.vertices.push(Vertex {
            pos: *p,
            uv: uv_of(*p),
            color: tint,
        });
    }
    #[allow(
        clippy::cast_possible_truncation,
        reason = "pts.len() is at most POINTS_PER_CORNER * 4 + 4 (44), never near u32::MAX"
    )]
    let point_count = pts.len() as u32;
    for i in 1..point_count - 1 {
        mesh.indices.extend_from_slice(&[0, i, i + 1]);
    }
    painter.add(Shape::mesh(mesh));
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "lerping between two u8 channel values always stays in 0.0..=255.0"
)]
fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp_u8 = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgba_premultiplied(
        lerp_u8(a.r(), b.r()),
        lerp_u8(a.g(), b.g()),
        lerp_u8(a.b(), b.b()),
        lerp_u8(a.a(), b.a()),
    )
}

/// The middle square of a picture `size` big, as texture coordinates — so
/// a picture that isn't square fills a circle without being squeezed.
#[must_use]
pub fn middle_square(size: egui::Vec2) -> egui::Rect {
    if size.x <= 0.0 || size.y <= 0.0 {
        return egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
    }
    let shorter = size.x.min(size.y);
    egui::Rect::from_center_size(
        egui::pos2(0.5, 0.5),
        egui::Vec2::new(shorter / size.x, shorter / size.y),
    )
}

#[cfg(test)]
mod corner_tests {
    use super::corner;

    /// A continuous corner is as round as its radius says — it passes
    /// through the circle's own point on the diagonal — and starts earlier
    /// along the edge. With no edge to start on (a capsule) it is the
    /// circle, so a bar growing into a panel changes shape without a jump.
    #[test]
    fn a_continuous_corner_is_as_round_as_a_circle_and_starts_earlier() {
        let (extent, power) = corner(20.0, 0.6, 200.0);
        assert!((extent - 32.0).abs() < 1e-4);
        let on_diagonal = extent * (1.0 - 0.5_f32.powf(1.0 / power));
        let circle = 20.0 * (1.0 - std::f32::consts::FRAC_1_SQRT_2);
        assert!(
            (on_diagonal - circle).abs() < 1e-3,
            "{on_diagonal} vs {circle}"
        );

        // A capsule, and no smoothing at all: a plain circle.
        assert_eq!(corner(18.0, 0.6, 18.0), (18.0, 2.0));
        assert_eq!(corner(20.0, 0.0, 200.0), (20.0, 2.0));
        // In between, it takes what edge there is.
        let (extent, power) = corner(18.0, 0.6, 22.0);
        assert!((extent - 22.0).abs() < 1e-4 && power > 2.0 && power < 3.0);
    }
}
