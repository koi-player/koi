//! Branded text input (docs/15; `design/components/forms/Input.prompt.md`).
//!
//! Wraps egui's `TextEdit` in a rounded, padded frame with a focus state, an
//! optional leading icon, and placeholder text. `pill()` gives the fully-rounded
//! search style; the default is the `r-md` form style.

use eframe::egui::{
    Align, Align2, CornerRadius, Frame, Margin, Rect, Response, Sense, Stroke, StrokeKind,
    TextEdit, Ui, Widget, pos2, vec2,
};

use crate::theme;
use crate::widgets::icon;

const HEIGHT: f32 = 40.0;
const PILL_RADIUS: u8 = 20; // HEIGHT / 2

pub(crate) struct Input<'a> {
    text: &'a mut String,
    placeholder: String,
    leading_icon: Option<char>,
    password: bool,
    pill: bool,
    desired_width: Option<f32>,
}

impl<'a> Input<'a> {
    pub(crate) fn new(text: &'a mut String) -> Self {
        Self {
            text,
            placeholder: String::new(),
            leading_icon: None,
            password: false,
            pill: false,
            desired_width: None,
        }
    }

    pub(crate) fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    pub(crate) fn icon(mut self, glyph: char) -> Self {
        self.leading_icon = Some(glyph);
        self
    }

    pub(crate) fn password(mut self, password: bool) -> Self {
        self.password = password;
        self
    }

    pub(crate) fn pill(mut self) -> Self {
        self.pill = true;
        self
    }

    pub(crate) fn desired_width(mut self, width: f32) -> Self {
        self.desired_width = Some(width);
        self
    }
}

impl Widget for Input<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let width = self.desired_width.unwrap_or_else(|| ui.available_width());
        let (rect, frame_resp) = ui.allocate_exact_size(vec2(width, HEIGHT), Sense::hover());
        let te_id = frame_resp.id.with("te");
        let focused = ui.memory(|m| m.has_focus(te_id));

        let radius = CornerRadius::same(if self.pill { PILL_RADIUS } else { theme::R_MD });
        let border = if focused {
            Stroke::new(1.5, theme::BRAND)
        } else if frame_resp.hovered() {
            Stroke::new(1.0, theme::BORDER_STRONG)
        } else {
            Stroke::new(1.0, theme::BORDER)
        };
        ui.painter()
            .rect(rect, radius, theme::BG_WELL, border, StrokeKind::Inside);

        let mut text_left = rect.left() + 14.0;
        if let Some(glyph) = self.leading_icon {
            let color = if focused {
                theme::TEXT_SECONDARY
            } else {
                theme::TEXT_MUTED
            };
            ui.painter().text(
                pos2(rect.left() + 14.0, rect.center().y),
                Align2::LEFT_CENTER,
                glyph,
                icon::font(17.0),
                color,
            );
            text_left = rect.left() + 38.0;
        }

        let inner = Rect::from_min_max(
            pos2(text_left, rect.top()),
            pos2(rect.right() - 12.0, rect.bottom()),
        );
        let mut edit = TextEdit::singleline(self.text)
            .frame(Frame::NONE)
            .id(te_id)
            .desired_width(inner.width())
            .vertical_align(Align::Center)
            .margin(Margin::same(0));
        if self.password {
            edit = edit.password(true);
        }
        if !self.placeholder.is_empty() {
            edit = edit.hint_text(self.placeholder.clone());
        }
        ui.put(inner, edit)
    }
}
