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
    self, Align, Align2, CursorIcon, Layout, Rect, Role, TextureId, UiBuilder, Vec2, WidgetInfo,
};

use crate::ui::label;
use crate::ui::material::{self, Body, Glass, Liquid};
use crate::ui::state::{self, Interaction};
use crate::ui::tokens::{Size, color, radius, sidebar, text};
use crate::widgets::icon;

use super::SearchField;

/// One line of a sidebar: a heading over a group, or a place to go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SidebarEntry<'a> {
    /// A quiet heading over the rows that follow it.
    Header(&'a str),
    /// A place: an icon and its name.
    Item { icon: char, label: &'a str },
    /// A person, as the place for their own profile: their picture (or
    /// first letter), their name and a line under it, on a taller row at
    /// the top, as System Settings puts the signed-in account.
    Person {
        name: &'a str,
        detail: &'a str,
        picture: Option<(TextureId, Vec2)>,
    },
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
pub struct Sidebar<'a> {
    selected: &'a mut usize,
    entries: &'a [SidebarEntry<'a>],
    label: &'a str,
    tiles: bool,
    again: bool,
    plain: bool,
    search: Option<(&'a mut String, &'a str)>,
}

impl<'a> Sidebar<'a> {
    pub fn new(selected: &'a mut usize, entries: &'a [SidebarEntry<'a>], label: &'a str) -> Self {
        Self {
            selected,
            entries,
            label,
            tiles: false,
            again: false,
            plain: false,
            search: None,
        }
    }

    /// A search field over the rows, as System Settings has: what is
    /// typed goes into `query`; what it finds is the caller's to show.
    /// `hint` is shown while it is empty and names it.
    pub fn search(mut self, query: &'a mut String, hint: &'a str) -> Self {
        self.search = Some((query, hint));
        self
    }

    /// No glass of its own: the rows only, as the middle column of a split
    /// view, beside a sidebar that is glass already. Two panes of glass
    /// side by side read as two sidebars.
    pub fn plain(mut self, plain: bool) -> Self {
        self.plain = plain;
        self
    }

    /// The current place pressed again counts too: for a place with pages
    /// of its own under it, where pressing it goes back to its top, as a
    /// tab bar's current tab does.
    pub fn again(mut self, again: bool) -> Self {
        self.again = again;
        self
    }

    /// Each place's icon in white on a tile, as System Settings' sidebar
    /// has (the settings' sections; not the app's own places).
    pub fn tiles(mut self, tiles: bool) -> Self {
        self.tiles = tiles;
        self
    }

    /// Draws the sidebar over `rect`. Returns whether the current place
    /// changed on this frame (or, with [`Self::again`], was pressed).
    pub fn show(self, ui: &mut egui::Ui, rect: Rect) -> bool {
        let id = ui.scope_id().with(("sidebar", self.label));
        let inner = if self.plain {
            // A split view's column: a hairline at its trailing edge
            // parts it from the detail, as in a Mac's split view.
            ui.painter().vline(
                rect.right(),
                rect.y_range(),
                egui::Stroke::new(1.0, color::separator()),
            );
            rect.shrink2(Vec2::new(0.0, sidebar::PAD))
                .with_max_x(rect.right() - sidebar::PAD)
        } else {
            let _ = Liquid::new(Glass::Regular)
                .radius(radius::PANEL)
                .shadow(sidebar::SHADOW)
                .paint(ui, id, rect, &Interaction::rest());
            rect.shrink(sidebar::PAD)
        };

        let mut changed = false;
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::top_down(Align::Min)),
        );
        child.spacing_mut().item_spacing.y = sidebar::GAP;
        // The field stays put while the rows scroll under it.
        if let Some((query, hint)) = self.search {
            let _ = child.add(
                SearchField::new(query, hint)
                    .size(Size::Small)
                    .width(child.available_width()),
            );
            child.add_space(sidebar::SEARCH_GAP);
        }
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
                            if row(ui, icon, label, current, self.tiles) && (!current || self.again)
                            {
                                *self.selected = place;
                                changed = true;
                            }
                            place += 1;
                        }
                        SidebarEntry::Person {
                            name,
                            detail,
                            picture,
                        } => {
                            let current = place == *self.selected;
                            if person(ui, name, detail, picture, current)
                                && (!current || self.again)
                            {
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
    let font = text::section();
    let height = sidebar::HEADER.max(text::line_height(font.size));
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), height),
        egui::Sense::hover(),
    );
    label::draw(
        ui.painter(),
        egui::pos2(rect.left() + sidebar::PAD_X, rect.center().y),
        Align2::LEFT_CENTER,
        words,
        font,
        color::secondary(),
    );
}

