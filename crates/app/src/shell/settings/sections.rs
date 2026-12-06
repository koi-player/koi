//! Each section of the settings page: its groups, and the rows in them.
//! Playback, Subtitles, Storage and Updates have files of their own
//! (`playback.rs`, `subtitles.rs`, `storage.rs`, `updates.rs`).

use eframe::egui::{self, Align2, Sense, Vec2};

use api::releases::Channel;

use super::rows::{button, choice, glass_row, toggle};
use super::{
    FILMS, INVITES, ITEM_VIEW, LICENSE_KEY, LOGS, MOTION, MUSIC, PAUSED, SEARCH_BUTTON, SETUP,
    SHOWS, Seen, TOUR, group, note, preview, separator,
};
use crate::config::{DiscordPrefs, ItemView, Prefs, SearchButton};
use crate::enhanced::Enhanced;
use crate::text_size::TextSize;
use crate::ui::label;
use crate::ui::motion::Setting as Motion;
use crate::ui::tokens::{color, settings as tokens, text};
use crate::widgets::icon::lucide;

/// Finding things: how an item opens, what the search button opens, how
/// big posters are. (The top bar's libraries are the server's: Servers.)
pub(super) fn browsing(ui: &mut egui::Ui, prefs: &mut Prefs, seen: &Seen<'_>) {
    group(ui, None, |ui| {
        let mut chosen = usize::from(prefs.item_view == ItemView::Page);
        if choice(
            ui,
            ITEM_VIEW,
            "How films and shows open",
            lucide::PANEL_TOP,
            &["Card", "Page"],
            &mut chosen,
        ) {
            prefs.item_view = if chosen == 1 {
                ItemView::Page
            } else {
                ItemView::Card
            };
        }
        separator(ui);
        let mut chosen = usize::from(prefs.search_button == SearchButton::Page);
        if choice(
            ui,
            SEARCH_BUTTON,
            "Right-click to open the other",
            lucide::SEARCH,
            &["Quick", "Page"],
            &mut chosen,
        ) {
            prefs.search_button = if chosen == 1 {
                SearchButton::Page
            } else {
                SearchButton::Quick
            };
        }
    });
    group(ui, None, |ui| {
        let mut size = crate::poster_size::PosterSize::ALL
            .iter()
            .position(|s| *s == prefs.poster_size)
            .unwrap_or(1);
        if choice(
            ui,
            super::POSTER_SIZE,
            "On Home, in libraries and search",
            lucide::LAYOUT_GRID,
            &["S", "M", "L", "XL"],
            &mut size,
        ) {
            prefs.poster_size = crate::poster_size::PosterSize::ALL
                .get(size)
                .copied()
                .unwrap_or_default();
        }
        separator(ui);
        preview::poster_example(ui, prefs.poster_size, seen.images);
    });
}

pub(super) fn appearance(ui: &mut egui::Ui, prefs: &mut Prefs) {
    // (An older config may say "system": shown as Full.)
    const MOTIONS: [Motion; 3] = [Motion::Full, Motion::Reduced, Motion::Off];
    preview::show(ui);
    group(ui, None, |ui| {
        use crate::appearance::Mode;
        let mut mode = Mode::ALL
            .iter()
            .position(|m| *m == prefs.appearance)
            .unwrap_or(0);
        // Light mode is in alpha: not every screen has been seen in it, so
        // Light carries a badge saying so, on the option itself.
        let _ = super::row(super::APPEARANCE)
            .subtitle("Dark, light or as Windows is")
            .icon(lucide::SUN_MOON)
            .show_with(ui, |ui| {
                if ui
                    .add(
                        crate::ui::components::Segmented::new(
                            &mut mode,
                            &["Dark", "Light", "Auto"],
                            super::APPEARANCE,
                        )
                        .plain()
                        .badge(1, "Alpha"),
                    )
                    .changed()
                {
                    prefs.appearance = Mode::ALL.get(mode).copied().unwrap_or_default();
                }
            });
        separator(ui);
        if let Some(glass) = glass_row(ui) {
            prefs.glass = glass;
        }
        separator(ui);
        let mut chosen = MOTIONS.iter().position(|m| *m == prefs.motion).unwrap_or(0);
        if choice(
            ui,
            MOTION,
            "How much Koi animates",
            lucide::SPARKLES,
            &["Full", "Reduced", "Off"],
            &mut chosen,
        ) {
            prefs.motion = MOTIONS.get(chosen).copied().unwrap_or(Motion::Full);
        }
        separator(ui);
        let mut size = TextSize::ALL
            .iter()
            .position(|s| *s == prefs.text_size)
            .unwrap_or(1);
        // Short, so it fits beside the five steps at the largest size.
        if choice(
            ui,
            super::TEXT_SIZE,
            "For all of Koi",
            lucide::TYPE,
            &["S", "M", "L", "XL", "XXL"],
            &mut size,
        ) {
            prefs.text_size = TextSize::ALL.get(size).copied().unwrap_or_default();
        }
    });
    // Windows' own setting, not one of these: said under the group rather
    // than by changing the glass row's line.
    if !crate::ui::material::system::transparency() {
        note(
            ui,
            "Transparency effects are off in Windows, so Koi keeps the glass frosted.",
        );
    }
}

