//! The settings page (features/0023): one centred column, the sections'
//! tabs at its top — Playback, Browsing, Appearance, Discord, Server,
//! Storage, Updates, About — and under them the chosen section, its
//! settings in groups on a quiet flat fill (grouped lists, as Apple's
//! settings have). The shell draws it (and its way back, in the bar); a
//! change goes to the app to keep in the config and to apply at once.
//!
//! The section shown is part of the shell's route
//! ([`Route::Settings`](super::Route::Settings)): choosing another is a
//! step in the back history, so Back goes to the section before rather
//! than leaving the settings.
//!
//! Every setting is a row of the same shape: an icon, a name, a line that
//! says what the current choice does, and the control at the row's end — a
//! switch, a short segmented choice, a drop-down or a button. The rows are
//! functions of their own, `pub(crate)`, because the welcome tour's setup
//! (`crate::first_setup`) draws the very same ones: a choice made there is
//! the setting here.

mod preview;
mod reorder;
mod rows;
mod sections;
mod storage;
mod updates;

use eframe::egui::{self, Align2, Rect, Sense, UiBuilder, Vec2};

use crate::config::Prefs;
use crate::ui::components::Segmented;
use crate::ui::label;
use crate::ui::layout;
use crate::ui::tokens::{color, list, radius, settings as tokens, text};
use crate::widgets::icon::lucide;

pub(crate) use rows::{cards, discord_row, glass_row, toggle};

/// The settings' names — what the tests and a screen reader find them by.
pub(crate) const NAV: &str = "Settings sections";
pub(crate) const SEARCH_BUTTON: &str = "Search button";
pub(crate) const ITEM_VIEW: &str = "Open items in";
pub(crate) const GLASS: &str = "Glass";
pub(crate) const MOTION: &str = "Motion";
pub(crate) const POSTER_SIZE: &str = "Poster size";
pub(crate) const TEXT_SIZE: &str = "Text size";
pub(crate) const APPEARANCE: &str = "Dark or light";
pub(crate) const CLEAR: &str = "Clear";
pub(crate) const NAV_LIBRARIES: &str = "Libraries in the top bar";
pub(crate) const SKIP: &str = "Intros and credits";
pub(crate) const AUTOPLAY: &str = "Autoplay next episode";
pub(crate) const CREDITS_VIEW: &str = "What's next during credits";
pub(crate) const ENDS_AT: &str = "Show end time";
pub(crate) const RATING: &str = "Show ratings";
pub(crate) const QUALITY: &str = "Streaming quality";
pub(crate) const SUBTITLES: &str = "Subtitles";
pub(crate) const LANGUAGE: &str = "Language";
pub(crate) const SIZE: &str = "Size";
pub(crate) const DISCORD: &str = "Rich Presence";
pub(crate) const POSTERS: &str = "Show poster";
pub(crate) const INVITES: &str = "Allow join requests";
pub(crate) const PAUSED: &str = "Show when paused";
pub(crate) const FILMS: &str = "Films";
pub(crate) const SHOWS: &str = "Shows";
pub(crate) const MUSIC: &str = "Music";
pub(crate) const CHECK: &str = "Check now";
pub(crate) const UPDATE_NOW: &str = "Update now";
pub(crate) const CHECK_ON_START: &str = "Check on start";
pub(crate) const CHANNEL: &str = "Channel";
pub(crate) const TOUR: &str = "Welcome tour";
pub(crate) const LOGS: &str = "Log files";
pub(crate) const SETUP: &str = "Setup";

/// A section of the settings, in the tabs' order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum Section {
    /// The player: skipping, autoplay, what shows over a film, quality,
    /// subtitles.
    #[default]
    Playback,
    /// Finding things: the top bar's libraries, how items open, the search
    /// button, poster size.
    Browsing,
    Appearance,
    Discord,
    /// The server signed in to, and Koi Enhanced on it.
    Server,
    Storage,
    Updates,
    About,
}

