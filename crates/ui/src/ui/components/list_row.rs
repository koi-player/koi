//! List row: one line of a list or a settings form — an icon, a title with
//! an optional second line under it, and at its end a value, a chevron, or
//! a control of its own.
//!
//! A row that leads somewhere or picks something is pressed as a whole
//! ([`Widget`]); a row that carries a control (a toggle, a select) is not
//! itself pressable — its control is ([`ListRow::show_with`]). Rows are not
//! glass (Apple's lists are not); put a group of them on a
//! [`Surface`](super::Surface) to make a grouped form.

use eframe::egui::{
    self, Align, Align2, CursorIcon, Layout, Rect, Response, Role, Sense, TextureId, UiBuilder,
    Vec2, Widget, WidgetInfo,
};

use crate::ui::label;
use crate::ui::material::{self, Body};
use crate::ui::state::{self, Interaction};
use crate::ui::tokens::{color, list, text};
use crate::widgets::icon::{self, lucide};

/// A row of a list.
/// `ui.add(ListRow::new("Playback").icon(lucide::PLAY).chevron(true))`.
#[must_use = "a ListRow does nothing until it is added to a Ui"]
pub struct ListRow<'a> {
    title: &'a str,
    subtitle: Option<&'a str>,
    icon: Option<char>,
    value: Option<&'a str>,
    chevron: bool,
    selected: bool,
    tile: bool,
    /// A person's picture (or their name's initial) in the icon's place.
    avatar: Option<(&'a str, Option<(TextureId, Vec2)>)>,
    /// A mark drawn in the icon's place: another service's logo.
    mark: Option<Mark>,
    /// A drawing of the caller's in the icon's place, this wide.
    lead: Option<(f32, Lead<'a>)>,
}

/// Draws a mark — a service's logo — into a square, at an opacity.
pub type Mark = fn(&egui::Painter, Rect, f32);

/// Draws into the room it is given, at an opacity.
pub type Lead<'a> = &'a dyn Fn(&egui::Painter, Rect, f32);

impl<'a> ListRow<'a> {
    pub fn new(title: &'a str) -> Self {
        Self {
            title,
            subtitle: None,
            icon: None,
            value: None,
            chevron: false,
            selected: false,
            tile: false,
            avatar: None,
            mark: None,
            lead: None,
        }
    }

    /// `draw` in the icon's place, `width` wide and as high as a tile: a
    /// logo that isn't square. Rows that share a width keep their words
    /// lined up.
    pub fn lead(mut self, width: f32, draw: Lead<'a>) -> Self {
        self.lead = Some((width, draw));
        self
    }

    /// Another service's logo where the icon goes, as big as a tile, drawn
    /// by `mark`: a row about linking that service, which is known by its
    /// logo rather than by a symbol of ours.
    pub fn mark(mut self, mark: Mark) -> Self {
        self.mark = Some(mark);
        self
    }

    /// A person's round picture where the icon goes, as big as a tile, so
    /// the words line up with tiled rows; until it arrives, or when they
    /// have none, the first letter of `name`.
    pub fn avatar(mut self, name: &'a str, picture: Option<(TextureId, Vec2)>) -> Self {
        self.avatar = Some((name, picture));
        self
    }

    /// The icon in white on a rounded tile of [`color::TILE`], as System
    /// Settings draws its rows' icons. Its words then start at
    /// [`list::tiled_inset`].
    pub fn tile(mut self, tile: bool) -> Self {
        self.tile = tile;
        self
    }

    /// A second, quieter line under the title.
    pub fn subtitle(mut self, subtitle: &'a str) -> Self {
        self.subtitle = Some(subtitle);
        self
    }

    /// An icon before the title.
    pub fn icon(mut self, icon: char) -> Self {
        self.icon = Some(icon);
        self
    }

    /// The current value, shown quietly at the row's end.
    pub fn value(mut self, value: &'a str) -> Self {
        self.value = Some(value);
        self
    }

    /// A chevron at the row's end: pressing the row leads somewhere.
    pub fn chevron(mut self, chevron: bool) -> Self {
        self.chevron = chevron;
        self
    }

    /// Shown as the current one of a list of rows.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Its height, grown with the text size by as much as its lines grew.
    fn height(&self) -> f32 {
        let one = text::grow(list::ROW, text::size::BODY);
        if self.subtitle.is_some() {
            text::grow(one + (list::ROW_TALL - list::ROW), text::size::CAPTION)
        } else {
            one
        }
    }

    /// Draws the row's fill, icon and trailing parts inside `rect`, and
    /// returns the room left between the icon and the trailing parts — for
    /// the words, and for a trailing control at its end.
    fn paint(&self, ui: &egui::Ui, rect: Rect, ix: &Interaction, pressable: bool) -> Rect {
        let opacity = ix.opacity();
        let painter = ui.painter();
        let glow = if pressable {
            list::HOVER * ix.hover + list::PRESS * ix.press.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let fill = if self.selected {
            color::ACCENT.gamma_multiply(list::SELECTED * opacity)
        } else {
            color::wash(material::to_u8(glow * opacity))
        };
        painter.rect_filled(rect, list::RADIUS, fill);
        material::focus_ring(
            painter,
            Body {
                rect,
                radius: list::RADIUS,
            },
            ix.focus,
        );

        let left = self.paint_icon(painter, rect, opacity);

        let mut right = rect.right() - list::PAD_X;
        if self.chevron {
            let side = text::symbol(list::CHEVRON);
            label::draw(
                painter,
                egui::pos2(right - side * 0.5, rect.center().y),
                Align2::CENTER_CENTER,
                &lucide::CHEVRON_RIGHT.to_string(),
                icon::font(side),
                color::tertiary().gamma_multiply(opacity),
            );
            right -= side + list::GAP * 0.5;
        }
        if let Some(value) = self.value {
            let drawn = label::draw(
                painter,
                egui::pos2(right, rect.center().y),
                Align2::RIGHT_CENTER,
                value,
                text::body(),
                color::secondary().gamma_multiply(opacity),
            );
            right = drawn.left() - list::GAP;
        }
        Rect::from_min_max(
            egui::pos2(left, rect.top()),
            egui::pos2(right, rect.bottom()),
        )
    }

    /// Draws whatever stands before the words, and returns where they start.
    fn paint_icon(&self, painter: &egui::Painter, rect: Rect, opacity: f32) -> f32 {
        let mut left = rect.left() + list::PAD_X;
        if let Some((name, picture)) = self.avatar {
            let side = text::symbol(list::TILE);
            let disc = Rect::from_center_size(
                egui::pos2(left + side * 0.5, rect.center().y),
                Vec2::splat(side),
            );
            super::avatar_button::face(painter, disc, name, picture, opacity);
            left += side + list::GAP;
        } else if let Some(mark) = self.mark {
            let side = text::symbol(list::TILE);
            mark(
                painter,
                Rect::from_center_size(
                    egui::pos2(left + side * 0.5, rect.center().y),
                    Vec2::splat(side),
                ),
                opacity,
            );
            left += side + list::GAP;
        } else if let Some((width, draw)) = self.lead {
            let side = text::symbol(list::TILE);
            draw(
                painter,
                Rect::from_min_size(
                    egui::pos2(left, rect.center().y - side * 0.5),
                    Vec2::new(width, side),
                ),
                opacity,
            );
            left += width + list::GAP;
        } else if let (Some(glyph), true) = (self.icon, self.tile) {
            let side = text::symbol(list::TILE);
            tile(
                painter,
                egui::pos2(left + side * 0.5, rect.center().y),
                Tile {
                    side,
                    radius: list::TILE_RADIUS,
                    symbol: text::symbol(list::TILE_ICON),
                },
                glyph,
                opacity,
            );
            left += side + list::GAP;
        } else if let Some(glyph) = self.icon {
            let side = text::symbol(list::ICON);
            label::draw(
                painter,
                egui::pos2(left + side * 0.5, rect.center().y),
                Align2::CENTER_CENTER,
                &glyph.to_string(),
                icon::font(side),
                color::secondary().gamma_multiply(opacity),
            );
            left += side + list::GAP;
        }
        left
    }

    /// Draws the title (and the line under it) from the left of `room` to
    /// `end`, each cut short with "…" if it does not fit: at a large text
    /// size the words would otherwise run under a control.
    fn words(&self, ui: &egui::Ui, room: Rect, end: f32, opacity: f32) {
        let width = (end - room.left()).max(0.0);
        let painter = ui.painter();
        let (title_font, caption_font) = (text::body(), text::caption());
        let title = label::fit(ui, self.title, &title_font, width);
        let ink = color::primary().gamma_multiply(opacity);
        if let Some(subtitle) = self.subtitle {
            let first = text::line_height(title_font.size);
            let second = text::line_height(caption_font.size);
            let top = room.center().y - f32::midpoint(first, second);
            label::draw(
                painter,
                egui::pos2(room.left(), top + first * 0.5),
                Align2::LEFT_CENTER,
                &title,
                title_font,
                ink,
            );
            let subtitle = label::fit(ui, subtitle, &caption_font, width);
            label::draw(
                painter,
                egui::pos2(room.left(), top + first + second * 0.5),
                Align2::LEFT_CENTER,
                &subtitle,
                caption_font,
                color::secondary().gamma_multiply(opacity),
            );
        } else {
            label::draw(
                painter,
                egui::pos2(room.left(), room.center().y),
                Align2::LEFT_CENTER,
                &title,
                title_font,
                ink,
            );
        }
    }

    /// Adds the row with a control of the caller's at its end — a toggle,
    /// a select. The row itself is then not pressable; its control is.
    pub fn show_with(self, ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) -> Response {
        let size = Vec2::new(ui.available_width(), self.height());
        let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
        let enabled = ui.is_enabled();
        response.widget_info(|| WidgetInfo::labeled(Role::Label, enabled, self.title));
        let ix = Interaction {
            enabled,
            ..Interaction::rest()
        };
        flashed(ui, self.title, rect, list::RADIUS);
        if ui.is_rect_visible(rect) {
            let room = self.paint(ui, rect, &ix, false);
            let mut trailing = ui.new_child(
                UiBuilder::new()
                    .max_rect(room)
                    .layout(Layout::right_to_left(Align::Center)),
            );
            add(&mut trailing);
            // The words take what the control left.
            let used = trailing.min_rect();
            let end = if used.width() > 0.0 {
                used.left() - list::GAP
            } else {
                room.right()
            };
            self.words(ui, room, end, ix.opacity());
        }
        response
    }
}

impl Widget for ListRow<'_> {
    fn ui(self, ui: &mut egui::Ui) -> Response {
        let size = Vec2::new(ui.available_width(), self.height());
        let (rect, response) = state::pressable(ui, size);
        let enabled = ui.is_enabled();
        response
            .widget_info(|| WidgetInfo::selected(Role::Button, enabled, self.selected, self.title));
        let ix = Interaction::track_pressable(ui, response.id, rect, &response);
        flashed(ui, self.title, rect, list::RADIUS);
        if ui.is_rect_visible(rect) {
            let room = self.paint(ui, rect, &ix, true);
            self.words(ui, room, room.right(), ix.opacity());
        }
        state::cursor(ui, response, CursorIcon::PointingHand)
    }
}

/// Points out the row titled `title`, as System Settings does with a
/// search result: the next time it is drawn it is scrolled into view and
/// lit in the accent, which holds a moment and fades. One not drawn soon
/// after is let go.
pub fn flash(ctx: &egui::Context, title: &str) {
    let now = ctx.input(|i| i.time);
    ctx.data_mut(|d| {
        d.insert_temp(
            flash_id(),
            Flash {
                title: title.to_owned(),
                asked: now,
                shown: None,
            },
        )
    });
}

/// A row to point out: its title, when it was asked for, and when it was
/// first drawn.
#[derive(Clone)]
struct Flash {
    title: String,
    asked: f64,
    shown: Option<f64>,
}

fn flash_id() -> egui::Id {
    egui::Id::unique("list-row-flash")
}

/// Lights whatever is named `title` at `rect` (corners of `radius`) if it
/// is the one [`flash`] pointed out: the first time it is drawn it is
/// scrolled to, then the accent holds and fades. Drawn under what is drawn
/// after it. Rows do this themselves; anything else that can be pointed
/// out (a sidebar's row, a group, a picture) calls it.
pub fn flashed(ui: &egui::Ui, title: &str, rect: Rect, radius: f32) {
    let Some(mut flash) = ui.data(|d| d.get_temp::<Flash>(flash_id())) else {
        return;
    };
    let now = ui.input(|i| i.time);
    if flash.title != title {
        if flash.shown.is_none() && now - flash.asked > list::FLASH_WAIT {
            ui.data_mut(|d| d.remove::<Flash>(flash_id()));
        }
        return;
    }
    let shown = *flash.shown.get_or_insert_with(|| {
        ui.scroll_to_rect(rect, Some(Align::Center));
        now
    });
    let lit = 1.0 - ((now - shown - list::FLASH_HOLD) / list::FLASH_FADE).clamp(0.0, 1.0);
    if lit <= 0.0 {
        ui.data_mut(|d| d.remove::<Flash>(flash_id()));
        return;
    }
    ui.data_mut(|d| d.insert_temp(flash_id(), flash));
    ui.ctx().request_repaint();
    #[allow(clippy::cast_possible_truncation, reason = "a fraction")]
    let lit = lit as f32;
    ui.painter().rect_filled(
        rect,
        radius,
        color::ACCENT.gamma_multiply(list::FLASH * lit),
    );
}

/// An icon tile's measurements: a list row's or a sidebar's.
#[derive(Clone, Copy)]
pub(super) struct Tile {
    pub(super) side: f32,
    pub(super) radius: f32,
    pub(super) symbol: f32,
}

/// `glyph` in white on a rounded square of [`color::TILE`], centred on
/// `centre` — faded with the row (`opacity`) when it is disabled.
pub(super) fn tile(
    painter: &egui::Painter,
    centre: egui::Pos2,
    size: Tile,
    glyph: char,
    opacity: f32,
) {
    painter.rect_filled(
        Rect::from_center_size(centre, Vec2::splat(size.side)),
        size.radius,
        color::TILE.gamma_multiply(opacity),
    );
    label::draw(
        painter,
        centre,
        Align2::CENTER_CENTER,
        &glyph.to_string(),
        icon::font(size.symbol),
        color::ON_TILE.gamma_multiply(opacity),
    );
}
