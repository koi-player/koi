//! The renderer behind headless UI tests: paints egui's output with
//! `egui_glow` — the same painter, and so the same shaders, the app ships
//! with — into an offscreen framebuffer, and reads the pixels back.
//!
//! `egui_kittest` brings one renderer of its own, built on wgpu. It is not
//! used here (ADR-0007): it would add wgpu's whole stack to the build, and
//! it cannot run this app's paint callbacks — the glass material and the
//! video surface are raw GL — so a "screenshot" would silently lack them.
//!
//! OpenGL needs a context, and on Windows a context needs a window. So this
//! owns exactly one, **never shown** (it cannot take focus, appear in the
//! taskbar or be clicked), on one thread that every test's renderer talks to
//! over a channel: a GL context belongs to a thread, tests run on many.
//! Each [`GlowRenderer`] gets its own `egui_glow::Painter` on that thread,
//! because each test's `egui::Context` numbers its textures from zero.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock, mpsc};
use std::time::Duration;

use eframe::egui;
use glow::HasContext as _;
use image::RgbaImage;

/// What eframe clears the window to before painting when the app does not
/// say otherwise (`eframe::App::clear_color`'s default) — and this app does
/// not. Repeated here so a test frame starts from the same background.
const CLEAR_COLOR: egui::Color32 = egui::Color32::from_rgb(12, 12, 12);

/// How often the render thread looks at its hidden window's message queue
/// while no test is asking for anything.
const PUMP_INTERVAL: Duration = Duration::from_millis(50);

enum Request {
    Textures {
        renderer: u64,
        delta: egui::TexturesDelta,
    },
    Render {
        renderer: u64,
        primitives: Vec<egui::ClippedPrimitive>,
        size_px: [u32; 2],
        pixels_per_point: f32,
        reply: mpsc::Sender<Result<RgbaImage, String>>,
    },
    Dropped {
        renderer: u64,
    },
}

/// The channel to the render thread, or why there isn't one (no usable GL).
static RENDER_THREAD: OnceLock<Result<mpsc::Sender<Request>, String>> = OnceLock::new();
static NEXT_RENDERER: AtomicU64 = AtomicU64::new(0);

fn render_thread() -> Result<mpsc::Sender<Request>, String> {
    RENDER_THREAD
        .get_or_init(|| {
            let (tx, rx) = mpsc::channel();
            let (ready_tx, ready_rx) = mpsc::channel();
            std::thread::Builder::new()
                .name("ui-test-gl".to_owned())
                .spawn(move || run(&rx, &ready_tx))
                .map_err(|error| format!("couldn't start the render thread: {error}"))?;
            ready_rx
                .recv()
                .map_err(|_| "the render thread died while starting".to_owned())??;
            Ok(tx)
        })
        .clone()
}

/// One test harness's renderer. Hand it to
/// `egui_kittest::HarnessBuilder::renderer`.
pub(crate) struct GlowRenderer {
    id: u64,
}

impl GlowRenderer {
    pub(crate) fn new() -> Self {
        Self {
            id: NEXT_RENDERER.fetch_add(1, Ordering::Relaxed),
        }
    }
}

impl egui_kittest::TestRenderer for GlowRenderer {
    fn handle_delta(&mut self, delta: &mut egui::TexturesDelta) {
        // Taken, not copied: the trait hands it over to be emptied (egui
        // 0.37), and it goes to the render thread whole.
        let delta = std::mem::take(delta);
        if delta.is_empty() {
            return;
        }
        // No GL at all is reported by `render`, where it can be returned.
        if let Ok(tx) = render_thread() {
            let _ = tx.send(Request::Textures {
                renderer: self.id,
                delta,
            });
        }
    }

