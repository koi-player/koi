//! Popover: a small panel of controls that opens from the control it
//! belongs to and floats over the page — playback settings from a gear
//! button, say. For a list of choices or actions use a
//! [`Select`](super::Select) or a [`Menu`](super::Menu); for something the
//! user must answer before going on, a [`Dialog`](super::Dialog). Never put
//! a warning in a popover (Apple's rule).
//!
//! Pressing the control opens it, and closes it again. It also closes on a
//! press anywhere outside it, on Escape, and when its control is scrolled
//! out of sight — until then it moves with its control. It does not dim the page and
//! does not stop the rest of the app being used.
//!
//! The caller says how big it is: a popover does not measure its content.

use eframe::egui::{self, Area, Id, Key, Layout, Order, Rect, Response, Sense, UiBuilder, Vec2};

use crate::ui::popup;
use crate::ui::tokens::popover;

/// A popover of a set size.
///
/// ```ignore
/// let gear = ui.add(IconButton::glass(lucide::SETTINGS, "Playback settings"));
/// Popover::new(vec2(260.0, 120.0)).show(ui, &gear, |ui| { … });
/// ```
#[must_use = "a Popover does nothing until it is shown"]
pub struct Popover {
    size: Vec2,
    /// What the popover opens beside, when that is more than its control:
    /// the bar the control sits on.
    around: Option<Rect>,
    /// Room between its edge and its content.
    pad: f32,
}

fn open_id(anchor: Id) -> Id {
    anchor.with("popover-open")
}

/// Whether the popover of the control `anchor` is open.
#[must_use]
pub fn is_open(ctx: &egui::Context, anchor: Id) -> bool {
    ctx.data(|d| d.get_temp::<bool>(open_id(anchor)))
        .unwrap_or(false)
}

/// Opens or closes the popover of the control `anchor`.
pub fn set_open(ctx: &egui::Context, anchor: Id, open: bool) {
    ctx.data_mut(|d| d.insert_temp(open_id(anchor), open));
    ctx.request_repaint();
}

impl Popover {
    /// A popover `size` points big, padding included.
    pub fn new(size: Vec2) -> Self {
        Self {
            size,
            around: None,
            pad: popover::PAD,
        }
    }

    /// Less room round the content than a popover of controls has: for
    /// one of menu rows, which bring their own (`menu::INSET`).
    pub fn pad(mut self, pad: f32) -> Self {
        self.pad = pad;
        self
    }

    /// Opens beside `around` rather than beside the control alone — the
    /// glass bar the control sits on, so the popover clears the whole bar
    /// and is not tucked a few points under its button, on the bar's edge.
    /// `around` should contain the control.
    pub fn around(mut self, around: Rect) -> Self {
        self.around = Some(around);
        self
    }

    /// Shows the popover of the control that gave `anchor` while it is open
    /// (or closing), and opens or closes it when that control is pressed.
    /// `add` draws its content, top to bottom. Returns whether it is open.
    /// In the app's appearance, whatever its control is drawn as.
    pub fn show(self, ui: &egui::Ui, anchor: &Response, add: impl FnOnce(&mut egui::Ui)) -> bool {
        crate::ui::tokens::color::as_the_app(|| self.show_in_force(ui, anchor, add))
    }

    fn show_in_force(
        self,
        ui: &egui::Ui,
        anchor: &Response,
        add: impl FnOnce(&mut egui::Ui),
    ) -> bool {
        let ctx = ui.ctx().clone();
        let id = anchor.id;
        let was_open = is_open(&ctx, id);
        let mut open = was_open;
        if anchor.clicked() {
            open = !open;
        }
        if open && ctx.input(|i| i.key_pressed(Key::Escape)) {
            open = false;
        }
        // Its control scrolled out of sight: it goes too.
        if open && popup::out_of_sight(anchor.rect, ui.clip_rect()) {
            open = false;
        }

        let presence = popup::presence(&ctx, id.with("popover-presence"), open);
        let beside = self.around.unwrap_or(anchor.rect);
        if presence.visible {
            // Placed once, when it opens, and from then on carried with
            // its control when the page scrolls.
            let offset_id = id.with("popover-offset");
            let just_opened = open && !was_open;
            let kept = ctx
                .data(|d| d.get_temp::<Vec2>(offset_id))
                .filter(|_| !just_opened);
            let offset = kept.unwrap_or_else(|| {
                let placed =
                    popup::place_beside(beside, self.size, ctx.content_rect(), popover::MARGIN);
                let offset = placed.min - anchor.rect.min;
                ctx.data_mut(|d| d.insert_temp(offset_id, offset));
                offset
            });
            let rect = Rect::from_min_size(anchor.rect.min + offset, self.size);
            let area = Area::new(id.with("popover-area"))
                .order(Order::Foreground)
                .fixed_pos(rect.min)
                .interactable(open)
                .show(&ctx, |ui| {
                    let (rect, _) = ui.allocate_exact_size(rect.size(), Sense::hover());
                    // It grows out of its control, as Apple's does.
                    let body = popup::unrolled(beside, rect, presence.progress);
                    let corner =
                        popup::grown_radius(anchor.rect, popover::RADIUS, presence.progress);
                    let _ = popup::panel(ui, id.with("popover-glass"), body, corner, presence);
                    ui.set_clip_rect(body);
                    let mut content = ui.new_child(
                        UiBuilder::new()
                            .max_rect(rect.shrink(self.pad))
                            .layout(Layout::top_down(egui::Align::Min)),
                    );
                    content.set_opacity(popup::fade_of(presence));
                    add(&mut content);
                });
            // A press anywhere else closes it; a press on its own control
            // is that control's to handle (above).
            if was_open
                && area.response.clicked_elsewhere()
                && !ui.rect_contains_pointer(anchor.rect)
            {
                open = false;
            }
        }
        if open != was_open {
            set_open(&ctx, id, open);
        }
        open
    }
}
