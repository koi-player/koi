//! Each section of the settings page: its groups, and the rows in them.

use eframe::egui::{self, Align2, Sense, Vec2};

use api::releases::Channel;

use super::rows::{button, cards, choice, glass_row, select, skip_row, toggle};
use super::{
    AUTOPLAY, CHECK, CREDITS_VIEW, FILMS, INVITES, ITEM_VIEW, LANGUAGE, LOGS, MOTION, MUSIC,
    PAUSED, POSTERS, SEARCH_BUTTON, SETUP, SHOWS, SIZE, SUBTITLES, TOUR, group, preview, separator,
};
use crate::config::{
    DiscordPrefs, ItemView, LANGUAGES, Prefs, SearchButton, SubtitleMode, SubtitleSize,
};
use crate::enhanced::Enhanced;
use crate::ui::label;
use crate::ui::motion::Setting as Motion;
use crate::ui::tokens::{color, settings as tokens, text};
use crate::widgets::icon::lucide;

pub(super) fn general(ui: &mut egui::Ui, prefs: &mut Prefs) {
    group(ui, Some(SEARCH_BUTTON), |ui| {
        let mut chosen = usize::from(prefs.search_button == SearchButton::Page);
        let options = [
            (lucide::SEARCH, "Quick search", "A search box over the page"),
            (lucide::LAYOUT_LIST, "Search page", "Results with filters"),
        ];
        if ui
            .push_id(SEARCH_BUTTON, |ui| cards(ui, &options, &mut chosen))
            .inner
        {
            prefs.search_button = if chosen == 1 {
                SearchButton::Page
            } else {
                SearchButton::Quick
            };
        }
    });
    note(ui, "Right-click the search button for the other one.");
    group(ui, Some(ITEM_VIEW), |ui| {
        let mut chosen = usize::from(prefs.item_view == ItemView::Page);
        let options = [
            (lucide::PANEL_TOP, "Detail card", "Pops up over the page"),
            (lucide::MAXIMIZE_2, "Detail page", "Opens a full page"),
        ];
        if ui
            .push_id(ITEM_VIEW, |ui| cards(ui, &options, &mut chosen))
            .inner
        {
            prefs.item_view = if chosen == 1 {
                ItemView::Page
            } else {
                ItemView::Card
            };
        }
    });
}

pub(super) fn playback(ui: &mut egui::Ui, prefs: &mut Prefs) {
    group(ui, Some(super::SKIP), |ui| {
        let _ = skip_row(ui, &mut prefs.skip);
    });
    group(ui, None, |ui| {
        let _ = toggle(
            ui,
            AUTOPLAY,
            "Starts the next one after a short countdown",
            lucide::SKIP_FORWARD,
            &mut prefs.autoplay_next,
        );
        separator(ui);
        let _ = toggle(
            ui,
            CREDITS_VIEW,
            "At the credits, the film shrinks and suggestions show",
            lucide::PICTURE_IN_PICTURE_2,
            &mut prefs.credits_view,
        );
    });
}

pub(super) fn subtitles(ui: &mut egui::Ui, prefs: &mut Prefs) {
    group(ui, Some(SUBTITLES), |ui| {
        let mut chosen = match prefs.subtitles {
            SubtitleMode::Server => 0,
            SubtitleMode::Language => 1,
            SubtitleMode::Off => 2,
        };
        let options = [
            (lucide::SERVER, "Server default", "Your Jellyfin settings"),
            (lucide::LANGUAGES, "My language", "When it's available"),
            (lucide::CAPTIONS_OFF, "Off", "Turn on anytime"),
        ];
        if ui
            .push_id(SUBTITLES, |ui| cards(ui, &options, &mut chosen))
            .inner
        {
            prefs.subtitles = match chosen {
                1 => SubtitleMode::Language,
                2 => SubtitleMode::Off,
                _ => SubtitleMode::Server,
            };
        }
    });
    group(ui, None, |ui| {
        let names: Vec<&str> = LANGUAGES.iter().map(|(name, _)| *name).collect();
        ui.add_enabled_ui(prefs.subtitles == SubtitleMode::Language, |ui| {
            let _ = select(
                ui,
                LANGUAGE,
                "Used when you pick My language",
                lucide::GLOBE,
                &names,
                &mut prefs.subtitle_language,
            );
        });
        separator(ui);
        let mut size = SubtitleSize::ALL
            .iter()
            .position(|s| *s == prefs.subtitle_size)
            .unwrap_or(1);
        if choice(
            ui,
            SIZE,
            "How big subtitles are",
            lucide::A_LARGE_SMALL,
            &["Small", "Normal", "Large", "Larger"],
            &mut size,
        ) {
            prefs.subtitle_size = SubtitleSize::ALL.get(size).copied().unwrap_or_default();
        }
    });
}