pub(super) fn discord(
    ui: &mut egui::Ui,
    discord: &mut DiscordPrefs,
    seen: &Seen<'_>,
    shown: &mut super::Shown,
) {
    group(ui, None, |ui| {
        let _ = super::discord_row(ui, &mut discord.on);
    });
    let on = discord.on;
    group(ui, Some("Media"), |ui| {
        ui.add_enabled_ui(on, |ui| {
            let _ = toggle(
                ui,
                FILMS,
                "Show the films you watch",
                lucide::FILM,
                &mut discord.movies,
            );
            separator(ui);
            let _ = toggle(
                ui,
                SHOWS,
                "Show the episodes you watch",
                lucide::TV,
                &mut discord.shows,
            );
            separator(ui);
            let _ = toggle(
                ui,
                MUSIC,
                "Show the music you play",
                lucide::MUSIC,
                &mut discord.music,
            );
        });
    });
    group(ui, None, |ui| {
        ui.add_enabled_ui(on, |ui| {
            let _ = toggle(
                ui,
                PAUSED,
                "Keep your status while paused",
                lucide::PAUSE,
                &mut discord.paused,
            );
            separator(ui);
            let _ = toggle(
                ui,
                INVITES,
                "Let friends join from Discord",
                lucide::USER_PLUS,
                &mut discord.invites,
            );
        });
    });
    // The poster is each server's own choice (Discord fetches it from that
    // server): the one in this window's, here where it is looked for; the
    // others' on their pages in Servers.
    let server = seen.server.address.as_str();
    if !server.is_empty() {
        let name = if seen.server.name.is_empty() {
            "this server".to_owned()
        } else {
            seen.server.name.clone()
        };
        let heading = format!("Posters on {name}");
        super::servers::discord(ui, server, Some(&heading), seen, shown);
    }
}

/// Koi Enhanced, the companion server plugin: whether this server has it,
/// then each feature only it adds, what the feature does, and what it is
/// on this server.
/// Where Koi Enhanced is got from: none until it is published. Once there
/// is one, the plugin's page offers it to everyone whose server lacks it.
const ENHANCED_PAGE: Option<&str> = None;

pub(super) fn enhanced(ui: &mut egui::Ui, enhanced: &Enhanced, shown: &mut super::Shown) {
    use crate::enhanced::{Answer, FEATURES, Status};
    // Whether the plugin is there at all, in plain words.
    group(ui, None, |ui| {
        let (line, version) = match &enhanced.answer {
            Answer::Asking => ("Checking this server…", String::new()),
            Answer::Unreachable => ("Couldn't check this server", String::new()),
            Answer::NotInstalled => ("Not installed on this server", String::new()),
            Answer::Installed(info) => ("Installed on this server", info.version.clone()),
        };
        let _ = super::row("Plugin")
            .subtitle(line)
            .icon(lucide::PLUG)
            .value(&version)
            .show_with(ui, |_| {});
    });
    group(ui, Some("Features"), |ui| {
        for (n, feature) in FEATURES.iter().enumerate() {
            if n > 0 {
                separator(ui);
            }
            let status = enhanced.status(feature.id);
            let _ = super::row(feature.name)
                .subtitle(feature.what)
                .icon(feature.icon)
                .value(status.short())
                .show_with(ui, |_| {});
        }
    });
    // What each state that shows here means, once.
    for status in [
        Status::NotInstalled,
        Status::Off,
        Status::NeedsSetup,
        Status::Unavailable,
    ] {
        let used = FEATURES
            .iter()
            .any(|feature| enhanced.status(feature.id) == status);
        if let (true, Some(words)) = (used, status.explained()) {
            note(ui, &format!("{}: {words}", status.short()));
        }
    }
    // How to get it, while this server hasn't: its admin installs it.
    if enhanced.answer == crate::enhanced::Answer::NotInstalled {
        let line = if enhanced.admin {
            "You administer this server: install it there"
        } else {
            "Your server's admin installs it"
        };
        group(ui, Some("Get Koi Enhanced"), |ui| match ENHANCED_PAGE {
            Some(page) => {
                if button(ui, "Koi Enhanced", line, lucide::DOWNLOAD, "Open") {
                    shown.link = Some(page.to_owned());
                }
            }
            None => {
                let _ = super::row("Koi Enhanced")
                    .subtitle("Not published yet")
                    .icon(lucide::DOWNLOAD)
                    .show_with(ui, |_| {});
            }
        });
    }
}

