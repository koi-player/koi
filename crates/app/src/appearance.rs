//! Dark or light (Settings → Appearance, features/0033). Dark is the
//! default: Koi is for watching films, and a dark page keeps the posters
//! and the picture in front. Light, or following Windows' app mode, is a
//! choice.
//!
//! What it changes is in `ui::tokens::color`: the page, the text colours,
//! the washes and tracks, and Regular glass, which is lifted toward white
//! instead of dimmed. Words and controls over a picture or video stay
//! white on dark in both modes.

use eframe::egui;
use serde::{Deserialize, Serialize};

use crate::ui::tokens::color::{self, Appearance};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Mode {
    #[default]
    Dark,
    Light,
    /// Whatever Windows' app mode is, changing when it does.
    System,
}

impl Mode {
    pub(crate) const ALL: [Self; 3] = [Self::Dark, Self::Light, Self::System];

    /// What it comes to now, given what Windows says (`None`: unknown).
    fn resolve(self, system: Option<egui::Theme>) -> Appearance {
        match (self, system) {
            (Self::Light, _) | (Self::System, Some(egui::Theme::Light)) => Appearance::Light,
            _ => Appearance::Dark,
        }
    }
}

/// Makes `mode` the one drawn from the next frame on. Cheap when nothing
/// changed: called every frame, so following Windows takes effect as soon
/// as its mode changes.
pub(crate) fn apply(ctx: &egui::Context, mode: Mode) {
    let appearance = dev_override().unwrap_or_else(|| mode.resolve(ctx.system_theme()));
    if color::appearance() != appearance {
        color::set_appearance(appearance);
        set_visuals(ctx);
        ctx.request_repaint();
    }
}

/// A dev-tools build started with `KOI_APPEARANCE=light` (or `dark`) draws
/// in that mode whatever the config says, so a scenario can look at either
/// without touching the saved settings (docs/14 §14.7). Read once.
fn dev_override() -> Option<Appearance> {
    #[cfg(debug_assertions)]
    {
        static CHOSEN: std::sync::OnceLock<Option<Appearance>> = std::sync::OnceLock::new();
        *CHOSEN.get_or_init(|| {
            match std::env::var("KOI_APPEARANCE")
                .ok()?
                .trim()
                .to_ascii_lowercase()
                .as_str()
            {
                "light" => Some(Appearance::Light),
                "dark" => Some(Appearance::Dark),
                _ => None,
            }
        })
    }
    #[cfg(not(debug_assertions))]
    None
}

/// egui's own colours (its scroll bars, text cursor, selection, the
/// window behind the page) for the appearance in force.
pub(crate) fn set_visuals(ctx: &egui::Context) {
    let mut visuals = match color::appearance() {
        Appearance::Dark => egui::Visuals::dark(),
        Appearance::Light => egui::Visuals::light(),
    };
    visuals.panel_fill = color::page();
    visuals.window_fill = color::page();
    visuals.extreme_bg_color = color::page();
    visuals.override_text_color = Some(color::primary());
    ctx.set_visuals(visuals);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Dark unless light is chosen, or Windows is light and followed.
    #[test]
    fn dark_unless_chosen() {
        assert_eq!(Mode::default(), Mode::Dark);
        assert_eq!(
            Mode::Dark.resolve(Some(egui::Theme::Light)),
            Appearance::Dark
        );
        assert_eq!(Mode::Light.resolve(None), Appearance::Light);
        assert_eq!(
            Mode::System.resolve(Some(egui::Theme::Light)),
            Appearance::Light
        );
        assert_eq!(Mode::System.resolve(None), Appearance::Dark);
    }
}
