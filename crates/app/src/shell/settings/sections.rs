//! Each section of the settings page: its groups, and the rows in them.

use eframe::egui::{self, Align2, Sense, Vec2};

use api::releases::Channel;

use super::rows::{button, cards, choice, glass_row, select, skip_row, toggle};
use super::{
    AUTOPLAY, CHECK, CREDITS_VIEW, ENDS_AT, FILMS, INVITES, ITEM_VIEW, LANGUAGE, LOGS, MOTION,
    MUSIC, PAUSED, POSTERS, RATING, SEARCH_BUTTON, SETUP, SHOWS, SIZE, SUBTITLES, TOUR, group,
    preview, separator,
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
            (lucide::SEARCH, "Quick search", "A box over the page"),
            (
                lucide::LAYOUT_LIST,
                "Search page",
                "A full page with filters",
            ),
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
    note(ui, "Right-click the search button to use the other one.");
    group(ui, Some(ITEM_VIEW), |ui| {
        let mut chosen = usize::from(prefs.item_view == ItemView::Page);
        let options = [
            (lucide::PANEL_TOP, "Detail card", "Opens over the page"),
            (lucide::MAXIMIZE_2, "Detail page", "Opens as its own page"),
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

/// Settings of this server: which libraries the top bar lists, and the
/// plugin that adds features to it.
pub(super) fn server(
    ui: &mut egui::Ui,
    libraries: &[crate::shell::nav::Library],
    hidden: &[String],
    enhanced_state: &Enhanced,
    shown: &mut super::Shown,
) {
    if !libraries.is_empty() {
        let mut now: Vec<String> = hidden.to_vec();
        let rows: Vec<super::reorder::Row<'_>> = libraries
            .iter()
            .map(|library| super::reorder::Row {
                id: &library.id,
                name: &library.name,
                icon: library.kind.icon(),
                on: !hidden.contains(&library.id),
            })
            .collect();
        let mut done = super::reorder::Done::default();
        group(ui, Some(super::NAV_LIBRARIES), |ui| {
            done = super::reorder::show(ui, &rows);
        });
        note(
            ui,
            "Drag a library by its handle to move it. Switch one off to hide it from the top bar; it stays on Home and \"See all\" still opens it.",
        );
        if let Some((id, on)) = done.switched {
            now.retain(|hidden_id| *hidden_id != id);
            if !on {
                now.push(id);
            }
        }
        if now != hidden {
            shown.hidden = Some(now);
        }
        shown.order = done.order;
    }
    enhanced(ui, enhanced_state);
}

pub(super) fn playback(ui: &mut egui::Ui, prefs: &mut Prefs) {
    group(ui, Some(super::SKIP), |ui| {
        let _ = skip_row(ui, &mut prefs.skip);
    });
    group(ui, None, |ui| {
        let _ = toggle(
            ui,
            AUTOPLAY,
            "Play the next episode after a short countdown",
            lucide::SKIP_FORWARD,
            &mut prefs.autoplay_next,
        );
        separator(ui);
        ui.add_enabled_ui(prefs.autoplay_next, |ui| {
            let words: Vec<String> = crate::config::AUTOPLAY_SECONDS
                .iter()
                .map(|s| format!("{s} s"))
                .collect();
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            let mut at = crate::config::AUTOPLAY_SECONDS
                .iter()
                .position(|s| *s == prefs.autoplay_seconds)
                .unwrap_or(1);
            if choice(
                ui,
                "Countdown",
                "How long before the next episode starts",
                lucide::TIMER,
                &words,
                &mut at,
            ) {
                prefs.autoplay_seconds = crate::config::AUTOPLAY_SECONDS
                    .get(at)
                    .copied()
                    .unwrap_or(crate::config::AUTOPLAY_DEFAULT);
            }
        });
        separator(ui);
        let _ = toggle(
            ui,
            CREDITS_VIEW,
            "Shrink the picture over the credits and suggest what to watch next",
            lucide::PICTURE_IN_PICTURE_2,
            &mut prefs.credits_view,
        );
        separator(ui);
        let _ = toggle(
            ui,
            ENDS_AT,
            "Show the time the video will finish, like \"Ends at 21:47\"",
            lucide::CLOCK,
            &mut prefs.show_ends_at,
        );
        separator(ui);
        let _ = toggle(
            ui,
            RATING,
            "Show the IMDb and Rotten Tomatoes scores while you watch",
            lucide::STAR,
            &mut prefs.show_rating,
        );
    });
    subtitles(ui, prefs);
}

pub(super) fn subtitles(ui: &mut egui::Ui, prefs: &mut Prefs) {
    group(ui, Some(SUBTITLES), |ui| {
        let mut chosen = match prefs.subtitles {
            SubtitleMode::Server => 0,
            SubtitleMode::Language => 1,
            SubtitleMode::Off => 2,
        };
        let options = [
            (lucide::SERVER, "Server default", "What your server picks"),
            (lucide::LANGUAGES, "My language", "If the video has it"),
            (lucide::CAPTIONS_OFF, "Off", "Turn on in the player"),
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
                "The language for My language",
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
            "Text size",
            lucide::A_LARGE_SMALL,
            &["Small", "Normal", "Large", "Larger"],
            &mut size,
        ) {
            prefs.subtitle_size = SubtitleSize::ALL.get(size).copied().unwrap_or_default();
        }
        separator(ui);
        #[allow(clippy::cast_possible_truncation, reason = "a scale of 0.8 to 1.5")]
        preview::subtitle_example(ui, prefs.subtitle_size.scale() as f32);
    });
}

pub(super) fn appearance(ui: &mut egui::Ui, prefs: &mut Prefs) {
    preview::show(ui);
    group(ui, None, |ui| {
        if let Some(glass) = glass_row(ui) {
            prefs.glass = glass;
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
            "On Home, in libraries, in search",
            lucide::LAYOUT_GRID,
            &["Small", "Medium", "Large", "Extra large"],
            &mut size,
        ) {
            prefs.poster_size = crate::poster_size::PosterSize::ALL
                .get(size)
                .copied()
                .unwrap_or_default();
        }
        separator(ui);
        preview::poster_example(ui, prefs.poster_size);
    });
    group(ui, Some(MOTION), |ui| {
        // (An older config may say "system": shown as Full.)
        let mut chosen = match prefs.motion {
            Motion::System | Motion::Full => 0,
            Motion::Reduced => 1,
            Motion::Off => 2,
        };
        let options = [
            (lucide::SPARKLES, "Full", "Everything animates"),
            (lucide::FEATHER, "Reduced", "Less movement"),
            (lucide::CIRCLE_SLASH, "Off", "Nothing moves"),
        ];
        if ui
            .push_id(MOTION, |ui| cards(ui, &options, &mut chosen))
            .inner
        {
            prefs.motion = match chosen {
                1 => Motion::Reduced,
                2 => Motion::Off,
                _ => Motion::Full,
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
                "Keep showing it while a video is paused",
                lucide::PAUSE,
                &mut discord.paused,
            );
            separator(ui);
            let _ = toggle(
                ui,
                POSTERS,
                "Needs your server to be reachable over https",
                lucide::IMAGE,
                &mut discord.posters,
            );
            separator(ui);
            let _ = toggle(
                ui,
                INVITES,
                "Let friends join your group from Discord",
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
            (lucide::BADGE_CHECK, "Stable", "Tested releases only"),
            (
                lucide::FLASK_CONICAL,
                "Beta",
                "Newest builds, may have bugs",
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
    use crate::enhanced::{Answer, FEATURES, Status};
    // Whether the plugin is there at all, in plain words.
    group(ui, Some("Koi Enhanced plugin"), |ui| {
        let (line, version) = match &enhanced.answer {
            Answer::Asking => ("Checking this server…", String::new()),
            Answer::Unreachable => ("Couldn't check this server", String::new()),
            Answer::NotInstalled => ("Not installed on this server", String::new()),
            Answer::Installed(info) => ("Installed on this server", info.version.clone()),
        };
        let _ = crate::ui::components::ListRow::new("Status")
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
        "Koi works without the plugin. It only adds these features.",
    );
    // For the server's admin: how to get it. Its plugin repository isn't
    // published yet, so there are no steps to give.
    if enhanced.admin && enhanced.answer == crate::enhanced::Answer::NotInstalled {
        group(ui, Some("You administer this server"), |ui| {
            let _ = crate::ui::components::ListRow::new("Install the plugin")
                .subtitle("Not published yet. The steps will show here once it is")
                .icon(lucide::DOWNLOAD)
                .show_with(ui, |_| {});
        });
    }
}

/// What Koi keeps on the disk: each kind with its size and a button to
/// clear it, and the total.
pub(super) fn storage(ui: &mut egui::Ui, usage: &crate::storage::Usage, shown: &mut super::Shown) {
    use crate::storage::{Ask, Kind, Usage, format_size};
    if *usage == Usage::Unknown {
        shown.storage = Some(Ask::Measure);
    }
    group(ui, Some("Used by Koi"), |ui| {
        for (n, kind) in Kind::ALL.iter().enumerate() {
            if n > 0 {
                separator(ui);
            }
            let size = usage.of(*kind).map_or_else(|| "…".to_owned(), format_size);
            let _ = crate::ui::components::ListRow::new(kind.name())
                .subtitle(kind.line())
                .icon(kind.icon())
                .value(&size)
                .show_with(ui, |ui| {
                    if kind.clearable()
                        && usage.of(*kind).is_some_and(|bytes| bytes > 0)
                        && ui
                            .add(
                                crate::ui::components::Button::new(super::CLEAR)
                                    .kind(crate::ui::components::ButtonKind::Plain)
                                    .size(crate::ui::tokens::Size::Small),
                            )
                            .clicked()
                    {
                        shown.storage = Some(Ask::Clear(*kind));
                    }
                });
        }
    });
    if let Some(total) = usage.total() {
        note(
            ui,
            &format!(
                "{} used in all. Clearing is safe: pictures download again when needed, and nothing on your server changes.",
                format_size(total)
            ),
        );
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
        color::TEXT,
    );
    centred(ui, &line, text::caption(), color::TEXT_SECONDARY);
    group(ui, None, |ui| {
        shown.tour = button(
            ui,
            TOUR,
            "A short walkthrough of Koi",
            lucide::SPARKLES,
            "Show",
        );
        separator(ui);
        shown.setup = button(
            ui,
            SETUP,
            "Choose your player, glass and Discord settings again",
            lucide::SLIDERS_HORIZONTAL,
            "Run",
        );
        separator(ui);
        shown.open_logs = button(
            ui,
            LOGS,
            "Open the folder with Koi's log files",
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
