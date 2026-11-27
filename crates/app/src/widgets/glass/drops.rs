//! Drops: several round beads of perfectly clear glass that reach for each
//! other, bridge and merge when they come close, as liquid does.
//!
//! The glass panels of the rest of the app are one rounded box each. This
//! is a second, much smaller shader for the one place that wants liquid
//! glass *joining*: the splash screen. Its shape is the smooth union of up
//! to [`MAX`] rounded boxes, each turned its own way and with waves round
//! its edge if it has any — a circle, a capsule, a rounded square and a
//! nine-sided cookie are all that one shape — so two drops near each
//! other grow a neck between them, and one pulled out of another pinches
//! off.
//!
//! It is as clear as glass gets, whatever the app's glass setting: no tint,
//! no frost, no lift, and **no outline**. Its edge is seen only by what it
//! does to the light — the band along the rim bends what is behind it
//! inward, the colours part a little there, the very edge is a shade
//! darker, there is one small glint toward the light and a brighter
//! crescent on the side away from it.
//!
//! What is seen *through* the drops can be something other than what is
//! right behind them: [`capture_under`] remembers the picture at one point
//! in the frame, and `reveal` shows that through the glass instead. The
//! splash uses it to show the app through the drop while the splash's own
//! dark is still all around it. That capture can't stand in for the
//! drops' own: it is taken earlier in the frame, before what the glass
//! should bend (the splash's grey wall, its words) is drawn.
//!
//! Cost (2026-11-26): the shader runs only over the part of the area the
//! beads, their merging and their shadow can reach ([`bounds`]), works out
//! each bead's distance once per pixel for both the shape and its
//! thickness, and finds the slope with two more looks at the shape, not
//! four — 24 bead distances for a pixel of glass instead of 56.
//!
//! Same mechanism, same scoped `unsafe`, as the parent module (ADR-0005).

use std::sync::{Arc, Mutex, OnceLock};

use eframe::egui::{self, Pos2, Rect, Vec2};
use glow::HasContext as _;

use super::{GLASS_VERT, GlassError, ensure_shared, gl};

/// The most drops one call can draw.
pub(crate) const MAX: usize = 8;

/// One bead: a rounded box whose edge may be waved. Where its middle is, in
/// points; half its width and height; its corner; how far it is turned, in
/// radians; and two sets of waves running round its edge, each a count and
/// a depth in points — a nine-sided cookie is a circle with nine shallow
/// waves. With both halves and the corner the same and no waves it is a
/// circle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Bead {
    pub(crate) centre: Pos2,
    pub(crate) half: Vec2,
    pub(crate) corner: f32,
    pub(crate) turn: f32,
    pub(crate) waves: [(f32, f32); 2],
}

impl Bead {
    /// A circle.
    pub(crate) fn round(centre: Pos2, radius: f32) -> Self {
        Self {
            centre,
            half: Vec2::splat(radius),
            corner: radius,
            turn: 0.0,
            waves: [(0.0, 0.0); 2],
        }
    }
}

/// How the drops look, in points where a length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Look {
    /// How far apart two drops start reaching for each other.
    pub(crate) reach: f32,
    /// The width of the band along the edge that bends light.
    pub(crate) bevel: f32,
    /// How far the very edge bends what is behind it.
    pub(crate) bend: f32,
    /// How far the colours part at the edge, as a part of the bend.
    pub(crate) dispersion: f32,
    /// The small bright spot toward the light, and the brighter crescent
    /// on the side away from it.
    pub(crate) glint: f32,
    pub(crate) caustic: f32,
    /// How much darker the very edge is.
    pub(crate) rim: f32,
    /// The soft shadow under the drops, and how far it spreads.
    pub(crate) shadow: f32,
    pub(crate) shadow_blur: f32,
    /// All of the above at once: `1.0` glass, `0.0` nothing there at all.
    pub(crate) strength: f32,
    /// What is seen through the drops: `0.0` what is right behind them,
    /// `1.0` the picture [`capture_under`] remembered.
    pub(crate) reveal: f32,
    /// How much what is seen through them is magnified, about the middle
    /// of the area.
    pub(crate) zoom: f32,
    pub(crate) opacity: f32,
}

