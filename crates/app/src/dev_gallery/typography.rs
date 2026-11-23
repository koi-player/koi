//! The gallery's typography page: the candidate UI typefaces side by side,
//! and switches that put any of them to work in the whole app.
//!
//! Three things can be switched, each on its own: the typeface of all text,
//! the typeface and weight of the labels on controls (buttons, segmented
//! controls — the owner found Inter Semibold "messy" there), and how glyphs
//! are fitted to the pixel grid.
//!
//! The candidates are not part of the app. Inter is bundled; the others are
//! loaded from `<cache dir>/font-candidates/` if they have been put there,
//! and Segoe UI from this PC's own font folder. Each line of the samples is
//! there for a reason (features/0008 Appendix C.3): a large title with
//! letter pairs that show kerning, the card title and its secondary line at
//! the sizes the grid uses, digits that show whether they hold their width,
//! and button labels.

use std::path::Path;
use std::time::Duration;

use eframe::egui::{self, Color32, FontId};

use crate::ui::components::{Button, ButtonKind, Segmented, Toggle};
use crate::ui::fonts::{self, Typeface, Weight};
use crate::ui::label;
use crate::ui::layout;
use crate::ui::tokens::{Size, color, space, text};
use crate::widgets::icon::lucide;

/// What the research said about each candidate, in one line.
fn note(name: &str) -> &'static str {
    match name {
        "Inter" => {
            "Bundled. The closest open match to Apple's SF Pro; tall x-height, made for screens. OFL."
        }
        "Inter Display" => {
            "Inter's cut for large sizes — tighter, finer. For titles of about 20 px and up. OFL."
        }
        "Geist" => {
            "The next closest to SF Pro: tighter, more technical. A third of Inter's file size. OFL."
        }
        "IBM Plex Sans" => {
            "More character, less Apple. Designed for UI, with its own hinting. OFL."
        }
        "Figtree" => "Friendlier and rounder than SF Pro. Very small files. OFL.",
        "Segoe UI" => {
            "Windows' own font, from this PC. Reads as Windows, not Apple. Cannot be shipped."
        }
        _ => "A typeface found in the candidates folder.",
    }
}

const WEIGHT_NAMES: [&str; 4] = ["Regular", "Medium", "Semibold", "Bold"];

pub(super) struct Typography {
    typefaces: Vec<Typeface>,
    /// Whether the sample clock ticks (it keeps the app drawing).
    ticking: bool,
    /// The sample segmented control's choice.
    sample_choice: usize,
}

impl Typography {
    /// Loads the candidates and registers each under its own family names.
    /// `candidates` is the folder extra typefaces are read from; `None`
    /// loads nothing from disk (tests).
    ///
    /// For screenshots and scenarios, two variables set the page's switches
    /// for one run: `JELLYRS_CONTROL_FONT=Geist:medium` (typeface, then
    /// weight) and `JELLYRS_TEXT=hinting=0,subpixel=0`.
    pub(super) fn new(ctx: &egui::Context, candidates: Option<&Path>) -> Self {
        let mut typefaces = vec![fonts::bundled()];
        if let Some(dir) = candidates {
            fonts::load_dir(dir, &mut typefaces);
            fonts::load_system(&mut typefaces);
        }
        fonts::register(ctx, &typefaces);

        if let Ok(wanted) = std::env::var("JELLYRS_CONTROL_FONT") {
            let (name, weight) = wanted.split_once(':').unwrap_or((wanted.as_str(), ""));
            let weight = Weight::ALL
                .into_iter()
                .find(|candidate| candidate.label().eq_ignore_ascii_case(weight.trim()))
                .unwrap_or(fonts::CONTROL_WEIGHT);
            fonts::use_for_controls(ctx, name.trim(), weight);
        }
        if let Ok(wanted) = std::env::var("JELLYRS_TEXT") {
            let mut rendering = fonts::rendering(ctx);
            for part in wanted.split(',') {
                match part.trim() {
                    "hinting=0" => rendering.hinting = false,
                    "hinting=1" => rendering.hinting = true,
                    "subpixel=0" => rendering.subpixel = false,
                    "subpixel=1" => rendering.subpixel = true,
                    _ => {}
                }
            }
            fonts::set_rendering(ctx, rendering);
        }
        Self {
            typefaces,
            ticking: false,
            sample_choice: 0,
        }
    }

