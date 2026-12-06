//! The dev menu: **F1** in a dev build opens one window with
//! every dev setting, and everything in it
//! is remembered from one launch to the next (`dev-tools.toml` in the
//! app's cache folder):
//!
//! - **Glass** — glass off: drawn flat, without the shader, to see what it
//!   costs.
//! - **Art loading** — hold art (placeholders only), placeholders on/off,
//!   slow fetch, reload art; counts of pictures loading, shown and failed
//!   (`images::DevArt`). `KOI_ART` wins for a run (`dev_loading`). The
//!   picture memory readout (`dev_memory`).
//! - **Frame readout** (the F3 meter) — what it shows; and where it is,
//!   which is set by dragging it.
//!
//! The menu's own open/closed state is remembered too. A scenario run
//! (`--scenario`) starts from the defaults and saves nothing, so its
//! screenshots don't depend on what a person last set. Drawn with egui's
//! own widgets — a tool, not part of the app.

#![cfg(debug_assertions)]

use std::path::{Path, PathBuf};

use eframe::egui;
use serde::{Deserialize, Serialize};

use crate::dev_perf::{OverlayLayout, OverlayMode, Perf};
use crate::images::{DevArt, ImageStore};

/// The settings file's name, in the app's cache folder.
pub(crate) const FILE: &str = "dev-tools.toml";

/// Everything the dev tools remember.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "unrelated switches, one per dev setting, as they are saved"
)]
pub(crate) struct DevSettings {
    /// The menu is open.
    open: bool,
    /// Glass drawn flat (plain translucent shapes, no shader) — for seeing
    /// what the material costs.
    glass_off: bool,
    /// How far colours part at the edge of glass, in place of the token
    /// (`ui::tokens::liquid::DISPERSION`) — for setting it by eye.
    dispersion: Option<f32>,
    /// How much glass's corners are smoothed, in place of the token
    /// (`ui::tokens::liquid::CORNER_SMOOTHING`) — `0` is plain circular
    /// corners, for comparing.
    corners: Option<f32>,
    art_hold: bool,
    art_no_placeholders: bool,
    /// Seconds before each picture is fetched.
    art_delay: f32,
    /// The picture memory readout (`dev_memory`) is shown.
    art_memory: bool,
    readout: OverlayMode,
    /// The readout's top-right corner, once dragged.
    readout_at: Option<[f32; 2]>,
}

impl DevSettings {
    /// Reads the settings at `path`; the defaults if there are none or they
    /// can't be read.
    #[expect(
        clippy::disallowed_methods,
        reason = "runs in main(), before the window exists: there is no frame to hold up yet"
    )]
    pub(crate) fn load(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(text) => toml::from_str(&text).unwrap_or_else(|error| {
                tracing::warn!(%error, "dev tools' settings couldn't be read; using the defaults");
                Self::default()
            }),
            Err(_) => Self::default(),
        }
    }

    fn art(&self) -> DevArt {
        DevArt {
            hold: self.art_hold,
            delay: self.art_delay,
            no_placeholders: self.art_no_placeholders,
        }
    }

    fn set_art(&mut self, art: DevArt) {
        self.art_hold = art.hold;
        self.art_delay = art.delay;
        self.art_no_placeholders = art.no_placeholders;
    }

    fn readout(&self) -> OverlayLayout {
        OverlayLayout {
            mode: self.readout,
            at: self.readout_at.map(|[x, y]| egui::pos2(x, y)),
        }
    }

    fn set_readout(&mut self, layout: OverlayLayout) {
        self.readout = layout.mode;
        self.readout_at = layout.at.map(|at| [at.x, at.y]);
    }
}

/// The dev menu, and what it last saved.
pub(crate) struct DevMenu {
    settings: DevSettings,
    saved: DevSettings,
    /// Where to save; `None` saves nothing (a scenario run).
    path: Option<PathBuf>,
}

