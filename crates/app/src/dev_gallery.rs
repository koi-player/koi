//! The dev gallery (features/0008 §1, ADR-0009): one page showing every
//! shared component in every state and every motion preset, to be looked
//! at, tried by hand and screenshot-tested. Dev builds only.
//!
//! - **F2** toggles it from any screen; it needs no server and no login.
//! - `JELLYRS_DEV_GALLERY=1` starts the app in it; `JELLYRS_DEV_GALLERY=slider`
//!   also scrolls to that section.
//!
//! The bar at the top acts on the whole app, not only this page: set
//! "Reduced, 1/4 speed" here, press F2, and the real screens run that way.
//!
//! This file is the one place outside `ui/` that is allowed to use the
//! foundation's internals freely — it is the foundation's own test page.
#![cfg(debug_assertions)]

mod backdrop;
mod icons;
mod motion_lab;
mod specimens;
mod typography;

use std::path::Path;

use eframe::egui::{
    self, Align, Color32, CornerRadius, Frame, Key, Layout, Margin, Rect, UiBuilder,
};

use crate::ui::components::{Button, ButtonKind, Segmented, Slider};
use crate::ui::label;
use crate::ui::layout;
use crate::ui::material::{self, Mode};
use crate::ui::motion::{self, Policy, Setting};
use crate::ui::state::{self, Forced};
use crate::ui::tokens::{Size, color, radius, space, text};

use specimens::{SPECIMENS, Specimen};

const BAR_HEIGHT: f32 = 112.0;
const NAV_WIDTH: f32 = 176.0;
/// Width of one cell of a state grid.
const STATE_CELL: f32 = 232.0;
const SPEEDS: [(&str, f32); 4] = [("1x", 1.0), ("1/2", 0.5), ("1/4", 0.25), ("1/10", 0.1)];

/// Sections that are not a single component.
const MOTION: &str = "motion";
const TRANSITIONS: &str = "transitions";
const TYPOGRAPHY: &str = "typography";
const ICONS: &str = "icons";
const NEIGHBOURS: &str = "neighbours";
const STRESS: &str = "stress";

/// The gallery's state. Owned by the app; costs nothing while closed.
pub(crate) struct Gallery {
    open: bool,
    /// A section to scroll to on the next frame.
    jump_to: Option<String>,
    backdrop: backdrop::Backdrop,
    demo: specimens::Demo,
    lab: motion_lab::Lab,
    typography: typography::Typography,
    icons: icons::Icons,
    backdrop_index: usize,
}

/// The bar's material controls: glass or flat, and how frosted the app's
/// standard glass is — clear at the left (the default), frosted at the right.
fn material_controls(ui: &mut egui::Ui, ctx: &egui::Context) {
    caption(ui, "Material");
    let mut flat = usize::from(material::mode(ctx) == Mode::Flat);
    if ui
        .add(Segmented::new(&mut flat, &["Glass", "Flat"], "Material"))
        .changed()
    {
        material::set_mode(ctx, if flat == 1 { Mode::Flat } else { Mode::Glass });
    }

    caption(ui, "Glass: clear");
    let mut glassiness = material::glassiness(ctx);
    if ui
        .add(Slider::new(&mut glassiness, 0.0..=1.0, "Glassiness").width(130.0))
        .changed()
    {
        material::set_glassiness(ctx, glassiness);
    }
    caption(ui, "frosted");
    ui.add_space(space::M);
}

impl Gallery {
    /// Reads `JELLYRS_DEV_GALLERY`: set at all, the gallery starts open; set
    /// to a section's name, it also scrolls there. Loads the candidate
    /// typefaces from `<cache_dir>/font-candidates/` and the candidate icon
    /// fonts from `<cache_dir>/icon-candidates/` — call it while the app is
    /// being constructed, before the first frame (it reads files).
    pub(crate) fn new(cache_dir: &Path, ctx: &egui::Context) -> Self {
        let requested = std::env::var("JELLYRS_DEV_GALLERY").ok();
        Self::with(ctx, Some(cache_dir), requested.as_deref())
    }

    /// `cache_dir` is where candidate fonts are looked for; `None` reads
    /// nothing from disk (tests).
    fn with(ctx: &egui::Context, cache_dir: Option<&Path>, requested: Option<&str>) -> Self {
        let fonts = cache_dir.map(|dir| dir.join("font-candidates"));
        let icon_fonts = cache_dir.map(|dir| dir.join("icon-candidates"));
        let jump_to = requested
            .map(str::trim)
            .filter(|name| !name.is_empty() && *name != "1")
            .map(str::to_owned);
        Self {
            open: requested.is_some(),
            jump_to,
            backdrop: backdrop::Backdrop::default(),
            demo: specimens::Demo::default(),
            lab: motion_lab::Lab::default(),
            typography: typography::Typography::new(ctx, fonts.as_deref()),
            icons: icons::Icons::new(ctx, icon_fonts.as_deref()),
            backdrop_index: 0,
        }
    }

