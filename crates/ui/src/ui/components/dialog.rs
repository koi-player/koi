//! Dialog: a panel in the middle of the window that has to be answered
//! before anything else — Apple's alert (a question with one to three
//! buttons) and sheet (a small task, such as adding a server).
//!
//! While it is open the page behind is dimmed and cannot be used, and the
//! keyboard stays inside the dialog. Escape closes it without choosing a
//! button. Keep alerts rare: for something that is not critical, do not
//! interrupt (Apple's rule).
//!
//! Buttons are listed in reading order and share the dialog's width
//! equally, side by side, so the last one listed — the one that goes ahead
//! — sits at the right, as in Apple's alerts. Give the one that goes ahead
//! a tinted or prominent kind and the others glass: a dialog's buttons are
//! glass on glass, never bare words.

use eframe::egui::{
    self, Align, Area, Color32, Key, Layout, Order, Rect, Sense, UiBuilder, Vec2, pos2,
};

use super::button::{Button, Kind};
use crate::ui::label;
use crate::ui::material;
use crate::ui::motion;
use crate::ui::popup;
use crate::ui::tokens::{Size, color, dialog, text};

/// A dialog.
///
/// ```ignore
/// let buttons = [("Cancel", ButtonKind::Plain), ("Remove", ButtonKind::Tinted)];
/// if let Some(1) = Dialog::new("Remove this server?")
///     .message("Your sign-in for it is forgotten.")
///     .buttons(&buttons)
///     .show(ui, &mut asking)
/// { … }
/// ```
#[must_use = "a Dialog does nothing until it is shown"]
pub struct Dialog<'a> {
    title: &'a str,
    message: Option<&'a str>,
    buttons: &'a [(&'a str, Kind)],
    ready: bool,
    centred: bool,
    /// What tells this dialog from others; the title when not given.
    id_salt: Option<&'a str>,
}

/// How tall the parts of a dialog are, top to bottom.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Heights {
    title: f32,
    message: f32,
    content: f32,
    buttons: f32,
}

impl Heights {
    /// The whole panel: the parts that are there, a gap between each two,
    /// and padding round them.
    fn total(&self) -> f32 {
        let parts = [self.title, self.message, self.content, self.buttons];
        let present = parts.iter().filter(|part| **part > 0.0).count();
        #[allow(clippy::cast_precision_loss, reason = "at most four parts")]
        let gaps = present.saturating_sub(1) as f32 * dialog::GAP;
        let above_buttons = if self.buttons > 0.0 && present > 1 {
            dialog::ABOVE_BUTTONS
        } else {
            0.0
        };
        parts.iter().sum::<f32>() + gaps + above_buttons + 2.0 * dialog::PAD
    }
}

/// The dimmed page behind the dialog, which takes every press that misses
/// the panel so nothing behind can be used; then the panel's glass,
/// frosted at least enough for its words to read over whatever page is
/// behind.
fn backdrop(
    ui: &mut egui::Ui,
    id: egui::Id,
    (screen, panel): (Rect, Rect),
    presence: motion::Presence,
    glass: motion::Presence,
) {
    let _ = ui.interact(screen, id.with("scrim"), Sense::click());
    ui.painter().rect_filled(
        screen,
        0.0,
        Color32::from_black_alpha(material::to_u8(
            255.0 * dialog::SCRIM * presence.opacity * presence.progress.clamp(0.0, 1.0),
        )),
    );
    let _ = material::Liquid::new(material::Glass::Regular)
        .radius(dialog::RADIUS)
        .appear(glass.progress)
        .opacity(glass.opacity)
        .shadow(crate::ui::tokens::menu::SHADOW)
        .min_frost(dialog::MIN_FROST)
        .paint(
            ui,
            id.with("glass"),
            panel,
            &crate::ui::state::Interaction::rest(),
        );
}

/// How tall `words` are in `font` when wrapped to `width`, in whole line
/// boxes.
fn wrapped_height(ui: &egui::Ui, words: &str, font: &egui::FontId, width: f32) -> f32 {
    let rows = ui
        .painter()
        .layout(words.to_owned(), font.clone(), Color32::WHITE, width)
        .rows
        .len();
    #[allow(clippy::cast_precision_loss, reason = "a few lines of text")]
    let rows = rows.max(1) as f32;
    rows * text::line_height(font.size)
}

