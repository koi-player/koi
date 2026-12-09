//! The settings page, laid out as Apple's Settings is
//! ([`navigation`]): in a wide window a glass sidebar of the sections —
//! Servers; Playback, Subtitles, Browsing; Appearance, Discord; Koi Enhanced,
//! Storage, Updates, About, License — with the chosen one beside it; in a
//! narrow one a list of the sections that leads into each. A section is its large title over its
//! settings, in groups on a quiet flat fill (grouped lists, as Apple's
//! settings have). Nothing sits under the app's bar: an eight-part
//! segmented control there made a second bar, and a segmented control is
//! for a few views of one thing, not for places. The shell draws the page
//! (and its way back, in the bar); a change goes to the app to keep in the
//! config and to apply at once.
//!
//! The section shown is part of the shell's route
//! ([`Route::Settings`](super::Route::Settings)): choosing another is a
//! step in the back history, so Back goes to the section (or the list)
//! before rather than leaving the settings.
//!
//! Every setting is a row of the same shape: an icon, a name, a line that
//! says what the setting does, and the control at the row's end — a
//! switch, a short segmented choice, a drop-down or a button. The rows are
//! functions of their own, `pub(crate)`, because the welcome tour's setup
//! (`crate::first_setup`) draws the very same ones: a choice made there is
//! the setting here.

pub(crate) mod acknowledgements;
pub(crate) mod audio;
mod enhanced;
mod navigation;
mod playback;
mod preview;
pub(crate) mod profile;
mod ratings;
mod reorder;
mod reset;
mod rows;
mod scoped;
pub(crate) mod search;
mod sections;
pub(crate) mod servers;
mod shortcuts;
mod storage;
mod subtitles;
mod updates;

use eframe::egui::{self, Align2, Rect, Sense, UiBuilder, Vec2};

use crate::config::Prefs;
use crate::ui::components::ListRow;
use crate::ui::label;
use crate::ui::layout;
use crate::ui::tokens::{color, list, radius, settings as tokens, text};
use crate::widgets::icon::lucide;

pub(crate) use rows::{cards, discord_row, glass_row, next_episode_row, toggle};

/// The settings' names — what the tests and a screen reader find them by.
pub(crate) const NAV: &str = "Settings sections";
/// A narrow window's way from a section back to the list of them.
pub(crate) const ALL_SETTINGS: &str = "All settings";
pub(crate) const SEARCH_BUTTON: &str = "Search button";
pub(crate) const ITEM_VIEW: &str = "Item view";
pub(crate) const GLASS: &str = "Glass";
pub(crate) const MOTION: &str = "Motion";
pub(crate) const POSTER_SIZE: &str = "Poster size";
pub(crate) const TEXT_SIZE: &str = "Text size";
pub(crate) const APPEARANCE: &str = "Theme";
pub(crate) const CLEAR: &str = "Clear";
pub(crate) const NAV_LIBRARIES: &str = "Top bar libraries";
pub(crate) const SKIP: &str = "Intros and credits";
pub(crate) const NEXT_EPISODE: &str = "Next episode";
pub(crate) const COUNTDOWN: &str = "Countdown";
pub(crate) const CREDITS_VIEW: &str = "Credits view";
pub(crate) const ENDS_AT: &str = "End time";
pub(crate) const RATINGS: &str = "Ratings";
pub(crate) const QUALITY: &str = "Streaming quality";
pub(crate) const AUDIO: &str = "Audio";
pub(crate) const SPEAKERS: &str = "Sound channels";
pub(crate) const EVEN_LOUDNESS: &str = "Even out loudness";
pub(crate) const NIGHT_MODE: &str = "Night mode";
pub(crate) const MAX_VOLUME: &str = "Maximum volume";
pub(crate) const OUTPUT: &str = "Output";
pub(crate) const PASSTHROUGH: &str = "Passthrough";
pub(crate) const CLEARER_VOICES: &str = "Clearer voices";
pub(crate) const AUDIO_DELAY: &str = "Audio delay";
pub(crate) const EQUALIZER: &str = "Equalizer";
pub(crate) const RESET_BANDS: &str = "Reset bands";
pub(crate) const TEST_SOUND: &str = "Test sound";
pub(crate) const SUBTITLES: &str = "Subtitles";
pub(crate) const LANGUAGE: &str = "Language";
pub(crate) const SIZE: &str = "Size";
pub(crate) const SDH: &str = "Prefer closed captions";
pub(crate) const COLOUR: &str = "Colour";
pub(crate) const EDGE: &str = "Edge";
pub(crate) const EDGE_COLOUR: &str = "Edge colour";
pub(crate) const BOLD: &str = "Bold";
pub(crate) const RESET_STYLE: &str = "Reset style";
pub(crate) const LICENSE: &str = "License";
pub(crate) const LICENSE_KEY: &str = "License key";
pub(crate) const DISCORD: &str = "Rich Presence";
pub(crate) const POSTERS: &str = "Posters";
pub(crate) const INVITES: &str = "Join requests";
pub(crate) const PAUSED: &str = "While paused";
pub(crate) const FILMS: &str = "Films";
pub(crate) const SHOWS: &str = "Shows";
pub(crate) const MUSIC: &str = "Music";
pub(crate) const CHECK: &str = "Check now";
pub(crate) const UPDATE_NOW: &str = "Update now";
pub(crate) const CHECK_ON_START: &str = "Startup check";
pub(crate) const CHANNEL: &str = "Release channel";
pub(crate) const TOUR: &str = "Welcome tour";
pub(crate) const WHATS_NEW: &str = "What's new";
pub(crate) const LOGS: &str = "Log files";
pub(crate) const RESET: &str = "Reset Koi";
pub(crate) const SETUP: &str = "Setup";

