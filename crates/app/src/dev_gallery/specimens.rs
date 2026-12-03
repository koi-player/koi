//! The gallery's registry: one [`Specimen`] per component in
//! `ui/components/`. The page is drawn from this list, and a test checks
//! that every component file has an entry — a component is not done until
//! it is here (ADR-0009).

mod controls;
mod panels;

use eframe::egui;

use crate::ui::components::{
    AvatarButton, Button, Checkbox, IconButton, ListRow, Menu, Radio, SearchField, Segmented,
    Select, Slider, TextField, Toggle,
};
use crate::ui::label;
use crate::ui::tokens::{Size, color, text};
use crate::widgets::icon::lucide;

use controls::{
    LIBRARIES, LIBRARY_ICONS, avatar_button_live, badge_live, button_live, checkbox_live,
    chip_live, code_field_live, glass_loader_live, icon_button_live, key_combo_live,
    media_row_live, poster_card_live, progress_live, radio_live, search_live, segmented_live,
    slider_live, step_dots_live, stepper_live, swatches_live, text_field_live, toggle_live,
};
use panels::{
    ACTIONS, AUDIO, SORT, context_menu_live, dialog_live, list_row_live, menu_live, popover_live,
    select_live, sidebar_live, surface_live, tab_bar_live, toolbar_live, tooltip_live,
};
pub(super) use panels::{neighbours, stress};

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
    genres: [bool; 4],
    remember: bool,
    resume: bool,
    streaming: usize,
    audio: usize,
    sort: usize,
    /// When the sample spinner stops, in seconds of app time.
    busy_until: f64,
    /// When the sample glass loaders stop, in seconds of app time.
    loading_until: f64,
    /// The step the sample step dots are on.
    step: usize,
    /// Open the sample select's list on the first frame — set by
    /// `KOI_GALLERY_POPUP`, so a screenshot can show an open list;
    /// `KOI_GALLERY_POPUP=menu` opens the sample menu instead.
    open_list: bool,
    open_menu: bool,
    query: String,
    asking: bool,
    adding: bool,
    library: usize,
    place: usize,
    /// What is typed in the sidebar's own search field.
    place_query: String,
    tab_place: usize,
    tab_open: bool,
    /// `KOI_GALLERY_SIDEBAR=cycle`: the tab bar opens and closes on
    /// its own, for looking at and measuring the change itself.
    tab_cycle: bool,
    /// `KOI_GALLERY_SIDEBAR=held`: the tab bar is drawn as if it were
    /// being held, its pill lifted into a lens — for a screenshot.
    tab_held: bool,
    countdown: u32,
    code: String,
    swatch: usize,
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
            genres: [false, true, false, false],
            remember: true,
            resume: false,
            streaming: 0,
            audio: 0,
            sort: 1,
            busy_until: 0.0,
            loading_until: 0.0,
            step: 1,
            open_list: std::env::var("KOI_GALLERY_POPUP").is_ok_and(|v| v != "menu"),
            open_menu: std::env::var("KOI_GALLERY_POPUP").is_ok_and(|v| v == "menu"),
            query: String::new(),
            asking: std::env::var_os("KOI_GALLERY_DIALOG").is_some(),
            adding: false,
            library: 0,
            place: 1,
            place_query: String::new(),
            tab_place: 1,
            tab_open: std::env::var("KOI_GALLERY_SIDEBAR").is_ok_and(|v| v != "held"),
            tab_cycle: std::env::var("KOI_GALLERY_SIDEBAR").is_ok_and(|v| v == "cycle"),
            tab_held: std::env::var("KOI_GALLERY_SIDEBAR").is_ok_and(|v| v == "held"),
            countdown: 10,
            code: "123".to_owned(),
            swatch: 1,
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
                let _ = ui.add(Button::glass("Play").icon(lucide::PLAY).size(Size::Large));
            }),
            ("glass · medium", |ui, _| {
                let _ = ui.add(Button::glass("Add to list").icon(lucide::PLUS));
            }),
            ("prominent · large", |ui, _| {
                let _ = ui.add(Button::prominent("Play").icon(lucide::PLAY));
            }),
            ("tinted · medium", |ui, _| {
                let _ = ui.add(Button::tinted("Connect"));
            }),
            ("plain · small", |ui, _| {
                let _ = ui.add(Button::plain("Cancel"));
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
                let _ = ui.add(IconButton::glass(lucide::X, "Close").size(Size::Large));
            }),
            ("medium", |ui, _| {
                let _ = ui.add(IconButton::glass(lucide::PLUS, "Add"));
            }),
            ("selected", |ui, _| {
                let _ = ui.add(IconButton::glass(lucide::HEART, "Favourite").selected(true));
            }),
        ],
    },
    Specimen {
        name: "media_row",
        title: "Media row",
        note: "A landscape picture (an episode's still) with a title and a second line beside it, pressed as a whole. For things whose picture is wide: episodes in search results, later an episode list. An icon stands in until the picture arrives. Not glass.",
        motion: "hover and press lighten the row a little; nothing moves",
        live: media_row_live,
        variants: &[
            ("no picture yet", |ui, _| {
                ui.set_width(360.0);
                let _ = ui.add(
                    crate::ui::components::MediaRow::new("Good News About Hell", lucide::TV)
                        .subtitle("Severance · S1 · E1"),
                );
            }),
            ("selected", |ui, _| {
                ui.set_width(360.0);
                let _ = ui.add(
                    crate::ui::components::MediaRow::new("Half Loop", lucide::TV)
                        .subtitle("Severance · S1 · E2")
                        .selected(true),
                );
            }),
        ],
    },
    Specimen {
        name: "poster_card",
        title: "Poster card",
        note: "A poster with its title under it and a second line under that, pressed as a whole to open the thing. Until the picture arrives (or when there is none) the poster's place shows an icon for the kind of thing. Not glass. The quick switcher's results are these (features/0013).",
        motion: "hover and press lighten the poster a little; nothing moves",
        live: poster_card_live,
        variants: &[
            ("no picture yet", |ui, _| {
                let _ = ui.add(
                    crate::ui::components::PosterCard::new("Dune", lucide::FILM)
                        .subtitle("Film · 2021"),
                );
            }),
            ("selected", |ui, _| {
                let _ = ui.add(
                    crate::ui::components::PosterCard::new(
                        "A very long series title indeed",
                        lucide::TV,
                    )
                    .subtitle("Series · 2008")
                    .selected(true),
                );
            }),
        ],
    },
    Specimen {
        name: "avatar_button",
        title: "Avatar button",
        note: "A round glass button showing a person: their picture inside the glass's rim, or the first letter of their name until it arrives (or when they have none). Opens what belongs to them — the account menu at the top of the app shell (features/0012). Here with initials; the picture is the splash's cached avatar.",
        motion: "press · hover · hold — as Icon button",
        live: avatar_button_live,
        variants: &[
            ("large", |ui, _| {
                let _ = ui.add(AvatarButton::new("Alex", "Account").size(Size::Large));
            }),
            ("medium", |ui, _| {
                let _ = ui.add(AvatarButton::new("sam", "Account"));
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
        motion: "pop (grows out of its control) · fade-quick (leaves)",
        live: popover_live,
        variants: &[],
    },
    Specimen {
        name: "dialog",
        title: "Dialog",
        note: "A panel in the middle of the window that has to be answered first — an alert (a question and one to three buttons) or a sheet (a small task). The page behind is dimmed and cannot be used; Escape closes it without choosing. The button that goes ahead sits at the right.",
        motion: "pop (fades in and settles to size; the page dims with it) · fade-quick (leaves)",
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
        name: "stepper",
        title: "Stepper",
        note: "A number nudged by a fixed step between a least and a most: Apple's stepper, a narrow glass capsule split into an up and a down arrow, the value beside it. At either end that half greys. With focus on a half, the arrow keys step.",
        motion: "none (a half lights under the pointer and when pressed)",
        live: stepper_live,
        variants: &[],
    },
    Specimen {
        name: "key_combo",
        title: "Key combo",
        note: "A keyboard shortcut as key caps, one a key held, as System Settings shows one. Pressing it is the caller's to answer: Settings → Shortcuts then waits for keys, ringed in the accent. Red when another command has the same shortcut.",
        motion: "none (a wash under the pointer)",
        live: key_combo_live,
        variants: &[],
    },
    Specimen {
        name: "code_field",
        title: "Code field",
        note: "A short code of digits, one box a digit, as a sign-in code is typed on Apple's devices: the next box has a ring and a caret, a paste fills them all, anything not a digit is left out. The caller acts once every box is full; there is nothing to press.",
        motion: "the caret blinks",
        live: code_field_live,
        variants: &[],
    },
    Specimen {
        name: "swatches",
        title: "Swatches",
        note: "A choice of a few colours, each a disc; the chosen one stands in a ring, as Apple's accent colours do. For when the colour itself is the choice. Each disc is a named radio button (\"Colour: Yellow\").",
        motion: "none (a disc grows a little under the pointer)",
        live: swatches_live,
        variants: &[],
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
        name: "option_card",
        title: "Option card",
        note: "One of a few options that exclude each other, each a card with an icon, a name and a line saying what it does — side by side, as one choice. Not glass, so it can sit on a panel.",
        motion: "snappy (the accent wash and ring arrive) · press (shrinks a touch) · hover (a faint lift)",
        live: controls::option_card_live,
        variants: &[],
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
        note: "Pick one of a list from a drop-down — Apple's pop-up button. The button is the app's standard glass and shows the current choice; the list is a floating glass panel that opens over the button with the current choice in place, a check mark on it. Space, Enter or an arrow opens it; arrows move; Enter chooses; Escape closes.",
        motion: "pop (the list grows out of its button) · fade-quick (it leaves) · press, hover, hold — as Button",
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
        motion: "pop (the list grows out of its button) · fade-quick (it leaves) · press, hover, hold — as Button",
        live: menu_live,
        variants: &[("medium", |ui, _| {
            let _ = Menu::new("More", &ACTIONS).show(ui);
        })],
    },
    Specimen {
        name: "context_menu",
        title: "Context menu",
        note: "What a right-click on something offers — Apple's contextual menu: the list a Menu drops down, opened where the pointer is, with only the actions that make sense for that thing (Play, Mark as watched, Add to favourites). Never the only way to do something. Right-click the poster.",
        motion: "pop (the list grows out of the pointer) · fade-quick (it leaves)",
        live: context_menu_live,
        variants: &[("on a poster", |ui, _| {
            let response = ui.add(
                crate::ui::components::PosterCard::new("Dune", lucide::FILM)
                    .subtitle("Film · 2021"),
            );
            let _ =
                crate::ui::components::ContextMenu::new(&panels::ITEM_ACTIONS).show(ui, &response);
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
        name: "glass_loader",
        title: "Glass loader",
        note: "A small drop of clear liquid glass that keeps changing its outline and turning, while droplets bud off, circle and merge back — the splash's drop at any size (every length follows the radius). Like the spinner it keeps the app drawing, so show it only while something is really happening; with motion off it is one still, round drop. The splash uses its parts to grow the same drop over the window at its end.",
        motion: "wobble (each change of outline overshoots and settles) · the turn and the droplets run on the motion clock at the splash's two paces — not presets: they have no end",
        live: glass_loader_live,
        variants: &[],
    },
    Specimen {
        name: "step_dots",
        title: "Step dots",
        note: "A minimal stepper: a short row of dots saying how far along a flow is — the current step a short bright capsule, the steps done bright, the ones to come dim. Apple's page control is the nearest relative. Not glass and not pressed. The setup screen shows them, a fixed way up from the window's bottom.",
        motion: "snappy (the capsule slides to the next step and the colours change with it)",
        live: step_dots_live,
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
        name: "chip",
        title: "Chip",
        note: "A filter that is on or off — Favourites, a genre. Accent-tinted when on. With a chevron it opens more chips (in a popover) instead of switching. Glass on the page; plain where it sits on glass.",
        motion: "press (as a button)",
        live: chip_live,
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
        motion: "one shared highlight for its buttons: snappy on its leading edge, smooth on the trailing one, so it stretches as it flows from button to button; it swells under a press",
        live: toolbar_live,
        variants: &[],
    },
    Specimen {
        name: "tab_bar",
        title: "Tab bar",
        note: "The app's top-level places as a capsule of glass floating at the top — which opens into a sidebar and closes back. iPadOS's navigation: the button at the bar's leading end turns it into a sidebar on the leading edge, the same button turns it back, and one piece of glass does both. Few tabs, one word each. The tabs are chosen from as a segmented control is: hold the bar and the pill lifts into a lens that follows the pointer; the choice is made by letting go.",
        motion: "expand (the glass travels between bar and sidebar while their contents cross over) · snappy (the pill slides to the chosen tab) · press (the pill follows a held pointer, and lifts into a lens)",
        live: tab_bar_live,
        variants: &[],
    },
    Specimen {
        name: "surface",
        title: "Surface",
        note: "A piece of glass that holds other things — a bar, a panel. Four kinds: standard (follows the app's glass setting), frosted and clear (always that), and panel (follows the setting but never fully clear — for text). What sits on it is not glass.",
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
        color::secondary(),
    );
}

#[cfg(test)]
mod tests {
    use super::SPECIMENS;

    /// The rule, as a test: every file in `ui/components/` has a gallery
    /// entry under its own name, and every entry names a real file.
    #[test]
    fn every_component_is_in_the_gallery() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui/src/ui/components");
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
}
