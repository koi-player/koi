//! Liquid Glass material (features/0003, ADR-0005, docs/15 §15.9).
//!
//! A genuinely single-window "liquid glass" panel: `egui_glow::PaintCallback`
//! gives this module direct access to eframe's raw OpenGL context mid-frame,
//! inside egui's own render pass. By the time this panel's callback runs,
//! egui has already rasterized everything drawn before it into the default
//! framebuffer, so it is captured straight into a texture with
//! `glCopyTexSubImage2D`, mip-mapped for blur, and run through a shader that
//! reproduces Apple's reverse-engineered Liquid Glass material — no second OS
//! window, no separate renderer, same single swapchain as the rest of the UI.
//!
//! The shader math (SDF + gradient smoothing, the two-band inner/outer
//! refraction profile, the face-color matrix, the two-sided specular, the
//! bleed glow) and the interaction model below were prototyped and verified
//! in a standalone spike before landing here; the non-obvious bugs found
//! along the way (the outer-band profile, the specular-gradient singularity)
//! are logged in docs/13 (L-0005, L-0006) so they aren't rediscovered.
//!
//! Used by the UI foundation's material (`ui::material`, features/0008) and,
//! through its older entry points, by the one screen not yet moved onto the
//! foundation (`library.rs`). Step 5 of features/0008 moves this file under
//! `ui/material/`.
#![cfg_attr(
    not(debug_assertions),
    allow(
        dead_code,
        reason = "a release build has no dev gallery, so the parts only the UI \
                  foundation uses have no caller there yet (features/0008 §5). Dev \
                  builds check this file in full."
    )
)]

pub(crate) mod drops;

use crate::motion;
use eframe::egui;
use egui::{Id, Rect, Vec2};
use glow::HasContext as _;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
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
}

const GLASS_FRAG: &str = r"
#version 140
in vec2 v_uv;
out vec4 fragColor;

uniform sampler2D u_tex;
// Every number the shader needs arrives in one array, uploaded in one call
// per panel. The layout is `shader_params` on the Rust side; the names
// below are how the rest of the shader reads it.
uniform vec4 u_p[10];
#define u_panelSize         (u_p[0].xy)
#define u_panelCenter       (u_p[0].zw)
#define u_shapeHalfSize     (u_p[1].xy)
#define u_cornerRadius      (u_p[1].z)
#define u_bevelWidth        (u_p[1].w)
#define u_innerRefractionPx (u_p[2].x)
#define u_outerRefractionPx (u_p[2].y)
#define u_outerBevelWidth   (u_p[2].z)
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
#define u_bleedLod          (u_p[5].z)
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

float sdRoundedBox(vec2 p, vec2 b, float r) {
    vec2 q = abs(p) - b + r;
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2(0.0))) - r;
}

// Apple's SDF gradient is explicitly SMOOTHED (reverse-engineered
// 'smoothness: 8' parameter), not the exact analytic normal — the exact
// gradient of a rounded box has a genuine discontinuity along the medial
// axis, which reads as a visible crease/triangle/center 'hot point'
// (docs/13 L-0005). A finite difference with a size-scaled step averages
// over that transition instead of reporting it exactly.
vec2 sdRoundedBoxGradient(vec2 p, vec2 b, float r) {
    float e = max(min(b.x, b.y) * 0.55, 8.0);
    float dx = sdRoundedBox(p + vec2(e, 0.0), b, r) - sdRoundedBox(p - vec2(e, 0.0), b, r);
    float dy = sdRoundedBox(p + vec2(0.0, e), b, r) - sdRoundedBox(p - vec2(0.0, e), b, r);
    return normalize(vec2(dx, dy) + vec2(1e-6));
}

float quarterCircleProfile(float t) {
    t = clamp(t, 0.0, 1.0);
    return 1.0 - sqrt(t * (2.0 - t));
}

// Apple's face color matrix plus its MaxLuma cap (Regular caps hard at 0.45,
// Clear effectively doesn't at 1.0).
vec3 faceColorMatrix(vec3 c, float white, float black, float sat, float maxLuma) {
    float luma = dot(c, vec3(0.299, 0.587, 0.114));
    vec3 satAdjusted = mix(vec3(luma), c, sat);
    vec3 mapped = satAdjusted * (white - black) + black;
    float mappedLuma = dot(mapped, vec3(0.299, 0.587, 0.114));
    if (maxLuma < 0.999 && mappedLuma > maxLuma) {
        mapped *= maxLuma / max(mappedLuma, 1e-4);
    }
    return mapped;
}