impl Section {
    pub(crate) const ALL: [Self; 8] = [
        Self::Playback,
        Self::Browsing,
        Self::Appearance,
        Self::Discord,
        Self::Server,
        Self::Storage,
        Self::Updates,
        Self::About,
    ];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Playback => "Playback",
            Self::Browsing => "Browsing",
            Self::Appearance => "Appearance",
            Self::Discord => "Discord",
            Self::Server => "Server",
            Self::Storage => "Storage",
            Self::Updates => "Updates",
            Self::About => "About",
        }
    }

    fn icon(self) -> char {
        match self {
            Self::Playback => lucide::PLAY,
            Self::Browsing => lucide::LAYOUT_GRID,
            Self::Appearance => lucide::PALETTE,
            Self::Discord => lucide::GAMEPAD_2,
            Self::Server => lucide::SERVER,
            Self::Storage => lucide::HARD_DRIVE,
            Self::Updates => lucide::CIRCLE_ARROW_DOWN,
            Self::About => lucide::INFO,
        }
    }

    fn index(self) -> usize {
        Self::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }
}

/// The server signed in to, as Settings → Server shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Server {
    /// The server's own name, if it gave one.
    pub(crate) name: String,
    pub(crate) address: String,
    /// Who is signed in.
    pub(crate) user: String,
    /// Its Jellyfin version.
    pub(crate) version: Jellyfin,
}

/// The server's Jellyfin version, as far as Koi knows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Jellyfin {
    /// Not answered yet.
    #[default]
    Asking,
    /// What it reported, "10.11.11".
    Said(String),
    /// It couldn't be asked, or didn't say.
    Unknown,
}

/// Whether Koi works with a server's Jellyfin version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Support {
    /// 10.11 or 12: what Koi is built and tried against (docs/04).
    Supported,
    /// Before 10.11: much works, but not everything Koi asks for (media
    /// segments need 10.10, the 10.11 paths, the `Authorization` header).
    Older,
    /// Newer than Koi was tried with, or a version that doesn't read.
    Unknown,
}

impl Jellyfin {
    /// Whether Koi works with this version.
    pub(crate) fn support(&self) -> Support {
        let Self::Said(version) = self else {
            return Support::Unknown;
        };
        let mut parts = version
            .split(['.', '-'])
            .map(|part| part.trim().parse::<u32>());
        let (Some(Ok(major)), Some(Ok(minor))) = (parts.next(), parts.next()) else {
            return Support::Unknown;
        };
        match (major, minor) {
            (12, _) | (10, 11..) => Support::Supported,
            (0..=10, _) => Support::Older,
            _ => Support::Unknown,
        }
    }
}

/// What the page shows: the settings and what the app knows.
pub(crate) struct Seen<'a> {
    pub(crate) prefs: Prefs,
    pub(crate) update: &'a crate::update::View,
    pub(crate) enhanced: &'a crate::enhanced::Enhanced,
    /// Every library of the server, in the user's order.
    pub(crate) libraries: &'a [crate::shell::nav::Library],
    pub(crate) hidden: &'a [String],
    pub(crate) storage: &'a crate::storage::Usage,
    pub(crate) server: &'a Server,
    /// The art already loaded: the poster-size example shows real posters.
    pub(crate) images: &'a crate::images::ImageStore,
}

/// What the page gives back.
#[derive(Debug, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "separate requests of one frame"
)]
pub(crate) struct Shown {
    /// Another section was chosen.
    pub(crate) section: Option<Section>,
    /// The settings, when one changed on this frame.
    pub(crate) prefs: Option<Prefs>,
    /// The libraries left out of the navigation, when that changed.
    pub(crate) hidden: Option<Vec<String>>,
    /// The libraries' order in the top bar, when it changed.
    pub(crate) order: Option<Vec<String>>,
    /// Something asked of the stored files (Settings → Storage).
    pub(crate) storage: Option<crate::storage::Ask>,
    /// A page to open in the browser (a release's notes).
    pub(crate) link: Option<String>,
    /// The welcome tour was asked for again.
    pub(crate) tour: bool,
    /// The setup was asked for again.
    pub(crate) setup: bool,
    /// Look for an update now.
    pub(crate) check_updates: bool,
    /// Take the update on offer.
    pub(crate) install_update: bool,
    /// Open the folder Koi writes its log to.
    pub(crate) open_logs: bool,
    /// Open the accounts dialog.
    pub(crate) accounts: bool,
}

