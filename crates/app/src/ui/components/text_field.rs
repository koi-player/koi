//! Text field: one line of typed input on a liquid body.
//!
//! Apple's own text fields are not glass — only search fields that sit in a
//! bar are. A glass field is **this project's choice** (the owner asked for
//! liquid inputs); it is meant for a field floating over artwork, such as
//! the login screen over a backdrop, not for a field inside a glass sheet.
//!
//! **The line of text never moves.** The field gives its text a line box of
//! a fixed height ([`text::line_height`]) at a fixed place, and lays out the
//! hint and whatever is typed in that same box — so the baseline is the same
//! whether the field is empty, holds a `!`, a `g`, or a character the UI
//! font does not have and another font has to supply.

use std::sync::Arc;

use eframe::egui::text::LayoutJob;
use eframe::egui::{
    self, Align, Align2, CursorIcon, FontId, Frame, Galley, Id, Layout, Margin, Rect, Response,
    RichText, Sense, Stroke, StrokeKind, TextBuffer, TextEdit, UiBuilder, Vec2, Widget,
    emath::GuiRounding as _,
};

use crate::ui::debounce::{Debounce, Poll};
use crate::ui::label;
use crate::ui::material::{self, Glass, Liquid};
use crate::ui::state::{Interaction, Signals};
use crate::ui::tokens::{Size, color, radius, text};
use crate::widgets::icon::{self, lucide};

/// What a hidden character is shown as.
const MASK: char = '\u{2022}';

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
    radius: f32,
    clearable: bool,
    glass: Glass,
    debounce: Option<f64>,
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
            radius: radius::FIELD,
            clearable: false,
            glass: Glass::Standard,
            debounce: None,
        }
    }

    /// Waits for typing to pause for `seconds` before saying the text has
    /// settled ([`settled`]) — for a field whose every change starts work:
    /// a search, a filter, a check against a server.
    pub(crate) fn debounce(mut self, seconds: f64) -> Self {
        self.debounce = Some(seconds);
        self
    }

    /// The glass it is made of — [`Glass::Standard`] unless it is part of
    /// the app's chrome ([`Glass::Bar`]).
    pub(crate) fn glass(mut self, glass: Glass) -> Self {
        self.glass = glass;
        self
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

    /// Makes the field a capsule rather than a rounded rectangle — the
    /// shape of a search field.
    pub(crate) fn capsule(mut self) -> Self {
        self.radius = material::CAPSULE;
        self
    }

    /// Shows a button at the end of the field, while there is something
    /// in it, that empties it.
    pub(crate) fn clearable(mut self, clearable: bool) -> Self {
        self.clearable = clearable;
        self
    }
}

/// The line box for a field's text: `line_height` tall, centred in `inner`,
/// on whole pixels so the text is not blurred.
fn line_box(inner: Rect, line_height: f32, pixels_per_point: f32) -> Rect {
    Rect::from_center_size(inner.center(), Vec2::new(inner.width(), line_height))
        .round_to_pixels(pixels_per_point)
}

/// Lays out what is in the field — or a row of dots for a password — as one
/// line in a line box `line_height` tall.
fn lay_out_line(
    ui: &egui::Ui,
    typed: &str,
    password: bool,
    font: &FontId,
    line_height: f32,
) -> Arc<Galley> {
    let shown = if password {
        std::iter::repeat_n(MASK, typed.chars().count()).collect()
    } else {
        typed.to_owned()
    };
    let mut job = LayoutJob::simple_singleline(shown, font.clone(), color::TEXT);
    // Trailing spaces stay: hiding them feels wrong while typing.
    job.keep_trailing_whitespace = true;
    for section in &mut job.sections {
        section.format.line_height = Some(line_height);
    }
    ui.fonts_mut(|fonts| fonts.layout_job(job))
}

