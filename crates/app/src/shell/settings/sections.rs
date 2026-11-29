//! Each section of the settings page: its groups, and the rows in them.

use eframe::egui::{self, Align2, Sense, Vec2};

use api::releases::Channel;

use super::rows::{button, cards, choice, glass_row, select, skip_row, toggle};
use super::{
    AUTOPLAY, CHECK, FILMS, FOLLOW_SYSTEM, INVITES, ITEM_VIEW, LANGUAGE, LOGS, MOTION, MUSIC,
    PAUSED, POSTERS, SEARCH_BUTTON, SHOWS, SIZE, SUBTITLES, TOUR, group, preview, separator,
};
use crate::config::{
    DiscordPrefs, ItemView, LANGUAGES, Prefs, SearchButton, SubtitleMode, SubtitleSize,
};
use crate::ui::label;
use crate::ui::motion::Setting as Motion;
use crate::ui::tokens::{color, settings as tokens, text};
use crate::widgets::icon::lucide;

pub(super) fn general(ui: &mut egui::Ui, prefs: &mut Prefs) {
    group(ui, None, |ui| {
        let mut chosen = usize::from(prefs.search_button == SearchButton::Page);
        if choice(
            ui,
            SEARCH_BUTTON,
            "Right-click it for the other",
            lucide::SEARCH,
            &["Quick search", "Search page"],
            &mut chosen,
        ) {
            prefs.search_button = if chosen == 1 {
                SearchButton::Page
            } else {
                SearchButton::Quick
            };
        }
    });
    group(ui, Some(ITEM_VIEW), |ui| {
        let mut chosen = usize::from(prefs.item_view == ItemView::Page);
        let options = [
            (
                lucide::PANEL_TOP,
                "Detail card",
                "Over the page; Enlarge for more",
            ),
            (
                lucide::MAXIMIZE_2,
                "Detail page",
                "A page of its own, at once",
            ),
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
            "At the end of an episode, after a short countdown",
            lucide::SKIP_FORWARD,
            &mut prefs.autoplay_next,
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
            (
                lucide::SERVER,
                "As your server picks",
                "Your Jellyfin settings",
            ),
            (lucide::LANGUAGES, "In my language", "When there are some"),
            (lucide::CAPTIONS_OFF, "Off", "Turn them on in the player"),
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
                "For “In my language”",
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
            "How large they are in the player",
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
        separator(ui);
        let _ = toggle(
            ui,
            FOLLOW_SYSTEM,
            "Frosted without transparency effects, flat with a contrast theme",
            lucide::MONITOR,
            &mut prefs.glass_follows_system,
        );
    });
    group(ui, Some(MOTION), |ui| {
        let mut chosen = match prefs.motion {
            Motion::System => 0,
            Motion::Full => 1,
            Motion::Reduced => 2,
            Motion::Off => 3,
        };
        let options = [
            (lucide::MONITOR, "System", "Like Windows"),
            (lucide::SPARKLES, "Full", "Springs and lenses"),
            (lucide::FEATHER, "Reduced", "Fades only"),
            (lucide::CIRCLE_SLASH, "Off", "Nothing moves"),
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
    group(ui, Some("Show it for"), |ui| {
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
                "Off clears your status until you play again",
                lucide::PAUSE,
                &mut discord.paused,
            );
            separator(ui);
            let _ = toggle(
                ui,
                POSTERS,
                "Discord fetches it from your server: https servers only",
                lucide::IMAGE,
                &mut discord.posters,
            );
            separator(ui);
            let _ = toggle(
                ui,
                INVITES,
                "Friends can ask to join your group from Discord",
                lucide::USER_PLUS,
                &mut discord.invites,
            );
        });
    });
}

pub(super) fn updates(ui: &mut egui::Ui, prefs: &mut Prefs, shown: &mut super::Shown) {
    group(ui, Some("Channel"), |ui| {
        let mut chosen = usize::from(prefs.updates == Channel::Beta);
        let options = [
            (lucide::BADGE_CHECK, "Stable", "Finished releases"),
            (
                lucide::FLASK_CONICAL,
                "Beta",
                "Nightly builds of what's new",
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
        let line = format!("{} {}", crate::config::APP_NAME, env!("CARGO_PKG_VERSION"));
        shown.check_updates = button(ui, "Installed", &line, lucide::DOWNLOAD, CHECK);
    });
    note(
        ui,
        "Back to Stable waits for its next release: nothing older than what is installed is ever installed.",
    );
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
        "A Jellyfin player for this computer",
        text::body(),
        color::TEXT,
    );
    centred(ui, &line, text::caption(), color::TEXT_SECONDARY);
    group(ui, None, |ui| {
        shown.tour = button(
            ui,
            TOUR,
            "What Koi can do, and your first choices",
            lucide::SPARKLES,
            "Show",
        );
        separator(ui);
        shown.open_logs = button(
            ui,
            LOGS,
            "What to send with a bug report",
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
