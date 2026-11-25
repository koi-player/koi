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
    self, Align, Align2, Color32, CursorIcon, Layout, Rect, Response, Role, Sense, UiBuilder, Vec2,
    Widget, WidgetInfo,
};

use crate::ui::label;
use crate::ui::material::{self, Body};
use crate::ui::state::{self, Interaction};
use crate::ui::tokens::{color, list, text};
use crate::widgets::icon::{self, lucide};

/// A row of a list.
/// `ui.add(ListRow::new("Playback").icon(lucide::PLAY).chevron(true))`.
#[must_use = "a ListRow does nothing until it is added to a Ui"]
pub(crate) struct ListRow<'a> {
    title: &'a str,
    subtitle: Option<&'a str>,
    icon: Option<char>,
    value: Option<&'a str>,
    chevron: bool,
    selected: bool,
}

impl<'a> ListRow<'a> {
    pub(crate) fn new(title: &'a str) -> Self {
        Self {
            title,
            subtitle: None,
            icon: None,
            value: None,
            chevron: false,
            selected: false,
        }
    }

    /// A second, quieter line under the title.
    pub(crate) fn subtitle(mut self, subtitle: &'a str) -> Self {
        self.subtitle = Some(subtitle);
        self
    }

    /// An icon before the title.
    pub(crate) fn icon(mut self, icon: char) -> Self {
        self.icon = Some(icon);
        self
    }

    /// The current value, shown quietly at the row's end.
    pub(crate) fn value(mut self, value: &'a str) -> Self {
        self.value = Some(value);
        self
    }

    /// A chevron at the row's end: pressing the row leads somewhere.
    pub(crate) fn chevron(mut self, chevron: bool) -> Self {
        self.chevron = chevron;
        self
    }

    /// Shown as the current one of a list of rows.
    pub(crate) fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    fn height(&self) -> f32 {
        if self.subtitle.is_some() {
            list::ROW_TALL
        } else {
            list::ROW
        }
    }

    /// Draws the row's own parts inside `rect`, and returns the room left
    /// at its end for a trailing control.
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
            Color32::from_white_alpha(material::to_u8(glow * opacity))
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

        let mut left = rect.left() + list::PAD_X;
        if let Some(glyph) = self.icon {
            label::draw(
                painter,
                egui::pos2(left, rect.center().y),
                Align2::LEFT_CENTER,
                &glyph.to_string(),
                icon::font(list::ICON),
                color::TEXT_SECONDARY.gamma_multiply(opacity),
            );
            left += list::ICON + list::GAP;
        }
        let ink = color::TEXT.gamma_multiply(opacity);
        match self.subtitle {
            Some(subtitle) => {
                let title = text::line_height(text::body().size);
                let second = text::line_height(text::caption().size);
                let top = rect.center().y - f32::midpoint(title, second);
                label::draw(
                    painter,
                    egui::pos2(left, top + title * 0.5),
                    Align2::LEFT_CENTER,
                    self.title,
                    text::body(),
                    ink,
                );
                label::draw(
                    painter,
                    egui::pos2(left, top + title + second * 0.5),
                    Align2::LEFT_CENTER,
                    subtitle,
                    text::caption(),
                    color::TEXT_SECONDARY.gamma_multiply(opacity),
                );
            }
            None => {
                label::draw(
                    painter,
                    egui::pos2(left, rect.center().y),
                    Align2::LEFT_CENTER,
                    self.title,
                    text::body(),
                    ink,
                );
            }
        }