/// Where a field's debounce is kept, and the pass on which it last settled.
fn debounce_ids(response: &Response) -> (Id, Id) {
    (response.id.with("debounce"), response.id.with("settled-on"))
}

/// Runs the field's debounce for this frame: restarts it on a change, and
/// notes the pass on which typing settles.
fn debounce(ui: &egui::Ui, response: &Response, pause: f64) {
    let (state_id, settled_id) = debounce_ids(response);
    let now = ui.input(|i| i.time);
    let mut state = ui
        .data(|d| d.get_temp::<Debounce>(state_id))
        .unwrap_or_else(|| Debounce::new(pause));
    if response.changed() {
        state.changed(now);
    }
    match state.poll(now) {
        Poll::Settled => {
            let pass = ui.ctx().cumulative_pass_nr();
            ui.data_mut(|d| d.insert_temp(settled_id, pass));
        }
        Poll::Waiting(due) => {
            #[allow(
                clippy::cast_possible_truncation,
                reason = "a fraction of a second, as f32 seconds"
            )]
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f32((due - now) as f32));
        }
        Poll::Idle => {}
    }
    ui.data_mut(|d| d.insert_temp(state_id, state));
}

/// Whether typing in the debounced field `response` settled on this frame
/// — the moment to act on its text. Always `false` for a field without
/// [`TextField::debounce`].
pub(crate) fn settled(ui: &egui::Ui, response: &Response) -> bool {
    let (_, settled_id) = debounce_ids(response);
    ui.data(|d| d.get_temp::<u64>(settled_id)) == Some(ui.ctx().cumulative_pass_nr())
}

/// Whether the debounced field `response` has typing still waiting to
/// settle.
pub(crate) fn typing(ui: &egui::Ui, response: &Response) -> bool {
    let (state_id, _) = debounce_ids(response);
    ui.data(|d| d.get_temp::<Debounce>(state_id))
        .is_some_and(|state| state.pending())
}

/// The field's glass body, its error outline and its focus ring.
fn paint_body(
    ui: &mut egui::Ui,
    id: Id,
    rect: Rect,
    radius: f32,
    ix: &Interaction,
    error: bool,
    glass: Glass,
) {
    // A field does not lean after a pointer dragged off it the way a button
    // does — the text in it stays put, and the glass must stay with the
    // text. The light still follows the pointer along it.
    let half = rect.size() * 0.5;
    let glass_ix = Interaction {
        pointer: ix
            .pointer
            .map(|p| Vec2::new(p.x.clamp(-half.x, half.x), p.y.clamp(-half.y, half.y))),
        ..*ix
    };
    let body = Liquid::new(glass)
        .radius(radius)
        .paint(ui, id, rect, &glass_ix);
    if error {
        ui.painter().rect_stroke(
            body.rect,
            body.radius,
            Stroke::new(1.5, color::DESTRUCTIVE.gamma_multiply(ix.opacity())),
            StrokeKind::Inside,
        );
    }
    material::focus_ring(ui.painter(), body, ix.focus);
}

/// The button at the end of a field that empties it. Takes its room off
/// the end of `inner`. Returns whether it was pressed, and whether the
/// pointer is over it.
fn clear_button(ui: &egui::Ui, id: Id, inner: &mut Rect, size: Size, opacity: f32) -> (bool, bool) {
    let glyph = size.icon();
    let hit = Rect::from_center_size(
        egui::pos2(inner.right() - glyph * 0.5, inner.center().y),
        Vec2::splat(glyph + 10.0),
    );
    inner.max.x -= glyph + 8.0;
    // Pressed, never focused: the keyboard stays with the text.
    let response = ui.interact(hit, id.with("clear"), Sense::CLICK);
    let ink = if response.hovered() {
        color::TEXT
    } else {
        color::TEXT_SECONDARY
    };
    label::draw(
        ui.painter(),
        hit.center(),
        Align2::CENTER_CENTER,
        &lucide::CIRCLE_X.to_string(),
        icon::font(glyph),
        ink.gamma_multiply(opacity),
    );
    (response.clicked(), response.hovered())
}

