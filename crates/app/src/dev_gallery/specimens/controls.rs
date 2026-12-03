//! The gallery's live samples of the controls: the things a user presses,
//! drags and types into. One function per component, named in the registry.

use eframe::egui;

use super::{Demo, note};
use crate::ui::components::{
    Badge, Button, Checkbox, Chip, CodeField, IconButton, KeyCombo, Progress, Radio, SearchField,
    Segmented, Slider, Stepper, Swatches, TextField, Toggle,
};
use crate::ui::label;
use crate::ui::layout;
use crate::ui::state;
use crate::ui::tokens::{Size, color, space, text};
use crate::widgets::icon::lucide;

pub(super) fn button_live(ui: &mut egui::Ui, demo: &mut Demo) {
    layout::wrap(ui, space::M, |ui| {
        if ui
            .add(Button::glass("Play").icon(lucide::PLAY).size(Size::Large))
            .clicked()
        {
            "Play (glass)".clone_into(&mut demo.last);
        }
        if ui
            .add(Button::prominent("Play").icon(lucide::PLAY))
            .clicked()
        {
            "Play (prominent)".clone_into(&mut demo.last);
        }
        if ui
            .add(Button::glass("Add to list").icon(lucide::PLUS))
            .clicked()
        {
            "Add to list".clone_into(&mut demo.last);
        }
        if ui.add(Button::tinted("Connect")).clicked() {
            "Connect".clone_into(&mut demo.last);
        }
        if ui.add(Button::plain("Cancel").size(Size::Medium)).clicked() {
            "Cancel".clone_into(&mut demo.last);
        }
        state::enabled(ui, false, |ui| {
            let _ = ui.add(Button::glass("Unavailable"));
        });
    });
    note(ui, demo);
}

pub(super) fn media_row_live(ui: &mut egui::Ui, demo: &mut Demo) {
    use crate::ui::components::MediaRow;
    ui.allocate_ui(egui::vec2(420.0, 3.0 * MediaRow::height()), |ui| {
        for (title, line) in [
            ("Good News About Hell", "Severance · S1 · E1"),
            ("Half Loop", "Severance · S1 · E2"),
            ("In Perpetuity", "Severance · S1 · E3"),
        ] {
            if ui
                .add(
                    MediaRow::new(title, lucide::TV)
                        .subtitle(line)
                        .picture(None),
                )
                .clicked()
            {
                title.clone_into(&mut demo.last);
            }
        }
    });
    note(ui, demo);
}

pub(super) fn poster_card_live(ui: &mut egui::Ui, demo: &mut Demo) {
    use crate::ui::components::PosterCard;
    layout::row_tall(ui, PosterCard::height(110.0), space::M, |ui| {
        for (title, line, glyph) in [
            ("Dune", "Film · 2021", lucide::FILM),
            ("Severance", "Series · 2022", lucide::TV),
            (
                "The Lord of the Rings Collection",
                "Collection",
                lucide::LIBRARY,
            ),
        ] {
            if ui
                .add(PosterCard::new(title, glyph).subtitle(line))
                .clicked()
            {
                title.clone_into(&mut demo.last);
            }
        }
        // Loading: its picture's BlurHash (BlurHash's own sample) shows
        // until the picture arrives.
        let blur = sample_blur(ui);
        if ui
            .add(
                PosterCard::new("Loading", lucide::FILM)
                    .subtitle("BlurHash placeholder")
                    .placeholder(blur),
            )
            .clicked()
        {
            "Loading".clone_into(&mut demo.last);
        }
    });
    note(ui, demo);
}

/// `BlurHash`'s sample hash, decoded once and kept.
fn sample_blur(ui: &egui::Ui) -> Option<egui::TextureId> {
    let id = egui::Id::unique("gallery-sample-blur");
    if let Some(texture) = ui.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(texture.id());
    }
    let image = crate::blurhash::decode("LEHV6nWB2yk8pyo0adR*.7kCMdnj")?;
    let texture = ui
        .ctx()
        .load_texture("gallery:blur", image, egui::TextureOptions::LINEAR);
    let shown = texture.id();
    ui.data_mut(|d| d.insert_temp(id, texture));
    Some(shown)
}