const FRAG: &str = r"
#version 140
in vec2 v_uv;
out vec4 fragColor;
uniform sampler2D u_scene;
uniform sampler2D u_under;
// The whole area's size in pixels: what the beads, the zoom and the
// captures are measured in. Only the part of it the drops can reach is
// drawn, so where a pixel is comes from the window, not from v_uv.
uniform vec2 u_size;
// The area's left edge and its top edge, in window pixels (GL's, from the
// bottom).
uniform vec2 u_frame;
// Middle x, y and half width, half height.
uniform vec4 u_drops[8];
// Corner, then the cosine and sine of its turn.
uniform vec4 u_turn[8];
// Two sets of waves round its edge: a count and a depth, twice.
uniform vec4 u_waves[8];
uniform int u_count;
// reach, bevel, bend, dispersion
uniform vec4 u_a;
// glint, caustic, shadow, shadow blur
uniform vec4 u_b;
// strength, reveal, zoom, opacity
uniform vec4 u_c;
// rim
uniform vec4 u_d;

// Smooth minimum: two shapes closer than k grow into each other.
float smin(float a, float b, float k) {
    float h = max(k - abs(a - b), 0.0) / k;
    return min(a, b) - h * h * k * 0.25;
}

// How far p is from drop i: a rounded box, turned.
float one(int i, vec2 p) {
    vec2 q = p - u_drops[i].xy;
    vec2 cs = u_turn[i].yz;
    q = vec2(cs.x * q.x + cs.y * q.y, cs.x * q.y - cs.y * q.x);
    vec2 half_size = u_drops[i].zw;
    float corner = min(u_turn[i].x, min(half_size.x, half_size.y));
    vec2 e = abs(q) - half_size + corner;
    float d = length(max(e, 0.0)) + min(max(e.x, e.y), 0.0) - corner;
    // Waves push its edge out and in as they go round it.
    vec4 w = u_waves[i];
    if (w.y != 0.0 || w.w != 0.0) {
        float around = atan(q.y, q.x);
        d -= w.y * cos(w.x * around) + w.w * cos(w.z * around);
    }
    return d;
}

// The drops merged, from each one's distance.
float merged(float ds[8]) {
    float k = max(u_a.x, 0.001);
    float d = 1e9;
    for (int i = 0; i < 8; i++) {
        if (i >= u_count) break;
        d = smin(d, ds[i], k);
    }
    return d;
}

float field(vec2 p) {
    float k = max(u_a.x, 0.001);
    float d = 1e9;
    for (int i = 0; i < 8; i++) {
        if (i >= u_count) break;
        d = smin(d, one(i, p), k);
    }
    return d;
}

// How thick the glass is where each drop is ds away: half the narrow side
// of the drop that is, passing smoothly from one drop's to the next's
// where two are joined.
float thickness(float ds[8]) {
    float nearest = 1e9;
    for (int i = 0; i < 8; i++) {
        if (i >= u_count) break;
        nearest = min(nearest, ds[i]);
    }
    float sum = 0.0;
    float weights = 0.0;
    for (int i = 0; i < 8; i++) {
        if (i >= u_count) break;
        float w = exp(-(ds[i] - nearest) / 8.0);
        sum += w * min(u_drops[i].z, u_drops[i].w);
        weights += w;
    }
    return sum / max(weights, 1e-5);
}

vec2 flipped(vec2 uv) {
    // The capture is bottom-up, v_uv top-down.
    return clamp(uv, vec2(0.001), vec2(0.999)) * vec2(1.0, -1.0) + vec2(0.0, 1.0);
}

