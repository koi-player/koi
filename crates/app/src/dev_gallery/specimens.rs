//! The gallery's registry: one [`Specimen`] per component in
//! `ui/components/`. The page is drawn from this list, and a test checks
//! that every component file has an entry — a component is not done until
//! it is here (ADR-0009).

use eframe::egui;

use crate::ui::components::{
    Button, ButtonKind, IconButton, Segmented, Slider, Surface, TextField, Toggle,
};
use crate::ui::label;
use crate::ui::layout;
use crate::ui::material::Glass;
use crate::ui::state;
use crate::ui::tokens::{Size, color, space, text};
use crate::widgets::icon::lucide;

/// The values the gallery's live specimens act on.
pub(super) struct Demo {
    pub(super) last: String,
    server: String,
    user: String,
    password: String,
    wrong: String,
    autoplay: bool,
    subtitles: bool,
    volume: f32,
    position: f32,
    speed: f32,
    quality: usize,
    tab: usize,
    favourite: bool,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            last: "nothing yet".to_owned(),
            server: String::new(),
            user: "alex".to_owned(),
            password: "hunter2".to_owned(),
            wrong: "htp:/server".to_owned(),
            autoplay: true,
            subtitles: false,
            volume: 0.6,
            position: 0.25,
            speed: 1.0,
            quality: 1,
            tab: 0,
            favourite: false,
        }
    }
}

