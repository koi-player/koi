//! Liquid Glass material (features/0003, ADR-0005, docs/15 §15.9).
//!
//! A genuinely single-window "liquid glass" panel: `egui_glow::PaintCallback`
//! gives this module direct access to eframe's raw OpenGL context mid-frame,
//! inside egui's own render pass. By the time a panel's callback runs,
//! egui has already rasterized everything drawn before it into the
//! framebuffer, so that is copied into a texture with
//! `glCopyTexSubImage2D`, blurred, and run through a shader modelled on
//! Apple's Liquid Glass material — no second OS window, no separate
//! renderer, same single swapchain as the rest of the UI.
//!
//! The picture is shared (ADR-0010): one texture the size of the window
//! (`backdrop`), copied into once for a whole group of panels that have
//! nothing drawn under them in between (`plan`), with its blur drawn level
//! by level over just that area. Sixty buttons cost a handful of copies,
//! not sixty.
//!
//! What is Apple's and what is ours (docs/17): the *structure* follows what
//! has been read out of Apple's system — a shape as a distance field, light
//! bent in a band along the edge, a colour adjustment of the face, two
//! highlights at opposite angles, a soft bleed. The *numbers* are this
//! project's, tuned by eye; no source gives Apple's. The shader's maths was
//! checked against Snell's law and reworked on 2026-11-26 (docs/17 §17.4,
//! §17.10): the edge's exact direction, colours parting at the rim, and the
//! result blended over the picture rather than mixed with a second read of
//! it. The bugs found on the way are in docs/13 (L-0005, L-0006).
//!
//! Used by the UI foundation's material (`ui::material`, features/0008).
//! Step 5 of features/0008 moves this file under `ui/material/`.
#![cfg_attr(
    not(debug_assertions),
    allow(
        dead_code,
        reason = "a release build has no dev gallery, so the parts only the UI \
                  foundation uses have no caller there yet (features/0008 §5). Dev \
                  builds check this file in full."
    )
)]

mod backdrop;
pub mod drops;
mod plan;

#[cfg_attr(
    not(test),
    allow(
        unused_imports,
        reason = "only the headless test renderer paints off screen"
    )
)]
pub use backdrop::painting_into;

use eframe::egui;
use egui::{Rect, Vec2};
use glow::HasContext as _;
use std::sync::{Arc, Mutex, OnceLock};
use thiserror::Error;

#[allow(
    unsafe_code,
    reason = "raw OpenGL via egui_glow's PaintCallback (ADR-0005): capturing \
              already-rasterized framebuffer content, generating a mip chain \
              for blur, and running this module's own shader has no safe \
              egui-painter equivalent — the same scoped exception the \
              project's `unsafe_code` policy already makes for the MPV FFI."
)]
mod gl {
    use super::GlassError;
    use glow::HasContext as _;

    pub(super) unsafe fn compile_shader(
        gl: &glow::Context,
        kind: u32,
        src: &str,
        kind_name: &'static str,
    ) -> Result<glow::Shader, GlassError> {
        // SAFETY: edition 2024 requires an explicit block even inside an
        // `unsafe fn`; the caller's contract (a live, current GL context) is
        // this function's own safety contract.
        unsafe {
            let shader = gl
                .create_shader(kind)
                .map_err(|e| GlassError::Alloc(format!("shader object: {e}")))?;
            gl.shader_source(shader, src);
            gl.compile_shader(shader);
            if gl.get_shader_compile_status(shader) {
                Ok(shader)
            } else {
                let log = gl.get_shader_info_log(shader);
                gl.delete_shader(shader);
                Err(GlassError::ShaderCompile {
                    kind: kind_name,
                    log,
                })
            }
        }
    }

    pub(super) unsafe fn link_program(
        gl: &glow::Context,
        vs: glow::Shader,
        fs: glow::Shader,
    ) -> Result<glow::Program, GlassError> {
        // SAFETY: same contract as `compile_shader` above.
        unsafe {
            let program = gl
                .create_program()
                .map_err(|e| GlassError::Alloc(format!("program object: {e}")))?;
            gl.attach_shader(program, vs);
            gl.attach_shader(program, fs);
            gl.bind_attrib_location(program, 0, "a_pos");
            gl.bind_attrib_location(program, 1, "a_uv");
            gl.link_program(program);
            gl.delete_shader(vs);
            gl.delete_shader(fs);
            if gl.get_program_link_status(program) {
                Ok(program)
            } else {
                let log = gl.get_program_info_log(program);
                gl.delete_program(program);
                Err(GlassError::ProgramLink { log })
            }
        }
    }
}