void main() {
    vec2 p = vec2(gl_FragCoord.x - u_frame.x, u_frame.y - gl_FragCoord.y);
    // Each drop's distance once; the merged field and the thickness are
    // both made from them.
    float ds[8];
    for (int i = 0; i < 8; i++) {
        if (i >= u_count) break;
        ds[i] = one(i, p);
    }
    float d = merged(ds);
    float strength = clamp(u_c.x, 0.0, 1.0);
    float opacity = clamp(u_c.w, 0.0, 1.0);

    if (d > 1.0) {
        // Outside: only the shadow, a little further below than above.
        float amount = u_b.z * strength;
        float blur = max(u_b.w, 0.001);
        if (amount <= 0.0 || d > blur * 1.5 + 2.0) discard;
        float below = field(p - vec2(0.0, blur * 0.35));
        float dark = amount * (1.0 - smoothstep(-blur * 0.4, blur, below)) * opacity;
        if (dark <= 0.003) discard;
        fragColor = vec4(0.0, 0.0, 0.0, dark);
        return;
    }

    // Which way is out, from the shape's own slope: half a pixel to the
    // right and half down from here (forward differences — two more looks
    // at the field, not four; the normal sits a quarter of a pixel over,
    // which halves the shift a whole-pixel step gave).
    vec2 g = vec2(field(p + vec2(0.5, 0.0)) - d, field(p + vec2(0.0, 0.5)) - d);
    float steep = length(g);
    vec2 n = steep > 1e-5 ? g / steep : vec2(0.0);

    // The band along the edge that bends light is no wider than the drop
    // is thick: a small drop is all edge except its very middle, and the
    // bending is gone before the middle is reached. (Without this a small
    // drop was still bending at its centre, where the way out turns
    // right round — and the centre showed as a mark.)
    float bevel = max(min(u_a.y, thickness(ds) * 0.86), 1.0);
    // 1 at the very edge, 0 once a bevel's width inside: how much the glass
    // is tilted here.
    float t = clamp(max(-d, 0.0) / bevel, 0.0, 1.0);
    float edge = (1.0 - t) * (1.0 - t);

    // The tilted edge shows what is further in — less far in a small drop,
    // which has less of an inside to show; the colours part there.
    vec2 off = -n * u_a.z * (bevel / max(u_a.y, 1.0)) * edge * strength;
    vec2 middle = u_size * 0.5;
    vec2 base = middle + (p - middle) / max(u_c.z, 0.001);
    float part = u_a.w * strength;
    // Blue is bent furthest and red least, as glass does it.
    vec2 uvR = flipped((base + off * (1.0 - part)) / u_size);
    vec2 uvG = flipped((base + off) / u_size);
    vec2 uvB = flipped((base + off * (1.0 + part)) / u_size);
    vec3 col = vec3(texture(u_scene, uvR).r, texture(u_scene, uvG).g, texture(u_scene, uvB).b);
    if (u_c.y > 0.0) {
        vec3 under = vec3(texture(u_under, uvR).r, texture(u_under, uvG).g, texture(u_under, uvB).b);
        col = mix(col, under, clamp(u_c.y, 0.0, 1.0));
    }

    // The very edge is a shade darker, as a drop's is.
    col *= 1.0 - u_d.x * strength * smoothstep(0.72, 1.0, edge);

    // One small glint toward the light (up and to the left), set a little
    // inside the edge so it is a spot and not a line along it.
    vec3 normal = normalize(vec3(n * edge * 1.6, 1.0));
    vec3 light = normalize(vec3(-0.42, -0.55, 0.72));
    // Fainter on a thin drop, where it would be a bright line from end to
    // end.
    float thin = bevel / max(u_a.y, 1.0);
    float glint = pow(max(dot(normal, light), 0.0), 90.0) * u_b.x * strength * thin * thin;

    // And the light the drop gathers: a brighter crescent on the far side.
    float away = max(dot(n, normalize(vec2(0.6, 0.8))), 0.0);
    float band = edge * (1.0 - edge) * 4.0;
    float caustic = away * away * away * band * u_b.y * strength;

    col += vec3(glint) + col * caustic * 1.4 + vec3(caustic * 0.1);

    float mask = (1.0 - smoothstep(-1.0, 1.0, d)) * opacity;
    fragColor = vec4(col * mask, mask);
}
";

/// The program and where its inputs are.
struct Program {
    handle: glow::Program,
    scene: Option<glow::UniformLocation>,
    under: Option<glow::UniformLocation>,
    size: Option<glow::UniformLocation>,
    frame: Option<glow::UniformLocation>,
    drops: Option<glow::UniformLocation>,
    turns: Option<glow::UniformLocation>,
    waves: Option<glow::UniformLocation>,
    count: Option<glow::UniformLocation>,
    a: Option<glow::UniformLocation>,
    b: Option<glow::UniformLocation>,
    c: Option<glow::UniformLocation>,
    d: Option<glow::UniformLocation>,
}

/// A capture of part of the picture, and how big it was made.
#[derive(Clone, Copy)]
struct Capture {
    texture: glow::Texture,
    width: i32,
    height: i32,
}

