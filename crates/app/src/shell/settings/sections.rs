//! Each section of the settings page: its groups, and the rows in them.
//! Storage and Updates have files of their own (`storage.rs`,
//! `updates.rs`).

use eframe::egui::{self, Align2, Sense, Vec2};

use api::releases::Channel;

use super::rows::{button, choice, glass_row, select, skip_row, toggle};
use super::{
    AUTOPLAY, CREDITS_VIEW, ENDS_AT, FILMS, INVITES, ITEM_VIEW, LANGUAGE, LOGS, MOTION, MUSIC,
    PAUSED, POSTERS, QUALITY, RATING, SEARCH_BUTTON, SETUP, SHOWS, SIZE, SUBTITLES, Seen, TOUR,
    group, note, preview, separator,
};
use crate::config::{
    DiscordPrefs, ItemView, LANGUAGES, Prefs, SearchButton, SubtitleMode, SubtitleSize,
};
use crate::enhanced::Enhanced;
use crate::quality::{Quality, Resolution, Tier};
use crate::text_size::TextSize;
use crate::ui::label;
use crate::ui::motion::Setting as Motion;
use crate::ui::tokens::{color, settings as tokens, text};
use crate::widgets::icon::lucide;

pub(super) fn playback(ui: &mut egui::Ui, prefs: &mut Prefs) {
    group(ui, None, |ui| {
        let _ = skip_row(ui, &mut prefs.skip);
        separator(ui);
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
                "Choose how long to wait before the next episode",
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
    });
    group(ui, Some("While you watch"), |ui| {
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
            "Show when the video finishes, like \"Ends at 21:47\"",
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
    quality(ui, prefs);
    subtitles(ui, prefs);
}

/// The qualities Settings offers, in the player's quality panel's order:
/// Original, Auto, then each resolution at each tier (480p has one).
fn qualities() -> Vec<Quality> {
    let mut all = vec![Quality::Original, Quality::Auto];
    for resolution in Resolution::ALL {
        if resolution == Resolution::P480 {
            all.push(Quality::Fixed(resolution, Tier::Medium));
            continue;
        }
        for tier in Tier::ALL.into_iter().rev() {
            all.push(Quality::Fixed(resolution, tier));
        }
    }
    all
}

fn quality_name(quality: Quality) -> String {
    match quality {
        Quality::Original => "Original".to_owned(),
        Quality::Auto => "Auto".to_owned(),
        Quality::Fixed(resolution, tier) => crate::quality::Target { resolution, tier }.name(),
    }
}

fn quality(ui: &mut egui::Ui, prefs: &mut Prefs) {
    group(ui, None, |ui| {
        let all = qualities();
        let names: Vec<String> = all.iter().copied().map(quality_name).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        // 480p is one choice whatever its tier says (the player's panel
        // may have kept any of them).
        let same = |q: &Quality| match (q, prefs.quality) {
            (Quality::Fixed(Resolution::P480, _), Quality::Fixed(Resolution::P480, _)) => true,
            (q, now) => *q == now,
        };
        let mut at = all.iter().position(same).unwrap_or(0);
        let line = match prefs.quality {
            Quality::Original => "Play the file as it is, without converting it",
            Quality::Auto => "Pick the best quality your connection allows",
            Quality::Fixed(..) => "Have the server convert films to this size",
        };
        if select(ui, QUALITY, line, lucide::GAUGE, &names, &mut at) {
            prefs.quality = all.get(at).copied().unwrap_or_default();
        }
    });
    note(
        ui,
        "The player's quality button changes this too. Koi plays the original whenever it already fits.",
    );
}

pub(super) fn subtitles(ui: &mut egui::Ui, prefs: &mut Prefs) {
    group(ui, Some(SUBTITLES), |ui| {
        const MODES: [SubtitleMode; 3] = [
            SubtitleMode::Server,
            SubtitleMode::Language,
            SubtitleMode::Off,
        ];
        let mut chosen = MODES
            .iter()
            .position(|m| *m == prefs.subtitles)
            .unwrap_or(0);
        let line = match prefs.subtitles {
            SubtitleMode::Server => "Use what your server picks",
            SubtitleMode::Language => "Show them in your language when the video has it",
            SubtitleMode::Off => "Hide them until you turn them on in the player",
        };
        if choice(
            ui,
            "Show",
            line,
            lucide::CAPTIONS,
            &["Server", "My language", "Off"],
            &mut chosen,
        ) {
            prefs.subtitles = MODES.get(chosen).copied().unwrap_or(SubtitleMode::Server);
        }
        separator(ui);
        let names: Vec<&str> = LANGUAGES.iter().map(|(name, _)| *name).collect();
        ui.add_enabled_ui(prefs.subtitles == SubtitleMode::Language, |ui| {
            let _ = select(
                ui,
                LANGUAGE,
                "Pick the language My language uses",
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
            "Set how big subtitles are",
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

/// Finding things: which libraries the top bar lists and in what order,
/// how an item opens, what the search button opens, how big posters are.
pub(super) fn browsing(
    ui: &mut egui::Ui,
    prefs: &mut Prefs,
    seen: &Seen<'_>,
    shown: &mut super::Shown,
) {
    group(ui, None, |ui| {
        let mut chosen = usize::from(prefs.item_view == ItemView::Page);
        let line = match prefs.item_view {
            ItemView::Card => "Open a film or show in a card over the page",
            ItemView::Page => "Open a film or show on a page of its own",
        };
        if choice(
            ui,
            ITEM_VIEW,
            line,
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
        let line = match prefs.search_button {
            SearchButton::Quick => "Open a search box over the page. Right-click for the page",
            SearchButton::Page => "Open the search page with filters. Right-click for the box",
        };
        if choice(
            ui,
            SEARCH_BUTTON,
            line,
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
            "Set how big posters are on Home, in libraries and in search",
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
    libraries(ui, seen.libraries, seen.hidden, shown);
}

/// Which libraries the top bar lists, in which order.
fn libraries(
    ui: &mut egui::Ui,
    libraries: &[crate::shell::nav::Library],
    hidden: &[String],
    shown: &mut super::Shown,
) {
    if libraries.is_empty() {
        return;
    }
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
        "Drag a library by its handle to move it. Switch one off to hide it from the top bar; Home and \"See all\" still show it.",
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
        // Light mode is in alpha: not every screen has been seen in it.
        let line = match prefs.appearance {
            Mode::Dark => "Dark · Light is in alpha",
            Mode::Light => "Light (alpha): some screens may look off",
            Mode::System => "As Windows is set · Light is in alpha",
        };
        if choice(
            ui,
            super::APPEARANCE,
            line,
            lucide::SUN_MOON,
            &["Dark", "Light", "Auto"],
            &mut mode,
        ) {
            prefs.appearance = Mode::ALL.get(mode).copied().unwrap_or_default();
        }
        separator(ui);
        if let Some(glass) = glass_row(ui) {
            prefs.glass = glass;
        }
        separator(ui);
        let mut chosen = MOTIONS.iter().position(|m| *m == prefs.motion).unwrap_or(0);
        let line = match prefs.motion {
            Motion::System | Motion::Full => "Animate everything",
            Motion::Reduced => "Fade instead of zoom, and move less",
            Motion::Off => "Keep everything still",
        };
        if choice(
            ui,
            MOTION,
            line,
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
        let line = format!("{}, for all text", prefs.text_size.name());
        if choice(
            ui,
            super::TEXT_SIZE,
            &line,
            lucide::TYPE,
            &["S", "M", "L", "XL", "XXL"],
            &mut size,
        ) {
            prefs.text_size = TextSize::ALL.get(size).copied().unwrap_or_default();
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
                "Keep showing it while you pause a video",
                lucide::PAUSE,
                &mut discord.paused,
            );
            separator(ui);
            let _ = toggle(
                ui,
                POSTERS,
                "Show the poster instead of Koi's logo. Your server must use https",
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

/// The server signed in to and who is, then Koi Enhanced on it.
pub(super) fn server(ui: &mut egui::Ui, seen: &Seen<'_>, shown: &mut super::Shown) {
    let server = seen.server;
    group(ui, Some("This server"), |ui| {
        let name = if server.name.is_empty() {
            "Jellyfin"
        } else {
            server.name.as_str()
        };
        let _ = crate::ui::components::ListRow::new(name)
            .subtitle(&server.address)
            .icon(lucide::SERVER)
            .show_with(ui, |_| {});
        separator(ui);
        jellyfin(ui, &server.version);
        separator(ui);
        let signed_in = if server.user.is_empty() {
            "Accounts".to_owned()
        } else {
            format!("Signed in as {}", server.user)
        };
        shown.accounts = button(
            ui,
            &signed_in,
            "Switch to another account or server, or add one",
            lucide::CIRCLE_USER,
            "Accounts…",
        );
    });
    enhanced(ui, seen.enhanced);
}

/// The server's Jellyfin version, and whether Koi supports it.
fn jellyfin(ui: &mut egui::Ui, version: &super::Jellyfin) {
    use super::{Jellyfin, Support};
    let (icon, line) = match (version, version.support()) {
        (Jellyfin::Asking, _) => (lucide::SERVER, "Asking the server…"),
        (_, Support::Supported) => (
            lucide::BADGE_CHECK,
            "Supported: Koi is built for this version",
        ),
        (_, Support::Older) => (
            lucide::TRIANGLE_ALERT,
            "Older than Koi supports: update Jellyfin to 10.11 or newer",
        ),
        (Jellyfin::Said(_), Support::Unknown) => (
            lucide::CIRCLE_HELP,
            "Unknown: Koi hasn't been tried with this version yet",
        ),
        (_, Support::Unknown) => (lucide::CIRCLE_HELP, "Unknown: the server didn't say"),
    };
    let value = match version {
        Jellyfin::Said(version) => version.as_str(),
        Jellyfin::Asking => "…",
        Jellyfin::Unknown => "",
    };
    let _ = crate::ui::components::ListRow::new("Jellyfin")
        .subtitle(line)
        .icon(icon)
        .value(value)
        .show_with(ui, |_| {});
}

/// Koi Enhanced, the companion server plugin: each of its features, what it
/// does, and what it is on this server (its spec's §4).
fn enhanced(ui: &mut egui::Ui, enhanced: &Enhanced) {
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
                .subtitle("Koi will show the steps here once the plugin is published")
                .icon(lucide::DOWNLOAD)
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
        shown.tour = button(
            ui,
            TOUR,
            "Take a short walk through Koi",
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
    });
    group(ui, None, |ui| {
        shown.open_logs = button(
            ui,
            LOGS,
            "Open the folder with Koi's log files to add to a bug report",
            lucide::FOLDER_OPEN,
            "Open",
        );
        separator(ui);
        if button(
            ui,
            "Koi on GitHub",
            "See its code and releases, or report a bug",
            lucide::EXTERNAL_LINK,
            "Open",
        ) {
            shown.link = Some(format!("https://github.com/{}", crate::update::REPO));
        }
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