/// A section of the settings, in the sidebar's and the list's order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum Section {
    /// The player: skipping, autoplay, what shows over a film, quality.
    #[default]
    Playback,
    /// How it sounds: the channels sent, loudness, night mode, the audio
    /// language, how far the volume goes.
    Audio,
    /// Which subtitles a video starts with, and how they look: a page of
    /// their own, as Apple's Accessibility → Subtitles & Captioning is.
    Subtitles,
    /// The signed-in person: their picture, their password, signing out
    /// At the top, with their picture.
    Profile,
    /// Finding things: the top bar's libraries, how items open, the search
    /// button, poster size.
    Browsing,
    /// Which sites' ratings show on Home, on cards and in the player.
    Ratings,
    Appearance,
    Discord,
    /// The keyboard shortcuts, each changeable.
    Shortcuts,
    /// Every server Koi has an account on, each with a page of what
    /// belongs to it alone ([`servers`]).
    Servers,
    /// Koi Enhanced, the companion server plugin: what it adds on this
    /// server.
    Enhanced,
    Storage,
    Updates,
    About,
    /// Koi's own paid license (a placeholder until licenses are sold).
    License,
}

impl Section {
    pub(crate) const ALL: [Self; 15] = [
        Self::Profile,
        Self::Servers,
        Self::Playback,
        Self::Audio,
        Self::Subtitles,
        Self::Browsing,
        Self::Ratings,
        Self::Appearance,
        Self::Discord,
        Self::Shortcuts,
        Self::Enhanced,
        Self::Storage,
        Self::Updates,
        Self::About,
        Self::License,
    ];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Playback => "Playback",
            Self::Audio => AUDIO,
            Self::Subtitles => SUBTITLES,
            Self::Profile => "Profile",
            Self::Browsing => "Browsing",
            Self::Ratings => RATINGS,
            Self::Appearance => "Appearance",
            Self::Discord => "Discord",
            Self::Shortcuts => "Shortcuts",
            Self::Servers => "Servers",
            Self::Enhanced => "Koi Enhanced",
            Self::Storage => "Storage",
            Self::Updates => "Updates",
            Self::About => "About",
            Self::License => LICENSE,
        }
    }

    fn icon(self) -> char {
        match self {
            Self::Playback => lucide::PLAY,
            Self::Audio => lucide::VOLUME_2,
            Self::Subtitles => lucide::CAPTIONS,
            Self::Profile => lucide::CIRCLE_USER,
            Self::Browsing => lucide::LAYOUT_GRID,
            Self::Ratings => lucide::STAR,
            Self::Appearance => lucide::PALETTE,
            Self::Discord => lucide::GAMEPAD_2,
            Self::Shortcuts => lucide::KEYBOARD,
            Self::Servers => lucide::SERVER,
            Self::Enhanced => lucide::PLUG,
            Self::Storage => lucide::HARD_DRIVE,
            Self::Updates => lucide::CIRCLE_ARROW_DOWN,
            Self::About => lucide::INFO,
            Self::License => lucide::KEY_ROUND,
        }
    }

    fn index(self) -> usize {
        Self::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }
}