    /// Call once per frame before drawing a screen: handles F2, and reports
    /// whether the gallery should be drawn in place of the screen.
    pub(crate) fn begin(&mut self, ctx: &egui::Context) -> bool {
        if ctx.input(|i| i.key_pressed(Key::F2)) {
            self.open = !self.open;
        }
        self.open
    }

    /// Draws the gallery over the whole of `ui`.
    pub(crate) fn show(&mut self, ui: &mut egui::Ui) {
        let full = ui.max_rect();
        self.backdrop.paint(ui, full, self.backdrop_index);

        let bar = Rect::from_min_size(
            full.min + egui::vec2(space::M, space::M),
            egui::vec2(full.width() - 2.0 * space::M, BAR_HEIGHT),
        );
        let below = Rect::from_min_max(
            egui::pos2(full.left() + space::M, bar.bottom() + space::M),
            full.max - egui::vec2(space::M, space::M),
        );
        let nav = Rect::from_min_size(below.min, egui::vec2(NAV_WIDTH, below.height()));
        let content =
            Rect::from_min_max(egui::pos2(nav.right() + space::M, below.top()), below.max);

        // The chrome is plain dark panels, not glass: the specimens are the
        // glass, and glass does not go on glass.
        self.show_bar(ui, bar);
        self.show_nav(ui, nav);
        self.show_content(ui, content);
    }

    fn show_bar(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let ctx = ui.ctx().clone();
        let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
        panel(&mut child, |ui| {
            ui.set_min_size(rect.size() - egui::Vec2::splat(2.0 * space::L));
            layout::row(ui, space::M, |ui| {
                label::show(ui, "Gallery", text::heading(), color::TEXT);
                label::show(
                    ui,
                    "dev only · F2 closes · these controls act on the whole app",
                    text::caption(),
                    color::TEXT_SECONDARY,
                );
            });
            ui.add_space(space::S);

            let settings = motion::settings(&ctx);
            layout::row(ui, space::M, |ui| {
                caption(ui, "Motion");
                let mut policy = match settings.forced {
                    None => 0,
                    Some(Policy::Full) => 1,
                    Some(Policy::Reduced) => 2,
                    Some(Policy::Off) => 3,
                };
                let system = format!("System ({})", policy_word(Setting::System.resolve()));
                let options = [system.as_str(), "Full", "Reduced", "Off"];
                if ui
                    .add(Segmented::new(&mut policy, &options, "Motion policy"))
                    .changed()
                {
                    let forced = [
                        None,
                        Some(Policy::Full),
                        Some(Policy::Reduced),
                        Some(Policy::Off),
                    ][policy.min(3)];
                    motion::update_settings(&ctx, |s| s.forced = forced);
                }

                caption(ui, "Speed");
                let mut speed = SPEEDS
                    .iter()
                    .position(|(_, scale)| (scale - settings.time_scale).abs() < 1e-3)
                    .unwrap_or(0);
                let names = SPEEDS.map(|(name, _)| name);
                if ui
                    .add(Segmented::new(&mut speed, &names, "Animation speed"))
                    .changed()
                {
                    let scale = SPEEDS[speed.min(SPEEDS.len() - 1)].1;
                    motion::update_settings(&ctx, |s| s.time_scale = scale);
                }

                let pause = if settings.paused { "Resume" } else { "Pause" };
                if ui
                    .add(Button::new(pause).size(Size::Small).min_width(78.0))
                    .clicked()
                {
                    motion::update_settings(&ctx, |s| s.paused = !s.paused);
                }
                if ui.add(Button::new("Step").size(Size::Small)).clicked() {
                    motion::update_settings(&ctx, |s| {
                        s.paused = true;
                        s.step = true;
                    });
                }
                if ui
                    .add(Button::new("Replay all").size(Size::Small))
                    .clicked()
                {
                    self.lab.replay(&ctx);
                }
            });
            ui.add_space(space::S);

            layout::row(ui, space::M, |ui| {
                caption(ui, "Backdrop");
                let _ = ui.add(Segmented::new(
                    &mut self.backdrop_index,
                    &backdrop::LABELS,
                    "Backdrop",
                ));

                material_controls(ui, &ctx);

                caption(ui, "Card zoom");
                let mut zoom = usize::from(settings.zoom_snappy);
                if ui
                    .add(Segmented::new(
                        &mut zoom,
                        &["As shipped", "Apple .snappy"],
                        "Card zoom spring",
                    ))
                    .changed()
                {
                    motion::update_settings(&ctx, |s| s.zoom_snappy = zoom == 1);
                }
            });
        });
    }

