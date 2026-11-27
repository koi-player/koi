//! The picture behind the glass: one texture as large as the window, which
//! every glass panel reads (ADR-0010, docs/17 §17.7).
//!
//! Level 0 of the texture is the frame as drawn so far, copied in piece by
//! piece as groups of panels need it ([`super::plan`] decides which pieces
//! and when). Levels 1 and up are that picture blurred, each half the size
//! of the one before — the texture's own mip levels, so a shader reads any
//! amount of blur with one `textureLod`.
//!
//! The levels are not made with `glGenerateMipmap`. That averages plain
//! 2×2 blocks, which is what made frosted glass look pixelated; and it can
//! only do the whole texture. Each level is drawn here instead, with the
//! "dual filter" downsample (Bjørge, SIGGRAPH 2015 — what KDE and Android
//! blur with): five reads, the middle one counted four times, the other
//! four half a texel out on the diagonals. It is drawn only over the area
//! just copied in. (The colours are averaged as the gamma-encoded numbers
//! the frame holds, not as light: see `readAt` in the parent's shader for
//! why.)
//!
//! Same mechanism and the same scoped `unsafe` as the parent (ADR-0005).

use std::sync::{Mutex, OnceLock};

use glow::HasContext as _;

use super::{GLASS_VERT, GlassError, gl};

/// How many blurred levels there are: the last is 1/64 of the window.
pub(super) const LEVELS: u8 = 6;

/// The texture is made in steps of this many pixels, so that a window being
/// resized gets a new one now and then and not on every frame. A multiple
/// of `2^LEVELS`, so every level's size is exactly half the one before.
const STEP: i32 = 256;

/// A rectangle of the frame in OpenGL's pixels: `x` from the left, `y` from
/// the bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Px {
    pub(super) x: i32,
    pub(super) y: i32,
    pub(super) w: i32,
    pub(super) h: i32,
}

impl Px {
    /// The part of this that is inside a frame of `screen` pixels.
    #[must_use]
    pub(super) fn on(self, screen: [i32; 2]) -> Self {
        let x0 = self.x.clamp(0, screen[0]);
        let y0 = self.y.clamp(0, screen[1]);
        let x1 = (self.x + self.w).clamp(0, screen[0]);
        let y1 = (self.y + self.h).clamp(0, screen[1]);
        Self {
            x: x0,
            y: y0,
            w: x1 - x0,
            h: y1 - y0,
        }
    }

    #[must_use]
    pub(super) fn is_empty(self) -> bool {
        self.w <= 0 || self.h <= 0
    }

    /// This area at blur level `level`: the texels of that level it
    /// touches, within a frame of `screen` pixels.
    #[must_use]
    fn at_level(self, level: u8, screen: [i32; 2]) -> Self {
        let size = 1_i32 << level;
        let x0 = self.x.div_euclid(size);
        let y0 = self.y.div_euclid(size);
        let x1 = (self.x + self.w + size - 1).div_euclid(size);
        let y1 = (self.y + self.h + size - 1).div_euclid(size);
        Self {
            x: x0,
            y: y0,
            w: x1 - x0,
            h: y1 - y0,
        }
        .on([
            (screen[0] + size - 1).div_euclid(size),
            (screen[1] + size - 1).div_euclid(size),
        ])
    }
}

const DOWN_FRAG: &str = r"
#version 140
out vec4 fragColor;
uniform sampler2D u_tex;
// xy: one pixel of the level being drawn, as a part of the texture.
// zw: the furthest into the texture that may be read — the middle of the
// window's last texel at the level being read. Past it the texture holds
// nothing of the window.
uniform vec4 u_a;

vec3 read(vec2 uv) {
    return texture(u_tex, min(uv, u_a.zw)).rgb;
}