/// The server signed in to, as its page in Settings → Servers shows it.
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
    /// 10.11 or 12: what Koi is built and tried against.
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
    /// Every saved account, the one in this window first.
    pub(crate) accounts: &'a [crate::shell::account::Saved],
    /// Discord shows posters, for the account in this window.
    pub(crate) posters: bool,
    /// The art already loaded: the poster-size example shows real posters.
    pub(crate) images: &'a crate::images::ImageStore,
    /// The section last shown: a wide window shows it when the route
    /// names none (the list, left for a wider window).
    pub(crate) last: Section,
    /// The app's own sidebar is open beside the page: the sections are a
    /// split view's plain middle column, not a second sidebar.
    pub(crate) beside_sidebar: bool,
    /// The profile's picture is on its way to the server.
    pub(crate) picture_busy: bool,
    /// A picture just chosen, to be cropped before it is sent: its texture
    /// and size in pixels.
    pub(crate) cropping: Option<(egui::TextureId, egui::Vec2)>,
    /// What the server said about the person (Settings → Profile).
    pub(crate) profile: &'a profile::Facts,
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
    /// Back to the list of sections (a narrow window's "All settings").
    pub(crate) list: bool,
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
    /// This version's What's new was asked for again.
    pub(crate) whats_new: bool,
    /// Look for an update now.
    pub(crate) check_updates: bool,
    /// Ask the server again whether it has Koi Enhanced.
    pub(crate) check_enhanced: bool,
    /// Take the update on offer.
    pub(crate) install_update: bool,
    /// Open the folder Koi writes its log to.
    pub(crate) open_logs: bool,
    /// Reset Koi, confirmed.
    pub(crate) reset: bool,
    /// Open the page of the server at this address.
    pub(crate) server: Option<String>,
    /// Switch to, sign out or add an account.
    pub(crate) account: Option<crate::shell::account::Ask>,
    /// Discord's posters switched, for the account in this window.
    pub(crate) posters: Option<bool>,
    /// Something asked of the signed-in person's profile.
    pub(crate) profile: Option<profile::Ask>,
    /// The profile's crop dialog has closed and finished fading: the
    /// picture it showed can go.
    pub(crate) crop_gone: bool,
}

/// Whether a page `width` wide shows the list of sections rather than the
/// sidebar beside a section.
pub(crate) fn narrow(width: f32) -> bool {
    width < tokens::NARROW
}

/// How far the section shown has come in, 0 to 1: each rises and fades in
/// as it is shown — gone to from the sidebar, the list or through the
/// history alike.
fn entering(ui: &egui::Ui, section: Option<Section>, server: Option<&str>) -> f32 {
    let which = egui::Id::unique("settings-section");
    let shown_now = which.with((section, server));
    let entered = ui.data_mut(|d| {
        let last = d.get_temp::<(egui::Id, u32)>(which);
        let count = match last {
            Some((was, count)) if was == shown_now => count,
            Some((_, count)) => count + 1,
            None => 0,
        };
        d.insert_temp(which, (shown_now, count));
        count
    });
    crate::ui::motion::animate_from(
        ui.ctx(),
        which.with(("enter", entered)),
        0.0,
        1.0,
        crate::ui::motion::Preset::Smooth,
    )
    .clamp(0.0, 1.0)
}

/// Draws the page in `ui` at `at` (a section, or the list of them), showing
/// `seen` as it is now. With `server` (an address) it is that server's page,
/// under Servers.
pub(crate) fn show(
    ui: &mut egui::Ui,
    at: Option<Section>,
    server: Option<&str>,
    seen: &Seen<'_>,
) -> Shown {
    let mut shown = Shown::default();
    let page = ui.max_rect();
    let mut changed = seen.prefs;
    let narrow = narrow(page.width());
    // What is typed in the search field, kept from frame to frame.
    let search_id = egui::Id::unique("settings-search");
    let mut query: String = ui.data(|d| d.get_temp(search_id)).unwrap_or_default();

    // Wide: the sidebar down the left, the section beside it (the list has
    // no place there: the sidebar is the list). Narrow: the whole page.
    let (content, section) = if narrow {
        (page, at)
    } else {
        let current = at.unwrap_or(seen.last);
        let side = Rect::from_min_max(
            page.min,
            egui::pos2(
                page.left() + tokens::SIDEBAR,
                page.bottom() - crate::ui::tokens::tab_bar::MARGIN,
            ),
        );
        let place = navigation::Place {
            rect: side,
            deeper: server.is_some(),
            plain: seen.beside_sidebar,
        };
        if let Some(chosen) = navigation::sidebar(ui, &place, current, seen, &mut query) {
            shown.section = Some(chosen);
            // A section chosen from the sidebar leaves the search.
            query.clear();
        }
        let content = Rect::from_min_max(
            egui::pos2(side.right() + tokens::SIDEBAR_GAP, page.top()),
            page.max,
        );
        (content, Some(current))
    };
    // One column, centred in what is left.
    let width = tokens::WIDTH.min(content.width()).max(1.0);
    let left = content.center().x - width * 0.5;

    let entering = entering(ui, section, server);
    let mut ui = ui.new_child(UiBuilder::new().id_salt("settings-page").max_rect(content));
    layout::scroll_bar(&mut ui);
    egui::ScrollArea::vertical()
        .id_salt(("settings-scroll", section, server))
        .auto_shrink([false, false])
        .show(&mut ui, |ui| {
            // The scroll area spans the content (so it scrolls from
            // anywhere beside the sidebar); the section sits in the column.
            ui.horizontal(|ui| {
                ui.add_space(left - content.left());
                ui.vertical(|ui| {
                    ui.set_width(width);
                    ui.set_opacity(entering);
                    ui.add_space(tokens::ENTER_RISE * (1.0 - entering));
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let Some(section) = section else {
                        navigation::list(ui, seen, &mut shown, &mut query);
                        ui.add_space(tokens::BOTTOM);
                        return;
                    };
                    // Wide, the sidebar's field: what it finds takes the
                    // page's place until one is chosen or it is cleared.
                    if !narrow && !query.trim().is_empty() {
                        navigation::title(ui, "Search");
                        if search::results(ui, &query, &seen.server.address, &mut shown) {
                            query.clear();
                        }
                        ui.add_space(tokens::BOTTOM);
                        return;
                    }
                    // A server's page has its own way back, to Servers.
                    if let (Section::Servers, Some(address)) = (section, server) {
                        servers::page(ui, address, seen, &mut shown);
                        ui.add_space(tokens::BOTTOM);
                        return;
                    }
                    if narrow {
                        navigation::back_to_list(ui, &mut shown);
                    }
                    // The profile opens on the person, not a title.
                    if section != Section::Profile {
                        navigation::title(ui, section.name());
                    }
                    // Each section under an id of its own: a control's id
                    // comes from its place, so a page opened where another
                    // was would take over that page's animations, and its
                    // pills and switches would slide in from that page's
                    // choices.
                    ui.push_id(section, |ui| {
                        section_page(ui, section, seen, &mut changed, &mut shown);
                    });
                    ui.add_space(tokens::BOTTOM);
                });
            });
        });
    ui.data_mut(|d| d.insert_temp(search_id, query));
    if changed != seen.prefs {
        shown.prefs = Some(changed);
    }
    shown
}

