//! The development build's tag: a small label in the window's bottom-left
//! corner saying "Development build: <name> · <version>", so builds of
//! different branches running side by side can be told apart.
//!
//! The name is `KOI_BUILD_NAME` in the `.env.worktree` of the checkout the
//! program was built in, read when it starts ([`name`]), or what
//! `KOI_BUILD_NAME` held when it was compiled, which wins:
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

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The name given to this build, if any. It also names the build's copy of
/// the installed Koi's settings (`main.rs`). Read once: first in `main`,
/// before the window exists.
pub(crate) fn name() -> Option<&'static str> {
    static NAME: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    NAME.get_or_init(|| {
        let named = |name: &str| Some(name.trim().to_owned()).filter(|name| !name.is_empty());
        option_env!("KOI_BUILD_NAME")
            .and_then(named)
            .or_else(|| (!crate::config::OFFICIAL).then(from_worktree).flatten())
    })
    .as_deref()
}

/// `KOI_BUILD_NAME` in the `.env.worktree` of the checkout this program is
/// in: the first folder above it that has one (`target\<profile>\koi.exe`
/// is two below the checkout). `KEY=value` lines, `#` for a comment.
#[expect(
    clippy::disallowed_methods,
    reason = "read once, at start-up, before the window exists (`name`)"
)]
fn from_worktree() -> Option<String> {
    crate::ui_thread::must_not_block("reading the checkout's .env.worktree");
    let exe = std::env::current_exe().ok()?;
    let text = exe
        .ancestors()
        .skip(1)
        .take(5)
        .find_map(|dir| std::fs::read_to_string(dir.join(".env.worktree")).ok())?;
    text.lines()
        .map(str::trim)
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once('='))
        .find(|(key, _)| key.trim() == "KOI_BUILD_NAME")
        .map(|(_, value)| {
            let value = value.trim();
            value
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .unwrap_or(value)
                .to_owned()
        })
        .filter(|value| !value.is_empty())
}

/// How far from the window's corner, and around the words.
const MARGIN: f32 = 8.0;
const PAD: Vec2 = Vec2::new(8.0, 4.0);

/// What the tag says.
fn words() -> String {
    match name() {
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