/// Errors from initializing the glass material's GL resources. Surfaced via
/// `tracing::error!` (logged once, not per-frame) rather than a panic: a
/// shader failing to compile on some driver is a real-world possibility this
/// module must degrade from, not crash the whole app over (docs/06 — no
/// `unwrap`/`expect`/`panic!` in non-test code).
#[derive(Debug, Error)]
enum GlassError {
    #[error("failed to compile glass {kind} shader: {log}")]
    ShaderCompile { kind: &'static str, log: String },
    #[error("failed to link glass shader program: {log}")]
    ProgramLink { log: String },
    #[error("failed to allocate GL object: {0}")]
    Alloc(String),
    /// Setting up failed on an earlier frame; it is not tried again.
    #[error("glass GL setup failed earlier")]
    FailedBefore,
}

/// What the glass's vertex and fragment shaders share: the parameters and
/// the functions that read the picture. The vertex shader works out the
/// adaptive dim (`adapt`) once per corner instead of once per pixel.
const GLASS_COMMON: &str = r"
uniform sampler2D u_tex;
// Every number the shader needs arrives in one array, uploaded in one call
// per panel. The layout is `shader_params` on the Rust side; the names
// below are how the rest of the shader reads it.
uniform vec4 u_p[14];
#define u_panelSize         (u_p[0].xy)
#define u_panelCenter       (u_p[0].zw)
#define u_shapeHalfSize     (u_p[1].xy)
#define u_cornerRadius      (u_p[1].z)
#define u_bevelWidth        (u_p[1].w)
#define u_refractionPx      (u_p[2].x)
#define u_rimLine           (u_p[2].y)
#define u_dim               (u_p[2].z)
#define u_dispersion        (u_p[2].w)
#define u_blurLod           (u_p[3].x)
#define u_faceWhite         (u_p[3].y)
#define u_faceBlack         (u_p[3].z)
#define u_faceSat           (u_p[3].w)
#define u_maxLuma           (u_p[4].x)
#define u_specPower         (u_p[4].y)
#define u_specIntensity     (u_p[4].z)
#define u_bleedAmount       (u_p[4].w)
#define u_lightDir          (u_p[5].xy)
#define u_ambientLod        (u_p[5].z)
#define u_clampHighlight    (u_p[5].w)
#define u_tint              (u_p[6])
// Interaction (features/0008): where the shape sits inside the panel, and
// the light a pointer adds. All zero for a panel nobody is touching.
#define u_shapeOffset       (u_p[7].xy)
#define u_pointer           (u_p[7].zw)
#define u_glow              (u_p[8].x)
#define u_glowRadius        (u_p[8].y)
#define u_flood             (u_p[8].z)
#define u_rimGlow           (u_p[8].w)
#define u_opacity           (u_p[9].x)
#define u_magnify           (u_p[9].y)
#define u_shadow            (u_p[9].z)
#define u_shadowBlur        (u_p[9].w)
// Where the panel is in the frame, and the picture of the frame: the
// viewport's left edge and its top edge in OpenGL's pixels (from the
// bottom); one over the picture's size; and the part of the picture that
// is this panel's to read (its least and greatest pixel).
#define u_frame             (u_p[10].xy)
#define u_texel             (u_p[10].zw)
#define u_region            (u_p[11])
#define u_rimWidth          (u_p[12].x)
// The corner: how much of each edge its curve takes up, and the power of
// the curve (2 is a circle). u_cornerRadius stays the corner's roundness.
#define u_cornerExtent      (u_p[12].y)
#define u_cornerPower       (u_p[12].z)
// The adaptive dim (features/0032): the grey what shows through is held
// at, and the most it may be dimmed to get there (0: not adaptive).
#define u_heldAt            (u_p[13].x)
#define u_mostDim           (u_p[13].y)
// Light mode's face: lifted toward white until it is at least u_heldAt,
// at most this much (0: not lifted). Used in place of the dim.
#define u_mostLift          (u_p[13].z)

// Brightness of an sRGB colour (Rec. 709).
const vec3 LUMA = vec3(0.2126, 0.7152, 0.0722);

// How far a corner's curve is from its own centre: the length that is the
// same all along a superellipse of power n. With n = 2 that is a circle
// and this is plain distance.
float cornerLength(vec2 q, float n) {
    return pow(pow(q.x, n) + pow(q.y, n), 1.0 / n);
}

// The distance to a box whose corners take up `e` of each edge and curve
// as a superellipse of power `n` (x), and the direction straight out of it
// (yz), from one evaluation. `n` of 2 is a plain rounded box of radius
// `e`, and exact; a continuous corner (`widgets::shapes::corner`) has a
// higher power, and there the distance is right at the edge and within a
// few per cent near it, which is all that is asked of it.
//
// The direction is the edge's own: along a straight side it is that side's
// normal for the whole length of the side, and it turns only round a
// corner. It jumps only on the shape's inner skeleton, which is at least a
// corner's extent in from the edge, and everything below that uses it has
// faded to nothing by then (the band is never wider than the corner, and
// the profile reaches zero with zero slope at its inner end). Using it
// where that does not hold is what drew a crease (docs/13 L-0005); the
// earlier answer was a direction averaged over a wide step, which was up to
// 31 degrees wrong near the corners of a large panel and cost four more
// distance evaluations (docs/17 section 17.4).
vec3 sdgCornerBox(vec2 p, vec2 b, float e, float n) {
    vec2 w = abs(p) - b + e;
    vec2 s = vec2(p.x < 0.0 ? -1.0 : 1.0, p.y < 0.0 ? -1.0 : 1.0);
    float g = max(w.x, w.y);
    if (g <= 0.0) {
        return vec3(g - e, s * (w.x > w.y ? vec2(1.0, 0.0) : vec2(0.0, 1.0)));
    }
    vec2 q = max(w, vec2(0.0));
    if (n <= 2.0) {
        float l = length(q);
        return vec3(l - e, s * q / l);
    }
    float l = cornerLength(q, n);
    // The slope of that length. It is not one everywhere, as distance's
    // is, so dividing by it turns the length back into a distance.
    vec2 slope = pow(q / l, vec2(n - 1.0));
    float steep = length(slope);
    return vec3((l - e) / steep, s * slope / steep);
}

float sdCornerBox(vec2 p, vec2 b, float e, float n) {
    return sdgCornerBox(p, b, e, n).x;
}

// How far the glass bends light, from 1 at the very edge to 0 a band in:
// what is left of a quarter circle. Not a published Apple curve (there is
// none); it is close to what a rounded bevel on a slab of glass gives by
// Snell's law (docs/17 section 17.4).
float quarterCircleProfile(float t) {
    t = clamp(t, 0.0, 1.0);
    return 1.0 - sqrt(t * (2.0 - t));
}

// The face's colour adjustment: saturation, a white and a black point, and
// a cap on brightness (frosted glass caps hard, clear glass not at all).
//
// Two things here keep vivid content behind frosted glass from turning
// neon (docs/13 L-0036):
// - The saturation change is kept inside the colour range. Unclamped, a
//   strong red went past 1 in one channel and below 0 in the others, and
//   the screen showed it as a pure primary.
// - The cap darkens towards grey, not by scaling the channels. Scaling
//   keeps each channel's share, so a bright pastel became a deep, rich
//   colour that read as more saturated. Mixing towards the capped
//   brightness takes colour out in step with the light: what is dimmed by
//   a factor k keeps k² of its colour, at exactly the capped brightness.
vec3 faceColorMatrix(vec3 c, float white, float black, float sat, float maxLuma) {
    float luma = dot(c, LUMA);
    vec3 satAdjusted = clamp(mix(vec3(luma), c, sat), 0.0, 1.0);
    vec3 mapped = satAdjusted * (white - black) + black;
    float mappedLuma = dot(mapped, LUMA);
    if (maxLuma < 0.999 && mappedLuma > maxLuma) {
        float k = maxLuma / max(mappedLuma, 1e-4);
        mapped = mix(vec3(maxLuma), mapped * k, k);
    }
    return mapped;
}

// Where in the picture of the frame a point of the panel (in pixels,
// top-down) is. The picture is the frame itself, bottom-up as OpenGL's
// are, so this is the point's own place on screen — kept inside what was
// copied for this panel: the rest of the picture is from some other time.
vec2 captured(vec2 px) {
    vec2 at = vec2(u_frame.x + px.x, u_frame.y - px.y);
    return clamp(at, u_region.xy, u_region.zw) * u_texel;
}

// One read of the picture at a blur level.
//
// The frame holds gamma-encoded numbers and they are averaged as they are,
// here and where the levels are made. Averaging them as light (squared
// first, rooted after) is the physically right blur and was tried
// (docs/17 section 17.11): bright things behind frosted glass stay
// brighter, which is exactly what a panel with words on it does not want.
// The page's own text showed through it more. Core Animation and every
// other glass surveyed blur the encoded numbers too.
vec3 readAt(vec2 px, float lod) {
    return textureLod(u_tex, captured(px), lod).rgb;
}

// What is seen through the glass at a point of the panel: the capture as
// it is for clear glass, blurred for frosted.
//
// The blur used to be one read of a coarse mip level made by averaging
// square blocks, and one read of it shows the blocks: frosted glass looked
// pixelated, and crawled as the page moved under it (docs/17 section 17.4,
// A8). Now the levels are drawn with a proper blur (`backdrop`), and this
// is nine reads of the level above the one asked for, spread over the same
// distance and weighted 1-2-1 each way: close to a true Gaussian of that
// width. The spread goes to nothing as the frost does, so barely frosted
// glass is barely blurred.
vec3 seenThrough(vec2 px) {
    if (u_blurLod <= 0.0) {
        return textureLod(u_tex, captured(px), 0.0).rgb;
    }
    float lod = max(u_blurLod - 1.0, 0.0);
    float d = 0.6 * (exp2(u_blurLod) - 1.0);
    vec3 sum = readAt(px, lod) * 4.0;
    sum += readAt(px + vec2(d, 0.0), lod) * 2.0;
    sum += readAt(px - vec2(d, 0.0), lod) * 2.0;
    sum += readAt(px + vec2(0.0, d), lod) * 2.0;
    sum += readAt(px - vec2(0.0, d), lod) * 2.0;
    sum += readAt(px + vec2(d, d), lod);
    sum += readAt(px - vec2(d, d), lod);
    sum += readAt(px + vec2(d, -d), lod);
    sum += readAt(px - vec2(d, -d), lod);
    return sum / 16.0;
}

// How much what is seen through this piece of glass is dimmed (x) or, in
// light mode, lifted toward white (y). One answer for the whole piece, so
// the vertex shader works it out and hands it on unchanged (`flat`): five
// reads a corner instead of five a pixel.
//
// Dimmed as much as the picture under it needs: until it is no brighter
// than u_heldAt — none over a dark picture, as much as needed over a bright
// one (Apple's own advice for glass over bright content is a 35% dimming
// layer; its glass adapts). How bright it is comes from five reads across
// the shape, through the same face adjustment and tint; the brightest
// decides, because words may sit over any part of it, and an average let a
// few bright things on a dark ground through undimmed. The reads are two
// levels finer than the bleed's (an eighth of the size, not a
// thirty-second), so a bright line of words or a thin bright shape still
// counts. The light on the glass is not darkened: a dimmed pane still
// shines.
//
// Light mode turns it round (u_mostLift): what shows through is lifted
// toward white until it is at least u_heldAt, and the darkest read decides,
// because the words on it are dark.
vec2 adapt() {
    float dim = 0.0;
    float lift = 0.0;
    if (u_mostDim > 0.0 || u_mostLift > 0.0) {
        vec2 origin = u_panelCenter + u_shapeOffset;
        vec2 h = u_shapeHalfSize * 0.5;
        float lod = max(u_ambientLod - 2.0, 0.0);
        float brightest = 0.0;
        float darkest = 1.0;
        for (int i = 0; i < 5; i++) {
            vec2 at = i == 0 ? vec2(0.0)
                : vec2((i == 1 || i == 3) ? h.x : -h.x, i < 3 ? h.y : -h.y);
            vec3 under = faceColorMatrix(readAt(origin + at, lod),
                u_faceWhite, u_faceBlack, u_faceSat, u_maxLuma);
            float grey = dot(mix(under, u_tint.rgb, u_tint.a), LUMA);
            brightest = max(brightest, grey);
            darkest = min(darkest, grey);
        }
        if (u_mostLift > 0.0) {
            lift = clamp((u_heldAt - darkest) / max(1.0 - darkest, 1e-3), 0.0, u_mostLift);
        } else {
            dim = clamp(1.0 - u_heldAt / max(brightest, 1e-3), 0.0, u_mostDim);
        }
    }
    return vec2(dim, lift);
}
";

const GLASS_FRAG_HEAD: &str = r"
#version 140
in vec2 v_uv;
flat in vec2 v_adapt;
out vec4 fragColor;
";

const GLASS_FRAG_MAIN: &str = r"
void main() {
    // Where the shape's centre is in what was captured: normally the middle
    // of it, but a panel that hangs off the edge of the window is captured
    // and drawn only where it is on screen (docs/13 L-0014).
    vec2 origin = u_panelCenter + u_shapeOffset;
    vec2 p = v_uv * u_panelSize - origin;

    vec3 sdg = sdgCornerBox(p, u_shapeHalfSize, u_cornerExtent, u_cornerPower);
    float sdEdge = sdg.x;
    // Measured here, before anything leaves early: a derivative taken after
    // a conditional return is undefined.
    float aa = max(fwidth(sdEdge), 0.0001);

    // A soft shadow under the shape: what is behind is darkened just
    // outside the glass, a little further below than above.
    float shadow = 0.0;
    if (u_shadow > 0.0) {
        float reach = max(u_shadowBlur, 0.001);
        float sdBelow = sdCornerBox(p - vec2(0.0, reach * 0.35), u_shapeHalfSize, u_cornerExtent, u_cornerPower);
        shadow = u_shadow * (1.0 - smoothstep(-reach * 0.4, reach, sdBelow)) * u_opacity;
    }
    // Outside the glass there is nothing but, perhaps, its shadow, and most
    // of a small control's panel is outside it. The picture behind is never
    // read for this: the result is blended over it.
    if (sdEdge > aa) {
        if (shadow <= 0.002) discard;
        fragColor = vec4(0.0, 0.0, 0.0, shadow);
        return;
    }

    vec2 n = sdg.yz;
    float insideDist = max(-sdEdge, 0.0);
    float bevel = max(min(u_bevelWidth, u_cornerRadius), 0.001);
    float depth = clamp(insideDist / bevel, 0.0, 1.0);
    float prof = quarterCircleProfile(depth);

    // The tilted edge shows what is further in. A lens also magnifies:
    // inside the shape, read from a point pulled toward its centre.
    vec2 offPx = -n * (u_refractionPx * prof);
    vec2 base = p / max(u_magnify, 1.0) + origin;

    // Glass bends blue a little further than red, so along the edge the
    // colours part: red is read from a little further out than green, blue
    // from a little further in. At the very rim that is `u_dispersion` of
    // the bend, as in glass; from there it fades across the band more
    // gently than the bend itself does (which is nearly gone a quarter of
    // the way in), so the fringe is a band and not one pixel. That gentler
    // fade is a look, not optics. Where the colours would part by less
    // than a quarter of a pixel (all of the flat middle) one read serves
    // all three.
    float fringe = u_dispersion * u_refractionPx * (1.0 - depth) * (1.0 - depth);
    vec3 refracted;
    if (fringe < 0.25) {
        refracted = seenThrough(base + offPx);
    } else {
        refracted = vec3(
            seenThrough(base + offPx + n * fringe).r,
            seenThrough(base + offPx).g,
            seenThrough(base + offPx - n * fringe).b
        );
    }
    refracted = faceColorMatrix(refracted, u_faceWhite, u_faceBlack, u_faceSat, u_maxLuma);

    // Rim highlight from two lights at opposite angles (key and fill). An
    // edge is as bright as it faces the light: a straight side is evenly
    // lit along its length, and the light turns only round the corners.
    vec3 keyDir = normalize(vec3(u_lightDir, 0.6));
    vec3 fillDir = normalize(vec3(-u_lightDir, 0.6));
    vec3 normal3 = normalize(vec3(n * prof, 1.0));
    float keySpec = pow(clamp(dot(normal3, keyDir), 0.0, 1.0), u_specPower) * u_specIntensity;
    float fillSpec = pow(clamp(dot(normal3, fillDir), 0.0, 1.0), u_specPower) * u_specIntensity * 0.6;
    float spec = keySpec + fillSpec;

    // Bleed: a soft glow from a heavily blurred read of where the glass is,
    // colour from nearby content spilling into the glass.
    vec3 bleed = vec3(0.0);
    if (u_bleedAmount > 0.0) {
        vec3 ambient = textureLod(u_tex, captured(base), u_ambientLod).rgb;
        bleed = ambient * u_bleedAmount * (0.4 + 0.6 * dot(ambient, LUMA));
    }

    // Pointer light: an even lift over the whole surface plus a soft pool
    // of light around the pointer, full strength out to half the radius,
    // gone at the radius. Apple describes pressed glass as lighting up from
    // the contact point outward (WWDC25 219); the falloff shape and the
    // rim boost are this project's own.
    float glowDist = length(p + u_shapeOffset - u_pointer);
    float pool = u_glow * (1.0 - smoothstep(u_glowRadius * 0.5, max(u_glowRadius, 1.0), glowDist));
    // Rim light: the border nearest the pointer brightens, a band that
    // hugs the edge and fades with distance from the pointer. This is what
    // hovering does; nothing is laid over the face of the control.
    float nearPointer = 1.0 - smoothstep(u_glowRadius * 0.35, max(u_glowRadius * 1.6, 1.0), glowDist);
    float rimBand = 1.0 - smoothstep(0.0, max(bevel * 0.45, 2.0), insideDist);
    float rim = u_rimGlow * nearPointer * rimBand;
    float light = u_flood + pool + rim;
    spec *= 1.0 + 6.0 * pool + 3.0 * u_rimGlow * nearPointer;

    // The adaptive dim or light mode's lift (`adapt`, worked out once for
    // the whole piece in the vertex shader), never less than the panel's
    // own fixed dim.
    float dim = max(u_dim, v_adapt.x);
    float lift = v_adapt.y;
    vec3 seen = mix(mix(refracted, u_tint.rgb, u_tint.a) * (1.0 - dim), vec3(1.0), lift);

    // The clamp keeps blown-out highlights from clipping to flat white.
    vec3 glassColor = min(seen + spec + bleed + vec3(light), vec3(u_clampHighlight));

    // A hairline of light along the very edge, a little brighter where the
    // edge faces the light or faces away from it than along the sides.
    if (u_rimLine > 0.0) {
        float facing = abs(dot(n, normalize(u_lightDir + vec2(1e-5))));
        float line = 1.0 - smoothstep(u_rimWidth - 0.5 * aa, u_rimWidth + 0.5 * aa, insideDist);
        float lit = u_rimLine * (0.4 + 0.9 * facing * facing);
        glassColor = mix(glassColor, vec3(1.0), clamp(lit * line, 0.0, 1.0));
    }

    // Blended over what is behind (premultiplied): the glass where it is,
    // the shadow where it is not. The glass is never darkened by its own
    // shadow.
    float cover = (1.0 - smoothstep(-aa, aa, sdEdge)) * u_opacity;
    fragColor = vec4(glassColor * cover, 1.0 - (1.0 - shadow) * (1.0 - cover));
}
";

const GLASS_VERT: &str = r"
#version 140
in vec2 a_pos;
in vec2 a_uv;
out vec2 v_uv;
void main() {
    v_uv = a_uv;
    gl_Position = vec4(a_pos, 0.0, 1.0);
}
";

/// The glass's own vertex shader: [`GLASS_VERT`], plus the adaptive dim
/// worked out per corner (`adapt` in [`GLASS_COMMON`]).
const GLASS_PANEL_VERT_HEAD: &str = r"
#version 140
in vec2 a_pos;
in vec2 a_uv;
out vec2 v_uv;
flat out vec2 v_adapt;
";

const GLASS_PANEL_VERT_MAIN: &str = r"
void main() {
    v_uv = a_uv;
    v_adapt = adapt();
    gl_Position = vec4(a_pos, 0.0, 1.0);
}
";

/// Shape-agnostic: one compiled program + one quad, shared by every glass
/// panel.
struct SharedGl {
    program: glow::Program,
    /// The shader's two uniforms — the capture, and its array of numbers
    /// — looked up once when the program is linked.
    tex: Option<glow::UniformLocation>,
    params: Option<glow::UniformLocation>,
    vao: glow::VertexArray,
    _vbo: glow::Buffer,
}

/// Whether the shared program and quad have been made yet — or could not
/// be. A failure is remembered: trying again would fail again, every
/// frame, compiling the shaders each time.
enum Shared {
    Uninit,
    Ready(SharedGl),
    Failed,
}

impl Shared {
    fn ready(&self) -> Option<&SharedGl> {
        match self {
            Self::Ready(shared) => Some(shared),
            Self::Uninit | Self::Failed => None,
        }
    }
}

static GL_SHARED: OnceLock<Mutex<Shared>> = OnceLock::new();

/// Whether the glass shader failed to initialise on this machine. Callers
/// that can draw a plain fallback should, instead of drawing nothing.
#[must_use]
pub fn init_failed() -> bool {
    INIT_FAILED_LOGGED.get().is_some()
}
/// Guards against re-logging the same init failure on every single frame.
static INIT_FAILED_LOGGED: OnceLock<()> = OnceLock::new();

#[allow(unsafe_code, reason = "see the `gl` module's justification above")]
fn ensure_shared(gl: &glow::Context) -> Result<(), GlassError> {
    let cell = GL_SHARED.get_or_init(|| Mutex::new(Shared::Uninit));
    let mut guard = cell
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    match *guard {
        Shared::Ready(_) => return Ok(()),
        Shared::Failed => return Err(GlassError::FailedBefore),
        Shared::Uninit => {}
    }

    // SAFETY: called with a live, current GL context from inside egui_glow's
    // PaintCallback; all handles created here are owned by `SharedGl` and
    // never used outside a later callback invocation on the same context.
    // On every error path, what was already made is deleted again.
    let built = unsafe {
        (|| {
            let vert = [GLASS_PANEL_VERT_HEAD, GLASS_COMMON, GLASS_PANEL_VERT_MAIN].concat();
            let frag = [GLASS_FRAG_HEAD, GLASS_COMMON, GLASS_FRAG_MAIN].concat();
            let vs = gl::compile_shader(gl, glow::VERTEX_SHADER, &vert, "vertex")?;
            let fs = match gl::compile_shader(gl, glow::FRAGMENT_SHADER, &frag, "fragment") {
                Ok(fs) => fs,
                Err(err) => {
                    gl.delete_shader(vs);
                    return Err(err);
                }
            };
            // Deletes both shaders, and the program if linking fails.
            let program = gl::link_program(gl, vs, fs)?;
            let vao = match gl.create_vertex_array() {
                Ok(vao) => vao,
                Err(e) => {
                    gl.delete_program(program);
                    return Err(GlassError::Alloc(format!("vertex array: {e}")));
                }
            };
            let vbo = match gl.create_buffer() {
                Ok(vbo) => vbo,
                Err(e) => {
                    gl.delete_vertex_array(vao);
                    gl.delete_program(program);
                    return Err(GlassError::Alloc(format!("vertex buffer: {e}")));
                }
            };
            Ok((program, vao, vbo))
        })()
    };
    let (program, vao, vbo) = match built {
        Ok(made) => made,
        Err(err) => {
            *guard = Shared::Failed;
            return Err(err);
        }
    };

    // SAFETY: as above; `program`, `vao` and `vbo` were just made on this
    // context and are handed to `SharedGl` below.
    let shared = unsafe {
        #[rustfmt::skip]
        let verts: [f32; 16] = [
            -1.0,  1.0, 0.0, 0.0,
             1.0,  1.0, 1.0, 0.0,
            -1.0, -1.0, 0.0, 1.0,
             1.0, -1.0, 1.0, 1.0,
        ];
        gl.bind_vertex_array(Some(vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes_of(&verts), glow::STATIC_DRAW);
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 16, 0);
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, 16, 8);
        gl.bind_vertex_array(None);

        SharedGl {
            program,
            tex: gl.get_uniform_location(program, "u_tex"),
            params: gl.get_uniform_location(program, "u_p"),
            vao,
            _vbo: vbo,
        }
    };