    fn show_nav(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
        panel(&mut child, |ui| {
            ui.set_min_width(rect.width() - 2.0 * space::L);
            egui::ScrollArea::vertical()
                .id_salt("gallery-nav")
                .show(ui, |ui| {
                    ui.with_layout(Layout::top_down(Align::Min), |ui| {
                        ui.spacing_mut().item_spacing.y = space::XS;
                        caption(ui, "MOTION");
                        self.nav_link(ui, "Presets", MOTION);
                        self.nav_link(ui, "Transitions", TRANSITIONS);
                        ui.add_space(space::M);
                        caption(ui, "FOUNDATIONS");
                        self.nav_link(ui, "Typography", TYPOGRAPHY);
                        self.nav_link(ui, "Icons", ICONS);
                        ui.add_space(space::M);
                        caption(ui, "COMPONENTS");
                        for specimen in SPECIMENS {
                            self.nav_link(ui, specimen.title, specimen.name);
                        }
                        ui.add_space(space::M);
                        caption(ui, "TOGETHER");
                        self.nav_link(ui, "Neighbours", NEIGHBOURS);
                        self.nav_link(ui, "Stress", STRESS);
                    });
                });
        });
    }

    fn nav_link(&mut self, ui: &mut egui::Ui, title: &str, anchor: &str) {
        if ui
            .add(Button::new(title).kind(ButtonKind::Plain).size(Size::Small))
            .clicked()
        {
            self.jump_to = Some(anchor.to_owned());
        }
    }

    fn show_content(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let jump_to = self.jump_to.take();
        let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
        egui::ScrollArea::vertical()
            .id_salt("gallery-content")
            .auto_shrink([false, false])
            .show(&mut child, |ui| {
                ui.set_max_width(rect.width() - space::M);
                let anchor = |ui: &mut egui::Ui, name: &str| {
                    if jump_to.as_deref() == Some(name) {
                        ui.scroll_to_cursor(Some(Align::Min));
                    }
                };

                anchor(ui, MOTION);
                card(ui, "Motion presets", "ui/motion/preset.rs", |ui| {
                    label::show(
                        ui,
                        "Play runs a preset; Reverse turns it round mid-flight. The hollow marker and the dot on the curve are the scrubbed time — the same curve whatever the frame rate.",
                        text::caption(),
                        color::TEXT_SECONDARY,
                    );
                    self.lab.presets(ui);
                });

                anchor(ui, TRANSITIONS);
                card(ui, "Transitions", "ui/motion/driver.rs — presence()", |ui| {
                    self.lab.transitions(ui);
                });

                anchor(ui, TYPOGRAPHY);
                card(ui, "Typography", "ui/fonts.rs · ui/tokens.rs", |ui| {
                    self.typography.show(ui);
                });

                anchor(ui, ICONS);
                card(ui, "Icons", "widgets/icon.rs — a candidate to replace Lucide", |ui| {
                    self.icons.show(ui);
                });

                for specimen in SPECIMENS {
                    anchor(ui, specimen.name);
                    self.show_specimen(ui, specimen);
                }

                anchor(ui, NEIGHBOURS);
                card(ui, "Neighbours", "ui/state.rs — light spilling between controls", |ui| {
                    label::show(
                        ui,
                        "Press and hold one: its light spreads through it and reaches the controls beside it. Move the pointer near a control without touching it: the edge nearest the pointer lights. Nothing moves until you press.",
                        text::caption(),
                        color::TEXT_SECONDARY,
                    );
                    ui.add_space(space::S);
                    specimens::neighbours(ui, &mut self.demo);
                });

                anchor(ui, STRESS);
                card(ui, "Stress", "60 glass buttons — read the cost off F3", |ui| {
                    specimens::stress(ui);
                });
                ui.add_space(space::XXL);
            });
    }

