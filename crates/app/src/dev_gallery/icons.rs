//! The gallery's icons page: the bundled icon font (Lucide) next to the
//! alternative that was considered (Phosphor), at the sizes the app uses and
//! beside the text they would sit with. **Decided 2026-11-24: Lucide stays.**
//! The page is kept so the comparison can be looked at again.
//!
//! Why compare at all (features/0008 Appendix F): Lucide has one stroke
//! weight, about half as heavy again as Inter Regular beside it, and no
//! filled variants for a selected state. Phosphor has a weight to go with
//! each text weight and a fill for every icon.
//!
//! Phosphor is not part of the app. Its three font files are read from
//! `<cache dir>/icon-candidates/` if they have been put there. The
//! codepoints below were read from that release's own name map
//! (`@phosphor-icons/web` 2.1.2, `src/regular/style.css`); every weight
//! uses the same codepoint for the same icon.

use std::path::Path;

use eframe::egui::{self, Color32, FontFamily, FontId};

use crate::ui::components::Segmented;
use crate::ui::fonts;
use crate::ui::label;
use crate::ui::layout;
use crate::ui::tokens::{color, family, space, text};
use crate::widgets::icon::{self, lucide};

/// The families the candidate's weights are registered under.
const REGULAR: &str = "icons-phosphor";
const BOLD: &str = "icons-phosphor-bold";
const FILL: &str = "icons-phosphor-fill";
const FILES: [(&str, &str); 3] = [
    (REGULAR, "Phosphor.ttf"),
    (BOLD, "Phosphor-Bold.ttf"),
    (FILL, "Phosphor-Fill.ttf"),
];

/// The same icon in both sets.
struct Pair {
    lucide: char,
    phosphor: char,
}

const fn pair(lucide: char, phosphor: char) -> Pair {
    Pair { lucide, phosphor }
}

/// The icons a media client leans on, in the order they are shown.
const PAIRS: [Pair; 23] = [
    pair(lucide::PLAY, '\u{e3d0}'),
    pair(lucide::PAUSE, '\u{e39e}'),
    pair(lucide::SKIP_BACK, '\u{e5a4}'),
    pair(lucide::SKIP_FORWARD, '\u{e5a6}'),
    pair(lucide::REWIND, '\u{e6a8}'),
    pair(lucide::FAST_FORWARD, '\u{e6a6}'),
    pair(lucide::VOLUME_2, '\u{e44a}'),
    pair(lucide::CAPTIONS, '\u{e1a8}'),
    pair(lucide::MAXIMIZE, '\u{e0a2}'),
    pair(lucide::PLUS, '\u{e3d4}'),
    pair(lucide::X, '\u{e4f6}'),
    pair(lucide::CHECK, '\u{e182}'),
    pair(lucide::HEART, '\u{e2a8}'),
    pair(lucide::STAR, '\u{e46a}'),
    pair(lucide::DOWNLOAD, '\u{e20c}'),
    pair(lucide::SEARCH, '\u{e30c}'),
    pair(lucide::HOUSE, '\u{e2c2}'),
    pair(lucide::SETTINGS, '\u{e270}'),
    pair(lucide::SERVER, '\u{e2a0}'),
    pair(lucide::USER, '\u{e4c2}'),
    pair(lucide::LOCK, '\u{e2fa}'),
    pair(lucide::INFO, '\u{e2ce}'),
    pair(lucide::CHEVRON_LEFT, '\u{e138}'),
];

// Positions in [`PAIRS`] of the icons the text samples use.
const PLAY: usize = 0;
const PLUS: usize = 9;
const HEART: usize = 12;
const DOWNLOAD: usize = 14;
const SEARCH: usize = 15;
const SETTINGS: usize = 17;

const SIZES: [f32; 3] = [16.0, 20.0, 24.0];
const SIZE_NAMES: [&str; 3] = ["16", "20", "24"];

pub(super) struct Icons {
    /// Whether the candidate's files were found.
    candidate: bool,
    size: usize,
}

impl Icons {
    /// Loads the candidate icon fonts from `dir`; `None` loads nothing
    /// (tests). Reads files: call it before the first frame.
    #[expect(
        clippy::disallowed_methods,
        reason = "reads font files; called while the app is being constructed, before the first frame"
    )]
    pub(super) fn new(ctx: &egui::Context, dir: Option<&Path>) -> Self {
        let files: Vec<(&str, Vec<u8>)> = dir
            .map(|dir| {
                FILES
                    .iter()
                    .filter_map(|(family, file)| {
                        std::fs::read(dir.join(file))
                            .ok()
                            .map(|bytes| (*family, bytes))
                    })
                    .collect()
            })
            .unwrap_or_default();
        // All three or none: a page with a weight missing would mislead.
        let candidate = files.len() == FILES.len();
        if candidate {
            for (family, bytes) in files {
                fonts::register_single(ctx, family, bytes);
            }
        }
        Self { candidate, size: 1 }
    }

    pub(super) fn show(&mut self, ui: &mut egui::Ui) {
        label::show(
            ui,
            "Lucide is the app's icon set — kept by the owner on 2026-11-24 after this comparison: one stroke weight, no filled icons. Phosphor is the alternative that was considered: a weight to go with each text weight, and a fill for every icon.",
            text::caption(),
            color::TEXT_SECONDARY,
        );
        if !self.candidate {
            ui.add_space(space::XS);
            label::show(
                ui,
                "Phosphor was not found. Put Phosphor.ttf, Phosphor-Bold.ttf and Phosphor-Fill.ttf in the app's cache folder under icon-candidates/ to compare.",
                text::caption(),
                color::TEXT_TERTIARY,
            );
        }
        ui.add_space(space::S);
        layout::row(ui, space::M, |ui| {
            label::show(ui, "Size", text::caption(), color::TEXT_TERTIARY);
            let _ = ui.add(Segmented::new(&mut self.size, &SIZE_NAMES, "Icon size"));
        });
        let size = SIZES.get(self.size).copied().unwrap_or(20.0);

        ui.add_space(space::M);
        strip(
            ui,
            "Lucide",
            "2 on a 24 grid",
            &icon_font(None, size),
            |p| p.lucide,
        );
        if self.candidate {
            for (title, stroke, family) in [
                ("Phosphor Regular", "1.5 on a 24 grid", REGULAR),
                ("Phosphor Bold", "2.25 on a 24 grid", BOLD),
                ("Phosphor Fill", "solid", FILL),
            ] {
                strip(ui, title, stroke, &icon_font(Some(family), size), |p| {
                    p.phosphor
                });
            }
        }

        ui.add_space(space::L);
        label::show(ui, "BESIDE TEXT", text::caption(), color::TEXT_TERTIARY);
        ui.add_space(space::XS);
        beside_text(ui, "Lucide", &Set::LUCIDE);
        if self.candidate {
            beside_text(ui, "Phosphor", &Set::PHOSPHOR);
        }
    }
}

