//! The GL half of the player: the offscreen target mpv renders into, the
//! textured quad that puts it on screen, and the function-pointer lookup
//! mpv's own GL loader needs. Everything here runs on the UI thread, inside
//! `player::paint`'s `egui_glow` callback, against egui's own GL context —
//! see `player`'s module doc for why there is deliberately no second thread
//! or second context involved.

use std::ffi::CString;

use glow::HasContext as _;

use super::PlayerError;

const BLIT_VERT: &str = r"
#version 140
in vec2 a_pos;
in vec2 a_uv;
out vec2 v_uv;
void main() {
    v_uv = a_uv;
    gl_Position = vec4(a_pos, 0.0, 1.0);
}
";

const BLIT_FRAG: &str = r"
#version 140
in vec2 v_uv;
out vec4 fragColor;
uniform sampler2D u_tex;
uniform float u_alpha;
uniform vec2 u_uv_scale;
uniform vec2 u_uv_max;
void main() {
    // `u_tex` is allocated bigger than the picture in it (see `Target`):
    // mpv renders into its bottom-left `rendered_w x rendered_h` texels, and
    // this quad's v=0 is the bottom, so scaling `v_uv` by rendered/capacity
    // selects exactly that region. The clamp keeps bilinear filtering from
    // reaching half a texel past it — into black, or into what is left of
    // an earlier, larger picture — when the picture is being stretched (see
    // `player::RESIZE_REDRAW_INTERVAL`).
    vec4 c = texture(u_tex, min(v_uv * u_uv_scale, u_uv_max));
    fragColor = vec4(c.rgb, c.a * u_alpha);
}
";

/// Capacity only ever grows, and only in steps of this many pixels, so a
/// window-resize drag or the preview→fullscreen zoom (both change the
/// requested size every frame) reallocates the texture a handful of times
/// instead of on every frame.
const CAPACITY_QUANTUM: i32 = 512;

fn quantize_capacity(requested: i32) -> i32 {
    let requested = requested.max(1);
    (requested + CAPACITY_QUANTUM - 1) / CAPACITY_QUANTUM * CAPACITY_QUANTUM
}

/// The texture + framebuffer mpv renders into. mpv fills a framebuffer from
/// its origin, so it can't draw straight into a sub-rect of the window —
/// hence rendering here and then drawing this as a quad (which is also what
/// lets the picture be alpha-faded and briefly stretched).
pub(super) struct Target {
    fbo: glow::Framebuffer,
    tex: glow::Texture,
    cap_w: i32,
    cap_h: i32,
}

impl Target {
    pub(super) fn fits(&self, w: i32, h: i32) -> bool {
        self.cap_w >= w && self.cap_h >= h
    }

    /// The framebuffer's GL name, in the form mpv's render API takes it.
    pub(super) fn fbo_name(&self) -> i32 {
        self.fbo.0.get().cast_signed()
    }
}