#[derive(Default)]
struct State {
    program: Option<Program>,
    /// What is right behind the drops.
    scene: Option<Capture>,
    /// What [`capture_under`] remembered.
    under: Option<Capture>,
    failed: bool,
}

static STATE: OnceLock<Mutex<State>> = OnceLock::new();

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE
        .get_or_init(|| Mutex::new(State::default()))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Copies the part of the picture in the current viewport into `slot`'s
/// texture, making or resizing the texture as needed, and leaves it bound.
#[allow(unsafe_code, reason = "see the parent module's `gl` justification")]
#[allow(
    clippy::cast_possible_wrap,
    reason = "GL enum constants are small, fixed values that always fit in i32"
)]
fn capture(
    gl: &glow::Context,
    slot: &mut Option<Capture>,
    vp: &egui::epaint::ViewportInPixels,
) -> Result<glow::Texture, GlassError> {
    let (width, height) = (vp.width_px.max(1), vp.height_px.max(1));
    // SAFETY: called from inside egui_glow's paint callback, with a live,
    // current GL context; the texture is owned by `STATE`.
    unsafe {
        let fresh = slot.is_none();
        let texture = match slot {
            Some(existing) => existing.texture,
            None => gl
                .create_texture()
                .map_err(|e| GlassError::Alloc(format!("texture: {e}")))?,
        };
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        if fresh {
            for (name, value) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
            }
        }
        let same = slot.is_some_and(|c| c.width == width && c.height == height);
        if same {
            gl.copy_tex_sub_image_2d(
                glow::TEXTURE_2D,
                0,
                0,
                0,
                vp.left_px,
                vp.from_bottom_px,
                width,
                height,
            );
        } else {
            // Sizes the texture and fills every texel of it in one call.
            gl.copy_tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA,
                vp.left_px,
                vp.from_bottom_px,
                width,
                height,
                0,
            );
        }
        *slot = Some(Capture {
            texture,
            width,
            height,
        });
        Ok(texture)
    }
}

/// Compiles the program the first time it is needed.
#[allow(unsafe_code, reason = "see the parent module's `gl` justification")]
fn program(gl: &glow::Context, state: &mut State) -> Option<()> {
    if state.program.is_some() {
        return Some(());
    }
    if state.failed {
        return None;
    }
    // SAFETY: called from inside egui_glow's paint callback, with a live,
    // current GL context; the program is owned by `STATE`.
    let built = unsafe {
        gl::compile_shader(gl, glow::VERTEX_SHADER, GLASS_VERT, "vertex").and_then(|vs| {
            let fs = match gl::compile_shader(gl, glow::FRAGMENT_SHADER, FRAG, "fragment") {
                Ok(fs) => fs,
                Err(err) => {
                    // Not left behind: a failure is remembered (`failed`),
                    // and nothing else would ever delete it.
                    gl.delete_shader(vs);
                    return Err(err);
                }
            };
            // Deletes both shaders, and the program if linking fails.
            let program = gl::link_program(gl, vs, fs)?;
            let at = |name: &str| gl.get_uniform_location(program, name);
            Ok(Program {
                handle: program,
                scene: at("u_scene"),
                under: at("u_under"),
                size: at("u_size"),
                frame: at("u_frame"),
                drops: at("u_drops"),
                turns: at("u_turn"),
                waves: at("u_waves"),
                count: at("u_count"),
                a: at("u_a"),
                b: at("u_b"),
                c: at("u_c"),
                d: at("u_d"),
            })
        })
    };
    match built {
        Ok(program) => {
            state.program = Some(program);
            Some(())
        }
        Err(err) => {
            state.failed = true;
            tracing::error!(%err, "glass drops: GL init failed, drawing none");
            None
        }
    }
}

/// Remembers the picture inside `rect` as it is at this point in the frame,
/// for [`drops`] to show through the glass with [`Look::reveal`]. Call it
/// before drawing whatever should *not* be seen through the drops.
pub(crate) fn capture_under(ui: &egui::Ui, rect: Rect) {
    let cb = egui_glow::CallbackFn::new(move |info, painter| {
        let mut state = state();
        if let Err(err) = capture(painter.gl(), &mut state.under, &info.viewport_in_pixels()) {
            tracing::error!(%err, "glass drops: capture failed");
        }
    });
    ui.painter().add(egui::PaintCallback {
        rect,
        callback: Arc::new(cb),
    });
}