impl<'a> Dialog<'a> {
    pub fn new(title: &'a str) -> Self {
        Self {
            title,
            message: None,
            buttons: &[],
            ready: true,
            centred: false,
            id_salt: None,
        }
    }

    /// Known by `salt` rather than by its title: for a title that changes
    /// while it is open ("Sign out 3 devices?"), which would otherwise make
    /// it a new dialog, arriving again.
    pub fn id_salt(mut self, salt: &'a str) -> Self {
        self.id_salt = Some(salt);
        self
    }

    /// The title, the message and the caller's content centred, as an
    /// alert's are on Apple's devices: for a dialog whose content is itself
    /// centred (a code's boxes), where words at the left looked off.
    pub fn centred(mut self, centred: bool) -> Self {
        self.centred = centred;
        self
    }

    /// Whether the last button — the one that goes ahead — can be pressed:
    /// a sheet's, until what it needs is filled in. Greyed until then.
    pub fn ready(mut self, ready: bool) -> Self {
        self.ready = ready;
        self
    }

    /// A sentence or two under the title.
    pub fn message(mut self, message: &'a str) -> Self {
        self.message = Some(message);
        self
    }

    /// The buttons, in reading order; the last one sits at the right edge.
    pub fn buttons(mut self, buttons: &'a [(&'a str, Kind)]) -> Self {
        self.buttons = buttons;
        self
    }

    /// Shows the dialog while `*open`. Returns the index of the button
    /// pressed on this frame — the dialog has then closed itself.
    pub fn show(self, ui: &egui::Ui, open: &mut bool) -> Option<usize> {
        self.show_with(ui, open, 0.0, |_| {})
    }

    /// Like [`show`](Self::show), with `add` drawing `content_height`
    /// points of the caller's own controls between the message and the
    /// buttons — a sheet.
    pub fn show_with(
        self,
        ui: &egui::Ui,
        open: &mut bool,
        content_height: f32,
        add: impl FnOnce(&mut egui::Ui),
    ) -> Option<usize> {
        let ctx = ui.ctx().clone();
        let id = egui::Id::unique(("koi.ui.dialog", self.id_salt.unwrap_or(self.title)));
        if *open && ctx.input(|i| i.key_pressed(Key::Escape)) {
            *open = false;
        }
        let presence = popup::presence(&ctx, id.with("presence"), *open);
        if !presence.visible {
            return None;
        }
        let fade = popup::fade_of(presence);
        let screen = ctx.content_rect();
        let inner_width = dialog::INNER;
        let message_font = text::body();
        let heights = Heights {
            title: text::line_height(text::heading().size),
            message: self.message.map_or(0.0, |message| {
                wrapped_height(ui, message, &message_font, inner_width)
            }),
            content: content_height.max(0.0),
            buttons: if self.buttons.is_empty() {
                0.0
            } else {
                Size::Medium.height()
            },
        };
        // It arrives a touch small and settles to size, fading in as it does;
        // it leaves the same way, quicker.
        // Its content is laid out once, at the full size, and only clipped
        // to the glass while that grows: laid out in the growing panel, it
        // slid sideways as the dialog arrived (AGENTS.md §7).
        let arriving = presence.progress.clamp(0.0, 1.1);
        let full =
            Rect::from_center_size(screen.center(), Vec2::new(dialog::WIDTH, heights.total()));
        let panel =
            full.scale_from_center(dialog::ARRIVE_SCALE + (1.0 - dialog::ARRIVE_SCALE) * arriving);
        let glass = motion::Presence {
            opacity: fade,
            ..presence
        };

        let mut pressed = None;
        let area = Area::new(id.with("area"))
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .interactable(*open)
            .show(&ctx, |ui| {
                backdrop(ui, id, (screen, panel), presence, glass);

                let inner = full.shrink(dialog::PAD);
                let clip = panel.intersect(ui.clip_rect());
                let mut content = ui.new_child(UiBuilder::new().max_rect(inner).layout(
                    Layout::top_down(if self.centred {
                        Align::Center
                    } else {
                        Align::Min
                    }),
                ));
                content.set_clip_rect(clip);
                content.set_opacity(fade);
                content.spacing_mut().item_spacing.y = dialog::GAP;
                label::show(&mut content, self.title, text::heading(), color::primary());
                if let Some(message) = self.message {
                    label::show(&mut content, message, message_font, color::secondary());
                }
                if heights.content > 0.0 {
                    content.allocate_ui(Vec2::new(inner_width, heights.content), add);
                }
                if !self.buttons.is_empty() {
                    let row = Rect::from_min_max(
                        pos2(inner.left(), inner.bottom() - heights.buttons),
                        inner.max,
                    );
                    let mut buttons = ui.new_child(
                        UiBuilder::new()
                            .max_rect(row)
                            .layout(Layout::left_to_right(Align::Center)),
                    );
                    buttons.set_opacity(fade);
                    buttons.set_clip_rect(clip);
                    pressed = self.button_row(&mut buttons, inner_width);
                }
            });
        if *open {
            // The keyboard stays inside the dialog while it is open.
            ctx.memory_mut(|memory| memory.set_modal_layer(area.response.layer_id));
        }
        if pressed.is_some() {
            *open = false;
        }
        pressed.filter(|_| presence.visible)
    }

    /// The buttons, side by side across `width`, sharing it equally; the
    /// last one greyed unless [`ready`](Self::ready). The one pressed.
    fn button_row(&self, ui: &mut egui::Ui, width: f32) -> Option<usize> {
        ui.spacing_mut().item_spacing.x = dialog::GAP;
        #[allow(clippy::cast_precision_loss, reason = "one to three buttons")]
        let count = self.buttons.len() as f32;
        let each = (width - dialog::GAP * (count - 1.0)) / count;
        let mut pressed = None;
        for (index, (words, kind)) in self.buttons.iter().enumerate() {
            // One size for the row, whatever each one's kind.
            let button = Button::of(words, *kind).size(Size::Medium).min_width(each);
            let can = self.ready || index + 1 < self.buttons.len();
            if ui.add_enabled(can, button).clicked() {
                pressed = Some(index);
            }
        }
        pressed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::testing::{Stage, button, moved};

    const BUTTONS: [(&str, Kind); 2] = [("Cancel", Kind::Glass), ("Remove", Kind::Tinted)];

    #[test]
    fn it_blocks_the_page_reports_its_button_and_closes() {
        let mut stage = Stage::new();
        let mut open = false;
        let mut behind = 0_u32;
        let mut show = |stage: &mut Stage, events: Vec<egui::Event>| {
            stage.frame(events, |ui| {
                let page = ui.add(Button::glass("On the page"));
                if page.clicked() {
                    behind += 1;
                }
                let pressed = Dialog::new("Remove this server?")
                    .message("Your sign-in for it is forgotten.")
                    .buttons(&BUTTONS)
                    .show(ui, &mut open);
                (page.rect, pressed, open, behind)
            })
        };
        let (page, ..) = show(&mut stage, vec![]);
        assert!(stage.glass.len() == 1, "closed: only the page's button");

        // Open it (the caller sets the flag), and let it arrive.
        open = true;
        let mut show = |stage: &mut Stage, events: Vec<egui::Event>| {
            stage.frame(events, |ui| {
                let page = ui.add(Button::glass("On the page"));
                if page.clicked() {
                    behind += 1;
                }
                let pressed = Dialog::new("Remove this server?")
                    .message("Your sign-in for it is forgotten.")
                    .buttons(&BUTTONS)
                    .show(ui, &mut open);
                (pressed, open, behind)
            })
        };
        for _ in 0..40 {
            show(&mut stage, vec![]);
        }
        // A press on the page's button, behind the dialog: nothing.
        let at = page.center();
        show(&mut stage, vec![moved(at)]);
        show(&mut stage, vec![button(at, true)]);
        let (_, open_now, clicks) = show(&mut stage, vec![button(at, false)]);
        assert_eq!(clicks, 0, "the page behind cannot be used");
        assert!(open_now);

        // The rightmost button is the last one listed. Find it by pressing
        // near the panel's bottom-right corner.
        let screen = stage.ctx.content_rect();
        let near_corner = pos2(
            screen.center().x + dialog::WIDTH * 0.5 - dialog::PAD - 20.0,
            // Read off the glass the dialog drew: its panel is the largest.
            stage.glass.iter().map(Rect::bottom).fold(0.0_f32, f32::max)
                - 12.0
                - dialog::PAD
                - Size::Medium.height() * 0.5,
        );
        show(&mut stage, vec![moved(near_corner)]);
        show(&mut stage, vec![button(near_corner, true)]);
        let (pressed, open_now, _) = show(&mut stage, vec![button(near_corner, false)]);
        assert_eq!(pressed, Some(1), "the button that goes ahead");
        assert!(!open_now, "and the dialog has closed");
    }
}
