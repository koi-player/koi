//! A glass pill between the two pills of the controls with "Ends at
//! 21:47", the time the video finishes if it plays on from here (a switch
//! in Settings → Playback). The ratings are on the pause screen, not
//! here: the controls come up to steer, and logos beside play and seek are
//! noise.

use eframe::egui::{self, Align2, Rect, Vec2, pos2};

use super::{Shown, cinema, parts};
use crate::ui::components::toolbar::GlassGroup;
use crate::ui::label;
use crate::ui::tokens::{color, text};

/// Narrower than this and the pills leave no room between them.
const LEAST_WIDTH: f32 = 1100.0;
/// Room inside the pill at each end.
const PAD: f32 = 18.0;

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

/// The pill, centred on the pills' line `middle`.
pub(super) fn show(ui: &mut egui::Ui, rect: Rect, shown: &Shown<'_>, middle: f32) {
    if rect.width() < LEAST_WIDTH || !shown.show_ends_at {
        return;
    }
    let Some(words) = ends_at(shown) else {
        return;
    };
    let ctx = ui.ctx().clone();
    let font = text::body();
    let width = label::measure(ui, &words, font.clone()).x + 2.0 * PAD;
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
    let _ = label::draw(
        ui.painter(),
        pos2(pill.left() + PAD, middle),
        Align2::LEFT_CENTER,
        &words,
        font,
        color::secondary().gamma_multiply(shown.seen),
    );
}
