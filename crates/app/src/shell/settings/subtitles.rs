//! Settings → Subtitles: which a video starts with, then how they look,
//! over a preview of them.

use eframe::egui;

use super::rows::{choice, select, toggle};
use super::{
    BOLD, COLOUR, EDGE, EDGE_COLOUR, LANGUAGE, RESET_STYLE, SDH, SIZE, group, preview, separator,
};
use crate::config::{
    LANGUAGES, Prefs, SubtitleColour, SubtitleEdge, SubtitleLook, SubtitleMode, SubtitleSize,
};
use crate::ui::components::{Button, Swatches};
use crate::ui::tokens::Size;
use crate::widgets::icon::lucide;

pub(super) fn show(ui: &mut egui::Ui, prefs: &mut Prefs) {
    group(ui, None, |ui| {
        const MODES: [SubtitleMode; 3] = [
            SubtitleMode::Server,
            SubtitleMode::Language,
            SubtitleMode::Off,
        ];
        let mut chosen = MODES
            .iter()
            .position(|m| *m == prefs.subtitles)
            .unwrap_or(0);
        if choice(
            ui,
            "Default",
            "Subtitles a video starts with",
            lucide::CAPTIONS,
            &["Server", "My language", "Off"],
            &mut chosen,
        ) {
            prefs.subtitles = MODES.get(chosen).copied().unwrap_or(SubtitleMode::Server);
        }
        separator(ui);
        let names: Vec<&str> = LANGUAGES.iter().map(|(name, _)| *name).collect();
        crate::ui::state::enabled(ui, prefs.subtitles == SubtitleMode::Language, |ui| {
            let _ = select(
                ui,
                LANGUAGE,
                "For My language",
                lucide::GLOBE,
                &names,
                &mut prefs.subtitle_language,
            );
            separator(ui);
            let _ = toggle(
                ui,
                SDH,
                "Subtitles that describe sounds too",
                lucide::EAR,
                &mut prefs.subtitle_sdh,
            );
        });
    });
    style(ui, prefs);
}

/// How plain-text subtitles look: size, colour, edge, edge colour, bold,
/// and a preview of them.
fn style(ui: &mut egui::Ui, prefs: &mut Prefs) {
    let look = &mut prefs.subtitle_look;
    group(ui, Some("Style"), |ui| {
        let mut size = SubtitleSize::ALL
            .iter()
            .position(|s| *s == prefs.subtitle_size)
            .unwrap_or(1);
        if choice(
            ui,
            SIZE,
            "How large the words are",
            lucide::A_LARGE_SMALL,
            &["Small", "Normal", "Large", "Larger"],
            &mut size,
        ) {
            prefs.subtitle_size = SubtitleSize::ALL.get(size).copied().unwrap_or_default();
        }
        separator(ui);
        colours(ui, COLOUR, "Of the words", &mut look.colour);
        separator(ui);
        let mut edge = SubtitleEdge::ALL
            .iter()
            .position(|e| *e == look.edge)
            .unwrap_or(1);
        let names = SubtitleEdge::ALL.map(SubtitleEdge::name);
        if choice(
            ui,
            EDGE,
            "What sets them off the picture",
            lucide::SQUARE,
            &names,
            &mut edge,
        ) {
            look.edge = SubtitleEdge::ALL.get(edge).copied().unwrap_or_default();
        }
        separator(ui);
        crate::ui::state::enabled(ui, look.edge != SubtitleEdge::None, |ui| {
            colours(
                ui,
                EDGE_COLOUR,
                "Of the outline, shadow or box",
                &mut look.edge_colour,
            );
        });
        separator(ui);
        let _ = toggle(ui, BOLD, "Heavier words", lucide::BOLD, &mut look.bold);
        separator(ui);
        #[allow(clippy::cast_possible_truncation, reason = "a scale of 0.8 to 1.5")]
        preview::subtitle_example(ui, prefs.subtitle_size.scale() as f32, *look);
    });
    // Back to the defaults in one press, after trying colours and edges.
    let changed =
        *look != SubtitleLook::default() || prefs.subtitle_size != SubtitleSize::default();
    group(ui, None, |ui| {
        let _ = super::row(RESET_STYLE)
            .subtitle("White, with a black outline, normal size")
            .icon(lucide::ROTATE_CCW)
            .show_with(ui, |ui| {
                if ui
                    .add_enabled(changed, Button::glass("Reset").size(Size::Small))
                    .clicked()
                {
                    *look = SubtitleLook::default();
                    prefs.subtitle_size = SubtitleSize::default();
                }
            });
    });
}

/// A row choosing one of the subtitle colours, as swatches.
fn colours(ui: &mut egui::Ui, name: &str, line: &str, colour: &mut SubtitleColour) {
    let inks = SubtitleColour::ALL.map(|c| {
        let [r, g, b] = c.rgb();
        egui::Color32::from_rgb(r, g, b)
    });
    let names = SubtitleColour::ALL.map(SubtitleColour::name);
    let mut at = SubtitleColour::ALL
        .iter()
        .position(|c| c == colour)
        .unwrap_or(0);
    let _ = super::row(name)
        .subtitle(line)
        .icon(lucide::PALETTE)
        .show_with(ui, |ui| {
            if ui
                .add(Swatches::new(&mut at, &inks, &names, name))
                .changed()
            {
                *colour = SubtitleColour::ALL.get(at).copied().unwrap_or_default();
            }
        });
}