/// The editable line itself: one line of text in a line box of a fixed
/// height, centred in `inner`.
#[allow(
    clippy::too_many_arguments,
    reason = "one field's worth of settings, passed once"
)]
fn edit_line(
    ui: &mut egui::Ui,
    edit_id: Id,
    inner: Rect,
    typed: &mut String,
    hint: &str,
    password: bool,
    size: Size,
    opacity: f32,
) -> Response {
    let font = text::input(size.text());
    let line_height = text::line_height(font.size);
    let line = line_box(inner, line_height, ui.pixels_per_point());
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(line)
            .layout(Layout::left_to_right(Align::Min)),
    );
    child.set_opacity(opacity);
    // egui's theme gives a text edit a minimum height (its
    // `interact_size`); the line box is the only height this one has.
    child.spacing_mut().interact_size.y = 0.0;
    {
        let visuals = child.visuals_mut();
        visuals.selection.bg_fill = color::ACCENT.gamma_multiply(0.55);
        visuals.selection.stroke = Stroke::new(1.0, color::TEXT);
        visuals.text_cursor.stroke = Stroke::new(1.5, color::TEXT);
    }
    let hint = RichText::new(hint)
        .font(font.clone())
        .color(color::TEXT_TERTIARY)
        .line_height(Some(line_height));
    let typed_font = font.clone();
    let mut layouter = |ui: &egui::Ui, buffer: &dyn TextBuffer, _wrap_width: f32| {
        lay_out_line(ui, buffer.as_str(), password, &typed_font, line_height)
    };
    child.add(
        TextEdit::singleline(typed)
            .id(edit_id)
            .frame(Frame::NONE)
            .margin(Margin::ZERO)
            .hint_text(hint)
            .password(password)
            .font(font)
            .text_color(color::TEXT)
            .layouter(&mut layouter)
            .desired_width(line.width()),
    )
}