void main() {
    vec2 pixelPos = v_uv * u_panelSize;
    // Where the panel's centre is in what was captured. Normally the
    // middle of it — but a panel that hangs off the edge of the window is
    // captured and drawn only where it is on screen, and its centre is
    // then off to one side, or outside altogether.
    vec2 panelCenter = u_panelCenter;
    vec2 p = pixelPos - panelCenter - u_shapeOffset;

    float sdEdge = sdRoundedBox(p, u_shapeHalfSize, u_cornerRadius);
    // Measured here, before anything leaves early: a derivative taken after
    // a conditional return is undefined.
    float aa = max(fwidth(sdEdge), 0.0001);
    // Outside the glass there is nothing to work out but, perhaps, its
    // shadow — and most of a small control's panel is outside it. Leaving
    // early spares those pixels a dozen texture reads; what is behind is
    // left exactly as it was.
    if (sdEdge > aa) {
        if (u_shadow <= 0.0) discard;
        float reach = max(u_shadowBlur, 0.001);
        float sdBelow = sdRoundedBox(p - vec2(0.0, reach * 0.35), u_shapeHalfSize, u_cornerRadius);
        float dark = u_shadow * (1.0 - smoothstep(-reach * 0.4, reach, sdBelow)) * u_opacity;
        if (dark <= 0.002) discard;
        vec2 under = clamp(v_uv, vec2(0.001), vec2(0.999)) * vec2(1.0, -1.0) + vec2(0.0, 1.0);
        fragColor = vec4(textureLod(u_tex, under, 0.0).rgb * (1.0 - dark), 1.0);
        return;
    }
    vec2 grad = sdRoundedBoxGradient(p, u_shapeHalfSize, u_cornerRadius);

    float insideDist = max(-sdEdge, 0.0);
    float safeBevel = min(u_bevelWidth, u_cornerRadius);
    float innerT = clamp(insideDist / safeBevel, 0.0, 1.0);
    float innerProf = quarterCircleProfile(innerT);

    // Outer band: opposite sign, active just outside the rim — Apple's
    // bright-edge 'corner hook' highlight. MUST be explicitly zeroed for any
    // point that isn't actually outside the shape: outsideDist is 0 for
    // every interior point (not just at the rim), and
    // quarterCircleProfile(0) == 1.0, so without the `sdEdge > 0.0` gate
    // this evaluates to full strength across the ENTIRE interior, dominating
    // max(inner, outer) everywhere — the exact cause of a 'looks flat, the
    // center is clearly visible' regression (docs/13 L-0006).
    float outsideDist = max(sdEdge, 0.0);
    float outerT = clamp(outsideDist / max(u_outerBevelWidth, 1.0), 0.0, 1.0);
    float outerProf = sdEdge > 0.0 ? quarterCircleProfile(outerT) : 0.0;

    vec2 offPx = -grad * u_innerRefractionPx * innerProf + grad * u_outerRefractionPx * outerProf;
    // A lens magnifies what is under it: inside the shape, read from a
    // point pulled toward the shape's centre. (1.0 = no magnification,
    // and then this is exactly v_uv.)
    vec2 baseUv = (p / max(u_magnify, 1.0) + panelCenter + u_shapeOffset) / u_panelSize;
    vec2 offUv = offPx / u_panelSize;

    // Apple's plain glass panels ship with Aberration*=nil — dispersion only
    // exists on the separate foreground-lens filter for controls like
    // sliders, never on a plain panel. u_dispersion is 0 for the presets
    // below; kept as a uniform so a future lens-style control can opt in.
    vec2 uvR = baseUv + offUv * (1.0 + u_dispersion);
    vec2 uvG = baseUv + offUv;
    vec2 uvB = baseUv + offUv * (1.0 - u_dispersion);

    // glCopyTexSubImage2D captures in OpenGL's bottom-up convention, but v_uv
    // (and the shape math above) is top-down — flip ONLY the texture-sample
    // coordinate, not the SDF/shape space, or the glass shape itself distorts.
    vec2 flipY = vec2(1.0, -1.0);
    vec2 flipOff = vec2(0.0, 1.0);

    // Without dispersion the three colours are read from the same place:
    // one read, not three.
    vec3 refracted;
    if (u_dispersion == 0.0) {
        refracted = textureLod(u_tex, clamp(uvG, vec2(0.001), vec2(0.999)) * flipY + flipOff, u_blurLod).rgb;
    } else {
        refracted = vec3(
            textureLod(u_tex, clamp(uvR, vec2(0.001), vec2(0.999)) * flipY + flipOff, u_blurLod).r,
            textureLod(u_tex, clamp(uvG, vec2(0.001), vec2(0.999)) * flipY + flipOff, u_blurLod).g,
            textureLod(u_tex, clamp(uvB, vec2(0.001), vec2(0.999)) * flipY + flipOff, u_blurLod).b
        );
    }
    refracted = faceColorMatrix(refracted, u_faceWhite, u_faceBlack, u_faceSat, u_maxLuma);

    // Two-sided rim highlight (key + fill at opposite angles) using a
    // DECOUPLED pure-radial gradient, not the box-SDF `grad` used for
    // refraction above: pow(dot(...), specPower) amplifies any tiny residual
    // direction discontinuity in the box gradient far more than the linear
    // refraction offset does, turning a barely-visible wobble into a sharp
    // triangular highlight (docs/13 L-0005). The radial field is singular
    // only at the exact center, where the profile weight below is ~0.
    vec2 specGrad = normalize(p + vec2(1e-5));
    vec3 keyDir = normalize(vec3(u_lightDir, 0.6));
    vec3 fillDir = normalize(vec3(-u_lightDir, 0.6));
    vec3 normal3 = normalize(vec3(specGrad * max(innerProf, outerProf), 1.0));
    float keySpec = pow(clamp(dot(normal3, keyDir), 0.0, 1.0), u_specPower) * u_specIntensity;
    float fillSpec = pow(clamp(dot(normal3, fillDir), 0.0, 1.0), u_specPower) * u_specIntensity * 0.6;
    float spec = keySpec + fillSpec;

    // Bleed: a soft glow pulled from a heavily blurred sample of the whole
    // shape — Apple's own words: 'light from colorful content nearby...
    // bleeds into the shadow as well.'
    vec3 bleed = vec3(0.0);
    if (u_bleedAmount > 0.0) {
        vec3 bleedSample = textureLod(u_tex, clamp(baseUv, vec2(0.001), vec2(0.999)) * flipY + flipOff, u_bleedLod).rgb;
        float bleedLuma = dot(bleedSample, vec3(0.299, 0.587, 0.114));
        bleed = bleedSample * u_bleedAmount * (0.4 + 0.6 * bleedLuma);
    }

    vec3 original = textureLod(u_tex, clamp(v_uv, vec2(0.001), vec2(0.999)) * flipY + flipOff, 0.0).rgb;
    // Pointer light: an even lift over the whole surface plus a soft pool
    // of light around the pointer — full strength out to half the radius,
    // gone at the radius. Apple describes pressed glass as lighting up from
    // the contact point outward (WWDC25 219); the falloff shape and the
    // rim boost are this project's own.
    float glowDist = length(p + u_shapeOffset - u_pointer);
    float pool = u_glow * (1.0 - smoothstep(u_glowRadius * 0.5, max(u_glowRadius, 1.0), glowDist));
    // Rim light: the border nearest the pointer brightens — a band that
    // hugs the edge and fades with distance from the pointer. This is what
    // hovering does; nothing is laid over the face of the control.
    float nearPointer = 1.0 - smoothstep(u_glowRadius * 0.35, max(u_glowRadius * 1.6, 1.0), glowDist);
    float band = 1.0 - smoothstep(0.0, max(min(u_cornerRadius, u_bevelWidth) * 0.45, 2.0), insideDist);
    float rim = u_rimGlow * nearPointer * band;
    float light = u_flood + pool + rim;
    spec *= 1.0 + 6.0 * pool + 3.0 * u_rimGlow * nearPointer;

    vec3 glassColor = mix(refracted, u_tint.rgb, u_tint.a) + spec + bleed + vec3(light);
    // Apple's highlight clamp (~1.2-1.3): keeps blown-out specular/bleed from
    // clipping to flat, characterless white.
    glassColor = min(glassColor, vec3(u_clampHighlight));

    float insideMask = 1.0 - smoothstep(-aa, aa, sdEdge);
    // A soft shadow under the shape: what is behind is darkened just
    // outside the glass, a little further below than above. The glass
    // itself is never darkened by its own shadow.
    float blur = max(u_shadowBlur, 0.001);
    float sdShadow = sdRoundedBox(p - vec2(0.0, blur * 0.35), u_shapeHalfSize, u_cornerRadius);
    float shadow = u_shadow * (1.0 - smoothstep(-blur * 0.4, blur, sdShadow)) * u_opacity;
    vec3 behind = original * (1.0 - shadow);
    vec3 finalColor = mix(behind, glassColor, insideMask * u_opacity);

    fragColor = vec4(finalColor, 1.0);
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

/// Shape-agnostic: one compiled program + one quad, shared by every glass
/// panel. Only the per-panel capture texture differs (each panel occupies a
/// different screen region, so each needs its own snapshot of what's behind
/// it).
struct SharedGl {
    program: glow::Program,
    /// The shader's two uniforms — the capture, and its array of numbers
    /// — looked up once when the program is linked.
    tex: Option<glow::UniformLocation>,
    params: Option<glow::UniformLocation>,
    vao: glow::VertexArray,
    _vbo: glow::Buffer,
}

struct CaptureTex {
    tex: glow::Texture,
    w: i32,
    h: i32,
    /// When this panel was last drawn — a panel that has not been drawn
    /// for a while (a closed menu, a screen left behind) gives its texture
    /// back.
    used: Instant,
}

/// Every panel's capture texture, and when unused ones were last looked
/// for.
struct Captures {
    textures: HashMap<GlassKey, CaptureTex>,
    swept: Instant,
}

/// How long a capture texture is kept after its panel was last drawn, and
/// how often unused ones are looked for.
const CAPTURE_KEPT: Duration = Duration::from_secs(10);
const SWEEP_EVERY: Duration = Duration::from_secs(2);

static GL_SHARED: OnceLock<Mutex<Option<SharedGl>>> = OnceLock::new();
static GL_TEXTURES: OnceLock<Mutex<Captures>> = OnceLock::new();

/// Names one glass panel's capture texture. A fixed panel can use a string
/// literal; a control drawn many times (a row of buttons) uses its `egui::Id`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct GlassKey(u64);

impl From<&'static str> for GlassKey {
    fn from(name: &'static str) -> Self {
        Self(Id::unique(name).value())
    }
}