void main() {
    vec2 uv = gl_FragCoord.xy * u_a.xy;
    // Half a pixel of this level is one texel of the level read.
    vec2 h = 0.5 * u_a.xy;
    vec3 sum = read(uv) * 4.0
        + read(uv + h)
        + read(uv - h)
        + read(uv + vec2(h.x, -h.y))
        + read(uv - vec2(h.x, -h.y));
    fragColor = vec4(sum / 8.0, 1.0);
}
";

struct Down {
    program: glow::Program,
    tex: Option<glow::UniformLocation>,
    a: Option<glow::UniformLocation>,
}

/// The texture and what draws into its levels.
pub(super) struct Backdrop {
    texture: glow::Texture,
    /// One per level, 0 included, each with that level attached.
    framebuffers: Vec<glow::Framebuffer>,
    /// The texture's own size: the window's, rounded up to [`STEP`].
    size: [i32; 2],
    down: Down,
}

static BACKDROP: OnceLock<Mutex<Option<Backdrop>>> = OnceLock::new();

/// The framebuffer egui is painting into, to put back after drawing into
/// the texture's levels. `None` is the window's own, which is what the app
/// paints into; the headless test renderer paints into one of its own and
/// says so here.
static TARGET: Mutex<Option<glow::Framebuffer>> = Mutex::new(None);

/// Says which framebuffer egui is painting into (see [`TARGET`]).
#[cfg_attr(
    not(test),
    allow(
        dead_code,
        reason = "only the headless test renderer paints off screen"
    )
)]
pub(crate) fn painting_into(framebuffer: Option<glow::Framebuffer>) {
    *TARGET
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = framebuffer;
}

