//! The gallery's registry: one [`Specimen`] per component in
//! `ui/components/`. The page is drawn from this list, and a test checks
//! that every component file has an entry — a component is not done until
//! it is here (ADR-0009).

use eframe::egui;

use crate::ui::components::{
    Badge, Button, ButtonKind, Checkbox, Dialog, IconButton, ListRow, Menu, MenuItem, Popover,
    Progress, Radio, SearchField, Segmented, Select, Sidebar, SidebarEntry, Slider, Surface,
    TextField, Toggle, Toolbar, Tooltip,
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
    /// `JELLYRS_GALLERY_POPUP`, so a screenshot can show an open list;
    /// `JELLYRS_GALLERY_POPUP=menu` opens the sample menu instead.
    open_list: bool,
    open_menu: bool,
    query: String,
    asking: bool,
    adding: bool,
    library: usize,
    place: usize,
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
            open_list: std::env::var("JELLYRS_GALLERY_POPUP").is_ok_and(|v| v != "menu"),
            open_menu: std::env::var("JELLYRS_GALLERY_POPUP").is_ok_and(|v| v == "menu"),
            query: String::new(),
            asking: std::env::var_os("JELLYRS_GALLERY_DIALOG").is_some(),
            adding: false,
            library: 0,
            place: 1,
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
        name: "search_field",
        title: "Search field",
        note: "A text field for finding things: a capsule with a magnifying glass at its start and, once something is typed, a button at its end that clears it. Escape clears it too. The one text field Apple itself makes of glass.",
        motion: "press, hover, hold — as Text field",
        live: search_live,
        variants: &[
            ("empty", |ui, _| {
                let mut query = String::new();
                let _ = ui.add(SearchField::new(&mut query, "Search").width(170.0));
            }),
            ("typed", |ui, _| {
                let mut query = "alien".to_owned();
                let _ = ui.add(SearchField::new(&mut query, "Search").width(170.0));
            }),
        ],
    },
    Specimen {
        name: "tooltip",
        title: "Tooltip",
        note: "A few words that name a control when the pointer rests on it — for controls with no words of their own. It shows after 0.6 s, under the control, and goes the moment the pointer leaves or a button is pressed. It can never be hovered, clicked or focused itself.",
        motion: "fade-quick (arrives and leaves)",
        live: tooltip_live,
        variants: &[],
    },
    Specimen {
        name: "popover",
        title: "Popover",
        note: "A small panel of controls that opens from the control it belongs to. It closes on a press outside it, on Escape, or on its own control again; it does not dim or block the page. Never for a warning — that is a dialog.",
        motion: "snappy (the panel materialises and leaves)",
        live: popover_live,
        variants: &[],
    },
    Specimen {
        name: "dialog",
        title: "Dialog",
        note: "A panel in the middle of the window that has to be answered first — an alert (a question and one to three buttons) or a sheet (a small task). The page behind is dimmed and cannot be used; Escape closes it without choosing. The button that goes ahead sits at the right.",
        motion: "smooth (the panel materialises; the page dims with it)",
        live: dialog_live,
        variants: &[],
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
        note: "A button that drops down a list of actions — Apple's pull-down button. For three or more actions that belong together; for one or two, use buttons. Rows can have an icon, a keyboard shortcut, be switched off or destructive, and be grouped by separators, laid out as on macOS. It remembers nothing: the button always shows the same label.",
        motion: "snappy (the list grows out of its button and goes back into it) · press, hover, hold — as Button",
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
        note: "One of a few closely related options, built to match Apple's adoption-guide video. The track is the app's standard glass. Press and the pill swells into a clear lens; hold and drag and it follows the pointer — but the choice is only made when you let go. An option is a word, or an icon with the word under it.",
        motion: "press (pill follows the pointer and swells) · snappy (settles on a segment) · hover (faint highlight)",
        live: segmented_live,
        variants: &[
            ("three segments", |ui, demo| {
                let _ = ui.add(Segmented::new(
                    &mut demo.quality,
                    &["Auto", "1080p", "720p"],
                    "Quality",
                ));
            }),
            ("with icons", |ui, demo| {
                let _ = ui.add(
                    Segmented::new(&mut demo.library, &LIBRARIES[..2], "Library")
                        .icons(&LIBRARY_ICONS[..2]),
                );
            }),
        ],
    },
    Specimen {
        name: "list_row",
        title: "List row",
        note: "One line of a list or a settings form: an icon, a title with an optional second line, and at its end a value, a chevron or a control. A row that leads somewhere is pressed as a whole; a row with a control leaves the pressing to its control. Not glass — put a group of rows on a surface.",
        motion: "hover (a faint fill under the pointer) · press (a little more)",
        live: list_row_live,
        variants: &[
            ("leads somewhere", |ui, _| {
                ui.set_max_width(190.0);
                let _ = ui.add(ListRow::new("Playback").icon(lucide::PLAY).chevron(true));
            }),
            ("current", |ui, _| {
                ui.set_max_width(190.0);
                let _ = ui.add(ListRow::new("Playback").icon(lucide::PLAY).selected(true));
            }),
        ],
    },
    Specimen {
        name: "sidebar",
        title: "Sidebar",
        note: "The app's top-level places down the side of the window: a panel of glass with headed groups of rows, one of them current. For many places, at most two levels; a segmented control when there are only a few.",
        motion: "hover and press on a row, as List row",
        live: sidebar_live,
        variants: &[],
    },
    Specimen {
        name: "toolbar",
        title: "Toolbar",
        note: "A capsule of glass holding a few controls that belong together. What sits on it is not glass: plain icon buttons, so there is one piece of glass and not glass on glass. It is as wide as what is in it.",
        motion: "hover and press on its buttons — a faint fill, no glass of their own",
        live: toolbar_live,
        variants: &[],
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

const LIBRARIES: [&str; 4] = ["Films", "Series", "Music", "Collections"];
const LIBRARY_ICONS: [char; 4] = [lucide::FILM, lucide::TV, lucide::MUSIC, lucide::LIBRARY];
const AUDIO: [&str; 4] = [
    "English · 5.1",
    "English · Stereo",
    "Dutch · 5.1",
    "Japanese · Stereo",
];
const SORT: [&str; 3] = ["Name", "Date added", "Release year"];
/// A menu with everything a row can have.
const MORE: [MenuItem<'static>; 8] = [
    MenuItem::new("Play next")
        .icon(lucide::PLAY)
        .shortcut("Enter"),
    MenuItem::new("Add to queue")
        .icon(lucide::LIST_PLUS)
        .shortcut("Q"),
    MenuItem::new("Download").icon(lucide::DOWNLOAD).disabled(),
    MenuItem::Separator,
    MenuItem::new("Mark as watched")
        .icon(lucide::CIRCLE_CHECK)
        .shortcut("W"),
    MenuItem::new("Show in library").icon(lucide::FOLDER_OPEN),
    MenuItem::Separator,
    MenuItem::new("Remove from server")
        .icon(lucide::TRASH_2)
        .destructive(),
];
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
        // Once it has scrolled into view: a list whose button is out of
        // sight closes at once.
        if demo.open_list && ui.is_rect_visible(audio.rect) {
            demo.open_list = false;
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
        let more = Menu::with_items("More", &MORE).show(ui);
        if demo.open_menu && ui.is_rect_visible(more.response.rect) {
            demo.open_menu = false;
            popup::set_open(ui.ctx(), more.response.id, true, Some(0));
        }
        if let Some(name) = more
            .chosen
            .and_then(|row| MORE.get(row))
            .and_then(MenuItem::label)
        {
            name.clone_into(&mut demo.last);
        }
        if let Some(action) = Menu::new("Plain", &ACTIONS).show(ui).chosen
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

fn search_live(ui: &mut egui::Ui, demo: &mut Demo) {
    layout::row_tall(ui, Size::Large.height(), space::M, |ui| {
        let _ = ui.add(SearchField::new(&mut demo.query, "Search your library"));
        let _ = ui.add(
            SearchField::new(&mut demo.query, "Search")
                .size(Size::Small)
                .width(180.0),
        );
    });
    label::show(
        ui,
        "Both fields show the same text. Type, then press the button at the end, or Escape.",
        text::caption(),
        color::TEXT_SECONDARY,
    );
}

fn tooltip_live(ui: &mut egui::Ui, _demo: &mut Demo) {
    layout::row_tall(ui, Size::Large.height(), space::S, |ui| {
        for (glyph, words) in [
            (lucide::PLUS, "Add to list"),
            (lucide::HEART, "Favourite"),
            (lucide::SETTINGS, "Playback settings"),
        ] {
            let response = ui.add(IconButton::new(glyph, words));
            Tooltip::new(words).show(ui, &response);
        }
    });
    label::show(
        ui,
        "Rest the pointer on a button for a moment.",
        text::caption(),
        color::TEXT_SECONDARY,
    );
}

fn popover_live(ui: &mut egui::Ui, demo: &mut Demo) {
    layout::row_tall(ui, Size::Large.height(), space::M, |ui| {
        let anchor = ui.add(Button::new("Playback").icon(lucide::SETTINGS));
        let _ = Popover::new(egui::vec2(270.0, 124.0)).show(ui, &anchor, |ui| {
            ui.spacing_mut().item_spacing.y = space::S;
            layout::row(ui, space::M, |ui| {
                let _ = ui.add(Toggle::new(&mut demo.autoplay, "Autoplay trailers"));
                label::show(ui, "Autoplay trailers", text::body(), color::TEXT);
            });
            label::show(ui, "Volume", text::caption(), color::TEXT_SECONDARY);
            let _ = ui.add(Slider::new(&mut demo.volume, 0.0..=1.0, "Volume").width(240.0));
        });
    });
    label::show(
        ui,
        "Press the button; use what is inside; press anywhere else to close it.",
        text::caption(),
        color::TEXT_SECONDARY,
    );
}

fn dialog_live(ui: &mut egui::Ui, demo: &mut Demo) {
    layout::row_tall(ui, Size::Large.height(), space::M, |ui| {
        if ui.add(Button::new("Remove server…")).clicked() {
            demo.asking = true;
        }
        if ui.add(Button::new("Add server…")).clicked() {
            demo.adding = true;
        }
    });
    let alert = [
        ("Cancel", ButtonKind::Glass),
        ("Remove", ButtonKind::Tinted),
    ];
    if let Some(pressed) = Dialog::new("Remove this server?")
        .message("Your sign-in for it is forgotten. What you have watched stays on the server.")
        .buttons(&alert)
        .show(ui, &mut demo.asking)
        && let Some((words, _)) = alert.get(pressed)
    {
        demo.last = format!("alert: {words}");
    }
    let sheet = [
        ("Cancel", ButtonKind::Glass),
        ("Connect", ButtonKind::Prominent),
    ];
    if let Some(pressed) = Dialog::new("Add a server")
        .message("The address of your Jellyfin server.")
        .buttons(&sheet)
        .show_with(ui, &mut demo.adding, Size::Medium.height(), |ui| {
            let _ = ui.add(
                TextField::new(&mut demo.server, "https://media.example.org")
                    .icon(lucide::SERVER)
                    .width(352.0),
            );
        })
        && let Some((words, _)) = sheet.get(pressed)
    {
        demo.last = format!("sheet: {words}");
    }
    note(ui, demo);
}

const PLACES: [SidebarEntry<'static>; 8] = [
    SidebarEntry::Header("LIBRARY"),
    SidebarEntry::Item {
        icon: lucide::HOUSE,
        label: "Home",
    },
    SidebarEntry::Item {
        icon: lucide::FILM,
        label: "Films",
    },
    SidebarEntry::Item {
        icon: lucide::TV,
        label: "Series",
    },
    SidebarEntry::Item {
        icon: lucide::MUSIC,
        label: "Music",
    },
    SidebarEntry::Header("YOU"),
    SidebarEntry::Item {
        icon: lucide::HEART,
        label: "Favourites",
    },
    SidebarEntry::Item {
        icon: lucide::DOWNLOAD,
        label: "Downloads",
    },
];

fn list_row_live(ui: &mut egui::Ui, demo: &mut Demo) {
    let (stage, _) = ui.allocate_exact_size(
        egui::vec2(
            ui.available_width().min(460.0),
            4.0 * 44.0 + 58.0 + 2.0 * space::S,
        ),
        egui::Sense::hover(),
    );
    Surface::new(Glass::Panel)
        .padding(space::S)
        .show(ui, "list-rows", stage, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if ui
                .add(
                    ListRow::new("Server")
                        .subtitle("media.example.org · signed in as alex")
                        .icon(lucide::SERVER)
                        .chevron(true),
                )
                .clicked()
            {
                "Server".clone_into(&mut demo.last);
            }
            if ui
                .add(
                    ListRow::new("Audio language")
                        .icon(lucide::LANGUAGES)
                        .value("English")
                        .chevron(true),
                )
                .clicked()
            {
                "Audio language".clone_into(&mut demo.last);
            }
            let _ = ListRow::new("Autoplay trailers")
                .icon(lucide::PLAY)
                .show_with(ui, |ui| {
                    let _ = ui.add(Toggle::new(&mut demo.autoplay, "Autoplay trailers"));
                });
            let _ = ListRow::new("Quality")
                .icon(lucide::MONITOR)
                .show_with(ui, |ui| {
                    let _ = ui.add(
                        Select::new(&mut demo.quality, &["Auto", "1080p", "720p"], "Quality")
                            .size(Size::Small),
                    );
                });
            state::enabled(ui, false, |ui| {
                let _ = ui.add(
                    ListRow::new("Downloads")
                        .icon(lucide::DOWNLOAD)
                        .value("Off"),
                );
            });
        });
    note(ui, demo);
}

fn sidebar_live(ui: &mut egui::Ui, demo: &mut Demo) {
    let (stage, _) = ui.allocate_exact_size(egui::vec2(220.0, 300.0), egui::Sense::hover());
    let _ = Sidebar::new(&mut demo.place, &PLACES, "Library").show(ui, stage);
}

fn toolbar_live(ui: &mut egui::Ui, demo: &mut Demo) {
    layout::row_tall(ui, 44.0, space::M, |ui| {
        Toolbar::new("history").show(ui, |ui| {
            for (glyph, words) in [
                (lucide::ARROW_LEFT, "Back"),
                (lucide::ARROW_RIGHT, "Forward"),
            ] {
                let response = ui.add(IconButton::new(glyph, words).plain());
                Tooltip::new(words).show(ui, &response);
                if response.clicked() {
                    words.clone_into(&mut demo.last);
                }
            }
        });
        Toolbar::new("transport").show(ui, |ui| {
            for (glyph, words) in [
                (lucide::SKIP_BACK, "Previous"),
                (lucide::PLAY, "Play"),
                (lucide::SKIP_FORWARD, "Next"),
            ] {
                if ui.add(IconButton::new(glyph, words).plain()).clicked() {
                    words.clone_into(&mut demo.last);
                }
            }
        });
        Toolbar::new("view").show(ui, |ui| {
            let subtitles = ui.add(
                IconButton::new(lucide::CAPTIONS, "Subtitles")
                    .plain()
                    .selected(demo.subtitles),
            );
            if subtitles.clicked() {
                demo.subtitles = !demo.subtitles;
            }
            let _ = ui.add(IconButton::new(lucide::VOLUME_2, "Volume").plain());
            let _ = ui.add(IconButton::new(lucide::MAXIMIZE, "Full screen").plain());
        });
    });
    note(ui, demo);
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
    ui.add_space(space::S);
    let _ = ui.add(Segmented::new(&mut demo.library, &LIBRARIES, "Library").icons(&LIBRARY_ICONS));
    ui.add_space(space::XS);
    label::show(
        ui,
        "Press and drag along a track — nothing changes until you let go. Arrow keys when focused.",
        text::caption(),
        color::TEXT_SECONDARY,
    );
}

fn surface_live(ui: &mut egui::Ui, _demo: &mut Demo) {
    let (stage, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().min(960.0), 150.0),
        egui::Sense::hover(),
    );
    #[allow(clippy::cast_precision_loss, reason = "a handful of panels")]
    let count = Glass::ALL.len() as f32;
    let width = (stage.width() - (count - 1.0) * space::L) / count;
    for (index, glass) in Glass::ALL.into_iter().enumerate() {
        #[allow(clippy::cast_precision_loss, reason = "a handful of panels")]
        let left = stage.left() + index as f32 * (width + space::L);
        let rect = egui::Rect::from_min_size(
            egui::pos2(left, stage.top()),
            egui::vec2(width, stage.height()),
        );
        let name: &'static str = match glass {
            Glass::Standard => "surface-standard",
            Glass::Frosted => "surface-frosted",
            Glass::Clear => "surface-clear",
            Glass::Panel => "surface-panel",
        };
        Surface::new(glass).show(ui, name, rect, |ui| {
            label::show(ui, glass.label(), text::subheading(), color::TEXT);
            label::show(
                ui,
                match glass {
                    Glass::Standard => "Follows the app's glass setting. Controls.",
                    Glass::Frosted => "Always frosted. Menus, dialogs, panels with text.",
                    Glass::Clear => "Always clear. Lenses; large surfaces over artwork.",
                    Glass::Panel => {
                        "Follows the setting, never fully clear. Lists, popovers, dialogs."
                    }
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