    *guard = Shared::Ready(shared);
    Ok(())
}

fn bytes_of(data: &[f32]) -> &[u8] {
    #[allow(
        unsafe_code,
        reason = "reinterpreting a `&[f32]` as its raw bytes for `glBufferData` \
                  is the standard glow upload pattern; the slice's lifetime and \
                  length are preserved exactly."
    )]
    unsafe {
        std::slice::from_raw_parts(data.as_ptr().cast::<u8>(), std::mem::size_of_val(data))
    }
}

/// How one piece of glass looks. The two presets below stand for Apple's
/// two variants — Regular (frosted: blurred, a strong colour adjustment of
/// the face, brightness capped) and Clear (sharp, almost no colour shift, no
/// bleed) — with this project's own numbers (docs/17 §17.5).
#[derive(Clone, Copy, Debug)]
pub struct GlassStyle {
    /// How far the very edge bends what is behind it, in points.
    pub refraction_px: f32,
    /// How far the colours part along the edge, as a part of the bend at
    /// the rim: blue is bent this much further than green there, red this
    /// much less, fading across the band. Real glass is about `0.007`;
    /// more is a look, not physics.
    pub dispersion: f32,
    /// How frosted: the capture's mip level the face is read from, as it
    /// would be at one pixel per point (a display's scaling is added when
    /// it is drawn, so glass is as frosted at 200% as at 100%).
    pub blur_lod: f32,
    pub face_white: f32,
    pub face_black: f32,
    pub face_sat: f32,
    pub max_luma: f32,
    pub light_dir: (f32, f32),
    pub spec_power: f32,
    pub spec_intensity: f32,
    pub bleed_amount: f32,
    pub bleed_lod: f32,
    pub clamp_highlight: f32,
    pub tint: (f32, f32, f32, f32),
    /// Where the shape's centre sits relative to the panel's centre, in
    /// points — lets a control lean or slide inside a fixed panel rect, so
    /// its capture texture is not reallocated while it moves.
    pub shape_offset: (f32, f32),
    /// The pointer's position relative to the panel's centre, in points.
    pub pointer: (f32, f32),
    /// Strength of the pool of light around the pointer (`0.0` = none).
    pub glow: f32,
    /// Radius of that pool, in points.
    pub glow_radius: f32,
    /// An even lift over the whole surface (`0.0` = none).
    pub flood: f32,
    /// Strength of the light along the border nearest the pointer.
    pub rim_glow: f32,
    /// How much of the glass shows over what is behind it: `1.0` normally,
    /// lower while a panel cross-fades in or out, or for a disabled control.
    pub opacity: f32,
    /// How much of the way in from the edge the glass bends light, as a
    /// fraction of the corner radius: `1.0` bends all the way to the middle
    /// (a pane); less leaves a flat, undistorted centre (a lens).
    pub bevel_scale: f32,
    /// How much the glass magnifies what is under it (`1.0` = not at all).
    pub magnify: f32,
    /// Strength of the soft shadow under the shape (`0.0` = none), and how
    /// far it spreads, in points.
    pub shadow: f32,
    pub shadow_blur: f32,
    /// Strength of the hairline of light along the very edge (`0.0` =
    /// none).
    pub rim_line: f32,
    /// How much what is seen through the glass is darkened at least (`0.0`
    /// = no more than the adaptive dim).
    pub dim: f32,
    /// The adaptive dim: the grey (of 1) what shows through is held at, and
    /// the most it may be dimmed to get there (`0.0`: not adaptive).
    pub held_at: f32,
    pub most_dim: f32,
    /// Light mode's face, in place of the dim: what shows through is
    /// lifted toward white until it is at least `held_at`, by at most this
    /// much (`0.0`: not lifted).
    pub most_lift: f32,
}

