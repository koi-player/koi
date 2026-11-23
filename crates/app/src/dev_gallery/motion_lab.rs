//! The gallery's motion section: every preset as something you can play,
//! reverse mid-flight and scrub, plus the two compound cases — something
//! growing into something else, and glass appearing.

use eframe::egui::{self, Color32, Id, Pos2, Rect, Sense, Stroke, Vec2, pos2, vec2};

use crate::ui::components::{Button, ButtonKind, Slider, Surface};
use crate::ui::label;
use crate::ui::layout;
use crate::ui::material::Glass;
use crate::ui::motion::{self, Policy, Preset, Timing};
use crate::ui::tokens::{Size, color, radius, space, text};

/// Seconds of each preset's curve the plot shows.
const PLOT_SECONDS: f32 = 1.0;
const PLOT: Vec2 = vec2(190.0, 64.0);
const TRACK: Vec2 = vec2(300.0, 34.0);
const BALL: f32 = 9.0;

/// The lab's own state: where each preset's demo is headed, and where its
/// scrubber sits.
pub(super) struct Lab {
    targets: [bool; Preset::ALL.len()],
    scrub: [f32; Preset::ALL.len()],
    card_open: bool,
    glass_open: bool,
}

impl Default for Lab {
    fn default() -> Self {
        Self {
            targets: [false; Preset::ALL.len()],
            scrub: [0.0; Preset::ALL.len()],
            card_open: false,
            glass_open: true,
        }
    }
}

fn demo_id(preset: Preset) -> Id {
    Id::unique(("gallery-motion", preset))
}

/// What a preset does under the policy in force, in words.
fn under_policy(preset: Preset, policy: Policy) -> &'static str {
    match (policy, preset.is_movement()) {
        (Policy::Full, _) => "now: animates as specified",
        (Policy::Off, _) => "now: jumps — motion is off",
        (Policy::Reduced, false) => "now: unchanged — a highlight or a fade, not movement",
        (Policy::Reduced, true) if preset == Preset::Press => {
            "now: reduced — eases as a highlight, nothing scales"
        }
        (Policy::Reduced, true) => "now: reduced — does not move; a cross-fade stands in",
    }
}

impl Lab {
    /// Restarts every preset's demo from the beginning.
    pub(super) fn replay(&mut self, ctx: &egui::Context) {
        for (index, preset) in Preset::ALL.into_iter().enumerate() {
            motion::set(ctx, demo_id(preset), 0.0);
            self.targets[index] = true;
        }
        ctx.request_repaint();
    }

    pub(super) fn presets(&mut self, ui: &mut egui::Ui) {
        let policy = motion::policy(ui.ctx());
        for (index, preset) in Preset::ALL.into_iter().enumerate() {
            ui.add_space(space::M);
            layout::row(ui, space::M, |ui| {
                label::show(ui, preset.name(), text::subheading(), color::TEXT);
                label::show(
                    ui,
                    preset.parameters(),
                    text::caption(),
                    color::TEXT_SECONDARY,
                );
                label::show(ui, preset.source(), text::caption(), color::TEXT_TERTIARY);
            });
            label::show(ui, preset.purpose(), text::caption(), color::TEXT_SECONDARY);
            ui.add_space(space::XS);
            layout::row_tall(ui, PLOT.y, space::L, |ui| {
                let target = &mut self.targets[index];
                let caption = if *target { "Reverse" } else { "Play" };
                if ui
                    .add(Button::new(caption).size(Size::Small).min_width(84.0))
                    .clicked()
                {
                    *target = !*target;
                }
                let goal = if *target { 1.0 } else { 0.0 };
                let value = motion::animate_from(ui.ctx(), demo_id(preset), 0.0, goal, preset);
                let timing = preset.timing();
                let settle = timing.settle_time(0.0, 0.0, 1.0);
                let scrubbed = timing.sample(0.0, 0.0, 1.0, self.scrub[index]).0;
                paint_track(ui, value, scrubbed);
                paint_plot(ui, timing, self.scrub[index]);
                layout::stack(ui, space::XS, |ui| {
                    ui.add(Slider::new(&mut self.scrub[index], 0.0..=settle, "Scrub").width(150.0));
                    label::show(
                        ui,
                        format!("t = {:.2} s  →  {:.3}", self.scrub[index], scrubbed),
                        text::caption(),
                        color::TEXT_SECONDARY,
                    );
                });
            });
            label::show(
                ui,
                under_policy(preset, policy),
                text::caption(),
                color::TEXT_TERTIARY,
            );
        }
    }

