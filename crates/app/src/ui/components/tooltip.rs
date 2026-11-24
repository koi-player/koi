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
pub(crate) struct Tooltip<'a> {
    words: &'a str,
}

/// When the pointer came to rest on a control, in seconds of app time.
#[derive(Clone, Copy, Debug, Default)]
struct Resting(Option<f64>);

/// How much longer the pointer has to rest before the tooltip is due, given
/// when it came to rest and the time now; `None` once it is due.
#[must_use]
fn wait_left(since: f64, now: f64) -> Option<f64> {
    let left = tooltip::DELAY - (now - since);
    (left > 0.0).then_some(left)
}

impl<'a> Tooltip<'a> {
    pub(crate) fn new(words: &'a str) -> Self {
        Self { words }
    }

    /// Shows the tooltip for the control that gave `response`, when it is
    /// due.
    pub(crate) fn show(self, ui: &egui::Ui, response: &Response) {
        let ctx = ui.ctx().clone();
        let id = response.id.with("tooltip");
        let now = ctx.input(|i| i.time);
        let resting = response.hovered() && !ctx.input(|i| i.pointer.any_down());

        let mut since = ctx.data(|d| d.get_temp::<Resting>(id)).unwrap_or_default();
        let before = since.0;
        since.0 = if resting { since.0.or(Some(now)) } else { None };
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
        let rect = popup::place_centred(response.rect, size, ctx.content_rect());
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
                    color::TEXT.gamma_multiply(popup::fade_of(presence)),
                );
            });
    }
}

/// Where a tooltip for `anchor` would go — for tests.
#[cfg(test)]
fn placed(anchor: Rect, size: Vec2, screen: Rect) -> Rect {
    popup::place_centred(anchor, size, screen)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::components::IconButton;
    use crate::ui::testing::{Stage, button, moved};
    use crate::widgets::icon::lucide;
    use eframe::egui::vec2;

    #[test]
    fn it_waits_for_the_pointer_to_rest_and_then_is_due() {
        assert!(wait_left(10.0, 10.0).is_some_and(|left| (left - tooltip::DELAY).abs() < 1e-9));
        assert!(wait_left(10.0, 10.0 + tooltip::DELAY * 0.5).is_some());
        assert!(wait_left(10.0, 10.0 + tooltip::DELAY + 0.001).is_none());
        assert!(wait_left(10.0, 99.0).is_none());
    }

    #[test]
    fn it_sits_centred_under_its_control() {
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
        let anchor = Rect::from_min_size(pos2(300.0, 100.0), vec2(36.0, 36.0));
        let tip = placed(anchor, vec2(90.0, 26.0), screen);
        assert!((tip.center().x - anchor.center().x).abs() < 1e-3);
        assert!(tip.top() > anchor.bottom());
    }

    #[test]
    fn it_shows_after_a_rest_and_goes_when_the_button_is_pressed() {
        let mut stage = Stage::new();
        let show = |stage: &mut Stage, events: Vec<egui::Event>| {
            stage.frame(events, |ui| {
                let response = ui.add(IconButton::new(lucide::PLUS, "Add to list"));
                Tooltip::new("Add to list").show(ui, &response);
                response.rect
            })
        };
        let rect = show(&mut stage, vec![]);
        show(&mut stage, vec![moved(rect.center())]);
        let at_once = stage.glass.len();
        // Rest there for a second: the tooltip's glass joins the button's.
        for _ in 0..60 {
            show(&mut stage, vec![]);
        }
        assert_eq!(stage.glass.len(), at_once + 1, "a tooltip has appeared");
        // Press: gone, once it has faded.
        show(&mut stage, vec![button(rect.center(), true)]);
        for _ in 0..40 {
            show(&mut stage, vec![]);
        }
        assert_eq!(stage.glass.len(), at_once, "pressing dismisses it");
    }
}
