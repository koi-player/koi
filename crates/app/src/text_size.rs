//! How large text is (Settings → Appearance, features/0032): five steps
//! around the size the app was designed at, after Apple's Dynamic Type. It
//! scales every role on the type scale (`ui::tokens::text`); layouts that
//! are measured from lines of text grow with it.

use serde::{Deserialize, Serialize};

use crate::ui::tokens::text;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum TextSize {
    Smaller,
    #[default]
    Default,
    Larger,
    EvenLarger,
    Largest,
}

impl TextSize {
    pub(crate) const ALL: [Self; 5] = [
        Self::Smaller,
        Self::Default,
        Self::Larger,
        Self::EvenLarger,
        Self::Largest,
    ];

    fn step(self) -> (f32, &'static str) {
        let at = Self::ALL.iter().position(|s| *s == self).unwrap_or(1);
        text::STEPS[at]
    }

    /// What every text size is multiplied by.
    pub(crate) fn scale(self) -> f32 {
        self.step().0
    }

    /// Its name, as Settings says it.
    pub(crate) fn name(self) -> &'static str {
        self.step().1
    }
}

/// Makes `size` the one text is drawn at from the next frame on.
pub(crate) fn apply(ctx: &eframe::egui::Context, size: TextSize) {
    if (text::scale() - size.scale()).abs() > f32::EPSILON {
        text::set_scale(size.scale());
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each step has its own factor, growing, with the default at 1.
    #[test]
    fn the_steps_grow_from_the_default() {
        assert!((TextSize::Default.scale() - 1.0).abs() < f32::EPSILON);
        for pair in TextSize::ALL.windows(2) {
            assert!(pair[0].scale() < pair[1].scale());
        }
    }
}