impl From<Id> for GlassKey {
    fn from(id: Id) -> Self {
        Self(id.value())
    }
}

/// Whether the glass shader failed to initialise on this machine. Callers
/// that can draw a plain fallback should, instead of drawing nothing.
#[must_use]
pub(crate) fn init_failed() -> bool {
    INIT_FAILED_LOGGED.get().is_some()
}
/// Guards against re-logging the same init failure on every single frame.
static INIT_FAILED_LOGGED: OnceLock<()> = OnceLock::new();

#[allow(unsafe_code, reason = "see the `gl` module's justification above")]
fn ensure_shared(gl: &glow::Context) -> Result<(), GlassError> {
    let cell = GL_SHARED.get_or_init(|| Mutex::new(None));
    let mut guard = cell
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if guard.is_some() {
        return Ok(());
    }

    // SAFETY: called with a live, current GL context from inside egui_glow's
    // PaintCallback; all handles created here are owned by `SharedGl` and
    // never used outside a later callback invocation on the same context.
    let shared = unsafe {
        let vs = gl::compile_shader(gl, glow::VERTEX_SHADER, GLASS_VERT, "vertex")?;
        let fs = gl::compile_shader(gl, glow::FRAGMENT_SHADER, GLASS_FRAG, "fragment")?;
        let program = gl::link_program(gl, vs, fs)?;

        #[rustfmt::skip]
        let verts: [f32; 16] = [
            -1.0,  1.0, 0.0, 0.0,
             1.0,  1.0, 1.0, 0.0,
            -1.0, -1.0, 0.0, 1.0,
             1.0, -1.0, 1.0, 1.0,
        ];
        let vao = gl
            .create_vertex_array()
            .map_err(|e| GlassError::Alloc(format!("vertex array: {e}")))?;
        let vbo = gl
            .create_buffer()
            .map_err(|e| GlassError::Alloc(format!("vertex buffer: {e}")))?;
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

    *guard = Some(shared);
    Ok(())
}

/// The capture texture for one named panel, and whether it has to be given
/// its storage on this frame — it is new, or the panel is a different size
/// from last time. The caller then makes the capture with
/// `glCopyTexImage2D`, which sizes the texture and fills every texel of it
/// from the framebuffer in one call.
///
/// Every texel has to be defined: storage left as the driver hands it out
/// showed through as a stray seam at a window's edge (docs/13 L-0007). It
/// used to be defined by uploading a buffer of zeros to a brand-new texture
/// at every change of size, which made a panel that was changing size —
/// a bar opening into a sidebar, a list growing out of its button — cost
/// an allocation, an upload and a new texture object on most frames.
#[allow(unsafe_code, reason = "see the `gl` module's justification above")]
#[allow(
    clippy::cast_possible_wrap,
    reason = "GL enum constants (LINEAR_MIPMAP_LINEAR/etc.) are small, fixed values that always fit in i32"
)]
fn ensure_texture(
    gl: &glow::Context,
    key: GlassKey,
    w: i32,
    h: i32,
) -> Result<(glow::Texture, bool), GlassError> {
    let now = Instant::now();
    let cell = GL_TEXTURES.get_or_init(|| {
        Mutex::new(Captures {
            textures: HashMap::new(),
            swept: now,
        })
    });
    let mut captures = cell
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    // Now and then, give back the textures of panels that are no longer
    // drawn: without this every menu ever opened and every control of every
    // screen ever shown would keep one for as long as the app runs.
    if now.duration_since(captures.swept) >= SWEEP_EVERY {
        captures.swept = now;
        captures.textures.retain(|other, capture| {
            let keep = *other == key || now.duration_since(capture.used) < CAPTURE_KEPT;
            if !keep {
                // SAFETY: the texture was created on this context, and is
                // referenced nowhere once it is out of the map.
                unsafe { gl.delete_texture(capture.tex) };
            }
            keep
        });
    }

    if let Some(existing) = captures.textures.get_mut(&key) {
        existing.used = now;
        let resized = existing.w != w || existing.h != h;
        existing.w = w;
        existing.h = h;
        return Ok((existing.tex, resized));
    }

    // SAFETY: called with a live, current GL context from inside egui_glow's
    // PaintCallback; the texture handle is owned by the `GL_TEXTURES` map.
    let tex = unsafe {
        let tex = gl
            .create_texture()
            .map_err(|e| GlassError::Alloc(format!("texture: {e}")))?;
        gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MIN_FILTER,
            glow::LINEAR_MIPMAP_LINEAR as i32,
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MAG_FILTER,
            glow::LINEAR as i32,
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_WRAP_S,
            glow::CLAMP_TO_EDGE as i32,
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_WRAP_T,
            glow::CLAMP_TO_EDGE as i32,
        );
        gl.bind_texture(glow::TEXTURE_2D, None);
        tex
    };

    captures.textures.insert(
        key,
        CaptureTex {
            tex,
            w,
            h,
            used: now,
        },
    );
    Ok((tex, true))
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