    /// The compound cases, drawn with `presence` so the same code is right
    /// under every policy.
    pub(super) fn transitions(&mut self, ui: &mut egui::Ui) {
        layout::row(ui, space::M, |ui| {
            let caption = if self.card_open {
                "Close the card"
            } else {
                "Open the card"
            };
            if ui
                .add(
                    Button::new(caption)
                        .kind(ButtonKind::Prominent)
                        .size(Size::Small),
                )
                .clicked()
            {
                self.card_open = !self.card_open;
            }
            let caption = if self.glass_open {
                "Dismiss the glass"
            } else {
                "Show the glass"
            };
            if ui.add(Button::new(caption).size(Size::Small)).clicked() {
                self.glass_open = !self.glass_open;
            }
            label::show(
                ui,
                "Click again while it is moving: it turns round without a jump.",
                text::caption(),
                color::TEXT_SECONDARY,
            );
        });
        ui.add_space(space::S);

        let (stage, _) =
            ui.allocate_exact_size(vec2(ui.available_width().min(720.0), 230.0), Sense::hover());
        let ctx = ui.ctx().clone();

        // A small card growing into a large one: `expand`.
        let card = motion::presence(
            &ctx,
            Id::unique("gallery-card"),
            self.card_open,
            Preset::Expand,
        );
        let small = Rect::from_min_size(stage.min + vec2(8.0, 120.0), vec2(66.0, 99.0));
        let large = Rect::from_min_size(stage.min + vec2(120.0, 8.0), vec2(150.0, 214.0));
        let painter = ui.painter();
        painter.rect_filled(small, radius::CHIP, Color32::from_rgb(70, 96, 150));
        if card.visible {
            let rect = Rect::from_center_size(
                small.center() + (large.center() - small.center()) * card.progress,
                small.size() + (large.size() - small.size()) * card.progress,
            );
            painter.rect_filled(
                rect,
                radius::CARD,
                Color32::from_rgb(96, 132, 210).gamma_multiply(card.opacity),
            );
        }

        // Glass appearing: its lensing comes up; it does not fade in.
        let glass = motion::presence(
            &ctx,
            Id::unique("gallery-glass"),
            self.glass_open,
            Preset::Bouncy,
        );
        if glass.visible {
            let rect = Rect::from_min_size(stage.min + vec2(330.0, 40.0), vec2(300.0, 150.0));
            Surface::new(Glass::Frosted)
                .presence(glass.progress, glass.opacity)
                .show(ui, "gallery-glass-panel", rect, |ui| {
                    label::show(ui, "Regular glass", text::subheading(), color::TEXT);
                    label::show(
                        ui,
                        "Appears by its lensing coming up. Reduced: a plain cross-fade. Off: it is simply there.",
                        text::caption(),
                        color::TEXT_SECONDARY,
                    );
                });
        }
    }
}

/// A rail with a ball at `value` along it, and a hollow marker at `ghost`.
fn paint_track(ui: &mut egui::Ui, value: f32, ghost: f32) {
    let (rect, _) = ui.allocate_exact_size(TRACK, Sense::hover());
    let painter = ui.painter();
    let (left, right) = (rect.left() + BALL + 12.0, rect.right() - BALL - 12.0);
    let y = rect.center().y;
    let at = |v: f32| pos2(left + (right - left) * v, y);
    painter.line_segment([at(0.0), at(1.0)], Stroke::new(2.0, color::TRACK));
    painter.circle_stroke(at(0.0), 3.0, Stroke::new(1.0, color::TEXT_TERTIARY));
    painter.circle_stroke(at(1.0), 3.0, Stroke::new(1.0, color::TEXT_TERTIARY));
    painter.circle_stroke(at(ghost), BALL, Stroke::new(1.0, color::TEXT_TERTIARY));
    painter.circle_filled(at(value), BALL, color::TEXT);
}

/// The preset's curve from 0 to 1 over [`PLOT_SECONDS`], with a marker at
/// the scrubbed time.
fn paint_plot(ui: &mut egui::Ui, timing: Timing, scrub: f32) {
    const SAMPLES: u8 = 64;
    let (rect, _) = ui.allocate_exact_size(PLOT, Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, radius::CHIP, Color32::from_black_alpha(90));
    // Leave headroom for overshoot: 1.0 sits at 80% of the height.
    let at = |t: f32, v: f32| -> Pos2 {
        pos2(
            rect.left() + rect.width() * (t / PLOT_SECONDS).clamp(0.0, 1.0),
            rect.bottom() - 6.0 - (rect.height() - 12.0) * 0.8 * v,
        )
    };
    painter.line_segment(
        [at(0.0, 1.0), at(PLOT_SECONDS, 1.0)],
        Stroke::new(1.0, color::SEPARATOR),
    );
    let points: Vec<Pos2> = (0..=SAMPLES)
        .map(|i| {
            let t = PLOT_SECONDS * f32::from(i) / f32::from(SAMPLES);
            at(t, timing.sample(0.0, 0.0, 1.0, t).0)
        })
        .collect();
    painter.line(points, Stroke::new(1.5, color::TEXT));
    let marker = at(scrub, timing.sample(0.0, 0.0, 1.0, scrub).0);
    painter.circle_filled(marker, 3.5, color::ACCENT);
}