        let mut right = rect.right() - list::PAD_X;
        if self.chevron {
            label::draw(
                painter,
                egui::pos2(right, rect.center().y),
                Align2::RIGHT_CENTER,
                &lucide::CHEVRON_RIGHT.to_string(),
                icon::font(list::CHEVRON),
                color::TEXT_TERTIARY.gamma_multiply(opacity),
            );
            right -= list::CHEVRON + list::GAP * 0.5;
        }
        if let Some(value) = self.value {
            let drawn = label::draw(
                painter,
                egui::pos2(right, rect.center().y),
                Align2::RIGHT_CENTER,
                value,
                text::body(),
                color::TEXT_SECONDARY.gamma_multiply(opacity),
            );
            right = drawn.left() - list::GAP;
        }
        Rect::from_min_max(
            egui::pos2(left, rect.top()),
            egui::pos2(right, rect.bottom()),
        )
    }

    /// Adds the row with a control of the caller's at its end — a toggle,
    /// a select. The row itself is then not pressable; its control is.
    pub(crate) fn show_with(self, ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) -> Response {
        let size = Vec2::new(ui.available_width(), self.height());
        let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
        let enabled = ui.is_enabled();
        response.widget_info(|| WidgetInfo::labeled(Role::Label, enabled, self.title));
        let ix = Interaction {
            enabled,
            ..Interaction::rest()
        };
        if ui.is_rect_visible(rect) {
            let room = self.paint(ui, rect, &ix, false);
            let mut trailing = ui.new_child(
                UiBuilder::new()
                    .max_rect(room)
                    .layout(Layout::right_to_left(Align::Center)),
            );
            add(&mut trailing);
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
        if ui.is_rect_visible(rect) {
            let _ = self.paint(ui, rect, &ix, true);
        }
        state::cursor(ui, response, CursorIcon::PointingHand)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::components::Toggle;
    use crate::ui::testing::{Stage, button, moved};

    #[test]
    fn a_plain_row_is_pressed_as_a_whole_and_a_second_line_makes_it_taller() {
        let mut stage = Stage::new();
        let mut presses = 0_u32;
        let mut show = |stage: &mut Stage, events: Vec<egui::Event>| {
            stage.frame(events, |ui| {
                ui.set_max_width(320.0);
                let plain = ui.add(ListRow::new("Playback").chevron(true));
                if plain.clicked() {
                    presses += 1;
                }
                let tall = ui.add(ListRow::new("Server").subtitle("media.example.org"));
                (plain.rect, tall.rect, presses)
            })
        };
        let (plain, tall, _) = show(&mut stage, vec![]);
        assert!((plain.height() - list::ROW).abs() < f32::EPSILON);
        assert!((tall.height() - list::ROW_TALL).abs() < f32::EPSILON);
        assert!((plain.width() - 320.0).abs() < 0.5, "a row fills the width");
        // Pressed at its far end, away from the words.
        let end = egui::pos2(plain.right() - 60.0, plain.center().y);
        show(&mut stage, vec![moved(end)]);
        assert_eq!(stage.cursor, CursorIcon::PointingHand);
        show(&mut stage, vec![button(end, true)]);
        let (.., count) = show(&mut stage, vec![button(end, false)]);
        assert_eq!(count, 1);
    }

    #[test]
    fn a_row_with_a_control_leaves_the_pressing_to_its_control() {
        let mut stage = Stage::new();
        let mut on = false;
        let mut show = |stage: &mut Stage, events: Vec<egui::Event>| {
            stage.frame(events, |ui| {
                ui.set_max_width(320.0);
                let mut toggle = None;
                let row = ListRow::new("Autoplay trailers").show_with(ui, |ui| {
                    toggle = Some(ui.add(Toggle::new(&mut on, "Autoplay trailers")).rect);
                });
                (row.rect, row.clicked(), toggle, on)
            })
        };
        let (row, _, toggle, _) = show(&mut stage, vec![]);
        let toggle = toggle.expect("the control is drawn");
        assert!(toggle.right() <= row.right() && toggle.left() > row.center().x);
        // A press on the row's words does nothing.
        let words = egui::pos2(row.left() + 40.0, row.center().y);
        show(&mut stage, vec![moved(words)]);
        show(&mut stage, vec![button(words, true)]);
        let (_, clicked, _, switched) = show(&mut stage, vec![button(words, false)]);
        assert!(!clicked && !switched);
        // A press on its switch switches it.
        let knob = toggle.center();
        show(&mut stage, vec![moved(knob)]);
        show(&mut stage, vec![button(knob, true)]);
        let (.., switched) = show(&mut stage, vec![button(knob, false)]);
        assert!(switched);
    }
}