pub(super) fn appearance(ui: &mut egui::Ui, prefs: &mut Prefs) {
    preview::show(ui);
    group(ui, None, |ui| {
        if let Some(glass) = glass_row(ui) {
            prefs.glass = glass;
        }
    });
    group(ui, Some(MOTION), |ui| {
        let mut chosen = match prefs.motion {
            Motion::System => 0,
            Motion::Full => 1,
            Motion::Reduced => 2,
            Motion::Off => 3,
        };
        let options = [
            (lucide::MONITOR, "System", "Same as Windows"),
            (lucide::SPARKLES, "Full", "All animations"),
            (lucide::FEATHER, "Reduced", "Fewer animations"),
            (lucide::CIRCLE_SLASH, "Off", "No animations"),
        ];
        if ui
            .push_id(MOTION, |ui| cards(ui, &options, &mut chosen))
            .inner
        {
            prefs.motion = match chosen {
                1 => Motion::Full,
                2 => Motion::Reduced,
                3 => Motion::Off,
                _ => Motion::System,
            };
        }
    });
}

pub(super) fn discord(ui: &mut egui::Ui, discord: &mut DiscordPrefs) {
    group(ui, None, |ui| {
        let _ = super::discord_row(ui, &mut discord.on);
    });
    let on = discord.on;
    group(ui, Some("Show for"), |ui| {
        ui.add_enabled_ui(on, |ui| {
            let _ = toggle(ui, FILMS, "", lucide::FILM, &mut discord.movies);
            separator(ui);
            let _ = toggle(ui, SHOWS, "", lucide::TV, &mut discord.shows);
            separator(ui);
            let _ = toggle(ui, MUSIC, "", lucide::MUSIC, &mut discord.music);
        });
    });
    group(ui, None, |ui| {
        ui.add_enabled_ui(on, |ui| {
            let _ = toggle(
                ui,
                PAUSED,
                "Keep your status while a video is paused",
                lucide::PAUSE,
                &mut discord.paused,
            );
            separator(ui);
            let _ = toggle(
                ui,
                POSTERS,
                "Needs a server that's reachable over https",
                lucide::IMAGE,
                &mut discord.posters,
            );
            separator(ui);
            let _ = toggle(
                ui,
                INVITES,
                "Let friends join your watch party from Discord",
                lucide::USER_PLUS,
                &mut discord.invites,
            );
        });
    });
}