pub(super) fn avatar_button_live(ui: &mut egui::Ui, demo: &mut Demo) {
    layout::row_tall(ui, Size::Large.height(), space::M, |ui| {
        if ui
            .add(crate::ui::components::AvatarButton::new("Alex", "Account").size(Size::Large))
            .clicked()
        {
            "Account (Alex)".clone_into(&mut demo.last);
        }
        if ui
            .add(crate::ui::components::AvatarButton::new("sam", "Account"))
            .clicked()
        {
            "Account (sam)".clone_into(&mut demo.last);
        }
    });
    note(ui, demo);
}

pub(super) fn icon_button_live(ui: &mut egui::Ui, demo: &mut Demo) {
    layout::row_tall(ui, Size::Large.height(), space::M, |ui| {
        if ui
            .add(IconButton::glass(lucide::X, "Close").size(Size::Large))
            .clicked()
        {
            "Close".clone_into(&mut demo.last);
        }
        if ui.add(IconButton::glass(lucide::PLUS, "Add")).clicked() {
            "Add".clone_into(&mut demo.last);
        }
        if ui
            .add(IconButton::glass(lucide::HEART, "Favourite").selected(demo.favourite))
            .clicked()
        {
            demo.favourite = !demo.favourite;
            demo.last = format!("Favourite = {}", demo.favourite);
        }
        let _ = ui.add(IconButton::glass(lucide::SETTINGS, "Settings").size(Size::Small));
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
        color::secondary(),
    );
}

pub(super) fn toggle_live(ui: &mut egui::Ui, demo: &mut Demo) {
    layout::row_tall(ui, Size::Large.height(), space::M, |ui| {
        let _ = ui.add(Toggle::new(&mut demo.autoplay, "Autoplay trailers"));
        label::show(ui, "Autoplay trailers", text::body(), color::primary());
        ui.add_space(space::XL);
        let _ = ui.add(Toggle::new(&mut demo.subtitles, "Subtitles"));
        label::show(ui, "Subtitles", text::body(), color::primary());
    });
    label::show(
        ui,
        "Press and hold a knob to see it lift into glass.",
        text::caption(),
        color::secondary(),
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

pub(super) fn stepper_live(ui: &mut egui::Ui, demo: &mut Demo) {
    layout::row_tall(ui, Size::Large.height(), space::XL, |ui| {
        let _ = ui.add(Stepper::new(&mut demo.countdown, 0..=30, 5, "Countdown").suffix(" s"));
        state::enabled(ui, false, |ui| {
            let mut off = 10;
            let _ = ui.add(Stepper::new(&mut off, 0..=30, 5, "Disabled").suffix(" s"));
        });
    });
}

pub(super) fn key_combo_live(ui: &mut egui::Ui, _demo: &mut Demo) {
    layout::row_tall(ui, Size::Large.height(), space::XL, |ui| {
        let _ = ui.add(KeyCombo::new(&["Ctrl", "Shift", "F"], "Search page"));
        let _ = ui.add(KeyCombo::new(&["Space"], "Play or pause"));
        let _ = ui.add(KeyCombo::new(&["M"], "Mute").clash(true));
        let _ = ui.add(KeyCombo::new(&[], "Waiting").recording(true));
    });
}

pub(super) fn code_field_live(ui: &mut egui::Ui, demo: &mut Demo) {
    let _ = ui.add(CodeField::new(&mut demo.code, 6, "Quick Connect code"));
    label::show(
        ui,
        "Type or paste six digits; the boxes fill from the left.",
        text::caption(),
        color::secondary(),
    );
}

pub(super) fn swatches_live(ui: &mut egui::Ui, demo: &mut Demo) {
    const INKS: [egui::Color32; 4] = [
        egui::Color32::WHITE,
        egui::Color32::from_rgb(255, 227, 51),
        egui::Color32::from_rgb(64, 224, 240),
        egui::Color32::BLACK,
    ];
    let _ = ui.add(Swatches::new(
        &mut demo.swatch,
        &INKS,
        &["White", "Yellow", "Cyan", "Black"],
        "Colour",
    ));
}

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
                    label::show(ui, words, text::caption(), color::secondary());
                });
            }
        });
    } else if ui
        .add(Button::glass("Load for 6 seconds").size(Size::Small))
        .clicked()
    {
        demo.loading_until = now + 6.0;
    }
}

