//! A glass pill between the two pills of the controls with the scores and
//! "Ends at 21:47", the time the video finishes if it plays on from here.
//! The scores are the community score with IMDb's mark and the critics'
//! with Rotten Tomatoes'. Each is a switch in Settings → Playback.

use eframe::egui::{self, Align2, Color32, Rect, Vec2, pos2};

use super::{Shown, cinema, parts};
use crate::ui::components::toolbar::GlassGroup;
use crate::ui::label;
use crate::ui::marks::{self, Mark};
use crate::ui::tokens::{color, home as home_tokens, text};

/// Narrower than this and the pills leave no room between them.
const LEAST_WIDTH: f32 = 1100.0;
/// Room inside the pill at each end, and between its parts.
const PAD: f32 = 18.0;
const GAP: f32 = 16.0;
/// Room between a mark and its score.
const MARK_GAP: f32 = 6.0;

/// One part of the pill.
enum Part {
    /// A site's mark and a score.
    Score(Mark, String),
    Words(String),
}

/// "Ends at 21:47": when the rest of the video, at its speed, is over.
fn ends_at(shown: &Shown<'_>) -> Option<String> {
    let now = shown.now;
    if now.duration <= 0.0 {
        return None;
    }
    let speed = if now.speed > 0.0 { now.speed } else { 1.0 };
    let left = ((now.duration - now.position) / speed).max(0.0);
    crate::ui::clock::ends_at(left).map(|time| format!("Ends at {time}"))
}

/// What to show, in order.
fn parts_of(shown: &Shown<'_>) -> Vec<Part> {
    let mut parts = Vec::new();
    if shown.show_rating {
        if let Some(score) = shown.community {
            parts.push(Part::Score(Mark::Imdb, format!("{score:.1}")));
        }
        if let Some(score) = shown.critic {
            let mark = if score >= home_tokens::FRESH_FROM {
                Mark::Fresh
            } else {
                Mark::Rotten
            };
            parts.push(Part::Score(mark, format!("{score:.0}%")));
        }
    }
    if shown.show_ends_at
        && let Some(words) = ends_at(shown)
    {
        parts.push(Part::Words(words));
    }
    parts
}

/// The pill, centred on the pills' line `middle`.
pub(super) fn show(ui: &mut egui::Ui, rect: Rect, shown: &Shown<'_>, middle: f32) {
    if rect.width() < LEAST_WIDTH {
        return;
    }
    let parts = parts_of(shown);
    if parts.is_empty() {
        return;
    }
    let ctx = ui.ctx().clone();
    let font = text::body();
    // Each part's width, the marks as they will be drawn.
    let widths: Vec<f32> = parts
        .iter()
        .map(|part| match part {
            Part::Score(mark, score) => {
                let mark_w = marks::texture(&ctx, *mark, home_tokens::RATING_MARK)
                    .map_or(0.0, |(_, size)| size.x + MARK_GAP);
                mark_w + label::measure(ui, score, font.clone()).x
            }
            Part::Words(words) => label::measure(ui, words, font.clone()).x,
        })
        .collect();
    #[allow(clippy::cast_precision_loss, reason = "a handful of parts")]
    let between = parts.len().saturating_sub(1) as f32 * GAP;
    let width = widths.iter().sum::<f32>() + between + 2.0 * PAD;
    let height = cinema::pill_h();
    let pill = Rect::from_center_size(pos2(rect.center().x, middle), Vec2::new(width, height));
    let light = ui.scope_id().with("cinema-facts-light");
    parts::panel(
        ui,
        ui.scope_id().with("cinema-facts"),
        (pill, crate::ui::material::Glass::Regular),
        height * 0.5,
        shown.seen,
        &GlassGroup::glass_interaction(&ctx, light, pill),
    );
    let mut x = pill.left() + PAD;
    for (part, width) in parts.iter().zip(&widths) {
        match part {
            Part::Score(mark, score) => {
                let mut at = x;
                if let Some((texture, size)) = marks::texture(&ctx, *mark, home_tokens::RATING_MARK)
                {
                    let place = Rect::from_min_size(pos2(at, middle - size.y * 0.5), size);
                    ui.painter().image(
                        texture.id(),
                        place,
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        Color32::WHITE.gamma_multiply(shown.seen),
                    );
                    at += size.x + MARK_GAP;
                }
                let _ = label::draw(
                    ui.painter(),
                    pos2(at, middle),
                    Align2::LEFT_CENTER,
                    score,
                    font.clone(),
                    color::primary().gamma_multiply(shown.seen),
                );
            }
            Part::Words(words) => {
                let _ = label::draw(
                    ui.painter(),
                    pos2(x, middle),
                    Align2::LEFT_CENTER,
                    words,
                    font.clone(),
                    color::secondary().gamma_multiply(shown.seen),
                );
            }
        }
        x += width + GAP;
    }
}