/// Makes sure `slot` holds a target with room for `w x h`, replacing it with
/// a bigger one if not. Returns whether it was replaced — the caller's
/// picture is gone in that case and has to be rendered again before the
/// next draw. Leaves no framebuffer or texture bound and scissoring off
/// (the caller restores egui's framebuffer binding and scissor afterwards).
#[allow(
    unsafe_code,
    reason = "player FFI: plain glow texture/FBO allocation in egui's GL context"
)]
pub(super) fn ensure_target(
    gl: &glow::Context,
    slot: &mut Option<Target>,
    w: i32,
    h: i32,
) -> Result<bool, PlayerError> {
    if slot.as_ref().is_some_and(|t| t.fits(w, h)) {
        return Ok(false);
    }
    // Grow-only in each dimension: never trade away capacity already held.
    let (old_w, old_h) = slot.as_ref().map_or((0, 0), |t| (t.cap_w, t.cap_h));
    let cap_w = quantize_capacity(w).max(old_w);
    let cap_h = quantize_capacity(h).max(old_h);

    // SAFETY: called from inside egui_glow's PaintCallback, so a GL context
    // is current on this thread; every object created is owned by the
    // returned `Target` (or deleted again on the error path).
    let new_target = unsafe {
        let tex = gl
            .create_texture()
            .map_err(|e| PlayerError::Gl(format!("texture: {e}")))?;
        gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        // Allocated without pixel data, then cleared to opaque black through
        // the framebuffer just below — a defined fill (docs/13 L-0007: never
        // leave new texture memory as whatever was there before) without
        // pushing a multi-megabyte zeroed buffer through the UI thread every
        // time the capacity grows.
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA8.cast_signed(),
            cap_w,
            cap_h,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(None),
        );
        for (param, value) in [
            (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
            (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, param, value.cast_signed());
        }
        gl.bind_texture(glow::TEXTURE_2D, None);

        let fbo = match gl.create_framebuffer() {
            Ok(fbo) => fbo,
            Err(e) => {
                gl.delete_texture(tex);
                return Err(PlayerError::Gl(format!("framebuffer: {e}")));
            }
        };
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
        gl.framebuffer_texture_2d(
            glow::FRAMEBUFFER,
            glow::COLOR_ATTACHMENT0,
            glow::TEXTURE_2D,
            Some(tex),
            0,
        );
        let complete = gl.check_framebuffer_status(glow::FRAMEBUFFER) == glow::FRAMEBUFFER_COMPLETE;
        if complete {
            // egui's painter has scissoring on; a clear honors it, so it has
            // to come off for this to reach the whole texture. (The caller
            // turns it off for mpv anyway, and back on before drawing.)
            gl.disable(glow::SCISSOR_TEST);
            gl.clear_color(0.0, 0.0, 0.0, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
        }
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        if !complete {
            gl.delete_framebuffer(fbo);
            gl.delete_texture(tex);
            return Err(PlayerError::Gl(format!(
                "framebuffer incomplete at {cap_w}x{cap_h}"
            )));
        }
        Target {
            fbo,
            tex,
            cap_w,
            cap_h,
        }
    };

    if let Some(old) = slot.replace(new_target) {
        // SAFETY: same context, same thread that created `old`; nothing else
        // holds its names (the only reader is `Blit::draw`, later this same
        // callback, against whatever `slot` holds by then).
        unsafe {
            gl.delete_framebuffer(old.fbo);
            gl.delete_texture(old.tex);
        }
    }
    Ok(true)
}

/// The shader + quad that draws a [`Target`]'s picture into egui's
/// framebuffer.
pub(super) struct Blit {
    program: glow::Program,
    vao: glow::VertexArray,
    _vbo: glow::Buffer,
    u_tex: Option<glow::UniformLocation>,
    u_alpha: Option<glow::UniformLocation>,
    u_uv_scale: Option<glow::UniformLocation>,
    u_uv_max: Option<glow::UniformLocation>,
}

impl Blit {
    #[allow(
        unsafe_code,
        reason = "player FFI: plain glow shader/VAO setup in egui's GL context"
    )]
    pub(super) fn new(gl: &glow::Context) -> Result<Self, PlayerError> {
        // SAFETY: called from inside egui_glow's PaintCallback with a live,
        // current GL context; all handles end up owned by the returned
        // `Blit`.
        unsafe {
            let vs = compile_shader(gl, glow::VERTEX_SHADER, BLIT_VERT)?;
            let fs = compile_shader(gl, glow::FRAGMENT_SHADER, BLIT_FRAG)?;
            let program = gl
                .create_program()
                .map_err(|e| PlayerError::Gl(format!("program: {e}")))?;
            gl.attach_shader(program, vs);
            gl.attach_shader(program, fs);
            gl.bind_attrib_location(program, 0, "a_pos");
            gl.bind_attrib_location(program, 1, "a_uv");
            gl.link_program(program);
            gl.delete_shader(vs);
            gl.delete_shader(fs);
            if !gl.get_program_link_status(program) {
                return Err(PlayerError::Gl(gl.get_program_info_log(program)));
            }

            #[rustfmt::skip]
            let verts: [f32; 16] = [
                -1.0,  1.0, 0.0, 1.0,
                 1.0,  1.0, 1.0, 1.0,
                -1.0, -1.0, 0.0, 0.0,
                 1.0, -1.0, 1.0, 0.0,
            ];
            let vao = gl
                .create_vertex_array()
                .map_err(|e| PlayerError::Gl(format!("vao: {e}")))?;
            let vbo = gl
                .create_buffer()
                .map_err(|e| PlayerError::Gl(format!("vbo: {e}")))?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            let bytes = std::slice::from_raw_parts(
                verts.as_ptr().cast::<u8>(),
                std::mem::size_of_val(&verts),
            );
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STATIC_DRAW);
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 16, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, 16, 8);
            gl.bind_vertex_array(None);

            Ok(Self {
                u_tex: gl.get_uniform_location(program, "u_tex"),
                u_alpha: gl.get_uniform_location(program, "u_alpha"),
                u_uv_scale: gl.get_uniform_location(program, "u_uv_scale"),
                u_uv_max: gl.get_uniform_location(program, "u_uv_max"),
                program,
                vao,
                _vbo: vbo,
            })
        }
    }

    /// Draws `target`'s picture — the `rendered` (w, h) pixels mpv last
    /// filled — over the whole current viewport, at `alpha`. Stretches if
    /// the viewport is a different size than `rendered`.
    #[allow(
        unsafe_code,
        reason = "player FFI: one textured-quad draw in egui's GL context"
    )]
    pub(super) fn draw(
        &self,
        gl: &glow::Context,
        target: &Target,
        rendered: (i32, i32),
        alpha: f32,
    ) {
        // Texture sizes are far below f32's exact-integer range (2^24).
        #[allow(
            clippy::cast_precision_loss,
            reason = "texture pixel sizes are far below f32's exact-integer range"
        )]
        let (w, h, cap_w, cap_h) = (
            rendered.0 as f32,
            rendered.1 as f32,
            target.cap_w as f32,
            target.cap_h as f32,
        );
        // SAFETY: standard glow draw sequence into whatever framebuffer the
        // caller has bound, with a live current context; `target.tex` was
        // created in this same context and is still alive (owned by the
        // caller's `Target`).
        unsafe {
            gl.use_program(Some(self.program));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(target.tex));
            gl.uniform_1_i32(self.u_tex.as_ref(), 0);
            gl.uniform_1_f32(self.u_alpha.as_ref(), alpha);
            gl.uniform_2_f32(self.u_uv_scale.as_ref(), w / cap_w, h / cap_h);
            gl.uniform_2_f32(self.u_uv_max.as_ref(), (w - 0.5) / cap_w, (h - 0.5) / cap_h);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            gl.bind_vertex_array(Some(self.vao));
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            gl.bind_vertex_array(None);
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.use_program(None);
        }
    }
}