/// The interaction fields of a style that nobody is touching.
const NO_INTERACTION: ((f32, f32), (f32, f32), f32, f32, f32) =
    ((0.0, 0.0), (0.0, 0.0), 0.0, 0.0, 0.0);

#[must_use]
pub fn regular_style() -> GlassStyle {
    GlassStyle {
        refraction_px: 20.0,
        // Set by the material for each surface (`ui::material`).
        dispersion: 0.0,
        // 2^5 = 32 points, so a panel at its 0.8 floor blurs 2^4 = 16
        // points. The old 3.2 (about 9 points, 6 at a panel) came from a
        // 50-point control (docs/17 §17.5) and left a poster's detail
        // readable through a popover, mottled and loud (docs/13 L-0036).
        blur_lod: 5.0,
        face_white: 1.125,
        face_black: 0.125,
        // Neutral: frosted glass calms what is behind it and never boosts
        // it. 1.3 made vivid posters neon behind panels (docs/13 L-0036),
        // and the 1.0 measured from Apple's glass agrees (docs/17 §17.5).
        face_sat: 1.0,
        max_luma: 0.45,
        light_dir: (-0.35, -0.5),
        spec_power: 7.0,
        // The highlight is two-sided (key+fill summed), so a single-term
        // intensity would effectively double it, reading as an overly
        // bright/streaky smear.
        spec_intensity: 0.15,
        bleed_amount: 0.04,
        bleed_lod: 7.5,
        clamp_highlight: 1.3,
        tint: (0.6, 0.7, 1.0, 0.10),
        shape_offset: NO_INTERACTION.0,
        pointer: NO_INTERACTION.1,
        glow: NO_INTERACTION.2,
        glow_radius: NO_INTERACTION.3,
        flood: NO_INTERACTION.4,
        rim_glow: 0.0,
        opacity: 1.0,
        bevel_scale: 1.0,
        magnify: 1.0,
        shadow: 0.0,
        shadow_blur: 0.0,
        rim_line: 0.0,
        dim: 0.0,
        held_at: 0.0,
        most_dim: 0.0,
        most_lift: 0.0,
    }
}