fn target() -> Option<glow::Framebuffer> {
    *TARGET
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Runs `with` on the backdrop for a frame of `screen` pixels, making or
/// remaking it first if there is none or the window has outgrown it.
#[allow(unsafe_code, reason = "see the parent module's `gl` justification")]
pub(super) fn with<R>(
    gl: &glow::Context,
    screen: [i32; 2],
    with: impl FnOnce(&Backdrop) -> R,
) -> Result<R, GlassError> {
    let cell = BACKDROP.get_or_init(|| Mutex::new(None));
    let mut slot = cell
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let fits = slot
        .as_ref()
        .is_some_and(|b| b.size[0] >= screen[0] && b.size[1] >= screen[1]);
    if !fits {
        let down = match slot.take() {
            Some(old) => {
                // SAFETY: the old texture and framebuffers were made on
                // this context and are referenced nowhere else.
                unsafe { old.delete_storage(gl) };
                old.down
            }
            // SAFETY: a live, current GL context (a paint callback).
            None => unsafe { Down::new(gl)? },
        };
        let size = [stepped(screen[0]), stepped(screen[1])];
        // SAFETY: as above.
        *slot = Some(unsafe { Backdrop::new(gl, size, down)? });
    }
    slot.as_ref()
        .map(with)
        .ok_or_else(|| GlassError::Alloc("backdrop".to_owned()))
}

fn stepped(pixels: i32) -> i32 {
    (pixels.max(1) + STEP - 1) / STEP * STEP
}

impl Down {
    #[allow(unsafe_code, reason = "see the parent module's `gl` justification")]
    unsafe fn new(gl: &glow::Context) -> Result<Self, GlassError> {
        // SAFETY: the caller's contract — a live, current GL context.
        unsafe {
            let vs = gl::compile_shader(gl, glow::VERTEX_SHADER, GLASS_VERT, "vertex")?;
            let fs = match gl::compile_shader(gl, glow::FRAGMENT_SHADER, DOWN_FRAG, "blur") {
                Ok(fs) => fs,
                Err(err) => {
                    gl.delete_shader(vs);
                    return Err(err);
                }
            };
            // Deletes both shaders, and the program if linking fails.
            let program = gl::link_program(gl, vs, fs)?;
            Ok(Self {
                program,
                tex: gl.get_uniform_location(program, "u_tex"),
                a: gl.get_uniform_location(program, "u_a"),
            })
        }
    }
}

impl Backdrop {
    /// Makes the texture with all its levels, and a framebuffer on each.
    /// Every texel is defined — cleared to black — before anything reads
    /// it: storage left as the driver hands it out has shown through as a
    /// stray seam before (docs/13 L-0007).
    #[allow(unsafe_code, reason = "see the parent module's `gl` justification")]
    #[allow(
        clippy::cast_possible_wrap,
        reason = "GL enum constants are small, fixed values that always fit in i32"
    )]
    unsafe fn new(gl: &glow::Context, size: [i32; 2], down: Down) -> Result<Self, GlassError> {
        // SAFETY: the caller's contract — a live, current GL context. What
        // is made here is owned by the returned value; on an error path it
        // is deleted again.
        unsafe {
            let texture = gl
                .create_texture()
                .map_err(|e| GlassError::Alloc(format!("backdrop texture: {e}")))?;
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            for (name, value) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
            }
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_BASE_LEVEL, 0);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAX_LEVEL, i32::from(LEVELS));
            for level in 0..=LEVELS {
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    i32::from(level),
                    glow::RGBA8 as i32,
                    size[0] >> level,
                    size[1] >> level,
                    0,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(None),
                );
            }

            let mut made = Self {
                texture,
                framebuffers: Vec::with_capacity(usize::from(LEVELS) + 1),
                size,
                down,
            };
            gl.disable(glow::SCISSOR_TEST);
            gl.clear_color(0.0, 0.0, 0.0, 1.0);
            for level in 0..=LEVELS {
                let framebuffer = match gl.create_framebuffer() {
                    Ok(framebuffer) => framebuffer,
                    Err(e) => {
                        gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, target());
                        made.delete_storage(gl);
                        gl.delete_program(made.down.program);
                        return Err(GlassError::Alloc(format!("backdrop framebuffer: {e}")));
                    }
                };
                made.framebuffers.push(framebuffer);
                gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(framebuffer));
                gl.framebuffer_texture_2d(
                    glow::DRAW_FRAMEBUFFER,
                    glow::COLOR_ATTACHMENT0,
                    glow::TEXTURE_2D,
                    Some(texture),
                    i32::from(level),
                );
                gl.clear(glow::COLOR_BUFFER_BIT);
            }
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, target());
            gl.enable(glow::SCISSOR_TEST);
            Ok(made)
        }
    }

    #[allow(unsafe_code, reason = "see the parent module's `gl` justification")]
    unsafe fn delete_storage(&self, gl: &glow::Context) {
        // SAFETY: the caller's contract — these were made on this context
        // and nothing else refers to them.
        unsafe {
            for &framebuffer in &self.framebuffers {
                gl.delete_framebuffer(framebuffer);
            }
            gl.delete_texture(self.texture);
        }
    }

    /// One over the texture's size: what turns a pixel into a place in it.
    #[allow(
        clippy::cast_precision_loss,
        reason = "pixel sizes, far inside f32's exact range"
    )]
    #[must_use]
    pub(super) fn texel(&self) -> (f32, f32) {
        (1.0 / self.size[0] as f32, 1.0 / self.size[1] as f32)
    }

    /// Copies `area` of the frame being drawn into the picture, and leaves
    /// the texture bound.
    #[allow(unsafe_code, reason = "see the parent module's `gl` justification")]
    pub(super) unsafe fn capture(&self, gl: &glow::Context, area: Px) {
        if area.is_empty() {
            return;
        }
        // SAFETY: the caller's contract — a live, current GL context, with
        // the frame being painted as the read framebuffer.
        unsafe {
            gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
            gl.copy_tex_sub_image_2d(
                glow::TEXTURE_2D,
                0,
                area.x,
                area.y,
                area.x,
                area.y,
                area.w,
                area.h,
            );
        }
    }

    /// Blurs `area` of the picture into the first `levels` levels, each
    /// from the one before. Leaves blending off and the scissor and the
    /// viewport changed: the caller sets them for what it draws next.
    #[allow(unsafe_code, reason = "see the parent module's `gl` justification")]
    #[allow(
        clippy::cast_precision_loss,
        reason = "pixel sizes, far inside f32's exact range"
    )]
    pub(super) unsafe fn blur(
        &self,
        gl: &glow::Context,
        quad: glow::VertexArray,
        area: Px,
        levels: u8,
        screen: [i32; 2],
    ) {
        let levels = levels.min(LEVELS);
        if levels == 0 || area.is_empty() {
            return;
        }
        // SAFETY: the caller's contract — a live, current GL context. The
        // level drawn into is never the level read: the texture is limited
        // to the one level being read for as long as each pass lasts, which
        // is what OpenGL asks for when a texture is both.
        unsafe {
            gl.disable(glow::BLEND);
            gl.enable(glow::SCISSOR_TEST);
            gl.use_program(Some(self.down.program));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
            gl.uniform_1_i32(self.down.tex.as_ref(), 0);
            gl.bind_vertex_array(Some(quad));
            for level in 1..=levels {
                let Some(&framebuffer) = self.framebuffers.get(usize::from(level)) else {
                    break;
                };
                let (w, h) = (self.size[0] >> level, self.size[1] >> level);
                let part = area.at_level(level, screen);
                if part.is_empty() {
                    break;
                }
                let read = i32::from(level) - 1;
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_BASE_LEVEL, read);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAX_LEVEL, read);
                gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(framebuffer));
                gl.viewport(0, 0, w, h);
                gl.scissor(part.x, part.y, part.w, part.h);
                // The middle of the window's last texel at the level read.
                let read_texel = (1_i32 << read) as f32;
                gl.uniform_4_f32(
                    self.down.a.as_ref(),
                    1.0 / w as f32,
                    1.0 / h as f32,
                    (screen[0] as f32 - 0.5 * read_texel).max(0.0) / self.size[0] as f32,
                    (screen[1] as f32 - 0.5 * read_texel).max(0.0) / self.size[1] as f32,
                );
                gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            }
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_BASE_LEVEL, 0);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAX_LEVEL, i32::from(LEVELS));
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, target());
            gl.bind_vertex_array(None);
        }
    }

    /// Binds the picture for a shader to read.
    #[allow(unsafe_code, reason = "see the parent module's `gl` justification")]
    pub(super) unsafe fn bind(&self, gl: &glow::Context) {
        // SAFETY: the caller's contract — a live, current GL context.
        unsafe {
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_area_is_kept_to_the_frame() {
        let screen = [1000, 600];
        let hanging = Px {
            x: -40,
            y: 560,
            w: 100,
            h: 100,
        };
        assert_eq!(
            hanging.on(screen),
            Px {
                x: 0,
                y: 560,
                w: 60,
                h: 40
            }
        );
        let outside = Px {
            x: 1200,
            y: 0,
            w: 50,
            h: 50,
        };
        assert!(outside.on(screen).is_empty());
    }

    /// A blur level is drawn over every texel the area touches — rounded
    /// outward, or a strip along its edge would keep last frame's picture.
    #[test]
    fn a_blur_level_covers_every_texel_the_area_touches() {
        let screen = [1000, 600];
        let area = Px {
            x: 101,
            y: 50,
            w: 30,
            h: 13,
        };
        assert_eq!(
            area.at_level(2, screen),
            Px {
                x: 25,
                y: 12,
                w: 8,
                h: 4
            }
        );
        // And never past the window's last texel at that level.
        let edge = Px {
            x: 990,
            y: 590,
            w: 10,
            h: 10,
        };
        let at = edge.at_level(3, screen);
        assert_eq!((at.x + at.w, at.y + at.h), (125, 75));
    }

    #[test]
    fn the_texture_grows_in_steps() {
        assert_eq!(stepped(1), 256);
        assert_eq!(stepped(256), 256);
        assert_eq!(stepped(1440), 1536);
        assert_eq!(stepped(0), 256);
    }
}