/// The beads with their middles measured from `rect`'s own corner, in a
/// row as long as the shader's.
fn placed(rect: Rect, beads: &[Bead]) -> [Bead; MAX] {
    let mut placed = [Bead::round(Pos2::ZERO, 0.0); MAX];
    for (slot, bead) in placed.iter_mut().zip(beads) {
        *slot = Bead {
            centre: (bead.centre - rect.min).to_pos2(),
            half: bead.half.max(Vec2::ZERO),
            corner: bead.corner.max(0.0),
            ..*bead
        };
    }
    placed
}

/// The beads as the shader takes them, in pixels.
struct Packed {
    /// Each one's middle and halves.
    middles: [f32; MAX * 4],
    /// Its corner, with the cosine and sine of its turn.
    turns: [f32; MAX * 4],
    /// Its two sets of waves: a count and a depth, twice.
    waves: [f32; MAX * 4],
}

fn packed(beads: &[Bead; MAX], ppp: f32) -> Packed {
    let mut packed = Packed {
        middles: [0.0; MAX * 4],
        turns: [0.0; MAX * 4],
        waves: [0.0; MAX * 4],
    };
    let rows = packed
        .middles
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(packed.turns.as_chunks_mut::<4>().0.iter_mut())
        .zip(packed.waves.as_chunks_mut::<4>().0.iter_mut());
    for (((middle, turn), waves), bead) in rows.zip(beads) {
        middle.copy_from_slice(&[
            bead.centre.x * ppp,
            bead.centre.y * ppp,
            bead.half.x * ppp,
            bead.half.y * ppp,
        ]);
        turn.copy_from_slice(&[bead.corner * ppp, bead.turn.cos(), bead.turn.sin(), 0.0]);
        let [(first, first_depth), (second, second_depth)] = bead.waves;
        waves.copy_from_slice(&[first, first_depth * ppp, second, second_depth * ppp]);
    }
    packed
}

/// The parent's quad, made first if need be; `None` if it can't be.
fn shared_quad(gl: &glow::Context) -> Option<glow::VertexArray> {
    ensure_shared(gl).ok()?;
    super::GL_SHARED.get().and_then(|cell| {
        cell.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .ready()
            .map(|shared| shared.vao)
    })
}

/// The rows of the first `count` beads only: the shader reads no further.
fn first(all: &[f32; MAX * 4], count: usize) -> &[f32] {
    all.get(..count * 4).unwrap_or(all)
}

/// The part of `rect` the drops can draw on: each bead's reach — its
/// halves' diagonal (it may be turned), its waves at their deepest, and how
/// far the smooth merge pulls the edge out (a quarter of [`Look::reach`]) —
/// plus the edge's soft pixel, and the shadow: as far again as its blur,
/// moved down by the shader's own 0.35 of it. A few points more on top, so
/// rounding to pixels never clips an edge. The shader runs only here.
fn bounds(rect: Rect, beads: &[Bead], look: Look) -> Rect {
    const SPARE: f32 = 4.0;
    let merge = look.reach.max(0.0) / 4.0;
    let blur = look.shadow_blur.max(0.0);
    let reached = beads.iter().fold(Rect::NOTHING, |all, bead| {
        let [(_, first), (_, second)] = bead.waves;
        let own = bead.half.max(Vec2::ZERO).length() + first.abs() + second.abs() + merge;
        let body = Rect::from_center_size(bead.centre, Vec2::splat(2.0 * (own + SPARE)));
        let shadow = Rect::from_center_size(
            bead.centre + Vec2::new(0.0, blur * 0.35),
            Vec2::splat(2.0 * (own + blur + SPARE)),
        );
        all.union(body).union(shadow)
    });
    reached.intersect(rect)
}