/// One drawing of a component: a name for the row and how to draw it.
pub(super) type Variant = (&'static str, fn(&mut egui::Ui, &mut Demo));

/// A component's page in the gallery.
pub(super) struct Specimen {
    /// The component's file stem under `ui/components/` — what the registry
    /// test matches on, and the section's anchor.
    pub(super) name: &'static str,
    pub(super) title: &'static str,
    /// What it is for and where its look comes from.
    pub(super) note: &'static str,
    /// Which motion presets it uses, and for what.
    pub(super) motion: &'static str,
    /// The live instances to try by hand.
    pub(super) live: fn(&mut egui::Ui, &mut Demo),
    /// The variants shown once per state in the state grid.
    pub(super) variants: &'static [Variant],
}

pub(super) const SPECIMENS: &[Specimen] = &[
    Specimen {
        name: "button",
        title: "Button",
        note: "A label that does something at once. Glass over artwork; prominent for the one main action; tinted for a primary action that stays glass; plain for quiet actions. It stays pressed for as long as you hold it, and acts when you let go over it.",
        motion: "press (grows in place, springs back) · hover (the rim nearest the pointer lights and the lensing deepens; nothing moves) · hold (light pools at the pointer, follows it, spreads, reaches neighbours; dragged off, the button leans after it)",
        live: button_live,
        variants: &[
            ("glass · large", |ui, _| {
                let _ = ui.add(Button::new("Play").icon(lucide::PLAY).size(Size::Large));
            }),
            ("glass · medium", |ui, _| {
                let _ = ui.add(Button::new("Add to list").icon(lucide::PLUS));
            }),
            ("prominent · large", |ui, _| {
                let _ = ui.add(
                    Button::new("Play")
                        .icon(lucide::PLAY)
                        .kind(ButtonKind::Prominent)
                        .size(Size::Large),
                );
            }),
            ("tinted · medium", |ui, _| {
                let _ = ui.add(Button::new("Connect").kind(ButtonKind::Tinted));
            }),
            ("plain · small", |ui, _| {
                let _ = ui.add(
                    Button::new("Cancel")
                        .kind(ButtonKind::Plain)
                        .size(Size::Small),
                );
            }),
        ],
    },
    Specimen {
        name: "icon_button",
        title: "Icon button",
        note: "A round glass button that is only an icon. Its label is required — it is what a screen reader and a test know it by.",
        motion: "press · hover · hold — as Button",
        live: icon_button_live,
        variants: &[
            ("large", |ui, _| {
                let _ = ui.add(IconButton::new(lucide::X, "Close").size(Size::Large));
            }),
            ("medium", |ui, _| {
                let _ = ui.add(IconButton::new(lucide::PLUS, "Add"));
            }),
            ("selected", |ui, _| {
                let _ = ui.add(IconButton::new(lucide::HEART, "Favourite").selected(true));
            }),
        ],
    },
    Specimen {
        name: "text_field",
        title: "Text field",
        note: "One line of typed input on a liquid body. Apple's own text fields are not glass (only search fields in a bar are) — a glass field is this project's choice, for a field floating over artwork.",
        motion: "hover (wakes up) · focus (lights, ring) · press",
        live: text_field_live,
        variants: &[
            ("empty", |ui, demo| {
                let _ = ui.add(TextField::new(&mut demo.server, "Server address").width(210.0));
            }),
            ("filled · icon", |ui, demo| {
                let _ = ui.add(
                    TextField::new(&mut demo.user, "Username")
                        .icon(lucide::USER)
                        .width(210.0),
                );
            }),
            ("error", |ui, demo| {
                let _ = ui.add(
                    TextField::new(&mut demo.wrong, "Server address")
                        .error(true)
                        .width(210.0),
                );
            }),
        ],
    },
    Specimen {
        name: "toggle",
        title: "Toggle",
        note: "A switch. The knob is solid at rest and lifts into a clear lens only while it is held — Apple's rule for knobs: glass only on the moving part, only during interaction.",
        motion: "snappy (knob travel) · press (knob widens) · hold (knob becomes a lens)",
        live: toggle_live,
        variants: &[
            ("on", |ui, demo| {
                let _ = ui.add(Toggle::new(&mut demo.autoplay, "Autoplay trailers"));
            }),
            ("off", |ui, demo| {
                let _ = ui.add(Toggle::new(&mut demo.subtitles, "Subtitles"));
            }),
        ],
    },
    Specimen {
        name: "slider",
        title: "Slider",
        note: "A value picked by dragging, built to match Apple's adoption-guide video: an accent-filled track, and a thumb that is solid at rest and swells into a clear glass lens the moment it is pressed. With steps, each stop is a dot under the track and the thumb snaps to them.",
        motion: "none while dragging (1:1) · press (thumb swells into a lens) · wobble (stretches with the drag, swings past round when it stops)",
        live: slider_live,
        variants: &[
            ("continuous", |ui, demo| {
                let _ = ui.add(Slider::new(&mut demo.volume, 0.0..=1.0, "Volume").width(170.0));
            }),
            ("7 steps", |ui, demo| {
                let _ = ui.add(
                    Slider::new(&mut demo.speed, 0.5..=2.0, "Speed")
                        .ticks(7)
                        .width(170.0),
                );
            }),
        ],
    },
    Specimen {
        name: "segmented",
        title: "Segmented control",
        note: "One of a few closely related options, built to match Apple's adoption-guide video: a plain track and a lighter pill. Press and the pill swells into a glass lens; hold and drag and it follows the pointer, the labels under it reading as selected; let go and it settles on the nearest segment.",
        motion: "press (pill follows the pointer and swells) · snappy (settles on a segment) · hover (faint highlight)",
        live: segmented_live,
        variants: &[("three segments", |ui, demo| {
            let _ = ui.add(Segmented::new(
                &mut demo.quality,
                &["Auto", "1080p", "720p"],
                "Quality",
            ));
        })],
    },
    Specimen {
        name: "surface",
        title: "Surface",
        note: "A piece of glass that holds other things — a bar, a panel, a dialog's sheet. Regular (frosted) for text; clear only over rich artwork with bold content. What sits on it is not glass.",
        motion: "bouncy (appears by its lensing coming up) — see Transitions",
        live: surface_live,
        variants: &[],
    },
];

fn note(ui: &mut egui::Ui, demo: &Demo) {
    label::show(
        ui,
        format!("last: {}", demo.last),
        text::caption(),
        color::TEXT_SECONDARY,
    );
}

fn button_live(ui: &mut egui::Ui, demo: &mut Demo) {
    layout::wrap(ui, space::M, |ui| {
        if ui
            .add(Button::new("Play").icon(lucide::PLAY).size(Size::Large))
            .clicked()
        {
            "Play (glass)".clone_into(&mut demo.last);
        }
        if ui
            .add(
                Button::new("Play")
                    .icon(lucide::PLAY)
                    .kind(ButtonKind::Prominent)
                    .size(Size::Large),
            )
            .clicked()
        {
            "Play (prominent)".clone_into(&mut demo.last);
        }
        if ui
            .add(Button::new("Add to list").icon(lucide::PLUS))
            .clicked()
        {
            "Add to list".clone_into(&mut demo.last);
        }
        if ui
            .add(Button::new("Connect").kind(ButtonKind::Tinted))
            .clicked()
        {
            "Connect".clone_into(&mut demo.last);
        }
        if ui
            .add(Button::new("Cancel").kind(ButtonKind::Plain))
            .clicked()
        {
            "Cancel".clone_into(&mut demo.last);
        }
        state::enabled(ui, false, |ui| {
            let _ = ui.add(Button::new("Unavailable"));
        });
    });
    note(ui, demo);
}

fn icon_button_live(ui: &mut egui::Ui, demo: &mut Demo) {
    layout::row_tall(ui, Size::Large.height(), space::M, |ui| {
        if ui
            .add(IconButton::new(lucide::X, "Close").size(Size::Large))
            .clicked()
        {
            "Close".clone_into(&mut demo.last);
        }
        if ui.add(IconButton::new(lucide::PLUS, "Add")).clicked() {
            "Add".clone_into(&mut demo.last);
        }
        if ui
            .add(IconButton::new(lucide::HEART, "Favourite").selected(demo.favourite))
            .clicked()
        {
            demo.favourite = !demo.favourite;
            demo.last = format!("Favourite = {}", demo.favourite);
        }
        let _ = ui.add(IconButton::new(lucide::SETTINGS, "Settings").size(Size::Small));
    });
    note(ui, demo);
}

fn text_field_live(ui: &mut egui::Ui, demo: &mut Demo) {
    layout::stack(ui, space::M, |ui| {
        let _ = ui.add(TextField::new(&mut demo.server, "Server address").icon(lucide::SERVER));
        let _ = ui.add(TextField::new(&mut demo.user, "Username").icon(lucide::USER));
        let _ = ui.add(
            TextField::new(&mut demo.password, "Password")
                .icon(lucide::LOCK)
                .password(true),
        );
        let _ = ui.add(
            TextField::new(&mut demo.wrong, "Server address")
                .error(true)
                .size(Size::Large),
        );
    });
    label::show(
        ui,
        "Click to focus, type, select, paste; Tab moves between them.",
        text::caption(),
        color::TEXT_SECONDARY,
    );
}

fn toggle_live(ui: &mut egui::Ui, demo: &mut Demo) {
    layout::row_tall(ui, Size::Large.height(), space::M, |ui| {
        let _ = ui.add(Toggle::new(&mut demo.autoplay, "Autoplay trailers"));
        label::show(ui, "Autoplay trailers", text::body(), color::TEXT);
        ui.add_space(space::XL);
        let _ = ui.add(Toggle::new(&mut demo.subtitles, "Subtitles"));
        label::show(ui, "Subtitles", text::body(), color::TEXT);
    });
    label::show(
        ui,
        "Press and hold a knob to see it lift into glass.",
        text::caption(),
        color::TEXT_SECONDARY,
    );
}

fn slider_live(ui: &mut egui::Ui, demo: &mut Demo) {
    layout::row(ui, space::L, |ui| {
        let _ = ui.add(Slider::new(&mut demo.volume, 0.0..=1.0, "Volume"));
        label::show(
            ui,
            format!("volume {:.2}", demo.volume),
            text::caption(),
            color::TEXT_SECONDARY,
        );
    });
    layout::row(ui, space::L, |ui| {
        let _ = ui.add(Slider::new(&mut demo.position, 0.0..=1.0, "Position").width(420.0));
        label::show(
            ui,
            format!("position {:.2}", demo.position),
            text::caption(),
            color::TEXT_SECONDARY,
        );
    });
    layout::row(ui, space::L, |ui| {
        let _ = ui.add(
            Slider::new(&mut demo.speed, 0.5..=2.0, "Speed")
                .ticks(7)
                .width(300.0),
        );
        label::show(
            ui,
            format!("speed {:.2}x — 7 steps", demo.speed),
            text::caption(),
            color::TEXT_SECONDARY,
        );
    });
    label::show(
        ui,
        "Drag fast, then let go: the bauble stretches and springs back. Arrow keys move it when focused — one step at a time on a stepped slider.",
        text::caption(),
        color::TEXT_SECONDARY,
    );
}

fn segmented_live(ui: &mut egui::Ui, demo: &mut Demo) {
    layout::row_tall(ui, Size::Large.height(), space::L, |ui| {
        let _ = ui.add(Segmented::new(
            &mut demo.quality,
            &["Auto", "1080p", "720p"],
            "Quality",
        ));
        let _ = ui.add(
            Segmented::new(
                &mut demo.tab,
                &["Overview", "Episodes", "Cast", "More like this"],
                "Detail tab",
            )
            .size(Size::Medium),
        );
    });
    label::show(
        ui,
        "Press and drag along a track; arrow keys when focused.",
        text::caption(),
        color::TEXT_SECONDARY,
    );
}

fn surface_live(ui: &mut egui::Ui, _demo: &mut Demo) {
    let (stage, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().min(720.0), 150.0),
        egui::Sense::hover(),
    );
    let width = (stage.width() - 2.0 * space::L) / 3.0;
    for (index, glass) in Glass::ALL.into_iter().enumerate() {
        #[allow(clippy::cast_precision_loss, reason = "three panels")]
        let left = stage.left() + index as f32 * (width + space::L);
        let rect = egui::Rect::from_min_size(
            egui::pos2(left, stage.top()),
            egui::vec2(width, stage.height()),
        );
        let name: &'static str = match glass {
            Glass::Standard => "surface-standard",
            Glass::Frosted => "surface-frosted",
            Glass::Clear => "surface-clear",
        };
        Surface::new(glass).show(ui, name, rect, |ui| {
            label::show(ui, glass.label(), text::subheading(), color::TEXT);
            label::show(
                ui,
                match glass {
                    Glass::Standard => "Follows the app's glass setting. Controls.",
                    Glass::Frosted => "Always frosted. Menus, dialogs, panels with text.",
                    Glass::Clear => "Always clear. Lenses; large surfaces over artwork.",
                },
                text::caption(),
                color::TEXT_SECONDARY,
            );
        });
    }
}

