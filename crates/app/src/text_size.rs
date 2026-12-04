//! How large text is (Settings → Appearance, features/0032): five steps
//! around the size the app was designed at, after Apple's Dynamic Type. It
//! scales every role on the type scale (`ui::tokens::text`); layouts that
//! are measured from lines of text grow with it.

pub(crate) use koi_config::TextSize;

use crate::ui::tokens::text;

/// What every text size is multiplied by: its step on the type scale.
fn scale(size: TextSize) -> f32 {
    let at = TextSize::ALL.iter().position(|s| *s == size).unwrap_or(1);
    text::STEPS[at].0
}

/// Makes `size` the one text is drawn at from the next frame on.
pub(crate) fn apply(ctx: &eframe::egui::Context, size: TextSize) {
    if (text::scale() - scale(size)).abs() > f32::EPSILON {
        text::set_scale(scale(size));
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each step has its own factor, growing, with the default at 1.
    #[test]
    fn the_steps_grow_from_the_default() {
        assert!((scale(TextSize::Default) - 1.0).abs() < f32::EPSILON);
        for pair in TextSize::ALL.windows(2) {
            assert!(scale(pair[0]) < scale(pair[1]));
        }
    }
}
