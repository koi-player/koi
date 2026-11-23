//! The gallery's registry: one [`Specimen`] per component in
//! `ui/components/`. The page is drawn from this list, and a test checks
//! that every component file has an entry — a component is not done until
//! it is here (ADR-0009).

use eframe::egui;

use crate::ui::components::{
    Badge, Button, ButtonKind, Checkbox, IconButton, Menu, Progress, Radio, Segmented, Select,
    Slider, Surface, TextField, Toggle,
};
use crate::ui::label;
use crate::ui::layout;
use crate::ui::material::Glass;
use crate::ui::popup;
use crate::ui::state;
use crate::ui::tokens::{Size, color, space, text};
use crate::widgets::icon::lucide;

/// The values the gallery's live specimens act on.
#[allow(
    clippy::struct_excessive_bools,
    reason = "a bag of unrelated demo values, one per control"
)]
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
    remember: bool,
    resume: bool,
    streaming: usize,
    audio: usize,
    sort: usize,
    /// When the sample spinner stops, in seconds of app time.
    busy_until: f64,
    /// Open the sample select's list on the first frame — set by
    /// `JELLYRS_GALLERY_POPUP`, so a screenshot can show an open list.
    open_list: bool,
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
            remember: true,
            resume: false,
            streaming: 0,
            audio: 0,
            sort: 1,
            busy_until: 0.0,
            open_list: std::env::var_os("JELLYRS_GALLERY_POPUP").is_some(),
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
        note: "A switch, shaped like Apple's: a long low track and a capsule knob. The knob is solid at rest and lifts into a clear lens only while it is held — larger than the track, overhanging its edges. It can be dragged; pulled past an end it follows a little way.",
        motion: "snappy (knob travel) · press (knob swells into a lens, and follows a drag)",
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
        name: "checkbox",
        title: "Checkbox",
        note: "An on/off choice with its label, for dense lists and for forms confirmed afterwards; a toggle is for a setting that takes effect at once. Not glass — Apple's is a plain filled box. Pressing the words ticks the box.",
        motion: "snappy (the tick arrives and leaves) · press (the box shrinks a touch) · hover (a faint lift)",
        live: checkbox_live,
        variants: &[
            ("off", |ui, _| {
                let mut off = false;
                let _ = ui.add(Checkbox::new(&mut off, "Subtitles"));
            }),
            ("on", |ui, _| {
                let mut on = true;
                let _ = ui.add(Checkbox::new(&mut on, "Subtitles"));
            }),
        ],
    },
    Specimen {
        name: "radio",
        title: "Radio button",
        note: "One of a few options that exclude each other, one per line with its own words. A segmented control when the options are short and switch a view; a select when there are many.",
        motion: "snappy (the dot arrives and leaves) · press (the ring shrinks a touch) · hover (a faint lift)",
        live: radio_live,
        variants: &[
            ("off", |ui, _| {
                let mut selected = 1;
                let _ = ui.add(Radio::new(&mut selected, 0, "Original"));
            }),
            ("on", |ui, _| {
                let mut selected = 0;
                let _ = ui.add(Radio::new(&mut selected, 0, "Original"));
            }),
        ],
    },
    Specimen {
        name: "select",
        title: "Select",
        note: "Pick one of a list from a drop-down — Apple's pop-up button. The button is the app's standard glass and shows the current choice; the list is frosted glass (text has to stay readable over anything) with a check on the current one. Space, Enter or an arrow opens it; arrows move; Enter chooses; Escape closes.",
        motion: "snappy (the list materialises and leaves) · press, hover, hold — as Button",
        live: select_live,
        variants: &[
            ("medium", |ui, _| {
                let mut selected = 0;
                let _ = ui.add(Select::new(&mut selected, &AUDIO, "Audio track"));
            }),
            ("small", |ui, _| {
                let mut selected = 1;
                let _ = ui.add(Select::new(&mut selected, &SORT, "Sort by").size(Size::Small));
            }),
        ],
    },
    Specimen {
        name: "menu",
        title: "Menu",
        note: "A button that drops down a list of actions — Apple's pull-down button. For three or more actions that belong together; for one or two, use buttons. It remembers nothing: the button always shows the same label.",
        motion: "snappy (the list materialises and leaves) · press, hover, hold — as Button",
        live: menu_live,
        variants: &[("medium", |ui, _| {
            let _ = Menu::new("More", &ACTIONS).show(ui);
        })],
    },
    Specimen {
        name: "progress",
        title: "Progress",
        note: "How far along something is: a bar when that is known, a spinner when it is not. Not glass. The spinner keeps the app drawing while it is on screen, so show one only while something is really happening; with motion off it is a still ring.",
        motion: "smooth (the bar glides to a new value) · the spinner turns once every 0.9 s — not a preset: it has no end to settle on",
        live: progress_live,
        variants: &[],
    },
    Specimen {
        name: "badge",
        title: "Badge",
        note: "A short fact in a small box — 4K, HDR, New, a count. It says something and does nothing: it cannot be pressed. Quiet by default; solid for the one fact that has to stand out.",
        motion: "none",
        live: badge_live,
        variants: &[],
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

const AUDIO: [&str; 4] = [
    "English · 5.1",
    "English · Stereo",
    "Dutch · 5.1",
    "Japanese · Stereo",
];
const SORT: [&str; 3] = ["Name", "Date added", "Release year"];
const ACTIONS: [&str; 4] = [
    "Play next",
    "Add to queue",
    "Mark as watched",
    "Show in library",
];
const DIRECT: [&str; 3] = [
    "Automatic — let the server decide",
    "Always original quality",
    "Always convert to 1080p",
];

fn checkbox_live(ui: &mut egui::Ui, demo: &mut Demo) {
    layout::stack(ui, space::S, |ui| {
        let _ = ui.add(Checkbox::new(&mut demo.remember, "Remember me on this PC"));
        let _ = ui.add(Checkbox::new(&mut demo.resume, "Resume where I left off"));
        state::enabled(ui, false, |ui| {
            let mut locked = true;
            let _ = ui.add(Checkbox::new(&mut locked, "Set by your server"));
        });
    });
}

fn radio_live(ui: &mut egui::Ui, demo: &mut Demo) {
    layout::stack(ui, space::S, |ui| {
        for (value, words) in DIRECT.iter().enumerate() {
            let _ = ui.add(Radio::new(&mut demo.streaming, value, words));
        }
    });
}

fn select_live(ui: &mut egui::Ui, demo: &mut Demo) {
    layout::row_tall(ui, Size::Medium.height(), space::M, |ui| {
        label::show(ui, "Audio", text::label(), color::TEXT);
        let audio = ui.add(Select::new(&mut demo.audio, &AUDIO, "Audio track"));
        if std::mem::take(&mut demo.open_list) {
            popup::set_open(ui.ctx(), audio.id, true, Some(demo.audio));
        }
        ui.add_space(space::L);
        label::show(ui, "Sort by", text::label(), color::TEXT);
        let _ = ui.add(Select::new(&mut demo.sort, &SORT, "Sort by").size(Size::Small));
    });
    label::show(
        ui,
        "Press one, or give it focus and press an arrow key.",
        text::caption(),
        color::TEXT_SECONDARY,
    );
}

fn menu_live(ui: &mut egui::Ui, demo: &mut Demo) {
    layout::row_tall(ui, Size::Medium.height(), space::M, |ui| {
        if let Some(action) = Menu::new("More", &ACTIONS).show(ui).chosen
            && let Some(name) = ACTIONS.get(action)
        {
            (*name).clone_into(&mut demo.last);
        }
        if let Some(order) = Menu::new("Sort", &SORT).size(Size::Small).show(ui).chosen
            && let Some(name) = SORT.get(order)
        {
            demo.last = format!("sort by {name}");
        }
    });
    note(ui, demo);
}

fn progress_live(ui: &mut egui::Ui, demo: &mut Demo) {
    layout::row(ui, space::L, |ui| {
        let _ = ui.add(Progress::bar(demo.position, "Download"));
        label::show(
            ui,
            format!("{:.0}%", demo.position * 100.0),
            text::caption(),
            color::TEXT_SECONDARY,
        );
        // A spinner keeps the app drawing, so the page shows one only for
        // a few seconds at a time, on request.
        let now = ui.input(|i| i.time);
        if now < demo.busy_until {
            let _ = ui.add(Progress::spinner("Connecting"));
            label::show(ui, "Connecting…", text::caption(), color::TEXT_SECONDARY);
        } else if ui
            .add(Button::new("Spin for 4 seconds").size(Size::Small))
            .clicked()
        {
            demo.busy_until = now + 4.0;
        }
    });
    layout::row(ui, space::L, |ui| {
        if ui.add(Button::new("Add 20%").size(Size::Small)).clicked() {
            demo.position = if demo.position >= 0.999 {
                0.0
            } else {
                (demo.position + 0.2).min(1.0)
            };
        }
        label::show(
            ui,
            "The bar glides to its new length; at 100% the button starts it over.",
            text::caption(),
            color::TEXT_SECONDARY,
        );
    });
}

fn badge_live(ui: &mut egui::Ui, _demo: &mut Demo) {
    layout::row(ui, space::S, |ui| {
        for fact in ["4K", "HDR", "Dolby Vision", "5.1", "CC"] {
            let _ = ui.add(Badge::new(fact));
        }
        ui.add_space(space::M);
        let _ = ui.add(Badge::new("New").solid(color::ACCENT));
        let _ = ui.add(Badge::new("12").solid(color::DESTRUCTIVE));
    });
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