impl DevMenu {
    /// The menu with `remembered` settings (as loaded) and the cache folder
    /// to save them in — or, with `None` (a scenario run), the defaults,
    /// saving nothing. Puts them into effect: the glass override, the art
    /// loading (unless `KOI_ART` says otherwise), the readout.
    pub(crate) fn new(
        remembered: Option<(DevSettings, &Path)>,
        images: &ImageStore,
        perf: &mut Perf,
    ) -> Self {
        let (mut settings, path) = match remembered {
            Some((settings, folder)) => (settings, Some(folder.join(FILE))),
            None => (DevSettings::default(), None),
        };
        if let Some(art) = crate::dev_loading::from_env() {
            settings.set_art(art);
        }
        // `KOI_GLASS_MODE=flat` draws glass flat for one run: the
        // baseline a measurement of the material is set against.
        if std::env::var("KOI_GLASS_MODE").is_ok_and(|v| v.trim().eq_ignore_ascii_case("flat")) {
            settings.glass_off = true;
        }
        // `KOI_GLASS_DISPERSION=0.4` sets how far colours part at the
        // edge of glass, for one run.
        if let Some(dispersion) = std::env::var("KOI_GLASS_DISPERSION")
            .ok()
            .and_then(|v| v.trim().parse::<f32>().ok())
        {
            settings.dispersion = Some(dispersion.clamp(0.0, 1.0));
        }
        // `KOI_GLASS_CORNERS=0` draws glass with plain circular corners
        // for one run (any amount of smoothing up to 1).
        if let Some(corners) = std::env::var("KOI_GLASS_CORNERS")
            .ok()
            .and_then(|v| v.trim().parse::<f32>().ok())
        {
            settings.corners = Some(corners.clamp(0.0, 1.0));
        }
        images.set_dev(settings.art());
        perf.set_overlay_layout(settings.readout());
        Self {
            saved: settings.clone(),
            settings,
            path,
        }
    }

    /// F1 opens and closes it; while open it is drawn. Notes the readout's
    /// layout (F3, dragging). Returns the settings to save, when they have
    /// changed and nothing is being dragged. Call once a frame.
    pub(crate) fn show(
        &mut self,
        ctx: &egui::Context,
        images: &ImageStore,
        perf: &Perf,
    ) -> Option<(PathBuf, String)> {
        if ctx.input(|i| i.key_pressed(egui::Key::F1)) {
            self.settings.open = !self.settings.open;
        }
        self.settings.set_readout(perf.overlay_layout());
        if self.settings.open && !crate::dev_chrome::hidden() {
            self.window(ctx, images);
        }
        if self.settings.art_memory && !crate::dev_chrome::hidden() {
            crate::dev_memory::show(ctx, images);
        }
        // Glass off: drawn flat. Set only when it differs — setting it asks
        // for a frame, and every frame would keep the app drawing.
        let mode = if self.settings.glass_off {
            crate::ui::material::Mode::Flat
        } else {
            crate::ui::material::Mode::Glass
        };
        if crate::ui::material::chosen_mode(ctx) != mode {
            crate::ui::material::set_mode(ctx, mode);
        }
        if crate::ui::material::dispersion_override(ctx) != self.settings.dispersion {
            crate::ui::material::set_dispersion(ctx, self.settings.dispersion);
        }
        if crate::ui::material::corner_smoothing_override(ctx) != self.settings.corners {
            crate::ui::material::set_corner_smoothing(ctx, self.settings.corners);
        }
        let settled = !ctx.input(|i| i.pointer.any_down());
        if !settled || self.settings == self.saved {
            return None;
        }
        self.saved = self.settings.clone();
        let path = self.path.clone()?;
        match toml::to_string_pretty(&self.settings) {
            Ok(text) => Some((path, text)),
            Err(error) => {
                tracing::warn!(%error, "dev tools' settings couldn't be written out");
                None
            }
        }
    }