/// Apple's two real system material variants, with the actual paired
/// constants from the reverse-engineered system values: Regular is
/// blur-dominant with a strong face-color remap and a hard `MaxLuma` cap;
/// Clear is near-sharp with almost no color shift and no bleed. Neither has
/// dispersion — that's exclusive to the separate foreground-lens filter
/// Apple uses for controls like sliders.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GlassStyle {
    pub(crate) inner_refraction_px: f32,
    pub(crate) outer_refraction_px: f32,
    pub(crate) outer_bevel_width: f32,
    pub(crate) dispersion: f32,
    pub(crate) blur_lod: f32,
    pub(crate) face_white: f32,
    pub(crate) face_black: f32,
    pub(crate) face_sat: f32,
    pub(crate) max_luma: f32,
    pub(crate) light_dir: (f32, f32),
    pub(crate) spec_power: f32,
    pub(crate) spec_intensity: f32,
    pub(crate) bleed_amount: f32,
    pub(crate) bleed_lod: f32,
    pub(crate) clamp_highlight: f32,
    pub(crate) tint: (f32, f32, f32, f32),
    /// Where the shape's centre sits relative to the panel's centre, in
    /// points — lets a control lean or slide inside a fixed panel rect, so
    /// its capture texture is not reallocated while it moves.
    pub(crate) shape_offset: (f32, f32),
    /// The pointer's position relative to the panel's centre, in points.
    pub(crate) pointer: (f32, f32),
    /// Strength of the pool of light around the pointer (`0.0` = none).
    pub(crate) glow: f32,
    /// Radius of that pool, in points.
    pub(crate) glow_radius: f32,
    /// An even lift over the whole surface (`0.0` = none).
    pub(crate) flood: f32,
    /// Strength of the light along the border nearest the pointer.
    pub(crate) rim_glow: f32,
    /// How much of the glass shows over what is behind it: `1.0` normally,
    /// lower while a panel cross-fades in or out, or for a disabled control.
    pub(crate) opacity: f32,
    /// How much of the way in from the edge the glass bends light, as a
    /// fraction of the corner radius: `1.0` bends all the way to the middle
    /// (a pane); less leaves a flat, undistorted centre (a lens).
    pub(crate) bevel_scale: f32,
    /// How much the glass magnifies what is under it (`1.0` = not at all).
    pub(crate) magnify: f32,
    /// Strength of the soft shadow under the shape (`0.0` = none), and how
    /// far it spreads, in points.
    pub(crate) shadow: f32,
    pub(crate) shadow_blur: f32,
}

