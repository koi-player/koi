//! The picture memory readout (dev menu → Art loading): what the artwork
//! holds on the graphics card against what is kept before the pictures
//! drawn longest ago are let go, split by size, with what is Home's, on
//! screen, loaded ahead of need, loading and let go. Below it, every texture egui
//! holds (the artwork, the font atlas, the glass's), for scale. Video
//! frames live in mpv's own memory and are not counted. Drawn with egui's
//! own widgets: a tool, not part of the app.

#![cfg(debug_assertions)]
#![allow(
    clippy::cast_precision_loss,
    reason = "byte counts shown in megabytes, to one decimal"
)]

use std::time::Duration;

use eframe::egui::{self, Color32};

use crate::images::{ArtMemory, ImageStore};

const TEXT: Color32 = Color32::from_gray(230);
const DIM: Color32 = Color32::from_gray(150);
const SMALL: Color32 = Color32::from_rgb(90, 160, 240);
const LARGE: Color32 = Color32::from_rgb(240, 160, 70);
const TRACK: Color32 = Color32::from_gray(60);

fn mb(bytes: usize) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

/// Draws the readout, where it was last dragged to. Call once a frame
/// while it is switched on.
pub(crate) fn show(ctx: &egui::Context, images: &ImageStore) {
    let memory = images.memory();
    let all_textures: usize = ctx
        .tex_manager()
        .read()
        .allocated()
        .map(|(_, meta)| meta.bytes_used())
        .sum();
    let held = memory.small.1 + memory.large.1;
    crate::ui::popup::area(egui::Id::unique("dev_memory_readout"))
        .default_pos([16.0, 120.0])
        .order(egui::Order::Tooltip)
        .movable(true)
        .constrain(true)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_black_alpha(200))
                .corner_radius(6.0)
                .inner_margin(egui::Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let line = |ui: &mut egui::Ui, text: String, color: Color32| {
                        ui.label(
                            egui::RichText::new(text)
                                .monospace()
                                .color(color)
                                .size(12.0),
                        );
                    };
                    line(
                        ui,
                        format!(
                            "pictures {:>6.1} / {:.0} MB",
                            mb(held),
                            mb(memory.keep_bytes)
                        ),
                        TEXT,
                    );
                    bar(ui, &memory);
                    for (text, color) in details(&memory, all_textures) {
                        line(ui, text, color);
                    }
                });
        });
    // The figures change as pictures arrive and go, without a frame asked
    // for by anything else.
    ctx.request_repaint_after(Duration::from_millis(500));
}

/// The lines under the bar, each with its colour.
fn details(memory: &ArtMemory, all_textures: usize) -> Vec<(String, Color32)> {
    let pair = |words: &str, (count, bytes): (usize, usize)| {
        format!("{words:<10}{count:>4}  {:>6.1} MB", mb(bytes))
    };
    let last = memory
        .last_let_go
        .map_or_else(|| "never".to_owned(), |secs| format!("{secs:.0} s ago"));
    vec![
        (pair("small", memory.small), SMALL),
        (pair("large", memory.large), LARGE),
        (pair("home", memory.home), DIM),
        (pair("on screen", memory.on_screen), DIM),
        (pair("previews", memory.previews), DIM),
        (pair("covered", memory.covered), DIM),
        (pair("blurs", memory.placeholders), DIM),
        (
            format!(
                "loading {}   let go {} (waiting {})",
                memory.loading, memory.let_go, memory.gone
            ),
            DIM,
        ),
        (format!("last let go  {last}"), DIM),
        (
            format!("all egui textures {:>6.1} MB", mb(all_textures)),
            DIM,
        ),
    ]
}

/// The kept amount as a bar: small pictures, then large ones, on a track as
/// long as what is kept before letting go.
fn bar(ui: &mut egui::Ui, memory: &ArtMemory) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(200.0, 6.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 3.0, TRACK);
    let whole = memory.keep_bytes.max(1) as f32;
    let small = (memory.small.1 as f32 / whole).min(1.0) * rect.width();
    let large = (memory.large.1 as f32 / whole).min(1.0) * rect.width();
    let small_rect = egui::Rect::from_min_size(rect.min, egui::vec2(small, rect.height()));
    painter.rect_filled(small_rect, 3.0, SMALL);
    let large_rect = egui::Rect::from_min_size(
        egui::pos2(rect.min.x + small, rect.min.y),
        egui::vec2(large.min(rect.width() - small), rect.height()),
    );
    painter.rect_filled(large_rect, 3.0, LARGE);
}