    fn render(
        &mut self,
        ctx: &egui::Context,
        output: &egui::FullOutput,
    ) -> Result<RgbaImage, String> {
        let pixels_per_point = ctx.pixels_per_point();
        let size = ctx.content_rect().size() * pixels_per_point;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a test window's size in pixels"
        )]
        let size_px = [size.x.round() as u32, size.y.round() as u32];
        let (reply, result) = mpsc::channel();
        render_thread()?
            .send(Request::Render {
                renderer: self.id,
                primitives: ctx.tessellate(output.shapes.clone(), pixels_per_point),
                size_px,
                pixels_per_point,
                reply,
            })
            .map_err(|_| "the render thread is gone".to_owned())?;
        result
            .recv()
            .map_err(|_| "the render thread dropped the request".to_owned())?
    }
}

impl Drop for GlowRenderer {
    fn drop(&mut self) {
        if let Some(Ok(tx)) = RENDER_THREAD.get() {
            let _ = tx.send(Request::Dropped { renderer: self.id });
        }
    }
}

/// The render thread's whole life: make the context, then serve requests.
fn run(requests: &mpsc::Receiver<Request>, ready: &mpsc::Sender<Result<(), String>>) {
    let mut context = match context::Offscreen::new() {
        Ok(context) => {
            let _ = ready.send(Ok(()));
            context
        }
        Err(error) => {
            let _ = ready.send(Err(format!(
                "no OpenGL context for headless rendering: {error}"
            )));
            return;
        }
    };
    let gl = context.gl();
    let mut painters: HashMap<u64, egui_glow::Painter> = HashMap::new();
    let mut target: Option<Target> = None;
    loop {
        match requests.recv_timeout(PUMP_INTERVAL) {
            Ok(Request::Textures {
                renderer,
                mut delta,
            }) => {
                if let Some(painter) = painter(&mut painters, &gl, renderer) {
                    for (id, images) in delta.set.drain() {
                        for image in &images {
                            painter.set_texture(id, image);
                        }
                    }
                    for id in delta.free.drain() {
                        painter.free_texture(id);
                    }
                }
            }
            Ok(Request::Render {
                renderer,
                primitives,
                size_px,
                pixels_per_point,
                reply,
            }) => {
                let image = match painter(&mut painters, &gl, renderer) {
                    Some(painter) => render(
                        &gl,
                        painter,
                        &mut target,
                        &primitives,
                        size_px,
                        pixels_per_point,
                    ),
                    None => Err("couldn't create an egui_glow painter".to_owned()),
                };
                let _ = reply.send(image);
            }
            Ok(Request::Dropped { renderer }) => {
                if let Some(mut painter) = painters.remove(&renderer) {
                    painter.destroy();
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        }
        context.pump_events();
    }
}

fn painter<'a>(
    painters: &'a mut HashMap<u64, egui_glow::Painter>,
    gl: &Arc<glow::Context>,
    renderer: u64,
) -> Option<&'a mut egui_glow::Painter> {
    match painters.entry(renderer) {
        Entry::Occupied(existing) => Some(existing.into_mut()),
        // The arguments eframe itself uses for a native window: no shader
        // prefix, version detected, dithering on (`NativeOptions` default).
        Entry::Vacant(slot) => match egui_glow::Painter::new(gl.clone(), "", None, true) {
            Ok(painter) => Some(slot.insert(painter)),
            Err(error) => {
                eprintln!("ui-test-gl: egui_glow::Painter::new failed: {error}");
                None
            }
        },
    }
}

/// The offscreen framebuffer frames are painted into.
struct Target {
    framebuffer: glow::Framebuffer,
    texture: glow::Texture,
    size_px: [u32; 2],
}

