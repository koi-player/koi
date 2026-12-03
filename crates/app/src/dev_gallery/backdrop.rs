//! What sits behind the gallery's specimens. Glass looks different over a
//! poster, a bright scene, a dark one, busy detail and something moving, so
//! the gallery can put each of those behind it. All generated — no network,
//! no real artwork — so a screenshot of the gallery is the same every run.

use eframe::egui::{self, Color32, Rect, TextureHandle, TextureOptions, Vec2, pos2, vec2};

use crate::dev_art;
use crate::ui::motion::{self, Policy};
use crate::ui::tokens::{color, radius};
use crate::widgets::shapes;

/// The backdrops, in the order the picker shows them.
pub(super) const LABELS: [&str; 5] = ["Posters", "Bright", "Dark", "Busy", "Moving"];

const POSTER: Vec2 = vec2(190.0, 285.0);
const POSTER_GAP: f32 = 22.0;
const HUES: [f32; 6] = [210.0, 320.0, 140.0, 40.0, 10.0, 280.0];

#[derive(Default)]
pub(super) struct Backdrop {
    posters: Vec<TextureHandle>,
}

impl Backdrop {
    fn posters(&mut self, ctx: &egui::Context) -> &[TextureHandle] {
        if self.posters.is_empty() {
            self.posters = HUES
                .iter()
                .enumerate()
                .map(|(index, hue)| {
                    ctx.load_texture(
                        format!("gallery:poster:{index}"),
                        dev_art::gradient_poster(48, 72, *hue),
                        TextureOptions::LINEAR,
                    )
                })
                .collect();
        }
        &self.posters
    }

    /// Paints backdrop number `kind` (an index into [`LABELS`]) over `rect`.
    pub(super) fn paint(&mut self, ui: &egui::Ui, rect: Rect, kind: usize) {
        let ctx = ui.ctx().clone();
        let painter = ui.painter().with_clip_rect(rect);
        painter.rect_filled(rect, 0.0, color::page());
        match kind {
            1 => shapes::fill_continuous_rect_vertical_fade(
                &painter,
                rect,
                0.0,
                Color32::from_rgb(236, 240, 248),
                Color32::from_rgb(250, 214, 170),
                rect.top(),
                rect.bottom(),
            ),
            2 => shapes::fill_continuous_rect_vertical_fade(
                &painter,
                rect,
                0.0,
                Color32::from_rgb(22, 26, 40),
                Color32::from_rgb(4, 4, 6),
                rect.top(),
                rect.bottom(),
            ),
            3 => paint_busy(&painter, rect),
            4 => {
                // A slow drift standing in for video. It stops with the
                // motion clock, so "off" and "paused" give a still picture.
                #[allow(clippy::cast_possible_truncation, reason = "wrapped to one tile")]
                let drift =
                    (motion::now(&ctx) * 40.0).rem_euclid(f64::from(POSTER.x + POSTER_GAP)) as f32;
                self.paint_posters(&ctx, &painter, rect, drift);
                if motion::policy(&ctx) != Policy::Off && !motion::settings(&ctx).paused {
                    ctx.request_repaint();
                }
            }
            _ => self.paint_posters(&ctx, &painter, rect, 0.0),
        }
    }

    fn paint_posters(
        &mut self,
        ctx: &egui::Context,
        painter: &egui::Painter,
        rect: Rect,
        drift: f32,
    ) {
        let posters = self.posters(ctx);
        if posters.is_empty() {
            return;
        }
        let step = POSTER + Vec2::splat(POSTER_GAP);
        let mut row = 0_usize;
        let mut y = rect.top() + POSTER_GAP;
        while y < rect.bottom() {
            let mut column = 0_usize;
            let mut x = rect.left() + POSTER_GAP - drift;
            while x < rect.right() {
                let texture = &posters[(row * 2 + column) % posters.len()];
                shapes::paint_continuous_texture(
                    painter,
                    Rect::from_min_size(pos2(x, y), POSTER),
                    radius::CARD,
                    texture.id(),
                );
                x += step.x;
                column += 1;
            }
            y += step.y;
            row += 1;
        }
    }
}

/// Small saturated tiles with hairlines between them: fine detail for the
/// glass to bend.
fn paint_busy(painter: &egui::Painter, rect: Rect) {
    const TILE: f32 = 26.0;
    let mut row = 0_u32;
    let mut y = rect.top();
    while y < rect.bottom() {
        let mut column = 0_u32;
        let mut x = rect.left();
        while x < rect.right() {
            // A fixed scramble of the cell's position: the same picture
            // every run.
            let seed =
                (row.wrapping_mul(73) ^ column.wrapping_mul(151)).wrapping_mul(2_654_435_761);
            let [red, green, blue, _] = seed.to_le_bytes();
            let tile = Rect::from_min_size(pos2(x, y), Vec2::splat(TILE - 1.0));
            painter.rect_filled(
                tile,
                3.0,
                Color32::from_rgb(red / 2 + 40, green / 2 + 40, blue / 2 + 60),
            );
            x += TILE;
            column += 1;
        }
        y += TILE;
        row += 1;
    }
}
