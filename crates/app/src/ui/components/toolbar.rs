//! Toolbar: a capsule of glass holding a few controls that belong together
//! — back and forward, the player's transport, a view's commands.
//!
//! Apple's 26 toolbars group their items on shared pieces of glass, with
//! related items on the same piece. What sits *on* a toolbar is not glass
//! itself: use plain icon buttons ([`IconButton::plain`](super::IconButton))
//! and plain buttons, so there is one piece of glass, not glass on glass.
//!
//! The toolbar is as wide as what is put in it. It learns that by drawing
//! it once: on the very first frame it is on screen it has no glass yet.

use eframe::egui::{self, Align, Id, Layout, Rect, Vec2};

use crate::ui::material::{Glass, Liquid};
use crate::ui::state::Interaction;
use crate::ui::tokens::toolbar;

/// A toolbar. `Toolbar::new("transport").show(ui, |ui| { … })`.
#[must_use = "a Toolbar does nothing until it is shown"]
pub(crate) struct Toolbar {
    name: &'static str,
}

/// Where a toolbar was on the last frame, measured from where its layout
/// was about to put it, and how big.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Measured {
    offset: Vec2,
    size: Vec2,
}

impl Toolbar {
    /// `name` tells this toolbar apart from others in the same place.
    pub(crate) fn new(name: &'static str) -> Self {
        Self { name }
    }

    /// Adds the toolbar, with `add` putting its controls in it, left to
    /// right.
    pub(crate) fn show<R>(self, ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
        let id = ui.scope_id().with(("toolbar", self.name));
        let memory = Id::unique(("jellyrs.ui.toolbar", id));
        let origin = ui.cursor().min;
        // The glass goes under its controls, so it has to be drawn first —
        // from the size they had on the frame before.
        let measured = ui.data(|d| d.get_temp::<Measured>(memory));
        if let Some(known) = measured {
            let rect = Rect::from_min_size(origin + known.offset, known.size);
            let _ = Liquid::new(Glass::Standard).paint(ui, id, rect, &Interaction::rest());
        }

        let inner = ui.allocate_ui_with_layout(
            Vec2::new(0.0, toolbar::HEIGHT),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_min_height(toolbar::HEIGHT);
                ui.spacing_mut().item_spacing.x = toolbar::GAP;
                ui.add_space(toolbar::PAD);
                let result = add(ui);
                ui.add_space(toolbar::PAD);
                result
            },
        );
        let now = Measured {
            offset: inner.response.rect.min - origin,
            size: inner.response.rect.size(),
        };
        if measured != Some(now) {
            ui.data_mut(|d| d.insert_temp(memory, now));
            ui.ctx().request_repaint();
        }
        inner.inner
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::components::IconButton;
    use crate::ui::testing::Stage;
    use crate::widgets::icon::lucide;

    #[test]
    fn it_is_one_piece_of_glass_as_wide_as_what_is_in_it() {
        let mut stage = Stage::new();
        let show = |stage: &mut Stage, buttons: usize| {
            stage.frame(vec![], |ui| {
                Toolbar::new("transport").show(ui, |ui| {
                    let mut last = None;
                    for _ in 0..buttons {
                        last = Some(ui.add(IconButton::new(lucide::PLAY, "Play").plain()).rect);
                    }
                    last
                })
            })
        };
        // First frame: measured, not yet drawn.
        let _ = show(&mut stage, 3);
        assert!(stage.glass.is_empty(), "no glass before it knows its size");
        let last = show(&mut stage, 3).expect("three buttons");
        assert_eq!(
            stage.glass.len(),
            1,
            "one piece of glass; its buttons are plain"
        );
        let glass = stage.glass[0];
        assert!(glass.right() >= last.right() + toolbar::PAD - 0.5);
        assert!(glass.height() >= toolbar::HEIGHT);

        // More controls: wider, a frame later.
        let _ = show(&mut stage, 5);
        let wider = show(&mut stage, 5).expect("five buttons");
        assert_eq!(stage.glass.len(), 1);
        assert!(stage.glass[0].width() > glass.width());
        assert!(stage.glass[0].right() >= wider.right());
    }
}