    #[allow(
        clippy::too_many_lines,
        reason = "the dev menu's sections, one after another"
    )]
    fn window(&mut self, ctx: &egui::Context, images: &ImageStore) {
        let settings = &mut self.settings;
        let mut reload = false;
        egui::Window::new("Dev (F1)")
            .default_pos([16.0, 70.0])
            .resizable(false)
            .show(ctx, |ui| {
                ui.heading("Glass");
                ui.checkbox(&mut settings.glass_off, "Glass off (flat, no shader)");
                let token = crate::ui::tokens::liquid::DISPERSION;
                let mut dispersion = settings.dispersion.unwrap_or(token);
                if ui
                    .add(
                        egui::Slider::new(&mut dispersion, 0.0..=1.0)
                            .text("Colour fringe at the edge")
                            .step_by(0.01),
                    )
                    .changed()
                {
                    settings.dispersion = Some(dispersion);
                }
                if settings.dispersion.is_some() && ui.button("Back to the default").clicked() {
                    settings.dispersion = None;
                }
                let token = crate::ui::tokens::liquid::CORNER_SMOOTHING;
                let mut corners = settings.corners.unwrap_or(token);
                if ui
                    .add(
                        egui::Slider::new(&mut corners, 0.0..=1.0)
                            .text("Corner smoothing (0 = circular)")
                            .step_by(0.05),
                    )
                    .changed()
                {
                    settings.corners = Some(corners);
                }
                if settings.corners.is_some() && ui.button("Corners back to the default").clicked()
                {
                    settings.corners = None;
                }

                ui.separator();
                ui.heading("Art loading");
                ui.checkbox(&mut settings.art_hold, "Hold art (placeholders only)");
                let mut placeholders = !settings.art_no_placeholders;
                ui.checkbox(&mut placeholders, "Placeholders (BlurHash)");
                settings.art_no_placeholders = !placeholders;
                ui.add(
                    egui::Slider::new(
                        &mut settings.art_delay,
                        0.0..=crate::dev_loading::MOST_DELAY,
                    )
                    .text("Slow fetch (s)")
                    .step_by(0.25),
                );
                reload = ui.button("Reload art").clicked();
                ui.checkbox(&mut settings.art_memory, "Picture memory readout");
                let counts = images.counts();
                ui.label(format!(
                    "{} loading · {} shown · {} failed · {} placeholders",
                    counts.loading, counts.ready, counts.failed, counts.placeholders
                ));

                ui.separator();
                ui.heading("Network (watch together)");
                let (mut delay, mut lost) = crate::dev_net::settings();
                let changed = ui
                    .add(egui::Slider::new(&mut delay, 0..=3_000).text("Delay to the server (ms)"))
                    .changed()
                    | ui.add(egui::Slider::new(&mut lost, 0..=50).text("Messages lost (%)"))
                        .changed();
                if changed {
                    crate::dev_net::set(delay, lost);
                }
                if ui.button("Stall the player for 3 s").clicked() {
                    crate::dev_net::stall_for(3_000);
                }
                if ui.button("Drop the connection for 5 s").clicked() {
                    crate::dev_net::drop_connection_for(5_000);
                }
                ui.label("This window only; not kept between runs.");

                ui.separator();
                ui.heading("Frame readout");
                ui.horizontal(|ui| {
                    for (mode, words) in [
                        (OverlayMode::Graph, "Graph"),
                        (OverlayMode::Text, "Text"),
                        (OverlayMode::Off, "Off"),
                    ] {
                        ui.radio_value(&mut settings.readout, mode, words);
                    }
                });
                ui.label("F3 cycles it; drag it to move it.");
                if ui.button("Put it back in the corner").clicked() {
                    settings.readout_at = None;
                }
            });
        if images.dev() != settings.art() {
            images.set_dev(settings.art());
        }
        if reload {
            images.reload(ctx);
        }
        // Counts change as pictures arrive.
        if images.counts().loading > 0 {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
    }

    /// The readout as the menu wants it — after the menu changed it.
    pub(crate) fn readout(&self) -> OverlayLayout {
        self.settings.readout()
    }
}
