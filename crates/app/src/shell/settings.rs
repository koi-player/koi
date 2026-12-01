//! The settings page (features/0023): one centred column, the sections'
//! tabs at its top — General, Playback, Subtitles, Appearance, Discord,
//! Updates, About — and under them the chosen section, its settings in
//! groups on a quiet flat fill (grouped lists, as Apple's settings
//! have). The shell draws it (and its way back, in the bar); a change goes
//! to the app to keep in the config and to apply at once.
//!
//! What sits in a group is plain, so the page stays calm: toggles, option
//! cards, plain segmented controls and selects. The rows are functions of
//! their own, `pub(crate)`, because the welcome tour's setup
//! (`crate::welcome`) draws the very same ones: a choice made there is the
//! setting here.

mod preview;
mod reorder;
mod rows;
mod sections;

use eframe::egui::{self, Align2, Rect, Sense, UiBuilder, Vec2};

use crate::config::Prefs;
use crate::ui::components::Segmented;
use crate::ui::label;
use crate::ui::layout;
use crate::ui::tokens::{color, list, radius, settings as tokens, text};
use crate::widgets::icon::lucide;

pub(crate) use rows::{cards, discord_row, glass_row, skip_row, toggle};

/// The settings' names — what the tests and a screen reader find them by.
pub(crate) const NAV: &str = "Settings sections";
pub(crate) const SEARCH_BUTTON: &str = "Search button opens";
pub(crate) const ITEM_VIEW: &str = "When you open something";
pub(crate) const GLASS: &str = "Glass";
pub(crate) const MOTION: &str = "Motion";
pub(crate) const POSTER_SIZE: &str = "Poster size";
pub(crate) const CLEAR: &str = "Clear";
pub(crate) const NAV_LIBRARIES: &str = "Libraries in the top bar";
pub(crate) const SKIP: &str = "Intros and credits";
pub(crate) const AUTOPLAY: &str = "Autoplay next episode";
pub(crate) const CREDITS_VIEW: &str = "What's next during credits";
pub(crate) const ENDS_AT: &str = "Show when it ends";
pub(crate) const RATING: &str = "Show ratings";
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
pub(crate) const TOUR: &str = "Welcome tour";
pub(crate) const LOGS: &str = "Log files";
pub(crate) const SETUP: &str = "Setup";

/// The sections, in the sidebar's order: a glyph and a name.
pub(crate) const SECTIONS: [(char, &str); 8] = [
    (lucide::SLIDERS_HORIZONTAL, "General"),
    (lucide::PLAY, "Playback"),
    (lucide::PALETTE, "Appearance"),
    (lucide::GAMEPAD_2, "Discord"),
    (lucide::DOWNLOAD, "Updates"),
    (lucide::SERVER, "Jellyfin"),
    (lucide::HARD_DRIVE, "Storage"),
    (lucide::INFO, "About"),
];

/// What the page gives back.
#[derive(Debug, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "separate requests of one frame"
)]
pub(crate) struct Shown {
    /// The settings, when one changed on this frame.
    pub(crate) prefs: Option<Prefs>,
    /// The libraries left out of the navigation, when that changed.
    pub(crate) hidden: Option<Vec<String>>,
    /// The libraries' order in the top bar, when it changed.
    pub(crate) order: Option<Vec<String>>,
    /// Something asked of the stored files (Settings → Storage).
    pub(crate) storage: Option<crate::storage::Ask>,
    /// The welcome tour was asked for again.
    pub(crate) tour: bool,
    /// The setup was asked for again.
    pub(crate) setup: bool,
    /// Look for an update now.
    pub(crate) check_updates: bool,
    /// Open the folder Koi writes its log to.
    pub(crate) open_logs: bool,
}

/// Draws the page in `ui`, showing `prefs` as they are now.
pub(crate) fn show(
    ui: &mut egui::Ui,
    prefs: Prefs,
    status: crate::update::Status,
    enhanced: &crate::enhanced::Enhanced,
    libraries: &[crate::shell::nav::Library],
    hidden: &[String],
    storage: &crate::storage::Usage,
) -> Shown {
    let mut shown = Shown::default();
    let page = ui.max_rect();
    let mut changed = prefs;

    // Which section is showing: kept by egui, from one frame to the next.
    let which = egui::Id::unique("settings-section");
    let mut section = ui.data(|d| d.get_temp::<usize>(which)).unwrap_or(0);

    // One centred column: the sections' tabs at its top, then the section.
    let width = tokens::WIDTH.min(page.width()).max(1.0);
    let column = Rect::from_min_size(
        egui::pos2(page.center().x - width * 0.5, page.top()),
        Vec2::new(width, page.height()),
    );
    let names: Vec<&str> = SECTIONS.iter().map(|(_, name)| *name).collect();
    let glyphs: Vec<char> = SECTIONS.iter().map(|(glyph, _)| *glyph).collect();
    let tabs_height = crate::ui::tokens::segmented::STACK_HEIGHT;
    let tabs = Rect::from_min_size(column.min, Vec2::new(width, tabs_height));
    let mut tabs_ui = ui.new_child(
        UiBuilder::new()
            .id_salt("settings-tabs")
            .max_rect(tabs)
            .layout(egui::Layout::top_down(egui::Align::Center)),
    );
    if tabs_ui
        .add(Segmented::new(&mut section, &names, NAV).icons(&glyphs))
        .changed()
    {
        ui.data_mut(|d| {
            d.insert_temp(which, section);
            *d.get_temp_mut_or_default::<u32>(which.with("entered")) += 1;
        });
    }
    // Each section rises and fades in as it is shown.
    let entered = ui.data(|d| d.get_temp::<u32>(which.with("entered")).unwrap_or(0));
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
                        0 => sections::general(ui, &mut changed),
                        1 => sections::playback(ui, &mut changed),
                        2 => sections::appearance(ui, &mut changed),
                        3 => sections::discord(ui, &mut changed.discord),
                        4 => sections::updates(ui, &mut changed, status, &mut shown),
                        5 => sections::server(ui, libraries, hidden, enhanced, &mut shown),
                        6 => sections::storage(ui, storage, &mut shown),
                        _ => sections::about(ui, prefs, &mut shown),
                    }
                    ui.add_space(tokens::BOTTOM);
                });
            });
        });
    if changed != prefs {
        shown.prefs = Some(changed);
    }
    shown
}

/// Shows the settings at `section` (of [`SECTIONS`]) next time — for the
/// tests.
#[cfg(test)]
pub(crate) fn go_to(ctx: &egui::Context, section: usize) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("settings-section"), section));
}

/// A group of settings on a flat fill, with an optional heading over
/// it. Its height is last frame's height of what is in it (a group is laid
/// out only once its glass is down); the first frame it guesses, and draws
/// again.
fn group(ui: &mut egui::Ui, heading: Option<&str>, add: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(tokens::GROUP_GAP);
    if let Some(heading) = heading {
        let font = text::caption();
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
            color::TEXT_SECONDARY,
        );
        ui.add_space(tokens::HEADING_GAP);
    }
    let id = ui.next_auto_id().with("settings-group");
    let guess = list::ROW_TALL + 2.0 * tokens::GROUP_PAD;
    let height = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(guess);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    // A quiet flat fill, not glass (glass under every
    // group was too much).
    ui.painter().rect_filled(
        rect,
        radius::PANEL,
        egui::Color32::from_white_alpha(tokens::GROUP_FILL),
    );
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
        egui::Stroke::new(1.0, color::SEPARATOR),
    );
}
