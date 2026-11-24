//! Sidebar: the app's top-level places down the side of the window — a
//! panel of glass with headed groups of rows, one of which is current.
//!
//! Apple's guidance: a sidebar for many places, at most two levels deep; a
//! tab bar or a segmented control when there are only a few. It floats over
//! the content beside it, which is why it is glass.
//!
//! Each row is pressed with the pointer or, with keyboard focus, with Space
//! or Enter; Tab and the arrow keys move between rows.

use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, Layout, Rect, Role, UiBuilder, Vec2, WidgetInfo,
};

use crate::ui::label;
use crate::ui::material::{self, Body, Glass, Liquid};
use crate::ui::state::{self, Interaction};
use crate::ui::tokens::{color, radius, sidebar, text};
use crate::widgets::icon;

/// One line of a sidebar: a heading over a group, or a place to go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SidebarEntry<'a> {
    /// A quiet heading over the rows that follow it.
    Header(&'a str),
    /// A place: an icon and its name.
    Item { icon: char, label: &'a str },
}

/// A sidebar over `entries`, with `selected` the current place — counted
/// among the places only, headings skipped.
///
/// ```ignore
/// Sidebar::new(&mut place, &ENTRIES, "Library").show(ui, rect);
/// ```
///
/// The label names the sidebar for accessibility and tests; it is not drawn.
#[must_use = "a Sidebar does nothing until it is shown"]
pub(crate) struct Sidebar<'a> {
    selected: &'a mut usize,
    entries: &'a [SidebarEntry<'a>],
    label: &'a str,
}

impl<'a> Sidebar<'a> {
    pub(crate) fn new(
        selected: &'a mut usize,
        entries: &'a [SidebarEntry<'a>],
        label: &'a str,
    ) -> Self {
        Self {
            selected,
            entries,
            label,
        }
    }

    /// Draws the sidebar over `rect`. Returns whether the current place
    /// changed on this frame.
    pub(crate) fn show(self, ui: &mut egui::Ui, rect: Rect) -> bool {
        let id = ui.scope_id().with(("sidebar", self.label));
        let _ = Liquid::new(Glass::Panel)
            .radius(radius::PANEL)
            .shadow(sidebar::SHADOW)
            .paint(ui, id, rect, &Interaction::rest());

        let mut changed = false;
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(rect.shrink(sidebar::PAD))
                .layout(Layout::top_down(Align::Min)),
        );
        child.spacing_mut().item_spacing.y = sidebar::GAP;
        egui::ScrollArea::vertical()
            .id_salt(id)
            .auto_shrink([false, false])
            .show(&mut child, |ui| {
                let mut place = 0_usize;
                for entry in self.entries {
                    match *entry {
                        SidebarEntry::Header(words) => header(ui, words, place > 0),
                        SidebarEntry::Item { icon, label } => {
                            let current = place == *self.selected;
                            if row(ui, icon, label, current) && !current {
                                *self.selected = place;
                                changed = true;
                            }
                            place += 1;
                        }
                    }
                }
            });
        changed
    }
}

/// A heading over a group of rows; `spaced` adds room above it.
pub(super) fn header(ui: &mut egui::Ui, words: &str, spaced: bool) {
    if spaced {
        ui.add_space(sidebar::GROUP_GAP);
    }
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), sidebar::HEADER),
        egui::Sense::hover(),
    );
    label::draw(
        ui.painter(),
        egui::pos2(rect.left() + sidebar::PAD_X, rect.center().y),
        Align2::LEFT_CENTER,
        words,
        text::caption(),
        color::TEXT_TERTIARY,
    );
}

/// One place. Returns whether it was pressed.
pub(super) fn row(ui: &mut egui::Ui, glyph: char, words: &str, current: bool) -> bool {
    let size = Vec2::new(ui.available_width(), sidebar::ROW);
    let (rect, response) = state::pressable(ui, size);
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(Role::Button, enabled, current, words));
    let ix = Interaction::track_pressable(ui, response.id, rect, &response);
    if ui.is_rect_visible(rect) {
        let opacity = ix.opacity();
        let lift = if current {
            sidebar::CURRENT
        } else {
            sidebar::HOVER * ix.hover + sidebar::PRESS * ix.press.clamp(0.0, 1.0)
        };
        let painter = ui.painter();
        painter.rect_filled(
            rect,
            sidebar::ROW_RADIUS,
            Color32::from_white_alpha(material::to_u8(lift * opacity)),
        );
        material::focus_ring(
            painter,
            Body {
                rect,
                radius: sidebar::ROW_RADIUS,
            },
            ix.focus,
        );
        let (icon_ink, ink) = if current {
            (color::TEXT, color::TEXT)
        } else {
            (color::TEXT_SECONDARY, color::TEXT)
        };
        label::draw(
            painter,
            egui::pos2(rect.left() + sidebar::PAD_X, rect.center().y),
            Align2::LEFT_CENTER,
            &glyph.to_string(),
            icon::font(sidebar::ICON),
            icon_ink.gamma_multiply(opacity),
        );
        label::draw(
            painter,
            egui::pos2(
                rect.left() + sidebar::PAD_X + sidebar::ICON + sidebar::ICON_GAP,
                rect.center().y,
            ),
            Align2::LEFT_CENTER,
            words,
            text::control(sidebar::TEXT),
            ink.gamma_multiply(opacity),
        );
    }
    let pressed = response.clicked();
    let _ = state::cursor(ui, response, CursorIcon::PointingHand);
    pressed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::testing::{Stage, button, moved};
    use crate::widgets::icon::lucide;
    use eframe::egui::pos2;

    const ENTRIES: [SidebarEntry<'static>; 5] = [
        SidebarEntry::Header("LIBRARY"),
        SidebarEntry::Item {
            icon: lucide::HOUSE,
            label: "Home",
        },
        SidebarEntry::Item {
            icon: lucide::FILM,
            label: "Films",
        },
        SidebarEntry::Header("YOU"),
        SidebarEntry::Item {
            icon: lucide::HEART,
            label: "Favourites",
        },
    ];

    #[test]
    fn pressing_a_place_makes_it_current_and_headings_do_not_count() {
        let mut stage = Stage::new();
        let mut selected = 0_usize;
        let area = Rect::from_min_size(pos2(10.0, 10.0), Vec2::new(220.0, 300.0));
        let mut show = |stage: &mut Stage, events: Vec<egui::Event>| {
            stage.frame(events, |ui| {
                let changed = Sidebar::new(&mut selected, &ENTRIES, "Library").show(ui, area);
                (changed, selected)
            })
        };
        show(&mut stage, vec![]);
        assert_eq!(stage.glass.len(), 1, "one panel of glass, rows are not");
        // The last row — "Favourites" — is the third place, after two
        // headings, two rows and the gap above the second heading.
        let y = area.top()
            + sidebar::PAD
            + 2.0 * (sidebar::HEADER + sidebar::GAP)
            + 2.0 * (sidebar::ROW + sidebar::GAP)
            + sidebar::GROUP_GAP
            + sidebar::GAP
            + sidebar::ROW * 0.5;
        let at = pos2(area.center().x, y);
        show(&mut stage, vec![moved(at)]);
        show(&mut stage, vec![button(at, true)]);
        let (changed, place) = show(&mut stage, vec![button(at, false)]);
        assert_eq!(place, 2, "the third place");
        assert!(changed);
        // Pressing the current place again changes nothing.
        show(&mut stage, vec![button(at, true)]);
        let (changed, place) = show(&mut stage, vec![button(at, false)]);
        assert_eq!(place, 2);
        assert!(!changed);
    }
}