#[allow(unsafe_code, reason = "player FFI: plain glow shader compile")]
fn compile_shader(gl: &glow::Context, kind: u32, src: &str) -> Result<glow::Shader, PlayerError> {
    // SAFETY: standard glow shader-compile sequence with a current context;
    // `shader` is owned by the caller afterward (or deleted on the error
    // path).
    unsafe {
        let shader = gl
            .create_shader(kind)
            .map_err(|e| PlayerError::Gl(format!("shader: {e}")))?;
        gl.shader_source(shader, src);
        gl.compile_shader(shader);
        if gl.get_shader_compile_status(shader) {
            Ok(shader)
        } else {
            let log = gl.get_shader_info_log(shader);
            gl.delete_shader(shader);
            Err(PlayerError::Gl(format!("compile: {log}")))
        }
    }
}

/// Resolve an OpenGL function pointer by name for mpv's internal use — mpv
/// manages its own GL state separately from the host (egui/eframe)'s own GL
/// loader, so it needs its own proc-address resolution, per libmpv's render
/// API contract.
#[allow(
    unsafe_code,
    reason = "player FFI (AGENTS.md's original sanctioned unsafe scope): \
              wglGetProcAddress/GetProcAddress are the standard Win32 GL \
              function-pointer lookup, required by libmpv's render API."
)]
pub(super) fn get_proc_address(_ctx: &(), name: &str) -> *mut std::ffi::c_void {
    let Ok(cname) = CString::new(name) else {
        return std::ptr::null_mut();
    };
    // SAFETY: `cname` is a valid, nul-terminated C string kept alive for the
    // duration of both calls; `wglGetProcAddress`/`GetProcAddress` are plain
    // Win32 queries with no other preconditions.
    unsafe {
        let p = windows_sys::Win32::Graphics::OpenGL::wglGetProcAddress(cname.as_ptr().cast());
        if p.is_some() {
            return p.map_or(std::ptr::null_mut(), |f| f as *mut std::ffi::c_void);
        }
        let module = windows_sys::Win32::System::LibraryLoader::GetModuleHandleA(
            c"opengl32.dll".as_ptr().cast(),
        );
        windows_sys::Win32::System::LibraryLoader::GetProcAddress(module, cname.as_ptr().cast())
            .map_or(std::ptr::null_mut(), |f| f as *mut std::ffi::c_void)
    }
}

#[cfg(test)]
mod tests {
    use super::quantize_capacity;

    #[test]
    fn capacity_rounds_up_to_the_next_quantum_and_never_to_zero() {
        assert_eq!(quantize_capacity(0), 512);
        assert_eq!(quantize_capacity(1), 512);
        assert_eq!(quantize_capacity(512), 512);
        assert_eq!(quantize_capacity(513), 1024);
        assert_eq!(quantize_capacity(2560), 2560);
    }
}
