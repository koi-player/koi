//! How Settings gets from section to section, as Apple's Settings does: a
//! sidebar of the sections when the window is wide (macOS System
//! Settings), a list that leads into each when it is narrow (iPad Settings
//! in a narrow window). Both list the sections in the same small groups.

use eframe::egui::{self, Align2, Rect, Sense, TextureId, Vec2};

use super::{ALL_SETTINGS, NAV, Section, Seen, Shown, group, separator};
use crate::ui::components::{Button, SearchField, Sidebar, SidebarEntry};
use crate::ui::label;
use crate::ui::tokens::{Size, color, list, settings as tokens, text};
use crate::widgets::icon::lucide;

/// The sections in their groups, in [`Section::ALL`]'s order. The profile
/// first, its own row with the person's picture, where System Settings
/// puts the signed-in account; Servers on its own under it; then what you
/// watch and how, how Koi looks and shows itself, and Koi itself.
const GROUPS: [(Option<&str>, &[Section]); 5] = [
    (None, &[Section::Profile]),
    (None, &[Section::Servers]),
    (
        Some("Watching"),
        &[
            Section::Playback,
            Section::Audio,
            Section::Subtitles,
            Section::Browsing,
            Section::Ratings,
        ],
    ),
    (
        Some("Customization"),
        &[Section::Appearance, Section::Discord, Section::Shortcuts],
    ),
    (
        Some("Koi"),
        &[
            Section::Enhanced,
            Section::Storage,
            Section::Updates,
            Section::About,
            Section::License,
        ],
    ),
];

/// Where the sidebar is drawn, and how.
pub(super) struct Place {
    pub(super) rect: Rect,
    /// A server's page under Servers is open: pressing Servers goes back
    /// to its list.
    pub(super) deeper: bool,
    /// Beside the app's own sidebar: a split view's plain middle column
    /// rather than a second pane of glass.
    pub(super) plain: bool,
}

/// The sidebar of the sections at `place`, `current` chosen. Returns the
/// section chosen on this frame.
pub(super) fn sidebar(
    ui: &mut egui::Ui,
    place: &Place,
    current: Section,
    seen: &Seen<'_>,
    query: &mut String,
) -> Option<Section> {
    let me = me(seen);
    let entries: Vec<SidebarEntry<'_>> = GROUPS
        .iter()
        .flat_map(|(heading, sections)| {
            heading
                .map(SidebarEntry::Header)
                .into_iter()
                .chain(sections.iter().map(|section| match section {
                    Section::Profile => SidebarEntry::Person {
                        name: me.0,
                        detail: me.1,
                        picture: me.2,
                    },
                    _ => SidebarEntry::Item {
                        icon: section.icon(),
                        label: section.name(),
                    },
                }))
        })
        .collect();
    // The sidebar counts places only, headings skipped: Section::ALL's order.
    let mut at = current.index();
    Sidebar::new(&mut at, &entries, NAV)
        .tiles(true)
        .again(place.deeper)
        .plain(place.plain)
        .search(query, super::search::HINT)
        .show(ui, place.rect)
        .then(|| Section::ALL.get(at).copied())
        .flatten()
}

/// Who is signed in, for the profile's row: their name, a line under it,
/// their picture.
pub(super) fn me<'a>(seen: &'a Seen<'_>) -> (&'a str, &'a str, Option<(TextureId, Vec2)>) {
    let (name, picture) = seen
        .accounts
        .iter()
        .find(|a| a.current)
        .map_or((seen.server.user.as_str(), None), |account| {
            (account.user.as_str(), account.picture)
        });
    // Not signed in yet, or no name known: the row is still the profile's.
    let name = if name.is_empty() {
        Section::Profile.name()
    } else {
        name
    };
    (name, PROFILE_LINE, picture)
}

/// The line under the person's name, as System Settings' "Apple Account".
const PROFILE_LINE: &str = "Profile and password";

/// The list of the sections, under the page's title and a search field: a
/// narrow window's Settings. With something typed, what it finds instead.
pub(super) fn list(ui: &mut egui::Ui, seen: &Seen<'_>, shown: &mut Shown, query: &mut String) {
    title(ui, "Settings");
    ui.add_space(tokens::GROUP_GAP);
    let _ = ui.add(
        SearchField::new(query, super::search::HINT)
            .size(Size::Small)
            .width(ui.available_width()),
    );
    if !query.trim().is_empty() {
        if super::search::results(ui, query, &seen.server.address, shown) {
            query.clear();
        }
        return;
    }
    for (heading, sections) in GROUPS {
        group(ui, heading, |ui| {
            for (index, section) in sections.iter().enumerate() {
                if index > 0 {
                    separator(ui);
                }
                let row = if *section == Section::Profile {
                    let (name, line, picture) = me(seen);
                    super::row(name).subtitle(line).avatar(name, picture)
                } else {
                    super::row(section.name()).icon(section.icon())
                }
                .chevron(true);
                if ui.add(row).clicked() {
                    shown.section = Some(*section);
                }
            }
        });
    }
}

/// A narrow window's way from a section back to the list, over its title —
/// where iPad Settings puts its "‹ Settings". (The bar's Back goes there
/// too, when the list came before.)
pub(super) fn back_to_list(ui: &mut egui::Ui, shown: &mut Shown) {
    if ui
        .add(Button::plain(ALL_SETTINGS).icon(lucide::CHEVRON_LEFT))
        .clicked()
    {
        shown.list = true;
    }
    ui.add_space(tokens::BACK_GAP);
}

/// The page's large title: the section's name, or "Settings" over the list.
/// It scrolls with the page, as a large title does.
pub(super) fn title(ui: &mut egui::Ui, words: &str) {
    let font = text::title();
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), text::line_height(font.size)),
        Sense::hover(),
    );
    label::draw(
        ui.painter(),
        egui::pos2(rect.left() + list::PAD_X, rect.center().y),
        Align2::LEFT_CENTER,
        words,
        font,
        color::primary(),
    );
}

#[cfg(test)]
mod tests {
    use super::{GROUPS, Section};

    /// The sidebar finds a section by its place among the rows, so the
    /// groups must list every section once, in `Section::ALL`'s order.
    #[test]
    fn the_groups_list_every_section_in_order() {
        let listed: Vec<Section> = GROUPS
            .iter()
            .flat_map(|(_, sections)| sections.iter().copied())
            .collect();
        assert_eq!(listed, Section::ALL);
    }
}
