//! The gallery's typography page: the candidate UI typefaces side by side,
//! and a switch that makes any of them the UI font for the whole app.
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

use crate::ui::components::{Segmented, Toggle};
use crate::ui::fonts::{self, Typeface, Weight};
use crate::ui::label;
use crate::ui::layout;
use crate::ui::tokens::{color, space, text};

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

pub(super) struct Typography {
    typefaces: Vec<Typeface>,
    /// Which typeface is the UI font right now.
    ui_font: usize,
    /// Whether the sample clock ticks (it keeps the app drawing).
    ticking: bool,
}

impl Typography {
    /// Loads the candidates and registers each under its own family names.
    /// `candidates` is the folder extra typefaces are read from; `None`
    /// loads nothing from disk (tests).
    pub(super) fn new(ctx: &egui::Context, candidates: Option<&Path>) -> Self {
        let mut typefaces = vec![fonts::bundled()];
        if let Some(dir) = candidates {
            fonts::load_dir(dir, &mut typefaces);
            fonts::load_system(&mut typefaces);
        }
        for typeface in &typefaces {
            fonts::register(ctx, typeface);
        }
        Self {
            typefaces,
            ui_font: 0,
            ticking: false,
        }
    }

    pub(super) fn show(&mut self, ui: &mut egui::Ui) {
        label::show(
            ui,
            "Pick the UI font: every component and this whole page switch to it at once, so each can be judged in real use. Below, the candidates side by side in the sizes the app uses.",
            text::caption(),
            color::TEXT_SECONDARY,
        );
        ui.add_space(space::S);

        layout::row(ui, space::M, |ui| {
            label::show(ui, "UI font", text::caption(), color::TEXT_TERTIARY);
            let names: Vec<&str> = self.typefaces.iter().map(|t| t.name.as_str()).collect();
            let mut choice = self.ui_font;
            if ui
                .add(Segmented::new(&mut choice, &names, "UI font"))
                .changed()
            {
                self.ui_font = choice.min(self.typefaces.len().saturating_sub(1));
                if let Some(typeface) = self.typefaces.get(self.ui_font) {
                    fonts::use_as_ui(ui.ctx(), typeface);
                }
            }
        });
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
}

fn line(ui: &mut egui::Ui, typeface: &Typeface, weight: Weight, size: f32, ink: Color32, s: &str) {
    label::show(ui, s, FontId::new(size, typeface.family(weight)), ink);
}

/// One typeface's block of samples.
#[allow(clippy::too_many_lines, reason = "a flat list of sample lines")]
fn sample(ui: &mut egui::Ui, typeface: &Typeface, time_code: &str) {
    let weights: Vec<&str> = [
        (Weight::Regular, "Regular"),
        (Weight::Medium, "Medium"),
        (Weight::Semibold, "Semibold"),
        (Weight::Bold, "Bold"),
    ]
    .into_iter()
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
    layout::row(ui, space::XL, |ui| {
        line(ui, typeface, Weight::Semibold, 16.0, color::TEXT, "Play");
        line(
            ui,
            typeface,
            Weight::Semibold,
            14.5,
            color::TEXT,
            "Add to list",
        );
        line(
            ui,
            typeface,
            Weight::Medium,
            14.5,
            color::TEXT,
            "Add to list (medium)",
        );
        line(ui, typeface, Weight::Semibold, 13.0, color::TEXT, "Cancel");
    });
}