/// The interaction fields of a style that nobody is touching.
const NO_INTERACTION: ((f32, f32), (f32, f32), f32, f32, f32) =
    ((0.0, 0.0), (0.0, 0.0), 0.0, 0.0, 0.0);

#[must_use]
pub(crate) fn regular_style() -> GlassStyle {
    GlassStyle {
        inner_refraction_px: 20.0,
        outer_refraction_px: 14.0,
        outer_bevel_width: 10.0,
        dispersion: 0.0,
        blur_lod: 3.2,
        face_white: 1.125,
        face_black: 0.125,
        face_sat: 1.3,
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
    }
}

#[must_use]
pub(crate) fn clear_style() -> GlassStyle {
    GlassStyle {
        inner_refraction_px: 24.0,
        outer_refraction_px: 16.0,
        outer_bevel_width: 10.0,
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
        // Much lighter tint than Regular's — enough to still read as glass,
        // not enough to look frosted.
        tint: (0.6, 0.7, 1.0, 0.04),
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
    }
}

/// A small-control variant: real Liquid Glass controls (buttons, chips) read
/// as near-transparent, not frosted — their legibility comes from the
/// specular rim + a crisp edge, not from blur/tint/darkening. [`regular_style`]
/// was tried for controls first and kept reading as "still super frosted"
/// (owner feedback, 2026-11-23) — this is deliberately much closer to
/// [`clear_style`] than to Regular, just with a touch more face-color
/// presence than Clear for contrast over bright backgrounds.
#[must_use]
pub(crate) fn control_style() -> GlassStyle {
    GlassStyle {
        inner_refraction_px: 18.0,
        outer_refraction_px: 12.0,
        outer_bevel_width: 9.0,
        dispersion: 0.0,
        // A touch more visibly frosted than before — owner, 2026-11-24:
        // with label color no longer adapting to the backdrop (see
        // `legible_glyph`), the material itself needs to read as more
        // definitely *present*, not just a crisp edge.
        blur_lod: 0.8,
        face_white: 1.03,
        face_black: 0.06,
        face_sat: 1.0,
        max_luma: 0.85,
        light_dir: (-0.35, -0.5),
        spec_power: 7.0,
        spec_intensity: 0.2,
        bleed_amount: 0.0,
        bleed_lod: 7.5,
        clamp_highlight: 1.25,
        tint: (0.6, 0.7, 1.0, 0.05),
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
    }
}