fn render(
    gl: &glow::Context,
    painter: &mut egui_glow::Painter,
    target: &mut Option<Target>,
    primitives: &[egui::ClippedPrimitive],
    size_px: [u32; 2],
    pixels_per_point: f32,
) -> Result<RgbaImage, String> {
    if size_px[0] == 0 || size_px[1] == 0 {
        return Err(format!("nothing to render at {size_px:?} pixels"));
    }
    let framebuffer = ensure_target(gl, target, size_px)?;
    // SAFETY: plain GL calls on this thread's own current context, binding
    // a framebuffer this module created on it.
    #[allow(unsafe_code, reason = "test-only GL: see the module doc")]
    unsafe {
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
    }
    // The glass draws into a texture of its own part of the way through,
    // and has to know what to come back to: not the window, here.
    crate::widgets::glass::painting_into(Some(framebuffer));
    painter.clear(size_px, CLEAR_COLOR.to_normalized_gamma_f32());
    painter.paint_primitives(size_px, pixels_per_point, primitives);
    crate::widgets::glass::painting_into(None);
    let frame = painter.read_screen_rgba(size_px);
    // SAFETY: as above; leaves the context as it was found.
    #[allow(unsafe_code, reason = "test-only GL: see the module doc")]
    unsafe {
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
    }

    let mut bytes = frame.as_raw().to_vec();
    // A window is opaque: whatever alpha the blending left behind is not
    // something a person looking at the app would see.
    for pixel in bytes.as_chunks_mut::<4>().0 {
        pixel[3] = 255;
    }
    RgbaImage::from_raw(size_px[0], size_px[1], bytes)
        .ok_or_else(|| "the frame read back had the wrong size".to_owned())
}

fn ensure_target(
    gl: &glow::Context,
    target: &mut Option<Target>,
    size_px: [u32; 2],
) -> Result<glow::Framebuffer, String> {
    if let Some(existing) = target.as_ref()
        && existing.size_px == size_px
    {
        return Ok(existing.framebuffer);
    }
    let (width, height) = (
        i32::try_from(size_px[0]).map_err(|e| e.to_string())?,
        i32::try_from(size_px[1]).map_err(|e| e.to_string())?,
    );
    // SAFETY: plain GL object creation on this thread's own current
    // context; every handle is checked, and the old target's handles (made
    // the same way) are deleted before being forgotten.
    #[allow(unsafe_code, reason = "test-only GL: see the module doc")]
    unsafe {
        if let Some(old) = target.take() {
            gl.delete_framebuffer(old.framebuffer);
            gl.delete_texture(old.texture);
        }
        let texture = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA8.cast_signed(),
            width,
            height,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(None),
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MIN_FILTER,
            glow::LINEAR.cast_signed(),
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MAG_FILTER,
            glow::LINEAR.cast_signed(),
        );
        gl.bind_texture(glow::TEXTURE_2D, None);

        let framebuffer = gl.create_framebuffer()?;
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
        gl.framebuffer_texture_2d(
            glow::FRAMEBUFFER,
            glow::COLOR_ATTACHMENT0,
            glow::TEXTURE_2D,
            Some(texture),
            0,
        );
        let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        if status != glow::FRAMEBUFFER_COMPLETE {
            gl.delete_framebuffer(framebuffer);
            gl.delete_texture(texture);
            return Err(format!("offscreen framebuffer incomplete: {status:#x}"));
        }
        *target = Some(Target {
            framebuffer,
            texture,
            size_px,
        });
        Ok(framebuffer)
    }
}

/// The hidden window and its GL context.
#[cfg(windows)]
mod context {
    use std::sync::Arc;
    use std::time::Duration;

    use glutin::config::ConfigTemplateBuilder;
    use glutin::context::{
        ContextAttributesBuilder, NotCurrentGlContext as _, PossiblyCurrentContext,
    };
    use glutin::display::{GetGlDisplay as _, GlDisplay as _};
    use glutin::surface::{Surface, SurfaceAttributesBuilder, WindowSurface};
    use glutin_winit::{ApiPreference, DisplayBuilder, GlWindow as _};
    use winit::application::ApplicationHandler;
    use winit::event::WindowEvent;
    use winit::event_loop::{ActiveEventLoop, EventLoop};
    use winit::platform::pump_events::EventLoopExtPumpEvents as _;
    use winit::platform::windows::EventLoopBuilderExtWindows as _;
    use winit::raw_window_handle::HasWindowHandle as _;
    use winit::window::{Window, WindowId};