    pub(super) fn show(&mut self, ui: &mut egui::Ui) {
        label::show(
            ui,
            "Pick fonts here and every component and this whole page switch at once, so each can be judged in real use. Below, the candidates side by side in the sizes the app uses.",
            text::caption(),
            color::TEXT_SECONDARY,
        );
        ui.add_space(space::S);
        self.switches(ui);
        ui.add_space(space::S);
        self.controls_sample(ui);
        ui.add_space(space::S);

        layout::row(ui, space::M, |ui| {
            let _ = ui.add(Toggle::new(&mut self.ticking, "Ticking clock"));
            label::show(
                ui,
                "Tick the clock in the samples, to see whether digits hold their width",
                text::caption(),
                color::TEXT_SECONDARY,
            );
        });
        if self.typefaces.len() == 1 {
            label::show(
                ui,
                "Only the bundled Inter was found. Put Family-Weight.ttf files in the app's cache folder under font-candidates/ to compare more.",
                text::caption(),
                color::TEXT_TERTIARY,
            );
        }

        // Whole seconds of real time, as a running time code.
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "seconds since start, floored and non-negative"
        )]
        let seconds = if self.ticking {
            ui.ctx().request_repaint_after(Duration::from_millis(250));
            ui.input(|i| i.time).max(0.0) as u64
        } else {
            0
        };
        let clock = seconds + 71 * 60 + 41;
        let time_code = format!(
            "{}:{:02}:{:02}",
            clock / 3600,
            (clock / 60) % 60,
            clock % 60
        );

        for typeface in &self.typefaces {
            ui.add_space(space::L);
            sample(ui, typeface, &time_code);
        }
    }

    /// The three switches: all text, control labels, glyph fitting. Each
    /// shows what is in use now — read back from the fonts module, so it
    /// cannot say one thing while the app draws another.
    fn switches(&self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let names: Vec<&str> = self.typefaces.iter().map(|t| t.name.as_str()).collect();
        let index_of = |name: &str| names.iter().position(|n| *n == name).unwrap_or(0);
        let (ui_font, (control_font, control_weight)) = fonts::in_use(&ctx);

        layout::row(ui, space::M, |ui| {
            label::show(ui, "All text", text::caption(), color::TEXT_TERTIARY);
            let mut choice = index_of(&ui_font);
            if ui
                .add(Segmented::new(&mut choice, &names, "UI font"))
                .changed()
                && let Some(name) = names.get(choice)
            {
                fonts::use_as_ui(&ctx, name);
            }
        });
        layout::row(ui, space::M, |ui| {
            label::show(ui, "Buttons", text::caption(), color::TEXT_TERTIARY);
            let mut face = index_of(&control_font);
            let mut weight = control_weight.index();
            let face_changed = ui
                .add(Segmented::new(&mut face, &names, "Button font"))
                .changed();
            let weight_changed = ui
                .add(Segmented::new(&mut weight, &WEIGHT_NAMES, "Button weight"))
                .changed();
            if (face_changed || weight_changed)
                && let Some(name) = names.get(face)
                && let Some(weight) = Weight::ALL.get(weight)
            {
                fonts::use_for_controls(&ctx, name, *weight);
            }
        });
        layout::row(ui, space::M, |ui| {
            let mut rendering = fonts::rendering(&ctx);
            let before = rendering;
            label::show(ui, "Glyphs", text::caption(), color::TEXT_TERTIARY);
            let _ = ui.add(Toggle::new(&mut rendering.hinting, "Hinting"));
            label::show(
                ui,
                "Hinting: stems snapped to whole pixels",
                text::caption(),
                color::TEXT_SECONDARY,
            );
            let _ = ui.add(Toggle::new(
                &mut rendering.subpixel,
                "Quarter-pixel positions",
            ));
            label::show(
                ui,
                "Quarter-pixel positions: more even spacing, softer and less even letters",
                text::caption(),
                color::TEXT_SECONDARY,
            );
            if rendering != before {
                fonts::set_rendering(&ctx, rendering);
            }
        });
    }

    /// Real controls, so the button font is judged where it is used.
    fn controls_sample(&mut self, ui: &mut egui::Ui) {
        layout::row_tall(ui, Size::Large.height(), space::M, |ui| {
            let _ = ui.add(
                Button::new("Play")
                    .icon(lucide::PLAY)
                    .kind(ButtonKind::Prominent)
                    .size(Size::Large),
            );
            let _ = ui.add(Button::new("Add to list").icon(lucide::PLUS));
            let _ = ui.add(Button::new("Connect").kind(ButtonKind::Tinted));
            let _ = ui.add(
                Button::new("Cancel")
                    .kind(ButtonKind::Plain)
                    .size(Size::Small),
            );
            let _ = ui.add(Segmented::new(
                &mut self.sample_choice,
                &["Overview", "Episodes", "Cast", "More like this"],
                "Sample tabs",
            ));
        });
    }
}