/// A section's own rows, under its title.
fn section_page(
    ui: &mut egui::Ui,
    section: Section,
    seen: &Seen<'_>,
    changed: &mut Prefs,
    shown: &mut Shown,
) {
    match section {
        Section::Playback => playback::show(ui, changed),
        Section::Audio => audio::show(ui, changed),
        Section::Subtitles => subtitles::show(ui, changed),
        Section::Profile => profile::show(ui, seen, shown),
        Section::Browsing => sections::browsing(ui, changed, seen, shown),
        Section::Ratings => ratings::show(ui, changed, seen, shown),
        Section::Appearance => sections::appearance(ui, changed),
        Section::Discord => sections::discord(ui, &mut changed.discord, seen, shown),
        Section::Shortcuts => shortcuts::show(ui, &mut changed.keys),
        Section::Servers => servers::list(ui, seen, shown),
        Section::Enhanced => enhanced::show(ui, seen, shown),
        Section::Storage => storage::show(ui, seen.storage, shown),
        Section::Updates => updates::show(ui, changed, seen.update, shown),
        Section::About => sections::about(ui, seen.prefs, shown),
        Section::License => sections::license(ui),
    }
}

/// A group of settings on a flat fill, with an optional heading over
/// it. Its height is last frame's height of what is in it (a group is laid
/// out only once its fill is down); the first frame it guesses, and draws
/// again.
fn group(ui: &mut egui::Ui, heading: Option<&str>, add: impl FnOnce(&mut egui::Ui)) {
    group_on(ui, heading, None, add);
}

/// [`group`], its heading followed by a badge, `badge`, when there is one:
/// how a group kept per server says which server ([`scoped`]).
fn group_on(
    ui: &mut egui::Ui,
    heading: Option<&str>,
    badge: Option<&str>,
    add: impl FnOnce(&mut egui::Ui),
) {
    ui.add_space(tokens::GROUP_GAP);
    if let Some(heading) = heading {
        let font = text::section();
        let (rect, response) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), text::line_height(font.size)),
            Sense::hover(),
        );
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, heading));
        let drawn = label::draw(
            ui.painter(),
            egui::pos2(rect.left() + list::PAD_X, rect.center().y),
            Align2::LEFT_CENTER,
            heading,
            font,
            color::secondary(),
        );
        if let Some(badge) = badge {
            scoped::badge(ui, egui::pos2(drawn.right(), rect.center().y), badge);
        }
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
    // A search for its heading lights the whole group.
    if let Some(heading) = heading {
        crate::ui::components::list_row::flashed(ui, heading, rect, radius::PANEL);
    }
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

/// A row of the settings: its icon on a tile, as every row here has.
fn row(name: &str) -> ListRow<'_> {
    ListRow::new(name).tile(true)
}

/// A hairline between two rows of a group, inset past their icons.
fn separator(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    let inset = list::tiled_inset();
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
    let inset = list::tiled_inset();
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