/// A tight row of glass controls: press and hold one and its light reaches
/// the others.
pub(super) fn neighbours(ui: &mut egui::Ui, demo: &mut Demo) {
    layout::row_tall(ui, Size::Large.height(), space::S, |ui| {
        for (name, glyph) in [
            ("Previous", lucide::SKIP_BACK),
            ("Rewind", lucide::REWIND),
            ("Play", lucide::PLAY),
            ("Forward", lucide::FAST_FORWARD),
            ("Next", lucide::SKIP_FORWARD),
        ] {
            if ui
                .add(IconButton::new(glyph, name).size(Size::Large))
                .clicked()
            {
                name.clone_into(&mut demo.last);
            }
        }
        ui.add_space(space::S);
        let _ = ui.add(Button::new("Audio & subtitles").size(Size::Large));
    });
}

/// Many of one component at once, to read its cost off the frame profiler.
pub(super) fn stress(ui: &mut egui::Ui) {
    layout::wrap(ui, space::S, |ui| {
        for _ in 0..60 {
            let _ = ui.add(Button::new("Glass").size(Size::Small));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::SPECIMENS;

    /// The rule, as a test: every file in `ui/components/` has a gallery
    /// entry under its own name, and every entry names a real file.
    #[test]
    fn every_component_is_in_the_gallery() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui/components");
        let mut files: Vec<String> = std::fs::read_dir(&dir)
            .unwrap_or_else(|error| panic!("reading {}: {error}", dir.display()))
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let path = entry.path();
                (path.extension().is_some_and(|ext| ext == "rs"))
                    .then(|| path.file_stem()?.to_str().map(str::to_owned))
                    .flatten()
            })
            .collect();
        files.sort();
        let mut registered: Vec<String> = SPECIMENS.iter().map(|s| s.name.to_owned()).collect();
        registered.sort();
        assert_eq!(
            files, registered,
            "ui/components/ and the gallery registry (dev_gallery/specimens.rs) must list the same components"
        );
    }

    #[test]
    fn every_specimen_says_what_it_is_and_how_it_moves() {
        for specimen in SPECIMENS {
            assert!(
                !specimen.title.is_empty() && !specimen.note.is_empty(),
                "{}",
                specimen.name
            );
            assert!(!specimen.motion.is_empty(), "{}", specimen.name);
        }
    }
}
