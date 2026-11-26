//! The gallery's live samples of everything made of a panel or that opens
//! one — lists, popovers, dialogs, list rows, sidebar, toolbar, surfaces —
//! and the two sections that show glass controls together.

use eframe::egui;

use super::{Demo, note};
use crate::ui::components::{
    Button, ButtonKind, Dialog, IconButton, ListRow, Menu, MenuItem, Popover, Select, Sidebar,
    SidebarEntry, Slider, Surface, TabBar, TextField, Toggle, Toolbar, Tooltip,
};
use crate::ui::label;
use crate::ui::layout;
use crate::ui::material::Glass;
use crate::ui::motion;
use crate::ui::popup;
use crate::ui::state;
use crate::ui::tokens::{Size, color, space, text};
use crate::widgets::icon::lucide;

pub(super) const AUDIO: [&str; 4] = [
    "English · 5.1",
    "English · Stereo",
    "Dutch · 5.1",
    "Japanese · Stereo",
];
pub(super) const SORT: [&str; 3] = ["Name", "Date added", "Release year"];
/// A menu with everything a row can have.
pub(super) const MORE: [MenuItem<'static>; 8] = [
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
pub(super) const ACTIONS: [&str; 4] = [
    "Play next",
    "Add to queue",
    "Mark as watched",
    "Show in library",
];

pub(super) fn select_live(ui: &mut egui::Ui, demo: &mut Demo) {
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

/// What a right-click on a film offers.
pub(in crate::dev_gallery) const ITEM_ACTIONS: [MenuItem<'static>; 5] = [
    MenuItem::new("Play").icon(lucide::PLAY),
    MenuItem::new("Details").icon(lucide::INFO),
    MenuItem::Separator,
    MenuItem::new("Mark as watched").icon(lucide::CIRCLE_CHECK),
    MenuItem::new("Add to favourites").icon(lucide::HEART),
];

pub(super) fn context_menu_live(ui: &mut egui::Ui, demo: &mut Demo) {
    use crate::ui::components::{ContextMenu, PosterCard};
    layout::row_tall(ui, PosterCard::height(110.0), space::M, |ui| {
        let response = ui.add(PosterCard::new("Dune", lucide::FILM).subtitle("Film · 2021"));
        if let Some(name) = ContextMenu::new(&ITEM_ACTIONS)
            .show(ui, &response)
            .and_then(|row| ITEM_ACTIONS.get(row))
            .and_then(MenuItem::label)
        {
            name.clone_into(&mut demo.last);
        }
    });
    note(ui, demo);
}

pub(super) fn menu_live(ui: &mut egui::Ui, demo: &mut Demo) {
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

pub(super) fn tooltip_live(ui: &mut egui::Ui, _demo: &mut Demo) {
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

pub(super) fn popover_live(ui: &mut egui::Ui, demo: &mut Demo) {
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

pub(super) fn dialog_live(ui: &mut egui::Ui, demo: &mut Demo) {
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

pub(super) const PLACES: [SidebarEntry<'static>; 8] = [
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

pub(super) fn list_row_live(ui: &mut egui::Ui, demo: &mut Demo) {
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

pub(super) const NAVIGATION: [SidebarEntry<'static>; 7] = [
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
];

/// Seconds the tab bar stays in each shape when it changes on its own.
const TAB_CYCLE: f64 = 1.2;

pub(super) fn tab_bar_live(ui: &mut egui::Ui, demo: &mut Demo) {
    let (stage, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().min(900.0), 340.0),
        egui::Sense::hover(),
    );
    if demo.tab_cycle {
        demo.tab_open = (motion::now(ui.ctx()) / TAB_CYCLE).rem_euclid(2.0) >= 1.0;
        ui.ctx().request_repaint();
    }
    // A stand-in for a window: the bar floats over whatever is behind it.
    ui.painter().rect_stroke(
        stage,
        crate::ui::tokens::radius::PANEL,
        egui::Stroke::new(1.0, color::SEPARATOR),
        egui::StrokeKind::Inside,
    );
    let place = NAVIGATION
        .iter()
        .filter_map(|entry| match entry {
            SidebarEntry::Item { label, .. } => Some(*label),
            SidebarEntry::Header(_) => None,
        })
        .nth(demo.tab_place)
        .unwrap_or_default();
    if demo.tab_held {
        state::force(ui.ctx(), Some(state::Forced::Pressed));
    }
    let _ = TabBar::new(&mut demo.tab_place, &mut demo.tab_open, &NAVIGATION, "Main").show(
        ui,
        stage,
        |ui| {
            let mut page =
                ui.new_child(egui::UiBuilder::new().max_rect(ui.max_rect().shrink(space::L)));
            label::show(&mut page, place, text::heading(), color::TEXT);
            label::show(
                &mut page,
                "The page goes here. Press the button at the bar's left end.",
                text::caption(),
                color::TEXT_SECONDARY,
            );
        },
    );
    if demo.tab_held {
        state::force(ui.ctx(), None);
    }
}

pub(super) fn sidebar_live(ui: &mut egui::Ui, demo: &mut Demo) {
    let (stage, _) = ui.allocate_exact_size(egui::vec2(220.0, 300.0), egui::Sense::hover());
    let _ = Sidebar::new(&mut demo.place, &PLACES, "Library").show(ui, stage);
}

pub(super) fn toolbar_live(ui: &mut egui::Ui, demo: &mut Demo) {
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

pub(super) fn surface_live(ui: &mut egui::Ui, _demo: &mut Demo) {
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
            Glass::Bar => "surface-bar",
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
                    Glass::Bar => "Mostly frosted, darkened. The tab bar, search, results.",
                },
                text::caption(),
                color::TEXT_SECONDARY,
            );
        });
    }
}

/// A tight row of glass controls: press and hold one and its light reaches
/// the others.
pub(in crate::dev_gallery) fn neighbours(ui: &mut egui::Ui, demo: &mut Demo) {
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
pub(in crate::dev_gallery) fn stress(ui: &mut egui::Ui) {
    layout::wrap(ui, space::S, |ui| {
        for _ in 0..60 {
            let _ = ui.add(Button::new("Glass").size(Size::Small));
        }
    });
}