/// Draws the page in `ui` at `section`, showing `seen` as it is now.
pub(crate) fn show(ui: &mut egui::Ui, section: Section, seen: &Seen<'_>) -> Shown {
    let mut shown = Shown::default();
    let page = ui.max_rect();
    let mut changed = seen.prefs;

    // One centred column: the sections' tabs at its top, then the section.
    let width = tokens::WIDTH.min(page.width()).max(1.0);
    let column = Rect::from_min_size(
        egui::pos2(page.center().x - width * 0.5, page.top()),
        Vec2::new(width, page.height()),
    );
    let names: Vec<&str> = Section::ALL.iter().map(|s| s.name()).collect();
    let glyphs: Vec<char> = Section::ALL.iter().map(|s| s.icon()).collect();
    let tabs_height = crate::ui::tokens::segmented::STACK_HEIGHT;
    let tabs = Rect::from_min_size(column.min, Vec2::new(width, tabs_height));
    let mut tabs_ui = ui.new_child(
        UiBuilder::new()
            .id_salt("settings-tabs")
            .max_rect(tabs)
            .layout(egui::Layout::top_down(egui::Align::Center)),
    );
    let mut at = section.index();
    if tabs_ui
        .add(Segmented::new(&mut at, &names, NAV).icons(&glyphs))
        .changed()
    {
        shown.section = Section::ALL.get(at).copied();
    }
    // Each section rises and fades in as it is shown — gone to by its tab
    // or through the history alike.
    let which = egui::Id::unique("settings-section");
    let entered = ui.data_mut(|d| {
        let last = d.get_temp::<(Section, u32)>(which);
        let count = match last {
            Some((was, count)) if was == section => count,
            Some((_, count)) => count + 1,
            None => 0,
        };
        d.insert_temp(which, (section, count));
        count
    });
    let entering = crate::ui::motion::animate_from(
        ui.ctx(),
        which.with(("enter", entered)),
        0.0,
        1.0,
        crate::ui::motion::Preset::Smooth,
    )
    .clamp(0.0, 1.0);

    let area = Rect::from_min_max(
        egui::pos2(page.left(), tabs.bottom() + tokens::TABS_GAP),
        page.max,
    );
    let mut ui = ui.new_child(UiBuilder::new().id_salt("settings-page").max_rect(area));
    layout::scroll_bar(&mut ui);
    egui::ScrollArea::vertical()
        .id_salt(("settings-scroll", section))
        .auto_shrink([false, false])
        .show(&mut ui, |ui| {
            // The scroll area spans the page (so it scrolls from anywhere);
            // the section sits in the centred column.
            ui.horizontal(|ui| {
                ui.add_space(column.left() - page.left());
                ui.vertical(|ui| {
                    ui.set_width(width);
                    ui.set_opacity(entering);
                    ui.add_space(tokens::ENTER_RISE * (1.0 - entering));
                    ui.spacing_mut().item_spacing.y = 0.0;
                    match section {
                        Section::Playback => sections::playback(ui, &mut changed),
                        Section::Browsing => sections::browsing(ui, &mut changed, seen, &mut shown),
                        Section::Appearance => sections::appearance(ui, &mut changed),
                        Section::Discord => sections::discord(ui, &mut changed.discord),
                        Section::Server => sections::server(ui, seen, &mut shown),
                        Section::Storage => storage::show(ui, seen.storage, &mut shown),
                        Section::Updates => {
                            updates::show(ui, &mut changed, seen.update, &mut shown);
                        }
                        Section::About => sections::about(ui, seen.prefs, &mut shown),
                    }
                    ui.add_space(tokens::BOTTOM);
                });
            });
        });
    if changed != seen.prefs {
        shown.prefs = Some(changed);
    }
    shown
}