#[must_use]
pub fn clear_style() -> GlassStyle {
    GlassStyle {
        refraction_px: 24.0,
        dispersion: 0.0,
        // Truly sharp, not "barely blurred" — Apple's Clear variant is
        // meant to read as see-through glass, not a light frost.
        blur_lod: 0.0,
        face_white: 1.02,
        // A nonzero black floor is what was reading as a frosted haze over
        // dark content; Clear keeps full contrast through the glass.
        face_black: 0.0,
        face_sat: 1.0,
        max_luma: 1.0,
        light_dir: (-0.35, -0.5),
        spec_power: 7.0,
        spec_intensity: 0.15,
        bleed_amount: 0.0,
        bleed_lod: 7.5,
        clamp_highlight: 1.192,
        // Clear means clear: no colour of the glass's own. It takes on
        // the frosted glass's faint cool tint as it frosts.
        tint: (0.6, 0.7, 1.0, 0.0),
        shape_offset: NO_INTERACTION.0,
        pointer: NO_INTERACTION.1,
        glow: NO_INTERACTION.2,
        glow_radius: NO_INTERACTION.3,
        flood: NO_INTERACTION.4,
        rim_glow: 0.0,
        opacity: 1.0,
        bevel_scale: 1.0,
        magnify: 1.0,
        shadow: 0.0,
        shadow_blur: 0.0,
        rim_line: 0.0,
        dim: 0.0,
        held_at: 0.0,
        most_dim: 0.0,
        most_lift: 0.0,
    }
}

