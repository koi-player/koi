//! The settings page (features/0023): a sidebar of sections on the left —
//! General, Playback, Subtitles, Appearance, Discord, Updates, About — and
//! the chosen section on the right, its settings in groups on a quiet flat
//! fill (grouped lists, as Apple's settings have). The shell draws it (and
//! its way back, in the bar); a change goes to the app to keep in the
//! config and to apply at once.
//!
//! What sits in a group is plain, so the page stays calm: toggles, option
//! cards, plain segmented controls and selects. The rows are functions of
//! their own, `pub(crate)`, because the welcome tour's setup
//! (`crate::welcome`) draws the very same ones: a choice made there is the
//! setting here.

mod preview;
mod rows;
mod sections;

use eframe::egui::{self, Align2, Rect, Sense, UiBuilder, Vec2};

use crate::config::Prefs;
use crate::ui::components::{Sidebar, SidebarEntry};
use crate::ui::label;
use crate::ui::layout;
use crate::ui::tokens::{Size, color, list, radius, settings as tokens, sidebar, text};
use crate::widgets::icon::lucide;

pub(crate) use rows::{cards, discord_row, glass_row, skip_row, toggle};

/// The settings' names — what the tests and a screen reader find them by.
pub(crate) const NAV: &str = "Settings sections";
pub(crate) const SEARCH_BUTTON: &str = "The search button opens";
pub(crate) const ITEM_VIEW: &str = "Opening an item shows";
pub(crate) const GLASS: &str = "Glass";
pub(crate) const FOLLOW_SYSTEM: &str = "Follow Windows";
pub(crate) const MOTION: &str = "Motion";
pub(crate) const SKIP: &str = "Intros and credits";
pub(crate) const AUTOPLAY: &str = "Play the next episode";
pub(crate) const SUBTITLES: &str = "Subtitles";
pub(crate) const LANGUAGE: &str = "Language";
pub(crate) const SIZE: &str = "Size";
pub(crate) const DISCORD: &str = "Rich Presence";
pub(crate) const POSTERS: &str = "Show the poster";
pub(crate) const INVITES: &str = "Invites to watch together";
pub(crate) const PAUSED: &str = "Show while paused";
pub(crate) const FILMS: &str = "Films";
pub(crate) const SHOWS: &str = "Shows";
pub(crate) const MUSIC: &str = "Music";
pub(crate) const CHECK: &str = "Check now";
pub(crate) const TOUR: &str = "Show the welcome tour";
pub(crate) const LOGS: &str = "Open the log folder";

/// The sections, in the sidebar's order: a glyph and a name.
pub(crate) const SECTIONS: [(char, &str); 7] = [
    (lucide::SLIDERS_HORIZONTAL, "General"),
    (lucide::PLAY, "Playback"),
    (lucide::CAPTIONS, "Subtitles"),
    (lucide::PALETTE, "Appearance"),
    (lucide::GAMEPAD_2, "Discord"),
    (lucide::DOWNLOAD, "Updates"),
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
    /// The welcome tour was asked for again.
    pub(crate) tour: bool,
    /// Look for an update now.
    pub(crate) check_updates: bool,
    /// Open the folder Koi writes its log to.
    pub(crate) open_logs: bool,
}

/// Draws the page in `ui`, showing `prefs` as they are now.
pub(crate) fn show(ui: &mut egui::Ui, prefs: Prefs) -> Shown {
    let mut shown = Shown::default();
    let page = ui.max_rect();
    let mut changed = prefs;

    // Which section is showing: kept by egui, from one frame to the next.
    let which = egui::Id::unique("settings-section");
    let mut section = ui.data(|d| d.get_temp::<usize>(which)).unwrap_or(0);

    // The sidebar of sections, on the left.
    let entries: Vec<SidebarEntry<'_>> = SECTIONS
        .iter()
        .map(|&(icon, label)| SidebarEntry::Item { icon, label })
        .collect();
    #[allow(clippy::cast_precision_loss, reason = "seven sections")]
    let rows = SECTIONS.len() as f32;
    let nav_height = (sidebar::ROW + sidebar::GAP) * rows + 2.0 * sidebar::PAD;
    let nav = Rect::from_min_size(
        page.min,
        Vec2::new(tokens::NAV, nav_height.min(page.height())),
    );
    if Sidebar::new(&mut section, &entries, NAV).show(ui, nav) {
        ui.data_mut(|d| d.insert_temp(which, section));
    }

    // The section, beside it, in a column that scrolls.
    let left = nav.right() + tokens::NAV_GAP;
    let width = tokens::WIDTH.min(page.right() - left).max(1.0);
    let area = Rect::from_min_max(egui::pos2(left, page.top()), page.max);
    let mut ui = ui.new_child(UiBuilder::new().id_salt("settings-page").max_rect(area));
    layout::scroll_bar(&mut ui);
    egui::ScrollArea::vertical()
        .id_salt(("settings-scroll", section))
        .auto_shrink([false, false])
        .show(&mut ui, |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 0.0;
            let name = SECTIONS.get(section).map_or("", |(_, name)| *name);
            title(ui, name);
            match section {
                0 => sections::general(ui, &mut changed),
                1 => sections::playback(ui, &mut changed),
                2 => sections::subtitles(ui, &mut changed),
                3 => sections::appearance(ui, &mut changed),
                4 => sections::discord(ui, &mut changed.discord),
                5 => sections::updates(ui, &mut changed, &mut shown),
                _ => sections::about(ui, prefs, &mut shown),
            }
            ui.add_space(tokens::BOTTOM);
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

/// The section's name, large, at the top of its column.
fn title(ui: &mut egui::Ui, name: &str) {
    let side = Size::Large.height();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), side), Sense::hover());
    label::draw(
        ui.painter(),
        rect.left_center(),
        Align2::LEFT_CENTER,
        name,
        text::title(),
        color::TEXT,
    );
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
    // A quiet flat fill, not glass (owner, 2026-11-29: glass under every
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
