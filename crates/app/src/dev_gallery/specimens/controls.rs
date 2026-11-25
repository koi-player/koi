//! The gallery's live samples of the controls: the things a user presses,
//! drags and types into. One function per component, named in the registry.

use eframe::egui;

use super::{Demo, note};
use crate::ui::components::{
    Badge, Button, ButtonKind, Checkbox, IconButton, Progress, Radio, SearchField, Segmented,
    Slider, TextField, Toggle,
};
use crate::ui::label;
use crate::ui::layout;
use crate::ui::state;
use crate::ui::tokens::{Size, color, space, text};
use crate::widgets::icon::lucide;

pub(super) fn button_live(ui: &mut egui::Ui, demo: &mut Demo) {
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

pub(super) fn icon_button_live(ui: &mut egui::Ui, demo: &mut Demo) {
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

pub(super) fn text_field_live(ui: &mut egui::Ui, demo: &mut Demo) {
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

pub(super) fn toggle_live(ui: &mut egui::Ui, demo: &mut Demo) {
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

pub(super) const LIBRARIES: [&str; 4] = ["Films", "Series", "Music", "Collections"];
pub(super) const LIBRARY_ICONS: [char; 4] =
    [lucide::FILM, lucide::TV, lucide::MUSIC, lucide::LIBRARY];
pub(super) const DIRECT: [&str; 3] = [
    "Automatic — let the server decide",
    "Always original quality",
    "Always convert to 1080p",
];

pub(super) fn checkbox_live(ui: &mut egui::Ui, demo: &mut Demo) {
    layout::stack(ui, space::S, |ui| {
        let _ = ui.add(Checkbox::new(&mut demo.remember, "Remember me on this PC"));
        let _ = ui.add(Checkbox::new(&mut demo.resume, "Resume where I left off"));
        state::enabled(ui, false, |ui| {
            let mut locked = true;
            let _ = ui.add(Checkbox::new(&mut locked, "Set by your server"));
        });
    });
}

pub(super) fn radio_live(ui: &mut egui::Ui, demo: &mut Demo) {
    layout::stack(ui, space::S, |ui| {
        for (value, words) in DIRECT.iter().enumerate() {
            let _ = ui.add(Radio::new(&mut demo.streaming, value, words));
        }
    });
}

/// Three sizes side by side: inline, as the splash uses it, and large. A
/// loader keeps the app drawing, so the page shows them only for a few
/// seconds at a time, on request — the gallery must come to rest.
pub(super) fn glass_loader_live(ui: &mut egui::Ui, demo: &mut Demo) {
    let now = ui.input(|i| i.time);
    if now < demo.loading_until {
        layout::row(ui, space::XL, |ui| {
            for (radius, words) in [(8.0, "Small"), (14.0, "As on the splash"), (32.0, "Large")] {
                layout::stack(ui, space::S, |ui| {
                    let _ = ui.add(crate::ui::components::GlassLoader::new(words).radius(radius));
                    label::show(ui, words, text::caption(), color::TEXT_SECONDARY);
                });
            }
        });
    } else if ui
        .add(Button::new("Load for 6 seconds").size(Size::Small))
        .clicked()
    {
        demo.loading_until = now + 6.0;
    }
}

/// Three steps and four, with buttons to move along.
pub(super) fn step_dots_live(ui: &mut egui::Ui, demo: &mut Demo) {
    layout::row(ui, space::L, |ui| {
        if ui.add(Button::new("Back").size(Size::Small)).clicked() {
            demo.step = demo.step.saturating_sub(1);
        }
        let _ = ui.add(crate::ui::components::StepDots::new(
            demo.step,
            3,
            "Three steps",
        ));
        let _ = ui.add(crate::ui::components::StepDots::new(
            demo.step,
            4,
            "Four steps",
        ));
        if ui.add(Button::new("Next").size(Size::Small)).clicked() {
            demo.step = (demo.step + 1).min(3);
        }
    });
}

pub(super) fn progress_live(ui: &mut egui::Ui, demo: &mut Demo) {
    layout::row(ui, space::L, |ui| {
        let _ = ui.add(Progress::bar(demo.position, "Download").width(260.0));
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

pub(super) fn badge_live(ui: &mut egui::Ui, _demo: &mut Demo) {
    layout::row(ui, space::S, |ui| {
        for fact in ["4K", "HDR", "Dolby Vision", "5.1", "CC"] {
            let _ = ui.add(Badge::new(fact));
        }
        ui.add_space(space::M);
        let _ = ui.add(Badge::new("New").solid(color::ACCENT));
        let _ = ui.add(Badge::new("12").solid(color::DESTRUCTIVE));
    });
}

pub(super) fn search_live(ui: &mut egui::Ui, demo: &mut Demo) {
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

pub(super) fn slider_live(ui: &mut egui::Ui, demo: &mut Demo) {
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
        "Drag fast, then let go: the thumb stretches and springs back. Arrow keys move it when focused — one step at a time on a stepped slider.",
        text::caption(),
        color::TEXT_SECONDARY,
    );
}

pub(super) fn segmented_live(ui: &mut egui::Ui, demo: &mut Demo) {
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