    fn show_specimen(&mut self, ui: &mut egui::Ui, specimen: &Specimen) {
        let file = format!("ui/components/{}.rs", specimen.name);
        card(ui, specimen.title, &file, |ui| {
            label::show(ui, specimen.note, text::caption(), color::TEXT_SECONDARY);

            ui.add_space(space::M);
            caption(ui, "TRY IT");
            ui.add_space(space::S);
            (specimen.live)(ui, &mut self.demo);

            if !specimen.variants.is_empty() {
                ui.add_space(space::L);
                caption(ui, "STATES");
                ui.add_space(space::XS);
                layout::row(ui, 0.0, |ui| {
                    cell(ui, egui::vec2(STATE_LABEL, 16.0), |_| {});
                    for forced in Forced::ALL {
                        cell(ui, egui::vec2(STATE_CELL, 16.0), |ui| {
                            label::show(ui, forced.label(), text::caption(), color::TEXT_TERTIARY);
                        });
                    }
                });
                for (name, draw) in specimen.variants {
                    layout::row_tall(ui, STATE_ROW, 0.0, |ui| {
                        cell(ui, egui::vec2(STATE_LABEL, STATE_ROW), |ui| {
                            label::show(ui, *name, text::caption(), color::TEXT_SECONDARY);
                        });
                        for forced in Forced::ALL {
                            cell(ui, egui::vec2(STATE_CELL, STATE_ROW), |ui| {
                                // A forced state is a picture; the disabled
                                // one is also really disabled, so it cannot
                                // be used and shows the right cursor.
                                state::force(ui.ctx(), Some(forced));
                                state::enabled(ui, forced != Forced::Disabled, |ui| {
                                    draw(ui, &mut self.demo);
                                });
                                state::force(ui.ctx(), None);
                            });
                        }
                    });
                }
            }

            ui.add_space(space::M);
            label::show(
                ui,
                format!("Motion: {}", specimen.motion),
                text::caption(),
                color::TEXT_TERTIARY,
            );
        });
    }
}

/// Width of the row-name column of a state grid.
const STATE_LABEL: f32 = 132.0;
/// Height of one row of a state grid.
const STATE_ROW: f32 = 60.0;

fn policy_word(policy: Policy) -> &'static str {
    match policy {
        Policy::Full => "full",
        Policy::Reduced => "reduced",
        Policy::Off => "off",
    }
}

fn caption(ui: &mut egui::Ui, text_value: &str) {
    label::show(ui, text_value, text::caption(), color::TEXT_TERTIARY);
}

/// A fixed-size cell of a grid row, its content centred vertically.
fn cell(ui: &mut egui::Ui, size: egui::Vec2, add: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_size(size);
        add(ui);
    });
}

/// A dark translucent panel for the gallery's own chrome and text.
fn panel<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "small token values"
    )]
    let (corner, margin) = (radius::PANEL as u8, space::L as i8);
    Frame::new()
        .fill(Color32::from_black_alpha(150))
        .corner_radius(CornerRadius::same(corner))
        .inner_margin(Margin::same(margin))
        .show(ui, add)
        .inner
}

/// One section of the page: a titled panel the full width of the content.
fn card(ui: &mut egui::Ui, title: &str, file: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(space::M);
    panel(ui, |ui| {
        ui.set_min_width(ui.available_width());
        layout::row(ui, space::M, |ui| {
            label::show(ui, title, text::heading(), color::TEXT);
            label::show(ui, file, text::caption(), color::TEXT_TERTIARY);
        });
        ui.add_space(space::S);
        layout::stack(ui, space::S, add);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{RawInput, pos2};

    /// Draws the whole gallery, with no window, on a screen tall enough that
    /// no section is scrolled out of view. Returns whether that frame asked
    /// for another one.
    fn draw(ctx: &egui::Context, gallery: &mut Gallery, time: f64) -> bool {
        let input = RawInput {
            time: Some(time),
            screen_rect: Some(Rect::from_min_size(
                pos2(0.0, 0.0),
                egui::vec2(1500.0, 9000.0),
            )),
            ..Default::default()
        };
        let mut asked = false;
        let mut output = ctx.run_ui(input, |ui| {
            gallery.show(ui);
            asked = ui.ctx().has_requested_repaint();
        });
        assert!(output.shapes.len() > 100, "the gallery drew almost nothing");
        output.textures_delta.clear();
        asked
    }

    fn gallery(policy: Policy) -> (egui::Context, Gallery) {
        let ctx = egui::Context::default();
        crate::ui::fonts::install(&ctx);
        motion::update_settings(&ctx, |s| s.forced = Some(policy));
        let mut gallery = Gallery::with(&ctx, None, None);
        gallery.open = true;
        (ctx, gallery)
    }

    /// Every component, in every state, under every policy, draws without
    /// panicking — the cheapest whole-foundation check there is.
    #[test]
    fn the_whole_gallery_draws_under_every_policy() {
        for policy in [Policy::Full, Policy::Reduced, Policy::Off] {
            let (ctx, mut gallery) = gallery(policy);
            for time in [0.0, 0.016, 0.5] {
                let _ = draw(&ctx, &mut gallery, time);
            }
        }
    }

    /// With motion off nothing may keep the app awake; with motion on, a
    /// gallery nobody is touching must come to rest too.
    #[test]
    fn an_untouched_gallery_comes_to_rest() {
        for policy in [Policy::Off, Policy::Full] {
            let (ctx, mut gallery) = gallery(policy);
            let mut asked = true;
            // Long enough for every appear animation to finish.
            for step in 0_u8..40 {
                asked = draw(&ctx, &mut gallery, f64::from(step) * 0.1);
            }
            assert!(!asked, "{policy:?}: the gallery is still asking for frames");
        }
    }
}