/// Interpolate between [`clear_style`] (`t = 0.0`) and [`regular_style`]
/// (`t = 1.0`) — a user-facing "how frosted does the glass look" control
/// (the Settings page's slider), not a third Apple-named material: Apple's
/// own system only has the two discrete presets this blends between, so
/// intermediate values are this app's own extrapolation, not a documented
/// Apple state. `t` is clamped to `0.0..=1.0`.
#[must_use]
pub fn style_from_intensity(t: f32) -> GlassStyle {
    let t = t.clamp(0.0, 1.0);
    let clear = clear_style();
    let regular = regular_style();
    let lerp = |a: f32, b: f32| a + (b - a) * t;
    GlassStyle {
        refraction_px: lerp(clear.refraction_px, regular.refraction_px),
        dispersion: lerp(clear.dispersion, regular.dispersion),
        blur_lod: lerp(clear.blur_lod, regular.blur_lod),
        face_white: lerp(clear.face_white, regular.face_white),
        face_black: lerp(clear.face_black, regular.face_black),
        face_sat: lerp(clear.face_sat, regular.face_sat),
        max_luma: lerp(clear.max_luma, regular.max_luma),
        light_dir: clear.light_dir,
        spec_power: lerp(clear.spec_power, regular.spec_power),
        spec_intensity: lerp(clear.spec_intensity, regular.spec_intensity),
        bleed_amount: lerp(clear.bleed_amount, regular.bleed_amount),
        bleed_lod: lerp(clear.bleed_lod, regular.bleed_lod),
        clamp_highlight: lerp(clear.clamp_highlight, regular.clamp_highlight),
        tint: (
            clear.tint.0,
            clear.tint.1,
            clear.tint.2,
            lerp(clear.tint.3, regular.tint.3),
        ),
        shape_offset: NO_INTERACTION.0,
        pointer: NO_INTERACTION.1,
        glow: NO_INTERACTION.2,
        glow_radius: NO_INTERACTION.3,
        flood: NO_INTERACTION.4,
        rim_glow: 0.0,
        opacity: 1.0,
        bevel_scale: 1.0,
        magnify: 1.0,
        shadow: 0.0,
        shadow_blur: 0.0,
        rim_line: 0.0,
        dim: 0.0,
        held_at: 0.0,
        most_dim: 0.0,
        most_lift: 0.0,
    }
}

/// `SwiftUI`'s `.bouncy` preset (`duration: 0.5, extraBounce: 0.3` per Apple's
/// `Spring` documentation), converted via Apple's own formulas (`omega =
/// 2π/duration`, `zeta = 1 - extraBounce`) — the same curve the shape-morph
/// spike used for its morph animation, reused here for materialize-in since
/// WWDC25 session 219 ("Meet Liquid Glass") describes both as the same
/// underlying motion: "gradually modulating the light bending and lensing".
const MATERIALIZE_OMEGA: f32 = 12.566_37; // 2π / 0.5
const MATERIALIZE_ZETA: f32 = 0.7; // 1 - 0.3

/// A panel's resting shape: a rounded box defined by its SDF half-size and
/// corner radius (animate both across frames for a shape morph).
#[derive(Clone, Copy, Debug)]
pub struct GlassShape {
    pub half: Vec2,
    pub radius: f32,
    /// How much the corners are smoothed into the edges: `0.0` plain
    /// circular corners, more for continuous ones
    /// (`widgets::shapes::corner`).
    pub smoothing: f32,
}

/// A blur level given for one pixel per point, as the mip level to read on
/// a display with `ppp` pixels per point: twice the pixels is one level
/// further down for the same blur in points. No blur stays no blur.
#[must_use]
fn lod_on_display(lod: f32, ppp: f32) -> f32 {
    if lod <= 0.0 {
        0.0
    } else {
        (lod + ppp.max(0.01).log2()).max(0.0)
    }
}

/// Where a panel is in the frame and in the picture of it, in OpenGL's
/// pixels (from the bottom).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Framing {
    /// The panel's viewport: its left edge, and its top edge.
    origin: (f32, f32),
    /// One over the picture's size.
    texel: (f32, f32),
    /// The part of the picture that is this panel's to read: the middles of
    /// its least and greatest pixels.
    region: [f32; 4],
}

/// The blur level that says what is around a piece of glass: read for the
/// bleed. Each of its texels is 32 pixels of the frame.
const AMBIENT: u8 = 5;
const _: () = assert!(AMBIENT <= backdrop::LEVELS);

/// How far past a piece of glass, in points, what is on screen has to be
/// what its picture shows.
const MUST_MATCH: f32 = 2.0;

/// A bleed fainter than this cannot be seen, and is not worth the blur
/// levels it would have made.
const LEAST_BLEED: f32 = 0.01;

/// What a panel reads of the picture behind it, in pixels of the display
/// it is on.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Reads {
    /// How many blur levels.
    levels: u8,
    /// How far past the glass its blur reads.
    reach: f32,
    /// How far past the glass the picture has to go for those levels to be
    /// made from nothing but the picture.
    margin: f32,
}

impl Reads {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a blur level: a small non-negative number"
    )]
    fn of(style: &GlassStyle, bleed_amount: f32, ppp: f32) -> Self {
        let blur = lod_on_display(style.blur_lod, ppp);
        // The nine reads of `seenThrough` go this far out (on the
        // diagonal), from the level above the blur's own.
        let reach = 0.6 * (blur.exp2() - 1.0) * 1.5;
        let for_blur = if blur > 0.0 {
            (blur - 1.0)
                .max(0.0)
                .ceil()
                .min(f32::from(backdrop::LEVELS)) as u8
        } else {
            0
        };
        // The bleed, the adaptive dim and light mode's lift read the coarse
        // levels; without them made, the lift read whatever an earlier
        // frame left there.
        let levels = if bleed_amount > 0.0 || style.most_dim > 0.0 || style.most_lift > 0.0 {
            for_blur.max(AMBIENT)
        } else {
            for_blur
        };
        // Each level is made from the one before with reads a texel out,
        // so what is clean shrinks by about a texel a level; three texels
        // of the deepest level is room enough.
        let margin = if levels > 0 {
            3.0 * f32::from(1_u16 << levels) + reach
        } else {
            reach
        };
        Self {
            levels,
            reach,
            margin,
        }
    }
}