/// Interpolate between [`clear_style`] (`t = 0.0`) and [`regular_style`]
/// (`t = 1.0`) — a user-facing "how frosted does the glass look" control
/// (the Settings page's slider), not a third Apple-named material: Apple's
/// own system only has the two discrete presets this blends between, so
/// intermediate values are this app's own extrapolation, not a documented
/// Apple state. `t` is clamped to `0.0..=1.0`.
#[must_use]
pub(crate) fn style_from_intensity(t: f32) -> GlassStyle {
    let t = t.clamp(0.0, 1.0);
    let clear = clear_style();
    let regular = regular_style();
    let lerp = |a: f32, b: f32| a + (b - a) * t;
    GlassStyle {
        inner_refraction_px: lerp(clear.inner_refraction_px, regular.inner_refraction_px),
        outer_refraction_px: lerp(clear.outer_refraction_px, regular.outer_refraction_px),
        outer_bevel_width: lerp(clear.outer_bevel_width, regular.outer_bevel_width),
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
        tint: clear.tint,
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

/// Hover smoothing time constant. Apple's HIG documents that Liquid Glass
/// has a pointer "highlight effect" but does not publish its exact timing;
/// 0.12s is tuned by feel to read as "waking up", not a sourced number.
const HOVER_TAU: f32 = 0.12;
/// How much hover boosts lensing depth / specular — tuned by feel (no
/// Apple-published number), same caveat as `PRESS_SCALE`/`HOVER_TAU`.
const HOVER_REFRACTION_BOOST: f32 = 0.22;
const HOVER_SPEC_BOOST: f32 = 0.4;

/// A panel's resting shape: a rounded box defined by its SDF half-size and
/// corner radius (animate both across frames for a shape morph).
#[derive(Clone, Copy, Debug)]
pub(crate) struct GlassShape {
    pub(crate) half: Vec2,
    pub(crate) radius: f32,
}

/// This frame's hover/press/materialize-in state for one panel, from
/// [`step_interaction`].
#[derive(Clone, Copy, Debug)]
pub(crate) struct GlassInteraction {
    pub(crate) hover: f32,
    pub(crate) materialize: f32,
}

/// Advances one panel's hover/press/materialize-in animation state for this
/// frame. State lives in `ctx`'s own memory keyed by `id` — the same
/// convention `motion::spring` already uses — so there's no separate
/// bookkeeping struct to carry around per panel.
///
/// `response` is the panel's interaction `Response` when it should answer the
/// pointer hovering over it; pass `None` for pure chrome (a panel that
/// should still materialize in, but never hover, like a navbar).
pub(crate) fn step_interaction(
    ctx: &egui::Context,
    id: Id,
    response: Option<&egui::Response>,
) -> GlassInteraction {
    let hovered = response.is_some_and(egui::Response::hovered);
    let hover_target = if hovered { 1.0 } else { 0.0 };
    let hover = motion::smooth_approach(ctx, id.with("glass_hover"), hover_target, HOVER_TAU);
    // Materialize-in springs from 0 toward 1 once on first appearance and
    // simply stays there.
    let materialize = motion::spring_with(
        ctx,
        id.with("glass_materialize"),
        1.0,
        MATERIALIZE_OMEGA,
        MATERIALIZE_ZETA,
    );

    GlassInteraction { hover, materialize }
}

/// Scales a style's lensing strength by materialize-in progress and hover —
/// WITHOUT touching the shader: Apple describes materialize-in as "gradually
/// modulating the light bending and lensing" (not a fade), so driving it
/// through these same refraction/spec/bleed terms is the direct translation.
#[must_use]
pub(crate) fn apply_dynamic(style: GlassStyle, interaction: GlassInteraction) -> GlassStyle {
    let m = interaction.materialize.clamp(0.0, 1.15); // the spring can slightly overshoot 1.0 — let it
    let hover_boost = 1.0 + interaction.hover * HOVER_REFRACTION_BOOST;
    GlassStyle {
        inner_refraction_px: style.inner_refraction_px * m * hover_boost,
        outer_refraction_px: style.outer_refraction_px * m * hover_boost,
        spec_intensity: style.spec_intensity * m * (1.0 + interaction.hover * HOVER_SPEC_BOOST),
        bleed_amount: style.bleed_amount * m,
        ..style
    }
}

/// Every number the shader needs for one panel, in the order its `u_p`
/// array is read (see the `#define`s at the top of the fragment shader):
/// ten groups of four. Lengths are converted from points to pixels here.
#[must_use]
fn shader_params(
    style: &GlassStyle,
    shape: GlassShape,
    viewport: (f32, f32),
    center: (f32, f32),
    ppp: f32,
    outer_refraction_px: f32,
    bleed_amount: f32,
) -> [f32; 40] {
    let bevel = (shape.radius * style.bevel_scale.clamp(0.05, 1.0) * ppp).max(1.0);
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
        // 2: refraction
        style.inner_refraction_px * ppp,
        outer_refraction_px * ppp,
        style.outer_bevel_width * ppp,
        style.dispersion,
        // 3: blur and the face's colour remap
        style.blur_lod,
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
        style.bleed_lod,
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
    ]
}

/// Where the centre of a panel occupying `panel` (in points) is, in pixels,
/// measured from the top-left of the part of it that is on screen —
/// `left_px`, `top_px`, as egui reports it.
///
/// egui clamps a paint callback's viewport to the window. A panel that is
/// wholly on screen has its centre in the middle of that viewport; one
/// that hangs off an edge does not, and drawing it as if it did put the
/// glass in the wrong place (the owner's screenshot, 2026-11-24). The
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

/// Draws one glass panel: `key` must be a distinct, stable name per panel —
/// it's the capture-texture map's key, and panels in different screen
/// regions can't share one capture.
#[allow(
    clippy::too_many_lines,
    reason = "one GL callback: capture, then one uniform per style field; \
              features/0008 step 5 moves and restructures this module"
)]
pub(crate) fn glass_panel(
    ui: &mut egui::Ui,
    key: impl Into<GlassKey>,
    rect: Rect,
    shape: GlassShape,
    style: GlassStyle,
) {
    let key = key.into();
    // Apple scales outer-refraction and bleed by minSide/200pt (capped at 1)
    // — "thicker material at larger sizes" is literally this scaling.
    // Inner refraction stays constant across sizes per the reverse-engineered
    // values.
    let size_scale = (shape.half.x.min(shape.half.y) * 2.0 / 200.0).min(1.0);
    let outer_refraction_px = style.outer_refraction_px * size_scale;
    let bleed_amount = style.bleed_amount * size_scale;

    let cb = egui_glow::CallbackFn::new(move |info, painter| {
        // The frame profiler's `glass` slice: time spent issuing this
        // panel's GL calls (dev builds only).
        #[cfg(debug_assertions)]
        let _timed = crate::dev_perf::scope("glass");
        let gl = painter.gl();
        if let Err(err) = ensure_shared(gl) {
            if INIT_FAILED_LOGGED.set(()).is_ok() {
                tracing::error!(%err, "glass material: GL init failed, skipping glass rendering");
            }
            return;
        }

        #[allow(unsafe_code, reason = "see the `gl` module's justification above")]
        // SAFETY: called from inside egui_glow's PaintCallback, i.e. with a
        // live, current GL context; every handle used below is owned by
        // `GL_SHARED`/`GL_TEXTURES` and bound/unbound within this call.
        unsafe {
            let vp = info.viewport_in_pixels();
            let w = vp.width_px.max(1);
            let h = vp.height_px.max(1);
            // The shader works in physical pixels (`u_panelSize`); shapes
            // and styles are given in points.
            let ppp = info.pixels_per_point;
            let Ok((tex, resized)) = ensure_texture(gl, key, w, h) else {
                return;
            };

            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            if resized {
                // New, or a new size: this gives the texture its storage
                // and fills all of it from the framebuffer.
                gl.copy_tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGBA,
                    vp.left_px,
                    vp.from_bottom_px,
                    w,
                    h,
                    0,
                );
            } else {
                gl.copy_tex_sub_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    0,
                    0,
                    vp.left_px,
                    vp.from_bottom_px,
                    w,
                    h,
                );
            }
            // Blur and bleed are read from the capture's mip levels. Build
            // only as far down as this style samples: a control's light
            // frost needs two levels, not the whole chain to 1x1 — and
            // clear glass with no bleed needs none.
            let deepest = if bleed_amount > 0.0 {
                style.blur_lod.max(style.bleed_lod)
            } else {
                style.blur_lod
            };
            #[allow(
                clippy::cast_possible_truncation,
                reason = "a mip level: a small non-negative number"
            )]
            let max_level = deepest.max(0.0).ceil() as i32;
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAX_LEVEL, max_level);
            if max_level > 0 {
                gl.generate_mipmap(glow::TEXTURE_2D);
            }
            let Some(shared_cell) = GL_SHARED.get() else {
                return;
            };
            let shared_guard = shared_cell
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let Some(shared) = shared_guard.as_ref() else {
                return;
            };

            gl.use_program(Some(shared.program));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            gl.uniform_1_i32(shared.tex.as_ref(), 0);
            // Window/viewport pixel dimensions never approach f32's 24-bit
            // exact-integer range in practice.
            #[allow(clippy::cast_precision_loss)]
            let viewport = (w as f32, h as f32);
            let center = panel_center_px(info.viewport, ppp, vp.left_px, vp.top_px);
            let params = shader_params(
                &style,
                shape,
                viewport,
                center,
                ppp,
                outer_refraction_px,
                bleed_amount,
            );
            gl.uniform_4_f32_slice(shared.params.as_ref(), &params);

            gl.bind_vertex_array(Some(shared.vao));
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            gl.bind_vertex_array(None);
            gl.use_program(None);
        }
    });
    ui.painter().add(egui::PaintCallback {
        rect,
        callback: Arc::new(cb),
    });
}

