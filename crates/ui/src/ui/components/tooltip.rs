//! Tooltip: a few words that name a control when the pointer rests on it —
//! for controls with no words of their own, an icon button above all.
//!
//! It appears after the pointer has been still on the control for a moment,
//! below it (above when there is no room), and goes the instant the pointer
//! leaves or a button is pressed. It never takes the pointer or the
//! keyboard: it cannot be hovered, clicked or focused.
//!
//! A tooltip is a hint, not the only way to learn what a control does: the
//! control still needs its accessible label.

use std::time::Duration;

use eframe::egui::{self, Align2, Area, Order, Rect, Response, Sense, Vec2, pos2};

use crate::ui::label;
use crate::ui::motion::{self, Preset};
use crate::ui::popup;
use crate::ui::tokens::{color, text, tooltip};

/// A tooltip. `Tooltip::new("Add to list").show(ui, &response);` right after
/// the control it describes is added.
#[must_use = "a Tooltip does nothing until it is shown"]
pub struct Tooltip<'a> {
    words: &'a str,
}

/// When the pointer came to rest on a control, in seconds of app time.
#[derive(Clone, Copy, Debug, Default)]
struct Resting(Option<f64>);

/// When any tooltip was last showing, in seconds of app time.
fn last_shown_key() -> egui::Id {
    egui::Id::unique("tooltip-last-shown")
}

/// How much longer the pointer has to rest before the tooltip is due, given
/// when it came to rest and the time now; `None` once it is due.
#[must_use]
fn wait_left(since: f64, now: f64) -> Option<f64> {
    let left = tooltip::DELAY - (now - since);
    (left > 0.0).then_some(left)
}

impl<'a> Tooltip<'a> {
    pub fn new(words: &'a str) -> Self {
        Self { words }
    }

    /// Shows the tooltip for the control that gave `response`, when it is
    /// due. In the app's appearance, whatever its control is drawn as.
    pub fn show(self, ui: &egui::Ui, response: &Response) {
        crate::ui::tokens::color::as_the_app(|| self.show_in_force(ui, response));
    }

    fn show_in_force(self, ui: &egui::Ui, response: &Response) {
        let ctx = ui.ctx().clone();
        let id = response.id.with("tooltip");
        let now = ctx.input(|i| i.time);
        // egui never counts a disabled widget as hovered, yet a greyed
        // control is where a tooltip saying why matters most: under the
        // pointer is enough for one.
        let under = response.hovered() || (!response.enabled() && response.contains_pointer());
        let resting = under && !ctx.input(|i| i.pointer.any_down());

        let mut since = ctx.data(|d| d.get_temp::<Resting>(id)).unwrap_or_default();
        let before = since.0;
        // Straight from another control's tooltip: this one's shows at once.
        let warm = ctx
            .data(|d| d.get_temp::<f64>(last_shown_key()))
            .is_some_and(|at| now - at < tooltip::WARM);
        let start = if warm { now - tooltip::DELAY } else { now };
        since.0 = if resting {
            since.0.or(Some(start))
        } else {
            None
        };
        if since.0 != before {
            ctx.data_mut(|d| d.insert_temp(id, since));
        }
        let due = match since.0.map(|at| wait_left(at, now)) {
            // Not yet: come back when it is.
            Some(Some(left)) => {
                ctx.request_repaint_after(Duration::from_secs_f64(left));
                false
            }
            Some(None) => true,
            None => false,
        };
        if due {
            ctx.data_mut(|d| d.insert_temp(last_shown_key(), now));
        }

        let presence = motion::presence(&ctx, id.with("presence"), due, Preset::FadeQuick);
        if !presence.visible {
            return;
        }
        let font = text::caption();
        let words = label::measure(ui, self.words, font.clone());
        let size = Vec2::new(
            words.x + 2.0 * tooltip::PAD_X,
            text::line_height(font.size) + 2.0 * tooltip::PAD_Y,
        );
        // Above the control; below only where there is no room above.
        let screen = ctx.content_rect();
        let above_top = response.rect.top() - tooltip::GAP - size.y;
        let rect = if above_top >= screen.top() {
            let left = (response.rect.center().x - size.x * 0.5)
                .clamp(screen.left(), (screen.right() - size.x).max(screen.left()));
            Rect::from_min_size(pos2(left, above_top), size)
        } else {
            popup::place_centred(response.rect, size, screen)
        };
        Area::new(id.with("area"))
            .order(Order::Tooltip)
            .fixed_pos(rect.min)
            .interactable(false)
            .show(&ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(rect.size(), Sense::hover());
                let _ = popup::panel(ui, id.with("glass"), rect, tooltip::RADIUS, presence);
                label::draw(
                    ui.painter(),
                    pos2(rect.center().x, rect.center().y),
                    Align2::CENTER_CENTER,
                    self.words,
                    font,
                    color::primary().gamma_multiply(popup::fade_of(presence)),
                );
            });
    }
}