/// Every number the shader needs for one panel, in the order its `u_p`
/// array is read (see the `#define`s at the top of the fragment shader):
/// fourteen groups of four. Lengths are converted from points to pixels
/// here.
#[must_use]
fn shader_params(
    style: &GlassStyle,
    shape: GlassShape,
    viewport: (f32, f32),
    center: (f32, f32),
    ppp: f32,
    bleed_amount: f32,
    framing: Framing,
) -> [f32; 56] {
    let bevel = (shape.radius * style.bevel_scale.clamp(0.05, 1.0) * ppp).max(1.0);
    let (extent, power) = super::shapes::corner(
        shape.radius,
        shape.smoothing,
        shape.half.x.min(shape.half.y),
    );
    [
        // 0: the captured area's size; where the panel's centre is in it
        viewport.0,
        viewport.1,
        center.0,
        center.1,
        // 1: the shape
        shape.half.x * ppp,
        shape.half.y * ppp,
        shape.radius * ppp,
        bevel,
        // 2: refraction, the edge line, the darkening, the colour fringe
        style.refraction_px * ppp,
        style.rim_line.clamp(0.0, 1.0),
        style.dim.clamp(0.0, 1.0),
        style.dispersion.clamp(0.0, 1.0),
        // 3: blur and the face's colour remap
        lod_on_display(style.blur_lod, ppp),
        style.face_white,
        style.face_black,
        style.face_sat,
        // 4
        style.max_luma,
        style.spec_power,
        style.spec_intensity,
        bleed_amount,
        // 5: light
        style.light_dir.0,
        style.light_dir.1,
        f32::from(AMBIENT),
        style.clamp_highlight,
        // 6: tint
        style.tint.0,
        style.tint.1,
        style.tint.2,
        style.tint.3,
        // 7: where the shape sits, and the pointer
        style.shape_offset.0 * ppp,
        style.shape_offset.1 * ppp,
        style.pointer.0 * ppp,
        style.pointer.1 * ppp,
        // 8: the light a pointer adds
        style.glow,
        style.glow_radius * ppp,
        style.flood,
        style.rim_glow,
        // 9
        style.opacity.clamp(0.0, 1.0),
        style.magnify.max(1.0),
        style.shadow.clamp(0.0, 1.0),
        style.shadow_blur * ppp,
        // 10: where the panel is in the frame; the picture's size
        framing.origin.0,
        framing.origin.1,
        framing.texel.0,
        framing.texel.1,
        // 11: what of the picture is this panel's
        framing.region[0],
        framing.region[1],
        framing.region[2],
        framing.region[3],
        // 12: the edge line's width; the corner's extent and power (one
        // spare)
        ppp,
        extent * ppp,
        power,
        0.0,
        // 13: the adaptive dim, or light mode's lift (one spare)
        style.held_at.clamp(0.0, 1.0),
        style.most_dim.clamp(0.0, 1.0),
        style.most_lift.clamp(0.0, 1.0),
        0.0,
    ]
}

/// Where the centre of a panel occupying `panel` (in points) is, in pixels,
/// measured from the top-left of the part of it that is on screen —
/// `left_px`, `top_px`, as egui reports it.
///
/// egui clamps a paint callback's viewport to the window. A panel that is
/// wholly on screen has its centre in the middle of that viewport; one
/// that hangs off an edge does not, and drawing it as if it did put the
/// glass in the wrong place. The
/// rounding matches egui's own, so the two agree to the pixel.
#[must_use]
#[allow(
    clippy::cast_precision_loss,
    reason = "pixel coordinates, far inside f32's exact range"
)]
fn panel_center_px(panel: Rect, pixels_per_point: f32, left_px: i32, top_px: i32) -> (f32, f32) {
    let left = (pixels_per_point * panel.min.x).round();
    let right = (pixels_per_point * panel.max.x).round();
    let top = (pixels_per_point * panel.min.y).round();
    let bottom = (pixels_per_point * panel.max.y).round();
    (
        f32::midpoint(left, right) - left_px as f32,
        f32::midpoint(top, bottom) - top_px as f32,
    )
}

/// An area in points as the pixels of a frame of `screen` pixels that it
/// touches, in OpenGL's terms (from the bottom).
#[allow(
    clippy::cast_possible_truncation,
    reason = "pixel coordinates, kept within a few screens' width first"
)]
#[must_use]
fn pixels_of(area: Rect, ppp: f32, screen: [i32; 2]) -> backdrop::Px {
    let px = |v: f32| (v * ppp).clamp(-1.0e6, 1.0e6);
    let (left, right) = (px(area.min.x).floor() as i32, px(area.max.x).ceil() as i32);
    let (top, bottom) = (px(area.min.y).floor() as i32, px(area.max.y).ceil() as i32);
    backdrop::Px {
        x: left,
        y: screen[1] - bottom,
        w: right - left,
        h: bottom - top,
    }
    .on(screen)
}

/// Draws one glass panel: `rect` is the area it draws into (the glass, its
/// shadow, and room for it to grow under a press); `shape` is the glass.
#[allow(
    clippy::too_many_lines,
    reason = "one GL callback: the group's picture, then this panel's draw"
)]
pub fn glass_panel(ui: &mut egui::Ui, rect: Rect, shape: GlassShape, style: GlassStyle) {
    // Larger glass is thicker glass (Apple, WWDC25 219), so it takes on more
    // of the colour around it: bleed grows with the shape's shorter side, up
    // to 200 points. The 200 is this project's own.
    let size_scale = (shape.half.x.min(shape.half.y) * 2.0 / 200.0).min(1.0);
    let bleed_amount = style.bleed_amount * size_scale;
    let bleed_amount = if bleed_amount < LEAST_BLEED {
        0.0
    } else {
        bleed_amount
    };

    // Where this panel is and what it reads of the picture behind it, for
    // deciding at the end of the pass which panels share one (`plan`).
    let ppp = ui.ctx().pixels_per_point().max(0.01);
    let reads = Reads::of(&style, bleed_amount, ppp);
    let body = Rect::from_center_size(
        rect.center() + Vec2::new(style.shape_offset.0, style.shape_offset.1),
        shape.half * 2.0,
    );
    // What has to be as it is on screen is the glass's own area and a hair
    // more. Its blur reads a little further out than that, but what is
    // drawn there in the meantime — the button beside it, a few points
    // away — reaches the glass only as the faintest edge of a blur, and a
    // row of frosted buttons would otherwise take a picture each.
    let panel = plan::Panel {
        body,
        must: body.expand(MUST_MATCH),
        want: body.expand(reads.margin / ppp + MUST_MATCH),
        levels: reads.levels,
    };
    // The shape's place in the layer is taken first, so the plan knows it;
    // the callback, which needs the plan's answer, is put there after.
    let idx = ui.painter().add(egui::Shape::Noop);
    let slot = plan::note(ui.ctx(), ui.layer_id(), idx, panel);

    let cb = egui_glow::CallbackFn::new(move |info, painter| {
        // The frame profiler's `glass` slice: time spent issuing this
        // panel's GL calls (dev builds only).
        #[cfg(debug_assertions)]
        let _timed = koi_perf::scope("glass");
        let gl = painter.gl();
        let failed = |err: &GlassError| {
            if INIT_FAILED_LOGGED.set(()).is_ok() {
                tracing::error!(%err, "glass material: GL setup failed, drawing glass flat from now on");
            }
        };
        if let Err(err) = ensure_shared(gl) {
            failed(&err);
            return;
        }
        let Some(shared_cell) = GL_SHARED.get() else {
            return;
        };
        let shared_guard = shared_cell
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(shared) = shared_guard.ready() else {
            return;
        };

        let vp = info.viewport_in_pixels();
        let clip = info.clip_rect_in_pixels();
        let ppp = info.pixels_per_point;
        let screen = [
            i32::try_from(info.screen_size_px[0]).unwrap_or(i32::MAX),
            i32::try_from(info.screen_size_px[1]).unwrap_or(i32::MAX),
        ];
        // This panel's group, as settled at the end of the pass — or, if
        // it was not (the first pass on a context; a layer that is moved
        // as a whole), a group of its own, around where it is drawn.
        let own;
        let (group, mine) = if let Some(group) = slot.get() {
            (group.as_ref(), panel.want)
        } else {
            let around = info.viewport.expand(reads.margin / ppp + MUST_MATCH);
            own = plan::Group::new(vec![around], reads.levels);
            (&own, around)
        };
        let mine = pixels_of(mine, ppp, screen);

        #[allow(unsafe_code, reason = "see the `gl` module's justification above")]
        #[allow(
            clippy::cast_precision_loss,
            reason = "pixel coordinates, far inside f32's exact range"
        )]
        let drawn = backdrop::with(gl, screen, |picture| {
            // SAFETY: called from inside egui_glow's PaintCallback, i.e.
            // with a live, current GL context and the frame being painted
            // bound; every handle used is owned by `GL_SHARED` or the
            // backdrop and bound and unbound within this call.
            unsafe {
                if group.take() {
                    // The picture for the whole group, all of it copied
                    // before any of it is blurred: the copies are what
                    // make the graphics card stop, and back to back they
                    // stop it once.
                    let areas: Vec<backdrop::Px> = group
                        .regions
                        .iter()
                        .map(|area| pixels_of(*area, ppp, screen))
                        .collect();
                    for &area in &areas {
                        picture.capture(gl, area);
                    }
                    if group.levels > 0 {
                        for &area in &areas {
                            picture.blur(gl, shared.vao, area, group.levels, screen);
                        }
                        // What egui had set for this callback, again.
                        gl.viewport(vp.left_px, vp.from_bottom_px, vp.width_px, vp.height_px);
                        gl.scissor(
                            clip.left_px,
                            clip.from_bottom_px,
                            clip.width_px,
                            clip.height_px,
                        );
                    }
                }

                gl.use_program(Some(shared.program));
                picture.bind(gl);
                gl.uniform_1_i32(shared.tex.as_ref(), 0);
                // The shader works in physical pixels; shapes and styles
                // are given in points.
                let viewport = (vp.width_px.max(1) as f32, vp.height_px.max(1) as f32);
                let center = panel_center_px(info.viewport, ppp, vp.left_px, vp.top_px);
                let framing = Framing {
                    origin: (vp.left_px as f32, (vp.from_bottom_px + vp.height_px) as f32),
                    texel: picture.texel(),
                    region: [
                        mine.x as f32 + 0.5,
                        mine.y as f32 + 0.5,
                        (mine.x + mine.w) as f32 - 0.5,
                        (mine.y + mine.h) as f32 - 0.5,
                    ],
                };
                let params =
                    shader_params(&style, shape, viewport, center, ppp, bleed_amount, framing);
                gl.uniform_4_f32_slice(shared.params.as_ref(), &params);

                // The shader's result is blended over the picture,
                // premultiplied — the blending egui itself draws with, set
                // here so the glass does not depend on what was drawn
                // before it.
                gl.enable(glow::BLEND);
                gl.blend_equation_separate(glow::FUNC_ADD, glow::FUNC_ADD);
                gl.blend_func_separate(
                    glow::ONE,
                    glow::ONE_MINUS_SRC_ALPHA,
                    glow::ONE_MINUS_DST_ALPHA,
                    glow::ONE,
                );

                gl.bind_vertex_array(Some(shared.vao));
                gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
                gl.bind_vertex_array(None);
                gl.use_program(None);
            }
        });
        if let Err(err) = drawn {
            failed(&err);
        }
    });
    ui.painter().set(
        idx,
        egui::PaintCallback {
            rect,
            callback: Arc::new(cb),
        },
    );
}