/// Draws `beads` as glass inside `rect`. Their centres are in the same
/// points as `rect`; anything of them outside it is not drawn. At most
/// [`MAX`] are drawn.
pub(crate) fn drops(ui: &egui::Ui, rect: Rect, beads: &[Bead], look: Look) {
    let count = beads.len().min(MAX);
    if count == 0 || look.opacity <= 0.003 {
        return;
    }
    let beads = beads.get(..count).unwrap_or(beads);
    let drawn = bounds(rect, beads, look);
    if !drawn.is_positive() {
        return;
    }
    let placed = placed(rect, beads);
    let cb = egui_glow::CallbackFn::new(move |info, painter| {
        #[cfg(debug_assertions)]
        let _timed = crate::dev_perf::scope("glass");
        let gl = painter.gl();
        let Some(vao) = shared_quad(gl) else {
            return;
        };
        let mut state = state();
        if program(gl, &mut state).is_none() {
            return;
        }
        let ppp = info.pixels_per_point;
        // The callback covers only `drawn`; the beads, the zoom and the
        // captures are all measured in the whole of `rect`, as before.
        let vp = egui::epaint::ViewportInPixels::from_points(&rect, ppp, info.screen_size_px);
        let Ok(scene) = capture(gl, &mut state.scene, &vp) else {
            return;
        };
        // With nothing remembered, the scene stands in for it.
        let under = state.under.map_or(scene, |c| c.texture);
        let Some(program) = state.program.as_ref() else {
            return;
        };
        let packed = packed(&placed, ppp);
        #[allow(unsafe_code, reason = "see the parent module's `gl` justification")]
        // SAFETY: called from inside egui_glow's paint callback, with a
        // live, current GL context; every handle used is owned by `STATE`
        // or the parent's shared objects, and unbound again below.
        unsafe {
            gl.use_program(Some(program.handle));
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(under));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(scene));
            gl.uniform_1_i32(program.scene.as_ref(), 0);
            gl.uniform_1_i32(program.under.as_ref(), 1);
            #[allow(
                clippy::cast_precision_loss,
                reason = "pixel sizes, far inside f32's exact range"
            )]
            gl.uniform_2_f32(
                program.size.as_ref(),
                vp.width_px.max(1) as f32,
                vp.height_px.max(1) as f32,
            );
            #[allow(
                clippy::cast_precision_loss,
                reason = "pixel offsets, far inside f32's exact range"
            )]
            gl.uniform_2_f32(
                program.frame.as_ref(),
                vp.left_px as f32,
                (vp.from_bottom_px + vp.height_px) as f32,
            );
            // Only the beads there are; the shader reads no further.
            gl.uniform_4_f32_slice(program.drops.as_ref(), first(&packed.middles, count));
            gl.uniform_4_f32_slice(program.turns.as_ref(), first(&packed.turns, count));
            gl.uniform_4_f32_slice(program.waves.as_ref(), first(&packed.waves, count));
            gl.uniform_1_i32(program.count.as_ref(), i32::try_from(count).unwrap_or(0));
            gl.uniform_4_f32(
                program.a.as_ref(),
                look.reach * ppp,
                look.bevel * ppp,
                look.bend * ppp,
                look.dispersion,
            );
            gl.uniform_4_f32(
                program.b.as_ref(),
                look.glint,
                look.caustic,
                look.shadow,
                look.shadow_blur * ppp,
            );
            gl.uniform_4_f32(
                program.c.as_ref(),
                look.strength,
                look.reveal,
                look.zoom,
                look.opacity,
            );
            gl.uniform_4_f32(program.d.as_ref(), look.rim, 0.0, 0.0, 0.0);
            gl.bind_vertex_array(Some(vao));
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            gl.bind_vertex_array(None);
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.active_texture(glow::TEXTURE0);
            gl.use_program(None);
        }
    });
    ui.painter().add(egui::PaintCallback {
        rect: drawn,
        callback: Arc::new(cb),
    });
}

/// Gives the captures back: they are as large as the window, and the splash
/// is the only thing that uses them. Call it once the drops are gone.
pub(crate) fn release(painter: &egui::Painter, rect: Rect) {
    let cb = egui_glow::CallbackFn::new(move |_info, painter| {
        let mut state = state();
        for capture in [state.scene.take(), state.under.take()]
            .into_iter()
            .flatten()
        {
            #[allow(unsafe_code, reason = "see the parent module's `gl` justification")]
            // SAFETY: the texture was created on this context and, taken
            // out of `STATE`, is referenced nowhere else.
            unsafe {
                painter.gl().delete_texture(capture.texture);
            }
        }
    });
    painter.add(egui::PaintCallback {
        rect,
        callback: Arc::new(cb),
    });
}