fn line(ui: &mut egui::Ui, typeface: &Typeface, weight: Weight, size: f32, ink: Color32, s: &str) {
    label::show(ui, s, FontId::new(size, typeface.family(weight)), ink);
}

/// One typeface's block of samples.
#[allow(clippy::too_many_lines, reason = "a flat list of sample lines")]
fn sample(ui: &mut egui::Ui, typeface: &Typeface, time_code: &str) {
    let weights: Vec<&str> = Weight::ALL
        .into_iter()
        .zip(WEIGHT_NAMES)
        .filter(|(weight, _)| typeface.has(*weight))
        .map(|(_, name)| name)
        .collect();
    layout::row(ui, space::M, |ui| {
        line(
            ui,
            typeface,
            Weight::Semibold,
            16.0,
            color::TEXT,
            &typeface.name,
        );
        label::show(
            ui,
            weights.join(" · "),
            text::caption(),
            color::TEXT_TERTIARY,
        );
    });
    label::show(
        ui,
        note(&typeface.name),
        text::caption(),
        color::TEXT_SECONDARY,
    );
    ui.add_space(space::XS);

    line(
        ui,
        typeface,
        Weight::Bold,
        40.0,
        color::TEXT,
        "To AV Ty LT — The Last Voyage",
    );
    line(
        ui,
        typeface,
        Weight::Semibold,
        19.0,
        color::TEXT,
        "Recently Added Movies",
    );
    layout::row(ui, space::XL, |ui| {
        layout::stack(ui, 2.0, |ui| {
            line(
                ui,
                typeface,
                Weight::Semibold,
                13.5,
                color::TEXT,
                "Alien: Covenant",
            );
            line(
                ui,
                typeface,
                Weight::Regular,
                11.5,
                color::TEXT_SECONDARY,
                "2017 · 2h 2m · Sci-Fi",
            );
        });
        line(
            ui,
            typeface,
            Weight::Regular,
            14.5,
            color::TEXT,
            &format!("2h 14m · 2024 · {time_code} · 1,111,111 · 0123456789"),
        );
    });
    line(
        ui,
        typeface,
        Weight::Regular,
        14.5,
        color::TEXT_SECONDARY,
        "The crew of a colony ship, bound for a remote planet, discover an uncharted paradise with a threat beyond their imagination.",
    );
    // Button labels: the same words in each weight the typeface has, at the
    // three control sizes.
    for (weight, name) in Weight::ALL.into_iter().zip(WEIGHT_NAMES) {
        if !typeface.has(weight) {
            continue;
        }
        layout::row(ui, space::XL, |ui| {
            label::show(ui, name, text::caption(), color::TEXT_TERTIARY);
            line(ui, typeface, weight, 16.0, color::TEXT, "Play");
            line(ui, typeface, weight, 14.5, color::TEXT, "Add to list");
            line(ui, typeface, weight, 13.0, color::TEXT, "Segmented control");
            line(ui, typeface, weight, 13.0, color::TEXT, "Cancel");
        });
    }
}