// zeta < 1 is what makes a spring feel springy rather than dead; zeta <= 0
// (or omega <= 0) would make it unstable. Enforced at compile time since
// these are all constants.
const _: () = assert!(MATERIALIZE_ZETA > 0.0 && MATERIALIZE_ZETA < 1.0);
const _: () = assert!(MATERIALIZE_OMEGA > 0.0);

#[cfg(test)]
mod tests {
    use super::*;

    fn framing() -> Framing {
        Framing {
            origin: (40.0, 700.0),
            texel: (1.0 / 1536.0, 1.0 / 1024.0),
            region: [30.5, 570.5, 349.5, 709.5],
        }
    }

    /// Frost was a number of pixels, so glass was half as frosted on a
    /// display at 200% as on one at 100% (docs/17 §17.4, A2).
    #[test]
    fn glass_is_as_frosted_at_any_display_scaling() {
        let frosted = regular_style();
        let shape = GlassShape {
            half: egui::vec2(60.0, 18.0),
            radius: 18.0,
            smoothing: 0.6,
        };
        let at = |ppp: f32| {
            shader_params(
                &frosted,
                shape,
                (300.0, 120.0),
                (150.0, 60.0),
                ppp,
                0.0,
                framing(),
            )
        };
        // One mip level further down halves the picture: the same blur in
        // points on twice the pixels.
        assert!((at(2.0)[12] - (at(1.0)[12] + 1.0)).abs() < 1e-4);
        // Clear glass stays sharp whatever the scaling.
        let clear = shader_params(
            &clear_style(),
            shape,
            (300.0, 120.0),
            (150.0, 60.0),
            2.0,
            0.0,
            framing(),
        );
        assert!(clear[12].abs() < f32::EPSILON);
    }

    /// The shader reads its numbers by position (its `#define`s); this pins
    /// the positions, and that lengths arrive in pixels.
    #[test]
    fn the_shaders_numbers_are_where_it_reads_them() {
        let mut style = clear_style();
        style.tint = (0.1, 0.2, 0.3, 0.4);
        style.pointer = (5.0, -7.0);
        style.opacity = 0.5;
        style.magnify = 1.08;
        style.shadow = 0.3;
        style.shadow_blur = 9.0;
        let shape = GlassShape {
            half: egui::vec2(60.0, 18.0),
            radius: 18.0,
            smoothing: 0.6,
        };
        style.dispersion = 0.25;
        style.rim_line = 0.14;
        style.dim = 0.32;
        let p = shader_params(
            &style,
            shape,
            (300.0, 120.0),
            (150.0, 60.0),
            2.0,
            0.0,
            framing(),
        );
        assert_eq!(
            &p[0..4],
            &[300.0, 120.0, 150.0, 60.0],
            "captured size, centre"
        );
        assert_eq!(&p[4..7], &[120.0, 36.0, 36.0], "the shape, in pixels");
        assert_eq!(
            &p[8..12],
            &[style.refraction_px * 2.0, 0.14, 0.32, 0.25],
            "refraction in pixels, edge line, darkening, dispersion"
        );
        assert_eq!(&p[24..28], &[0.1, 0.2, 0.3, 0.4], "tint");
        assert_eq!(&p[30..32], &[10.0, -14.0], "the pointer, in pixels");
        assert_eq!(
            &p[36..40],
            &[0.5, 1.08, 0.3, 18.0],
            "opacity, magnify, shadow"
        );
        assert_eq!(
            &p[40..48],
            &[
                40.0,
                700.0,
                1.0 / 1536.0,
                1.0 / 1024.0,
                30.5,
                570.5,
                349.5,
                709.5
            ],
            "where the panel is in the frame, and what of the picture is its"
        );
        assert!(
            (p[48] - 2.0).abs() < f32::EPSILON,
            "the edge line is a point wide"
        );
        // A capsule has no edge left for a continuous corner to start on:
        // its corner is the circle it was.
        assert_eq!(&p[49..51], &[36.0, 2.0], "the corner's extent and power");
        let panel = GlassShape {
            half: egui::vec2(160.0, 120.0),
            radius: 20.0,
            smoothing: 0.6,
        };
        let p = shader_params(
            &style,
            panel,
            (400.0, 300.0),
            (200.0, 150.0),
            1.0,
            0.0,
            framing(),
        );
        assert!(
            (p[49] - 32.0).abs() < 1e-4,
            "it starts 1.6 radii along the edge"
        );
        assert!(
            p[50] > 3.0 && p[50] < 4.0,
            "and curves more squarely than a circle"
        );
    }
}