/// The icon font to draw a set with: the bundled one, or a candidate family.
fn icon_font(candidate: Option<&str>, size: f32) -> FontId {
    match candidate {
        Some(family) => FontId::new(size, FontFamily::Name(family.into())),
        None => icon::font(size),
    }
}

/// One set's icons in a row.
fn strip(ui: &mut egui::Ui, title: &str, stroke: &str, font: &FontId, pick: fn(&Pair) -> char) {
    layout::row(ui, space::M, |ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(170.0, font.size + 8.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                label::show(ui, title, text::label(), color::TEXT);
                label::show(ui, stroke, text::caption(), color::TEXT_TERTIARY);
            },
        );
        for pair in &PAIRS {
            label::show(ui, pick(pair).to_string(), font.clone(), color::TEXT);
        }
    });
    ui.add_space(space::S);
}

/// Which family a set draws an icon with next to text of each weight, and
/// how it shows a selected icon.
struct Set {
    /// Beside regular text, beside semibold text, and selected.
    regular: Option<&'static str>,
    strong: Option<&'static str>,
    selected: Option<&'static str>,
    pick: fn(&Pair) -> char,
}

impl Set {
    /// One weight for everything; selection can only be shown by colour.
    const LUCIDE: Self = Self {
        regular: None,
        strong: None,
        selected: None,
        pick: |pair| pair.lucide,
    };
    const PHOSPHOR: Self = Self {
        regular: Some(REGULAR),
        strong: Some(BOLD),
        selected: Some(FILL),
        pick: |pair| pair.phosphor,
    };
}

/// An icon and a label, as a control or a list row would pair them.
fn pairing(
    ui: &mut egui::Ui,
    glyph: char,
    icon: FontId,
    label_text: &str,
    font: FontId,
    ink: Color32,
) {
    layout::row(ui, 7.0, |ui| {
        label::show(ui, glyph.to_string(), icon, ink);
        label::show(ui, label_text, font, ink);
    });
}

/// One set's icons next to the text weights they would sit with.
fn beside_text(ui: &mut egui::Ui, title: &str, set: &Set) {
    let glyph = |index: usize| PAIRS.get(index).map_or(' ', set.pick);
    let body = || FontId::new(14.5, FontFamily::Name(family::REGULAR.into()));
    layout::row(ui, space::XL, |ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(90.0, 24.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| label::show(ui, title, text::label(), color::TEXT),
        );
        // Regular text, regular icon.
        for (index, words) in [
            (SETTINGS, "Settings"),
            (SEARCH, "Search"),
            (DOWNLOAD, "Download"),
        ] {
            let icon = icon_font(set.regular, 17.0);
            pairing(ui, glyph(index), icon, words, body(), color::TEXT_SECONDARY);
        }
        // Semibold text (a button's label), the heavier icon.
        for (index, words) in [(PLAY, "Play"), (PLUS, "Add to list")] {
            let icon = icon_font(set.strong, 17.0);
            pairing(
                ui,
                glyph(index),
                icon,
                words,
                text::control(14.5),
                color::TEXT,
            );
        }
        // Not selected, then selected.
        let outline = icon_font(set.regular, 17.0);
        pairing(
            ui,
            glyph(HEART),
            outline,
            "Favourite",
            body(),
            color::TEXT_SECONDARY,
        );
        let chosen = icon_font(set.selected, 17.0);
        pairing(ui, glyph(HEART), chosen, "Favourite", body(), color::ACCENT);
    });
    ui.add_space(space::S);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_samples_point_at_the_icons_they_name() {
        assert_eq!(PAIRS[PLAY].lucide, lucide::PLAY);
        assert_eq!(PAIRS[PLUS].lucide, lucide::PLUS);
        assert_eq!(PAIRS[HEART].lucide, lucide::HEART);
        assert_eq!(PAIRS[DOWNLOAD].lucide, lucide::DOWNLOAD);
        assert_eq!(PAIRS[SEARCH].lucide, lucide::SEARCH);
        assert_eq!(PAIRS[SETTINGS].lucide, lucide::SETTINGS);
    }

    #[test]
    fn without_the_files_the_page_says_so_and_draws_only_the_bundled_set() {
        let ctx = egui::Context::default();
        fonts::install(&ctx);
        let mut icons = Icons::new(&ctx, None);
        assert!(!icons.candidate);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| icons.show(ui));
        output.textures_delta.clear();
    }
}