impl Widget for TextField<'_> {
    fn ui(self, ui: &mut egui::Ui) -> Response {
        let height = self.size.height();
        let width = self.width.min(ui.available_width()).max(height * 2.0);
        // The body is pressed, never focused: the keyboard belongs to the
        // editable line inside. (A focusable body was a stop of its own for
        // Tab, where typing did nothing — the owner pressed Tab from one
        // field to the next and got stuck on the second's glass.)
        let (rect, body_response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::CLICK);
        let id = body_response.id;
        let edit_id = id.with("edit");
        let enabled = ui.is_enabled();

        // A click on the body asks for the keyboard a frame later. Asked for
        // on the click's own frame, egui takes it straight back: a click
        // that is not over the focused widget — and the editable line is
        // narrower than the field — ends its focus (`surrender_focus_on`).
        let focus_next_id = id.with("focus-next");
        if ui
            .data(|d| d.get_temp::<bool>(focus_next_id))
            .unwrap_or(false)
        {
            ui.data_mut(|d| d.remove::<bool>(focus_next_id));
            ui.memory_mut(|m| m.request_focus(edit_id));
        }

        // The editable part sits on top of the body, so the body's own
        // response never sees the pointer over the text. Whether the button
        // is held on the editable part is known only once it has been
        // added, so that is remembered from the frame before.
        let held_id = id.with("held");
        let pointer_over = enabled && ui.rect_contains_pointer(rect);
        let held_on_text = ui.data(|d| d.get_temp::<bool>(held_id)).unwrap_or(false);
        let pressing = enabled && (body_response.is_pointer_button_down_on() || held_on_text);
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
            ui.data_mut(|d| d.insert_temp(focus_next_id, true));
            ui.ctx().request_repaint();
        }

        paint_body(ui, id, rect, self.radius, &ix, self.error, self.glass);

        // The text is placed from the field's own rectangle, not from the
        // body the material shaped: a press grows the glass, and the line
        // being typed on must not move with it.
        let mut inner = rect.shrink2(Vec2::new(self.size.pad_x(), 0.0));
        if let Some(glyph) = self.icon {
            label::draw(
                ui.painter(),
                egui::pos2(inner.left(), inner.center().y),
                Align2::LEFT_CENTER,
                &glyph.to_string(),
                icon::font(self.size.icon()),
                color::TEXT_SECONDARY.gamma_multiply(ix.opacity()),
            );
            inner.min.x += self.size.icon() + 9.0;
        }
        let mut cleared = false;
        let mut over_clear = false;
        if self.clearable && enabled && !self.text.is_empty() {
            (cleared, over_clear) = clear_button(ui, id, &mut inner, self.size, ix.opacity());
            if cleared {
                self.text.clear();
            }
        }

        let mut response = edit_line(
            ui,
            edit_id,
            inner,
            self.text,
            self.hint,
            self.password,
            self.size,
            ix.opacity(),
        );
        if cleared {
            // Emptied by its button: say so, and stay ready to type.
            response.mark_changed();
            // A frame later, as for a click on the body (see above).
            ui.data_mut(|d| d.insert_temp(focus_next_id, true));
            ui.ctx().request_repaint();
        }
        if response.gained_focus() {
            response.scroll_to_me(None);
        }
        if let Some(pause) = self.debounce {
            debounce(ui, &response, pause);
        }
        let held = enabled && response.is_pointer_button_down_on();
        if held != held_on_text {
            ui.data_mut(|d| d.insert_temp(held_id, held));
        }

        // The cursor speaks for the whole field, padding included — except
        // over the clear button, which is pressed, not typed in.
        if over_clear {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        } else if ui.rect_contains_pointer(rect) || held {
            ui.ctx().set_cursor_icon(if enabled {
                CursorIcon::Text
            } else {
                CursorIcon::NotAllowed
            });
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::testing::{Stage, button, key, moved};
    use eframe::egui::{Event, pos2};

    #[test]
    fn the_line_box_is_the_token_height_centred_and_on_whole_pixels() {
        let inner = Rect::from_min_size(pos2(16.0, 10.0), Vec2::new(200.0, 36.0));
        for pixels_per_point in [1.0_f32, 1.25, 1.5, 1.75, 2.0] {
            let line = line_box(inner, 19.0, pixels_per_point);
            let top = line.top() * pixels_per_point;
            assert!((top - top.round()).abs() < 1e-3, "top on a pixel");
            assert!((line.height() - 19.0).abs() <= 1.0 / pixels_per_point);
            assert!((line.center().y - inner.center().y).abs() <= 1.0 / pixels_per_point);
        }
    }

    /// Two fields, one under the other; returns the ids of their editable
    /// parts and the first field's outline.
    fn two_fields(stage: &mut Stage, events: Vec<Event>) -> (Id, Id, Rect) {
        let mut first = String::new();
        let mut second = String::new();
        stage.frame(events, |ui| {
            let a = ui.add(TextField::new(&mut first, "Username"));
            let b = ui.add(TextField::new(&mut second, "Password").password(true));
            // The outline: the field's whole height round its line.
            let outline =
                Rect::from_center_size(a.rect.center(), Vec2::new(280.0, Size::default().height()));
            (a.id, b.id, outline)
        })
    }

    fn focused(stage: &Stage) -> Option<Id> {
        stage.ctx.memory(egui::Memory::focused)
    }

    /// The owner pressed Tab in the username field and nothing happened:
    /// the keyboard has to go to the next field's text, not stop on its
    /// glass.
    #[test]
    fn tab_goes_from_one_field_to_the_next() {
        let mut stage = Stage::new();
        let (first, second, _) = two_fields(&mut stage, vec![]);
        stage.ctx.memory_mut(|m| m.request_focus(first));
        two_fields(&mut stage, vec![]);
        assert_eq!(focused(&stage), Some(first));

        two_fields(&mut stage, vec![key(egui::Key::Tab, true)]);
        two_fields(&mut stage, vec![key(egui::Key::Tab, false)]);
        two_fields(&mut stage, vec![]);
        assert_eq!(focused(&stage), Some(second), "Tab reaches the next field");
    }

    /// The owner clicked a field near its edge, off the text, and the
    /// field didn't take the keyboard.
    #[test]
    fn a_click_anywhere_on_the_field_puts_the_keyboard_in_it() {
        for edge in [
            |r: Rect| r.left_center() + Vec2::new(4.0, 0.0),
            |r: Rect| r.center_top() + Vec2::new(0.0, 3.0),
        ] {
            let mut stage = Stage::new();
            let (first, _, outline) = two_fields(&mut stage, vec![]);
            let at = edge(outline);
            two_fields(&mut stage, vec![moved(at)]);
            two_fields(&mut stage, vec![button(at, true)]);
            two_fields(&mut stage, vec![button(at, false)]);
            two_fields(&mut stage, vec![]);
            two_fields(&mut stage, vec![]);
            assert_eq!(focused(&stage), Some(first), "clicked at {at:?}");
        }
    }

    /// Emptying a field with its clear button leaves the keyboard in it.
    #[test]
    fn clearing_a_field_keeps_the_keyboard_in_it() {
        let mut stage = Stage::new();
        let mut text = "old".to_owned();
        let mut show = |stage: &mut Stage, events: Vec<Event>| {
            stage.frame(events, |ui| {
                let field = ui.add(TextField::new(&mut text, "Search").clearable(true));
                (field.id, field.rect)
            })
        };
        let (id, line) = show(&mut stage, vec![]);
        // The clear button sits at the field's right end, past the line.
        let at = line.right_center() + Vec2::new(8.0, 0.0);
        show(&mut stage, vec![moved(at)]);
        show(&mut stage, vec![button(at, true)]);
        show(&mut stage, vec![button(at, false)]);
        show(&mut stage, vec![]);
        show(&mut stage, vec![]);
        assert!(text.is_empty(), "cleared");
        assert_eq!(focused(&stage), Some(id));
    }

    /// The owner saw the line shift on typing `!`. Whatever is in the field
    /// — nothing, punctuation, descenders, accents, a character that has to
    /// come from a fallback font — the editable line is in the same place
    /// and is the same height.
    #[test]
    fn the_line_of_text_does_not_move_with_what_is_typed() {
        for pixels_per_point in [1.0_f32, 1.25, 1.5] {
            let mut stage = Stage::new();
            stage.ctx.set_pixels_per_point(pixels_per_point);
            let mut text = String::new();
            let mut show = |stage: &mut Stage, events: Vec<Event>| {
                stage.frame(events, |ui| {
                    ui.add(TextField::new(&mut text, "Server address")).rect
                })
            };
            let empty = show(&mut stage, vec![]);
            let expected = text::line_height(Size::default().text());
            assert!(
                (empty.height() - expected).abs() <= 1.0 / pixels_per_point,
                "the line is the token's height: {} against {expected}",
                empty.height()
            );
            let at = pos2(60.0, 20.0);
            show(&mut stage, vec![moved(at)]);
            show(&mut stage, vec![button(at, true)]);
            show(&mut stage, vec![button(at, false)]);
            let focused = show(&mut stage, vec![]);
            assert_eq!(focused, empty, "focusing the field moves nothing");
            for typed in ["!", "g", "Åj|", "漢字", "🙂"] {
                show(&mut stage, vec![Event::Text(typed.to_owned())]);
                let after = show(&mut stage, vec![]);
                assert_eq!(
                    (after.top(), after.height()),
                    (empty.top(), empty.height()),
                    "after typing {typed:?} at {pixels_per_point}x"
                );
            }
        }
    }
}