// zeta < 1 is what makes a spring feel springy rather than dead; zeta <= 0
// (or omega <= 0) would make it unstable. Enforced at compile time since
// these are all constants.
const _: () = assert!(MATERIALIZE_ZETA > 0.0 && MATERIALIZE_ZETA < 1.0);
const _: () = assert!(MATERIALIZE_OMEGA > 0.0);

#[cfg(test)]
mod tests {
    use super::*;

    /// The owner's screenshot: a glass button hanging off the edge of the
    /// window was drawn as if the part still on screen were the whole of
    /// it.
    #[test]
    fn a_panel_hanging_off_the_window_keeps_its_centre_where_it_is() {
        use egui::pos2;
        // Wholly on screen: egui's viewport is the panel, and the centre
        // is its middle.
        let panel = Rect::from_min_max(pos2(100.0, 40.0), pos2(260.0, 84.0));
        assert_eq!(panel_center_px(panel, 1.0, 100, 40), (80.0, 22.0));
        assert_eq!(panel_center_px(panel, 1.5, 150, 60), (120.0, 33.0));
        // Its right half is past the edge of an 180-point window: egui
        // gives a viewport from 100 to 180. The centre is where it was —
        // at the very edge of what is on screen, not in the middle of it.
        assert_eq!(panel_center_px(panel, 1.0, 100, 40), (80.0, 22.0));
        // Hanging off the left and top: the viewport starts at 0, and
        // the centre can be outside it altogether.
        let off = Rect::from_min_max(pos2(-150.0, -30.0), pos2(10.0, 14.0));
        assert_eq!(panel_center_px(off, 1.0, 0, 0), (-70.0, -8.0));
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
        };
        let p = shader_params(&style, shape, (300.0, 120.0), (150.0, 60.0), 2.0, 16.0, 0.0);
        assert_eq!(
            &p[0..4],
            &[300.0, 120.0, 150.0, 60.0],
            "captured size, centre"
        );
        assert_eq!(&p[4..7], &[120.0, 36.0, 36.0], "the shape, in pixels");
        assert_eq!(
            &p[8..10],
            &[style.inner_refraction_px * 2.0, 32.0],
            "refraction, in pixels"
        );
        assert_eq!(&p[24..28], &[0.1, 0.2, 0.3, 0.4], "tint");
        assert_eq!(&p[30..32], &[10.0, -14.0], "the pointer, in pixels");
        assert_eq!(
            &p[36..40],
            &[0.5, 1.08, 0.3, 18.0],
            "opacity, magnify, shadow"
        );
    }

    #[test]
    fn materialize_in_scales_lensing_from_zero() {
        let style = clear_style();
        let at_rest = GlassInteraction {
            hover: 0.0,
            materialize: 0.0,
        };
        let dynamic = apply_dynamic(style, at_rest);
        assert!(
            dynamic.inner_refraction_px.abs() < f32::EPSILON,
            "fully dematerialized ⇒ no lensing"
        );
        assert!(
            dynamic.spec_intensity.abs() < f32::EPSILON,
            "fully dematerialized ⇒ no specular"
        );
    }

    #[test]
    fn materialized_hover_boosts_lensing_above_base_style() {
        let style = clear_style();
        let settled_hovered = GlassInteraction {
            hover: 1.0,
            materialize: 1.0,
        };
        let dynamic = apply_dynamic(style, settled_hovered);
        assert!(
            dynamic.inner_refraction_px > style.inner_refraction_px,
            "hover should deepen lensing, not flatten it"
        );
        assert!(dynamic.spec_intensity > style.spec_intensity);
    }
}
