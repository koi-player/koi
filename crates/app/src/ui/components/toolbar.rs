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
//!
//! Its controls are **one group** ([`GlassGroup`]), as Apple's grouped
//! glass controls are: no button lights up on its own. The glass under them
//! answers as a whole — its light follows the pointer along it, and a press
//! on any of its controls swells all of it (owner, 2026-11-29: "those
//! merged buttons don't have individual hover effects on iOS, they're sort
//! of one group"). The player's pills, glass of their own, are groups too.
//!
//! Apple's documentation (checked 2026-11-29) says grouped glass is merged
//! into one shape (`GlassEffectContainer`, `glassEffectUnion`) and that
//! interactive glass reacts to touch and pointer "in real time", but not
//! whether a group's controls get feedback of their own; the HIG and the
//! macOS pages are silent too. This follows what the owner sees on iOS.

use eframe::egui::{self, Align, Id, LayerId, Layout, Rect, Vec2};

use crate::ui::material::{Glass, Liquid};
use crate::ui::state::Interaction;
use crate::ui::tokens::toolbar;

/// The group being gathered: plain controls drawn on this layer report to
/// it rather than lighting up themselves.
#[derive(Clone, Copy, Debug)]
struct Active {
    id: Id,
    layer: LayerId,
}

/// How much of a press on one of its controls the whole piece of glass
/// shows.
const GROUP_PRESS: f32 = 0.6;

fn active_id() -> Id {
    Id::unique("koi.ui.toolbar.glass-group")
}

/// How the group is being touched: the most any of its controls is
/// hovered and pressed, and where the pointer is.
#[derive(Clone, Copy, Debug, Default)]
struct Touch {
    hover: f32,
    press: f32,
    pointer: Option<egui::Pos2>,
}

/// The plain controls drawn between [`Self::begin`] and [`Self::end`] on one
/// piece of glass, as one group.
#[must_use = "a glass group is closed by `end`"]
pub(crate) struct GlassGroup {
    id: Id,
    outer: Option<Active>,
}

impl GlassGroup {
    /// From here on, the plain controls added to `ui` are one group.
    pub(crate) fn begin(ui: &egui::Ui, id: Id) -> Self {
        let layer = ui.layer_id();
        let outer = ui.ctx().data_mut(|d| {
            d.insert_temp(id.with("gathering"), Touch::default());
            let outer = d.get_temp::<Option<Active>>(active_id()).flatten();
            d.insert_temp(active_id(), Some(Active { id, layer }));
            outer
        });
        Self { id, outer }
    }

    /// How the glass `rect` of group `id` answers the pointer: as one piece
    /// — the light follows the pointer along it, a press swells all of it.
    /// (The glass is drawn before its controls, so this is as of the frame
    /// before.)
    pub(crate) fn glass_interaction(ctx: &egui::Context, id: Id, rect: Rect) -> Interaction {
        let Some(touch) = ctx.data(|d| d.get_temp::<Touch>(id.with("touch"))) else {
            return Interaction::rest();
        };
        Interaction {
            hover: touch.hover,
            press: touch.press * GROUP_PRESS,
            hold: touch.press,
            proximity: touch.hover,
            pointer: touch.pointer.map(|at| at - rect.center()),
            ..Interaction::rest()
        }
    }

    /// Closes the group: what its controls felt is kept for its glass.
    pub(crate) fn end(self, ui: &egui::Ui) {
        let ctx = ui.ctx();
        let pointer = ctx.pointer_hover_pos();
        ctx.data_mut(|d| {
            d.insert_temp(active_id(), self.outer);
            let touch = d
                .remove_temp::<Touch>(self.id.with("gathering"))
                .unwrap_or_default();
            d.insert_temp(self.id.with("touch"), Touch { pointer, ..touch });
        });
    }
}

/// A plain control with `ix` on `layer`: part of the glass group being
/// gathered there, if any — it then shows no hover or press of its own.
/// Whether it is.
pub(crate) fn in_group(ctx: &egui::Context, layer: LayerId, ix: &Interaction) -> bool {
    let Some(active) = ctx
        .data(|d| d.get_temp::<Option<Active>>(active_id()))
        .flatten()
    else {
        return false;
    };
    if active.layer != layer {
        return false; // a popup's, not the glass's
    }
    ctx.data_mut(|d| {
        let touch = d.get_temp_mut_or_default::<Touch>(active.id.with("gathering"));
        touch.hover = touch.hover.max(ix.hover);
        touch.press = touch.press.max(ix.press.clamp(0.0, 1.0));
    });
    true
}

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
        let memory = Id::unique(("koi.ui.toolbar", id));
        let origin = ui.cursor().min;
        // The glass goes under its controls, so it has to be drawn first —
        // from the size they had on the frame before.
        let measured = ui.data(|d| d.get_temp::<Measured>(memory));
        if let Some(known) = measured {
            let rect = Rect::from_min_size(origin + known.offset, known.size);
            let ix = GlassGroup::glass_interaction(ui.ctx(), id.with("highlight"), rect);
            let _ = Liquid::new(Glass::Standard).paint(ui, id, rect, &ix);
        }

        let inner = ui.allocate_ui_with_layout(
            Vec2::new(0.0, toolbar::HEIGHT),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_min_height(toolbar::HEIGHT);
                ui.spacing_mut().item_spacing.x = toolbar::GAP;
                ui.add_space(toolbar::PAD);
                let shared = GlassGroup::begin(ui, id.with("highlight"));
                let result = add(ui);
                shared.end(ui);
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
