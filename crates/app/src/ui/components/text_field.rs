//! Text field: one line of typed input on a liquid body.
//!
//! Apple's own text fields are not glass — only search fields that sit in a
//! bar are. A glass field is **this project's choice** (the owner asked for
//! liquid inputs); it is meant for a field floating over artwork, such as
//! the login screen over a backdrop, not for a field inside a glass sheet.

use eframe::egui::{
    self, Align, Align2, CursorIcon, Frame, Layout, Margin, Response, RichText, Sense, Stroke,
    TextEdit, UiBuilder, Vec2, Widget,
};

use crate::ui::label;
use crate::ui::material::{self, Glass, Liquid};
use crate::ui::state::{Interaction, Signals};
use crate::ui::tokens::{Size, color, radius, text};
use crate::widgets::{icon, shapes};

/// A single-line text field.
/// `ui.add(TextField::new(&mut form.server, "Server address"))`.
#[must_use = "a TextField does nothing until it is added to a Ui"]
pub(crate) struct TextField<'a> {
    text: &'a mut String,
    hint: &'a str,
    icon: Option<char>,
    password: bool,
    error: bool,
    size: Size,
    width: f32,
}

impl<'a> TextField<'a> {
    /// `hint` is shown while the field is empty and names it for
    /// accessibility and tests.
    pub(crate) fn new(text: &'a mut String, hint: &'a str) -> Self {
        Self {
            text,
            hint,
            icon: None,
            password: false,
            error: false,
            size: Size::default(),
            width: 280.0,
        }
    }

    /// A leading icon (a Lucide glyph).
    pub(crate) fn icon(mut self, icon: char) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Hides what is typed.
    pub(crate) fn password(mut self, password: bool) -> Self {
        self.password = password;
        self
    }

    /// Marks the field as holding something invalid.
    pub(crate) fn error(mut self, error: bool) -> Self {
        self.error = error;
        self
    }

    pub(crate) fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    pub(crate) fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
}

impl Widget for TextField<'_> {
    fn ui(self, ui: &mut egui::Ui) -> Response {
        let height = self.size.height();
        let width = self.width.min(ui.available_width()).max(height * 2.0);
        let (rect, body_response) =
            ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
        let id = body_response.id;
        let edit_id = id.with("edit");
        let enabled = ui.is_enabled();

        // The editable part sits on top of the body, so the body's own
        // response never sees the pointer over the text: read the facts
        // directly.
        let pointer_over = enabled && ui.rect_contains_pointer(rect);
        let pressing = pointer_over && ui.input(|i| i.pointer.primary_down());
        let focused = ui.memory(|m| m.has_focus(edit_id));
        let ix = Interaction::track_signals(
            ui,
            id,
            rect,
            Signals {
                hovered: pointer_over,
                pressed: pressing,
                focused,
            },
        );
        if body_response.clicked() {
            ui.memory_mut(|m| m.request_focus(edit_id));
        }

        let body = Liquid::new(Glass::Control)
            .radius(radius::FIELD)
            .anchored()
            .paint(ui, id, rect, &ix);
        if self.error {
            shapes::stroke_continuous_rect(
                ui.painter(),
                body.rect,
                body.radius,
                Stroke::new(1.5, color::DESTRUCTIVE.gamma_multiply(ix.opacity())),
            );
        }
        material::focus_ring(ui.painter(), body, ix.focus);

        let mut inner = body.rect.shrink2(Vec2::new(self.size.pad_x(), 0.0));
        if let Some(glyph) = self.icon {
            label::draw_on_glass(
                ui.painter(),
                egui::pos2(inner.left(), inner.center().y),
                Align2::LEFT_CENTER,
                &glyph.to_string(),
                &icon::font(self.size.icon()),
                color::TEXT_SECONDARY.gamma_multiply(ix.opacity()),
            );
            inner.min.x += self.size.icon() + 9.0;
        }

        let font = text::input(self.size.text());
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::left_to_right(Align::Center)),
        );
        child.set_opacity(ix.opacity());
        {
            let visuals = child.visuals_mut();
            visuals.selection.bg_fill = color::ACCENT.gamma_multiply(0.55);
            visuals.selection.stroke = Stroke::new(1.0, color::TEXT);
            visuals.text_cursor.stroke = Stroke::new(1.5, color::TEXT);
        }
        let hint = RichText::new(self.hint)
            .font(font.clone())
            .color(color::TEXT_TERTIARY);
        let edit = TextEdit::singleline(self.text)
            .id(edit_id)
            .frame(Frame::NONE)
            .margin(Margin::ZERO)
            .hint_text(hint)
            .password(self.password)
            .font(font)
            .text_color(color::TEXT)
            .desired_width(inner.width());
        let response = child.add(edit);

        if enabled {
            response.on_hover_cursor(CursorIcon::Text)
        } else {
            response
        }
    }
}
