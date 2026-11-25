//! Screenshots of the real window: a GL readback of the frame egui has just
//! painted — glass, video and all — taken from inside egui's own render
//! pass, the same raw-GL-callback pattern `widgets::glass` and `player`
//! draw with, used in reverse.
//!
//! Only the readback happens on the UI thread (it must: that is where the
//! GL context is; it costs a few milliseconds and is recorded as the
//! profiler's `screenshot` slice). Turning the pixels into a PNG on disk is
//! the results thread's job.

use eframe::egui;
use glow::HasContext as _;

use super::results::Writer;

/// Queues a readback at the very end of the frame being built; the picture
/// lands in the results directory as `<name>.png`.
pub(super) fn queue(ui: &egui::Ui, name: String, writer: Writer) {
    let screen_rect = ui.ctx().content_rect();
    let callback = egui_glow::CallbackFn::new(move |info, painter| {
        let viewport = info.viewport_in_pixels();
        let (width, height) = (viewport.width_px.max(1), viewport.height_px.max(1));
        let scope = crate::dev_perf::scope("screenshot");
        let mut pixels =
            vec![0u8; width.unsigned_abs() as usize * height.unsigned_abs() as usize * 4];
        #[allow(
            unsafe_code,
            reason = "reading the already-rendered framebuffer from inside egui_glow's own PaintCallback, the same context every other GL callback in this app draws with"
        )]
        // SAFETY: a standard glow readback into a buffer of exactly
        // width * height * 4 bytes, called from inside egui_glow's
        // PaintCallback with a live, current GL context.
        unsafe {
            painter.gl().read_pixels(
                0,
                0,
                width,
                height,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut pixels)),
            );
        }
        drop(scope);
        writer.screenshot(
            name.clone(),
            pixels,
            width.unsigned_abs(),
            height.unsigned_abs(),
        );
    });
    // On egui's topmost layer, so the readback runs after every other layer
    // has been painted and the capture shows what the window really shows.
    ui.ctx()
        .layer_painter(egui::LayerId::new(
            egui::Order::Debug,
            egui::Id::unique("scenario_screenshot"),
        ))
        .add(egui::PaintCallback {
            rect: screen_rect,
            callback: std::sync::Arc::new(callback),
        });
}