pub(super) fn updates(
    ui: &mut egui::Ui,
    prefs: &mut Prefs,
    status: crate::update::Status,
    shown: &mut super::Shown,
) {
    group(ui, Some("Channel"), |ui| {
        let mut chosen = usize::from(prefs.updates == Channel::Beta);
        let options = [
            (lucide::BADGE_CHECK, "Stable", "Tested releases"),
            (
                lucide::FLASK_CONICAL,
                "Beta",
                "Newest features, might be buggy",
            ),
        ];
        if ui
            .push_id("Channel", |ui| cards(ui, &options, &mut chosen))
            .inner
        {
            prefs.updates = if chosen == 1 {
                Channel::Beta
            } else {
                Channel::Stable
            };
        }
    });
    group(ui, None, |ui| {
        use crate::update::Status;
        let version = format!("{} {}", crate::config::APP_NAME, env!("CARGO_PKG_VERSION"));
        let found = match status {
            Status::Unchecked => None,
            Status::Off => Some("Dev builds don't update by themselves"),
            Status::Checking => Some("Checking for updates…"),
            Status::UpToDate => Some("You're up to date"),
            Status::Available => Some("An update is available"),
            Status::Unreachable => Some("Couldn't reach GitHub"),
        };
        let line = found.map_or_else(|| version.clone(), |found| format!("{version} · {found}"));
        let _ = crate::ui::components::ListRow::new("Current version")
            .subtitle(&line)
            .icon(lucide::DOWNLOAD)
            .show_with(ui, |ui| {
                if status == Status::Checking {
                    let _ = ui.add(crate::ui::components::Progress::spinner("Checking"));
                } else {
                    shown.check_updates = ui
                        .add(
                            crate::ui::components::Button::new(CHECK)
                                .kind(crate::ui::components::ButtonKind::Plain),
                        )
                        .clicked();
                }
            });
    });
    note(
        ui,
        "Switching back to Stable waits for the next stable release. Koi never downgrades.",
    );
}

/// Koi Enhanced, the companion server plugin: each of its features, what it
/// does, and what it is on this server (its spec's §4).
pub(super) fn enhanced(ui: &mut egui::Ui, enhanced: &Enhanced) {
    use crate::enhanced::{FEATURES, Status};
    group(ui, Some("Koi Enhanced"), |ui| {
        for (n, feature) in FEATURES.iter().enumerate() {
            if n > 0 {
                separator(ui);
            }
            let status = enhanced.status(feature.id);
            let _ = crate::ui::components::ListRow::new(feature.name)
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
    note(
        ui,
        "Koi Enhanced is a plugin for Jellyfin servers. Koi works without it; it adds features.",
    );
    // For the server's admin: how to get it. Its plugin repository isn't
    // published yet, so there are no steps to give.
    if enhanced.admin && enhanced.answer == crate::enhanced::Answer::NotInstalled {
        group(ui, Some("For admins"), |ui| {
            let _ = crate::ui::components::ListRow::new("Install on your server")
                .subtitle("Coming soon: the plugin isn't in a catalog yet")
                .icon(lucide::PLUG)
                .show_with(ui, |_| {});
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
    crate::brand::koi(ui, rect);
    ui.add_space(tokens::LOGO_ROOM * 0.5);
    let channel = if prefs.updates == Channel::Beta {
        "Beta"
    } else {
        "Stable"
    };
    let line = format!("Version {} · {channel}", env!("CARGO_PKG_VERSION"));
    centred(
        ui,
        "A Jellyfin client for your desktop",
        text::body(),
        color::TEXT,
    );
    centred(ui, &line, text::caption(), color::TEXT_SECONDARY);
    group(ui, None, |ui| {
        shown.tour = button(
            ui,
            TOUR,
            "A quick look around the app",
            lucide::SPARKLES,
            "Show",
        );
        separator(ui);
        shown.setup = button(
            ui,
            SETUP,
            "Pick your player, glass and Discord settings with a sample video",
            lucide::SLIDERS_HORIZONTAL,
            "Run",
        );
        separator(ui);
        shown.open_logs = button(
            ui,
            LOGS,
            "Handy when reporting a bug",
            lucide::FOLDER_OPEN,
            "Open",
        );
    });
}

/// A line of small words under a group.
fn note(ui: &mut egui::Ui, words: &str) {
    ui.add_space(tokens::HEADING_GAP);
    ui.add(
        egui::Label::new(
            egui::RichText::new(words)
                .font(text::caption())
                .color(color::TEXT_TERTIARY),
        )
        .wrap(),
    );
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