/// A group of settings on a flat fill, with an optional heading over
/// it. Its height is last frame's height of what is in it (a group is laid
/// out only once its fill is down); the first frame it guesses, and draws
/// again.
fn group(ui: &mut egui::Ui, heading: Option<&str>, add: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(tokens::GROUP_GAP);
    if let Some(heading) = heading {
        let font = text::section();
        let (rect, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), text::line_height(font.size)),
            Sense::hover(),
        );
        label::draw(
            ui.painter(),
            egui::pos2(rect.left() + list::PAD_X, rect.center().y),
            Align2::LEFT_CENTER,
            heading,
            font,
            color::secondary(),
        );
        ui.add_space(tokens::HEADING_GAP);
    }
    let id = ui.next_auto_id().with("settings-group");
    let guess = list::ROW_TALL + 2.0 * tokens::GROUP_PAD;
    let height = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(guess);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    // A quiet flat fill, not glass (glass under every
    // group was too much).
    ui.painter()
        .rect_filled(rect, radius::PANEL, color::group());
    let mut inside = ui.new_child(
        UiBuilder::new()
            .id_salt(id)
            .max_rect(rect.shrink(tokens::GROUP_PAD))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    inside.spacing_mut().item_spacing.y = 0.0;
    add(&mut inside);
    let used = inside.min_rect().height() + 2.0 * tokens::GROUP_PAD;
    if (used - height).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(id, used));
        ui.ctx().request_repaint();
    }
}

/// A hairline between two rows of a group, inset past their icons.
fn separator(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    let inset = list::PAD_X * 2.0 + list::ICON;
    ui.painter().hline(
        (rect.left() + inset)..=(rect.right() - list::PAD_X),
        rect.center().y,
        egui::Stroke::new(1.0, color::separator()),
    );
}

/// A line of small words under a group.
fn note(ui: &mut egui::Ui, words: &str) {
    ui.add_space(tokens::HEADING_GAP);
    ui.horizontal(|ui| {
        ui.add_space(list::PAD_X);
        ui.add(
            egui::Label::new(
                egui::RichText::new(words)
                    .font(text::caption())
                    .color(color::tertiary()),
            )
            .wrap(),
        );
    });
}

/// Lines of words inside a group, under its rows, lined up with the rows'
/// names.
fn words(ui: &mut egui::Ui, lines: &[String], ink: egui::Color32) {
    let inset = list::PAD_X * 2.0 + list::ICON;
    ui.add_space(tokens::HEADING_GAP);
    for line in lines {
        ui.horizontal(|ui| {
            ui.add_space(inset);
            ui.add(
                egui::Label::new(egui::RichText::new(line).font(text::caption()).color(ink)).wrap(),
            );
        });
        ui.add_space(tokens::LINE_GAP);
    }
    ui.add_space(tokens::HEADING_GAP);
}

#[cfg(test)]
mod tests {
    use super::{Jellyfin, Support};

    #[test]
    fn jellyfin_versions_read_as_supported_older_or_unknown() {
        let of = |v: &str| Jellyfin::Said(v.to_owned()).support();
        assert_eq!(of("10.11.11"), Support::Supported);
        assert_eq!(of("12.0.0"), Support::Supported);
        assert_eq!(of("10.10.7"), Support::Older);
        assert_eq!(of("13.0.0"), Support::Unknown);
        assert_eq!(of("nightly"), Support::Unknown);
        assert_eq!(Jellyfin::Unknown.support(), Support::Unknown);
    }
}