/// Three steps and four, with buttons to move along.
pub(super) fn step_dots_live(ui: &mut egui::Ui, demo: &mut Demo) {
    layout::row(ui, space::L, |ui| {
        if ui.add(Button::glass("Back").size(Size::Small)).clicked() {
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
        if ui.add(Button::glass("Next").size(Size::Small)).clicked() {
            demo.step = (demo.step + 1).min(3);
        }
    });
}

pub(super) fn progress_live(ui: &mut egui::Ui, demo: &mut Demo) {
    layout::row(ui, space::L, |ui| {
        let _ = ui.add(Progress::bar(demo.position, "Download").width(260.0));
        let _ = ui.add(Progress::sweep("Searching").width(160.0));
        label::show(
            ui,
            format!("{:.0}%", demo.position * 100.0),
            text::caption(),
            color::secondary(),
        );
        // A spinner keeps the app drawing, so the page shows one only for
        // a few seconds at a time, on request.
        let now = ui.input(|i| i.time);
        if now < demo.busy_until {
            let _ = ui.add(Progress::spinner("Connecting"));
            label::show(ui, "Connecting…", text::caption(), color::secondary());
        } else if ui
            .add(Button::glass("Spin for 4 seconds").size(Size::Small))
            .clicked()
        {
            demo.busy_until = now + 4.0;
        }
    });
    layout::row(ui, space::L, |ui| {
        if ui.add(Button::glass("Add 20%").size(Size::Small)).clicked() {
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
            color::secondary(),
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

pub(super) fn chip_live(ui: &mut egui::Ui, demo: &mut Demo) {
    layout::row(ui, space::S, |ui| {
        if ui
            .add(Chip::new("Favourites", demo.favourite).icon(lucide::HEART))
            .clicked()
        {
            demo.favourite = !demo.favourite;
        }
        let _ = ui.add(Chip::new("Genre", demo.genres.iter().any(|on| *on)).menu());
    });
    ui.add_space(space::S);
    layout::row(ui, space::S, |ui| {
        for (genre, on) in ["Drama", "Comedy", "Science Fiction", "Horror"]
            .iter()
            .zip(demo.genres.iter_mut())
        {
            if ui.add(Chip::new(genre, *on).plain()).clicked() {
                *on = !*on;
            }
        }
    });
    label::show(
        ui,
        "Glass on the page; plain (the second row) where it sits on glass, as in the genre popover.",
        text::caption(),
        color::secondary(),
    );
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
        color::secondary(),
    );
}

pub(super) fn slider_live(ui: &mut egui::Ui, demo: &mut Demo) {
    layout::row(ui, space::L, |ui| {
        let _ = ui.add(Slider::new(&mut demo.volume, 0.0..=1.0, "Volume"));
        label::show(
            ui,
            format!("volume {:.2}", demo.volume),
            text::caption(),
            color::secondary(),
        );
    });
    layout::row(ui, space::L, |ui| {
        let _ = ui.add(Slider::new(&mut demo.position, 0.0..=1.0, "Position").width(420.0));
        label::show(
            ui,
            format!("position {:.2}", demo.position),
            text::caption(),
            color::secondary(),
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
            color::secondary(),
        );
    });
    label::show(
        ui,
        "Drag fast, then let go: the thumb stretches and springs back. Arrow keys move it when focused — one step at a time on a stepped slider.",
        text::caption(),
        color::secondary(),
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
        color::secondary(),
    );
}

/// Motion's choice, as Settings shows it: four cards in a row.
pub(super) fn option_card_live(ui: &mut egui::Ui, demo: &mut Demo) {
    use crate::ui::components::OptionCard;
    use crate::widgets::icon::lucide;
    let cards = [
        (lucide::MONITOR, "System", "Like Windows"),
        (lucide::SPARKLES, "Full", "Springs and lenses"),
        (lucide::FEATHER, "Reduced", "Fades only"),
        (lucide::CIRCLE_SLASH, "Off", "Nothing moves"),
    ];
    layout::row(ui, space::S, |ui| {
        for (value, (glyph, title, line)) in cards.into_iter().enumerate() {
            let _ = ui.add(
                OptionCard::new(&mut demo.streaming, value, title)
                    .icon(glyph)
                    .line(line),
            );
        }
    });
}
