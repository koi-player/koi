//! The development build's tag: a small label in the window's bottom-left
//! corner saying "Development build: <name> · <version>", so builds of
//! different branches running side by side can be told apart.
//!
//! The name is what `KOI_BUILD_NAME` held when the build was compiled:
//!
//! ```text
//! $env:KOI_BUILD_NAME = "Toolbar redesign"; cargo run --release -p koi
//! ```
//!
//! Official builds (`config::OFFICIAL`) never show it. It takes no clicks,
//! and fades nearly away while the pointer is near it, so it never covers
//! what is under it.

use eframe::egui::{self, Color32, LayerId, Order, Rect, Vec2, pos2};

use crate::ui::motion::{self, Preset};
use crate::ui::tokens::{color, text};

/// The name given to this build, if any.
const NAME: Option<&str> = option_env!("KOI_BUILD_NAME");
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// How far from the window's corner, and around the words.
const MARGIN: f32 = 8.0;
const PAD: Vec2 = Vec2::new(8.0, 4.0);

/// What the tag says.
fn words() -> String {
    match NAME.map(str::trim).filter(|name| !name.is_empty()) {
        Some(name) => format!("Development build: {name} · {VERSION}"),
        None => format!("Development build: unnamed (set KOI_BUILD_NAME) · {VERSION}"),
    }
}

/// Draws the tag over everything, on development builds only.
pub(crate) fn show(ctx: &egui::Context) {
    if crate::config::OFFICIAL || cfg!(test) {
        return;
    }
    let painter = ctx.layer_painter(LayerId::new(
        Order::Tooltip,
        egui::Id::unique("koi.dev_tag"),
    ));
    let galley = painter.layout_no_wrap(words(), text::caption(), color::on_picture::PRIMARY);
    let screen = ctx.content_rect();
    let rect = Rect::from_min_size(
        pos2(
            screen.left() + MARGIN,
            screen.bottom() - MARGIN - galley.size().y - 2.0 * PAD.y,
        ),
        galley.size() + 2.0 * PAD,
    );
    // Out of the way while the pointer is near: nearly gone, not moved.
    let near = ctx
        .pointer_hover_pos()
        .is_some_and(|at| rect.expand(24.0).contains(at));
    let shown = motion::animate(
        ctx,
        egui::Id::unique("koi.dev_tag.shown"),
        if near { 0.15 } else { 0.85 },
        Preset::Fade,
    );
    painter.rect_filled(
        rect,
        rect.height() * 0.5,
        Color32::from_black_alpha(170).gamma_multiply(shown),
    );
    painter.galley_with_override_text_color(
        rect.min + PAD,
        galley,
        color::on_picture::PRIMARY.gamma_multiply(shown),
    );
}
