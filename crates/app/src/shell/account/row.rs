//! A row of the account menu, and the lines between its groups: a menu
//! row (`tokens::menu`) — its height, padding and soft highlight — drawn
//! here because these rows carry a face, a value or a chevron, which a
//! drop-down list's rows don't.

use eframe::egui::{self, Align2, Color32, Rect, Response, Role, Sense, TextureId, Vec2, pos2};

use crate::ui::components::avatar_button::face;
use crate::ui::label;
use crate::ui::tokens::{Size, account_menu as tokens, color, menu, text};
use crate::widgets::icon::{self, lucide};

/// What comes before a row's words.
#[derive(Clone, Copy)]
enum Lead<'a> {
    Icon(char),
    Face(&'a str, Option<(TextureId, Vec2)>),
}

/// One row: words, and what goes with them.
#[must_use = "a row does nothing until it is shown"]
pub(super) struct Row<'a> {
    words: &'a str,
    lead: Option<Lead<'a>>,
    value: Option<&'a str>,
    chevron: bool,
    destructive: bool,
    lit: bool,
}

impl<'a> Row<'a> {
    pub(super) fn new(words: &'a str) -> Self {
        Self {
            words,
            lead: None,
            value: None,
            chevron: false,
            destructive: false,
            lit: false,
        }
    }

    pub(super) fn icon(mut self, icon: char) -> Self {
        self.lead = Some(Lead::Icon(icon));
        self
    }

    /// An account's picture before its name.
    pub(super) fn face(mut self, name: &'a str, picture: Option<(TextureId, Vec2)>) -> Self {
        self.lead = Some(Lead::Face(name, picture));
        self
    }

    /// Quiet words at the row's end: a status, a server.
    pub(super) fn value(mut self, value: Option<&'a str>) -> Self {
        self.value = value;
        self
    }

    /// A chevron at the row's end: the row opens a menu of its own.
    pub(super) fn chevron(mut self) -> Self {
        self.chevron = true;
        self
    }

    /// In red: the row ends something.
    pub(super) fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }

    /// Highlighted without the pointer on it: its own menu is open.
    pub(super) fn lit(mut self, lit: bool) -> Self {
        self.lit = lit;
        self
    }

    pub(super) fn show(self, ui: &mut egui::Ui) -> Response {
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), menu::row()), Sense::click());
        highlight(ui, rect, &response, self.words, self.lit, self.destructive);
        if !ui.is_rect_visible(rect) {
            return response;
        }
        let painter = ui.painter();
        let ink = if self.destructive {
            color::DESTRUCTIVE
        } else {
            color::primary()
        };
        let glyph = Size::Small.worded_icon();
        let mut x = rect.left() + menu::PAD_X;
        match self.lead {
            Some(Lead::Icon(symbol)) => {
                label::draw(
                    painter,
                    pos2(x, rect.center().y),
                    Align2::LEFT_CENTER,
                    &symbol.to_string(),
                    icon::font(glyph),
                    ink,
                );
                x += glyph + menu::MARK_GAP;
            }
            Some(Lead::Face(name, picture)) => {
                let disc = Rect::from_center_size(
                    pos2(x + glyph * 0.5, rect.center().y),
                    Vec2::splat(tokens::AVATAR),
                );
                face(painter, disc, name, picture, 1.0);
                x += glyph + menu::MARK_GAP;
            }
            None => {}
        }

        let mut end = rect.right() - menu::PAD_X;
        if self.chevron {
            let rect = label::draw(
                painter,
                pos2(end, rect.center().y),
                Align2::RIGHT_CENTER,
                &lucide::CHEVRON_RIGHT.to_string(),
                icon::font(glyph * 0.85),
                color::secondary(),
            );
            end = rect.left() - menu::MARK_GAP;
        }
        let font = text::body();
        if let Some(value) = self.value {
            // The value gives way to the words: at most half the row.
            let room = (end - x) * 0.5;
            let value = label::fit(ui, value, &text::caption(), room);
            let rect = label::draw(
                painter,
                pos2(end, rect.center().y),
                Align2::RIGHT_CENTER,
                &value,
                text::caption(),
                color::tertiary(),
            );
            end = rect.left() - menu::MARK_GAP;
        }
        label::draw(
            painter,
            pos2(x, rect.center().y),
            Align2::LEFT_CENTER,
            &label::fit(ui, self.words, &font, end - x),
            font,
            ink,
        );
        response
    }
}

/// What every pressable part of the menu does: it is named `words` (the
/// tests and a screen reader find it by that), the pointer becomes a hand
/// over it, and it lifts softly under the pointer or while `lit`, in red
/// for one that ends something.
fn highlight(
    ui: &egui::Ui,
    rect: Rect,
    response: &Response,
    words: &str,
    lit: bool,
    destructive: bool,
) {
    response.widget_info(|| egui::WidgetInfo::labeled(Role::Button, true, words));
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if response.hovered() || lit {
        let fill = if destructive {
            color::DESTRUCTIVE.gamma_multiply(1.6 * menu::HIGHLIGHT)
        } else {
            Color32::WHITE.gamma_multiply(menu::HIGHLIGHT)
        };
        ui.painter().rect_filled(rect, menu::HIGHLIGHT_RADIUS, fill);
    }
}

/// Who is signed in, at the top of the menu: their picture, their name and
/// their server. A button, called `words`, to their profile, as the Apple
/// Account at the top of System Settings is.
pub(super) fn header(
    ui: &mut egui::Ui,
    words: &str,
    name: &str,
    picture: Option<(TextureId, Vec2)>,
    server: &str,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), tokens::HEADER),
        Sense::click(),
    );
    highlight(ui, rect, &response, words, false, false);
    let painter = ui.painter();
    let disc = Rect::from_min_size(
        pos2(
            rect.left() + menu::PAD_X * 0.5,
            rect.center().y - tokens::HEADER_AVATAR * 0.5,
        ),
        Vec2::splat(tokens::HEADER_AVATAR),
    );
    face(painter, disc, name, picture, 1.0);
    let x = disc.right() + menu::MARK_GAP;
    let room = rect.right() - menu::PAD_X - x;
    let (font, small) = (text::headline(), text::caption());
    let line = |words: &str, font: &egui::FontId| label::fit(ui, words, font, room);
    if server.is_empty() {
        label::draw(
            painter,
            pos2(x, rect.center().y),
            Align2::LEFT_CENTER,
            &line(name, &font),
            font,
            color::primary(),
        );
        return response;
    }
    label::draw(
        painter,
        pos2(x, rect.center().y),
        Align2::LEFT_BOTTOM,
        &line(name, &font),
        font,
        color::primary(),
    );
    label::draw(
        painter,
        pos2(x, rect.center().y + 1.0),
        Align2::LEFT_TOP,
        &line(server, &small),
        small,
        color::secondary(),
    );
    response
}

/// A hairline between groups of rows, inset to line up with the words.
pub(super) fn line(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), menu::SEPARATOR),
        Sense::hover(),
    );
    ui.painter().hline(
        rect.left() + menu::PAD_X..=rect.right() - menu::PAD_X,
        rect.center().y,
        egui::Stroke::new(1.0, color::separator().gamma_multiply(2.0)),
    );
}