pub(super) fn about(ui: &mut egui::Ui, prefs: Prefs, shown: &mut super::Shown) {
    // The logo, large, over the name and the version.
    ui.add_space(tokens::LOGO_ROOM);
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), tokens::LOGO),
        Sense::hover(),
    );
    crate::brand::koi_on_page(ui, rect);
    ui.add_space(tokens::LOGO_ROOM * 0.5);
    // A build from `cargo run` isn't on a release channel at all.
    let channel = if !crate::config::OFFICIAL {
        "Dev"
    } else if prefs.updates == Channel::Beta {
        "Beta"
    } else {
        "Stable"
    };
    let line = format!("Version {} · {channel}", env!("CARGO_PKG_VERSION"));
    centred(
        ui,
        "Jellyfin, beautifully native",
        text::body(),
        color::primary(),
    );
    centred(ui, &line, text::caption(), color::secondary());
    group(ui, None, |ui| {
        // A version without notes has nothing to show here.
        if crate::whats_new::releases::latest().is_some() {
            shown.whats_new = button(
                ui,
                super::WHATS_NEW,
                "The highlights of this version",
                lucide::GIFT,
                "Show",
            );
            separator(ui);
        }
        shown.tour = button(ui, TOUR, "A short tour of Koi", lucide::SPARKLES, "Start");
        separator(ui);
        shown.setup = button(
            ui,
            SETUP,
            "Run the first setup again",
            lucide::SLIDERS_HORIZONTAL,
            "Run",
        );
    });
    group(ui, None, |ui| {
        shown.open_logs = button(
            ui,
            LOGS,
            "Attach them to a bug report",
            lucide::FOLDER_OPEN,
            "Open",
        );
        separator(ui);
        if button(
            ui,
            "GitHub",
            "View the code or report a bug",
            lucide::EXTERNAL_LINK,
            "Open",
        ) {
            shown.link = Some(format!("https://github.com/{}", crate::update::REPO));
        }
    });
    super::acknowledgements::show(ui, &mut shown.link);
    super::reset::show(ui, shown);
}

/// Koi's own paid license: which one this copy has, a key to activate one,
/// and where to get one. A placeholder until licenses are sold: everything
/// is free meanwhile, the controls are in place and greyed, saying so on
/// hover.
pub(super) fn license(ui: &mut egui::Ui) {
    const SOON: &str = "Coming soon";
    group(ui, None, |ui| {
        let (rect, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), tokens::LICENSE_PLACEHOLDER),
            Sense::hover(),
        );
        let painter = ui.painter();
        label::draw(
            painter,
            rect.center() - Vec2::new(0.0, 30.0),
            Align2::CENTER_CENTER,
            &lucide::CROWN.to_string(),
            crate::widgets::icon::font(30.0),
            color::ACCENT,
        );
        label::draw(
            painter,
            rect.center() + Vec2::new(0.0, 10.0),
            Align2::CENTER_CENTER,
            "Koi Free",
            text::headline(),
            color::primary(),
        );
        label::draw(
            painter,
            rect.center() + Vec2::new(0.0, 32.0),
            Align2::CENTER_CENTER,
            "Everything in Koi is free until licenses are on sale.",
            text::caption(),
            color::secondary(),
        );
    });
    group(ui, None, |ui| {
        let _ = super::row(LICENSE_KEY)
            .subtitle("From your purchase email")
            .icon(lucide::KEY_ROUND)
            .show_with(ui, |ui| {
                let response =
                    ui.add_enabled(false, crate::ui::components::Button::plain("Activate"));
                crate::ui::components::Tooltip::new(SOON).show(ui, &response);
                let mut key = String::new();
                let field = ui.add_enabled(
                    false,
                    crate::ui::components::TextField::new(&mut key, "XXXX-XXXX-XXXX-XXXX")
                        .width(tokens::LICENSE_FIELD),
                );
                crate::ui::components::Tooltip::new(SOON).show(ui, &field);
            });
        separator(ui);
        let _ = super::row("Get a license")
            .subtitle("Support Koi's development")
            .icon(lucide::SHOPPING_CART)
            .show_with(ui, |ui| {
                let response = ui.add_enabled(false, crate::ui::components::Button::plain("Buy"));
                crate::ui::components::Tooltip::new(SOON).show(ui, &response);
            });
    });
}

/// One line of words, centred across the column.
fn centred(ui: &mut egui::Ui, words: &str, font: egui::FontId, ink: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), text::line_height(font.size)),
        Sense::hover(),
    );
    label::draw(
        ui.painter(),
        rect.center(),
        Align2::CENTER_CENTER,
        words,
        font,
        ink,
    );
}