/// One place, its icon on a tile if `tiled`. Returns whether it was
/// pressed.
pub(super) fn row(ui: &mut egui::Ui, glyph: char, words: &str, current: bool, tiled: bool) -> bool {
    let size = Vec2::new(
        ui.available_width(),
        text::grow(sidebar::ROW, sidebar::TEXT),
    );
    let (rect, response) = state::pressable(ui, size);
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(Role::Button, enabled, current, words));
    let ix = Interaction::track_pressable(ui, response.id, rect, &response);
    // A place pointed out (a section found by a search) lights up.
    super::list_row::flashed(ui, words, rect, sidebar::ROW_RADIUS);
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
            color::wash(material::to_u8(lift * opacity)),
        );
        material::focus_ring(
            painter,
            Body {
                rect,
                radius: sidebar::ROW_RADIUS,
            },
            ix.focus,
        );
        // Icons in the accent, as Apple's sidebars draw them by default
        // (HIG, Sidebars); the words plain.
        let (icon_ink, ink) = (color::ACCENT, color::primary());
        let glyph_size = text::symbol(if tiled { sidebar::TILE } else { sidebar::ICON });
        let centre = egui::pos2(
            rect.left() + sidebar::PAD_X + glyph_size * 0.5,
            rect.center().y,
        );
        if tiled {
            super::list_row::tile(
                painter,
                centre,
                super::list_row::Tile {
                    side: glyph_size,
                    radius: sidebar::TILE_RADIUS,
                    symbol: text::symbol(sidebar::TILE_ICON),
                },
                glyph,
                opacity,
            );
        } else {
            label::draw(
                painter,
                centre,
                Align2::CENTER_CENTER,
                &glyph.to_string(),
                icon::font(glyph_size),
                icon_ink.gamma_multiply(opacity),
            );
        }
        label::draw(
            painter,
            egui::pos2(
                rect.left() + sidebar::PAD_X + glyph_size + sidebar::ICON_GAP,
                rect.center().y,
            ),
            Align2::LEFT_CENTER,
            words,
            // One weight for every row: the highlight alone marks the
            // current one. A semibold current row, beside the bold page
            // titles and headings, made the sidebar look restless.
            text::control(sidebar::TEXT),
            ink.gamma_multiply(opacity),
        );
    }
    let pressed = response.clicked();
    let _ = state::cursor(ui, response, CursorIcon::PointingHand);
    pressed
}

/// The person's row: their picture, name and a line under it, taller than
/// a place's. Returns whether it was pressed.
fn person(
    ui: &mut egui::Ui,
    name: &str,
    detail: &str,
    picture: Option<(TextureId, Vec2)>,
    current: bool,
) -> bool {
    let size = Vec2::new(
        ui.available_width(),
        text::grow(sidebar::PERSON_ROW, sidebar::TEXT),
    );
    let (rect, response) = state::pressable(ui, size);
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(Role::Button, enabled, current, name));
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
            color::wash(material::to_u8(lift * opacity)),
        );
        material::focus_ring(
            painter,
            Body {
                rect,
                radius: sidebar::ROW_RADIUS,
            },
            ix.focus,
        );
        let diameter = sidebar::PERSON_PICTURE;
        let disc = Rect::from_min_size(
            egui::pos2(
                rect.left() + sidebar::PAD_X * 0.6,
                rect.center().y - diameter * 0.5,
            ),
            Vec2::splat(diameter),
        );
        super::avatar_button::face(painter, disc, name, picture, opacity);
        let start = disc.right() + sidebar::ICON_GAP;
        let width = (rect.right() - sidebar::PAD_X - start).max(0.0);
        let (title, caption) = (text::control(sidebar::TEXT + 1.0), text::caption());
        let first = text::line_height(title.size);
        let second = text::line_height(caption.size);
        let top = rect.center().y - f32::midpoint(first, second);
        let name = label::fit(ui, name, &title, width);
        label::draw(
            painter,
            egui::pos2(start, top + first * 0.5),
            Align2::LEFT_CENTER,
            &name,
            title,
            color::primary().gamma_multiply(opacity),
        );
        let detail = label::fit(ui, detail, &caption, width);
        label::draw(
            painter,
            egui::pos2(start, top + first + second * 0.5),
            Align2::LEFT_CENTER,
            &detail,
            caption,
            color::secondary().gamma_multiply(opacity),
        );
    }
    let pressed = response.clicked();
    let _ = state::cursor(ui, response, CursorIcon::PointingHand);
    pressed
}