    /// Everything that has to stay alive for `gl` to stay usable. Field
    /// order is drop order: the context goes before the surface, the
    /// surface before the window it draws to.
    pub(super) struct Offscreen {
        gl: Arc<glow::Context>,
        _context: PossiblyCurrentContext,
        _surface: Surface<WindowSurface>,
        _window: Window,
        event_loop: EventLoop<()>,
    }

    impl Offscreen {
        /// Makes the window (hidden) and a context current on the calling
        /// thread — set up the way eframe sets up the app's own, so the
        /// same shaders compile.
        pub(super) fn new() -> Result<Self, String> {
            let event_loop = EventLoop::builder()
                // Tests do not run on the process's main thread.
                .with_any_thread(true)
                .build()
                .map_err(|e| e.to_string())?;
            let attributes = Window::default_attributes()
                .with_title("JellyRS headless UI tests")
                .with_visible(false)
                .with_inner_size(winit::dpi::PhysicalSize::new(64_u32, 64_u32));
            let (window, config) = DisplayBuilder::new()
                .with_preference(ApiPreference::FallbackEgl)
                .with_window_attributes(Some(attributes))
                .build(&event_loop, ConfigTemplateBuilder::new(), |mut configs| {
                    configs
                        .next()
                        .expect("the display offers no GL framebuffer configuration")
                })
                .map_err(|e| e.to_string())?;
            let window = window.ok_or("the hidden window was not created")?;
            let display = config.display();
            let handle = window.window_handle().map_err(|e| e.to_string())?.as_raw();
            let context_attributes = ContextAttributesBuilder::new().build(Some(handle));
            // SAFETY: `handle` is the live window's, and the window is kept
            // (in the returned struct) for as long as the context is.
            #[allow(unsafe_code, reason = "test-only GL: see the parent module doc")]
            let not_current = unsafe { display.create_context(&config, &context_attributes) }
                .map_err(|e| e.to_string())?;
            let surface_attributes = window
                .build_surface_attributes(SurfaceAttributesBuilder::<WindowSurface>::new())
                .map_err(|e| e.to_string())?;
            // SAFETY: as above — the attributes carry that same live handle.
            #[allow(unsafe_code, reason = "test-only GL: see the parent module doc")]
            let surface = unsafe { display.create_window_surface(&config, &surface_attributes) }
                .map_err(|e| e.to_string())?;
            let context = not_current
                .make_current(&surface)
                .map_err(|e| e.to_string())?;
            // SAFETY: the loader is asked for symbols while the context made
            // just above is current on this thread, and that context outlives
            // the returned `glow::Context` (same struct, dropped after it).
            #[allow(unsafe_code, reason = "test-only GL: see the parent module doc")]
            let gl = unsafe {
                glow::Context::from_loader_function_cstr(|name| display.get_proc_address(name))
            };
            Ok(Self {
                gl: Arc::new(gl),
                _context: context,
                _surface: surface,
                _window: window,
                event_loop,
            })
        }

        pub(super) fn gl(&self) -> Arc<glow::Context> {
            self.gl.clone()
        }

        /// Answers whatever the OS has sent the hidden window, so it never
        /// looks hung to a program broadcasting to every window.
        pub(super) fn pump_events(&mut self) {
            let _ = self
                .event_loop
                .pump_app_events(Some(Duration::ZERO), &mut Idle);
        }
    }

    struct Idle;

    impl ApplicationHandler for Idle {
        fn resumed(&mut self, _: &ActiveEventLoop) {}
        fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
    }
}

/// Only Windows is wired up so far: winit's "event loop on any thread"
/// switch is per platform, and the other two arrive with cross-platform
/// packaging (M4).
#[cfg(not(windows))]
mod context {
    use std::sync::Arc;

    pub(super) struct Offscreen {
        gl: Arc<glow::Context>,
    }

    impl Offscreen {
        pub(super) fn new() -> Result<Self, String> {
            Err("headless rendering is only implemented for Windows so far".to_owned())
        }

        pub(super) fn gl(&self) -> Arc<glow::Context> {
            self.gl.clone()
        }

        pub(super) fn pump_events(&mut self) {}
    }
}
