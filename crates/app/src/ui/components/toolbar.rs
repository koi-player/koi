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
//! Its controls share **one highlight** ([`SharedHighlight`]), as Apple's
//! grouped glass controls do: not a fill per button, but one piece of
//! light on the glass that flows from control to control as the pointer
//! moves — its leading edge first, the trailing one catching up, so it
//! stretches like liquid on the way — and swells under a press (owner,
//! 2026-11-29: "in Apple it's sort of one button that's liquid"). The
//! player's pills, glass of their own, use it too.

use eframe::egui::{self, Align, Id, LayerId, Layout, Rect, Vec2, layers::ShapeIdx};

use crate::ui::material::{self, Glass, Liquid};
use crate::ui::motion::{self, Preset};
use crate::ui::state::Interaction;
use crate::ui::tokens::toolbar;

/// The highlight being gathered for: plain controls drawn on this layer
/// light it rather than themselves.
#[derive(Clone, Copy, Debug)]
struct Active {
    id: Id,
    layer: LayerId,
}

/// How much of a press on one of its controls the whole piece of glass
/// feels.
const PILL_PRESS: f32 = 0.25;
/// How much bigger than its control the lens is.
const LENS_GROW: f32 = 4.0;

fn active_id() -> Id {
    Id::unique("koi.ui.toolbar.shared-highlight")
}

/// How the group's glass is being touched, as of the last frame: it is
/// drawn before its controls, so it answers a frame late.
#[derive(Clone, Copy, Debug)]
struct Touch {
    hover: f32,
    press: f32,
    pointer: Option<egui::Pos2>,
}

/// A plain control on a shared highlight, this frame.
#[derive(Clone, Copy, Debug)]
struct Lit {
    rect: Rect,
    hover: f32,
    press: f32,
}

/// One highlight for the plain controls drawn between [`Self::begin`] and
/// [`Self::end`] on one piece of glass.
#[must_use = "a shared highlight is drawn by `end`"]
pub(crate) struct SharedHighlight {
    id: Id,
    slot: ShapeIdx,
    outer: Option<Active>,
}

impl SharedHighlight {
    /// From here on, the plain controls added to `ui` share one highlight.
    pub(crate) fn begin(ui: &egui::Ui, id: Id) -> Self {
        // Its place in the drawing, under the controls still to come.
        let slot = ui.painter().add(egui::Shape::Noop);
        let layer = ui.layer_id();
        let outer = ui.ctx().data_mut(|d| {
            d.insert_temp(id.with("lit"), Vec::<Lit>::new());
            let outer = d.get_temp::<Option<Active>>(active_id()).flatten();
            d.insert_temp(active_id(), Some(Active { id, layer }));
            outer
        });
        Self { id, slot, outer }
    }

    /// How the glass `rect` under highlight `id` should answer the pointer:
    /// one piece of glass — the light follows the pointer along all of it,
    /// and a press swells it a little — not a panel with buttons on it.
    pub(crate) fn glass_interaction(ctx: &egui::Context, id: Id, rect: Rect) -> Interaction {
        let Some(touch) = ctx.data(|d| d.get_temp::<Touch>(id.with("touch"))) else {
            return Interaction::rest();
        };
        Interaction {
            hover: touch.hover,
            press: touch.press * PILL_PRESS,
            proximity: touch.hover,
            pointer: touch.pointer.map(|at| at - rect.center()),
            ..Interaction::rest()
        }
    }

    /// Draws the highlight under whichever control the pointer is on — a
    /// soft light that flows between them, which lifts into a clear lens
    /// over the control while it is pressed.
    pub(crate) fn end(self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let id = self.id;
        let lit: Vec<Lit> = ctx
            .data_mut(|d| {
                d.insert_temp(active_id(), self.outer);
                d.remove_temp::<Vec<Lit>>(id.with("lit"))
            })
            .unwrap_or_default();
        let on = lit
            .iter()
            .copied()
            .filter(|lit| lit.hover + lit.press > 0.01)
            .max_by(|a, b| (a.hover + a.press).total_cmp(&(b.hover + b.press)));
        let pointer = ctx.pointer_hover_pos();
        ctx.data_mut(|d| {
            d.insert_temp(
                id.with("touch"),
                Touch {
                    hover: on.map_or(0.0, |lit| lit.hover),
                    press: on.map_or(0.0, |lit| lit.press),
                    pointer,
                },
            );
        });
        // Where it is, kept while it fades out.
        let target_id = id.with("target");
        let target = match on {
            Some(lit) => {
                ctx.data_mut(|d| d.insert_temp(target_id, lit.rect));
                Some(lit.rect)
            }
            None => ctx.data(|d| d.get_temp::<Rect>(target_id)),
        };
        let Some(target) = target else {
            return;
        };
        let shown_id = id.with("shown");
        let was_shown = motion::current(&ctx, shown_id).map_or(0.0, |(value, _)| value);
        let shown = motion::animate(
            &ctx,
            shown_id,
            if on.is_some() { 1.0 } else { 0.0 },
            Preset::Hover,
        )
        .clamp(0.0, 1.0);
        let (left_id, right_id) = (id.with("left"), id.with("right"));
        if was_shown < 0.02 {
            // Coming up from nothing: where the pointer is, not sliding in
            // from where it last was.
            motion::set(&ctx, left_id, target.left());
            motion::set(&ctx, right_id, target.right());
        }
        // The edge it moves towards leads; the other follows — so it
        // stretches as it flows from one control to the next.
        let now_mid = 0.5
            * (motion::current(&ctx, left_id).map_or(target.left(), |(v, _)| v)
                + motion::current(&ctx, right_id).map_or(target.right(), |(v, _)| v));
        let rightward = target.center().x >= now_mid;
        let (lead, follow) = (Preset::Snappy, Preset::Smooth);
        let left = motion::animate(
            &ctx,
            left_id,
            target.left(),
            if rightward { follow } else { lead },
        );
        let right = motion::animate(
            &ctx,
            right_id,
            target.right(),
            if rightward { lead } else { follow },
        );
        let press = on.map_or(0.0, |lit| lit.press);
        let body = Rect::from_min_max(
            egui::pos2(left.min(right), target.top()),
            egui::pos2(right.max(left), target.bottom()),
        )
        .expand(1.5 * press);
        // Held: the light lifts into a clear lens over the control, drawn
        // over it so the lens bends it — as the tab bar's pill does.
        let lifted = motion::animate(
            &ctx,
            id.with("lifted"),
            if press > 0.3 { 1.0 } else { 0.0 },
            Preset::Press,
        )
        .clamp(0.0, 1.0);
        let strength = (26.0 + 22.0 * press) * shown * (1.0 - lifted);
        if strength >= 0.5 {
            ui.painter().set(
                self.slot,
                egui::Shape::rect_filled(
                    body,
                    body.height() * 0.5,
                    egui::Color32::from_white_alpha(material::to_u8(strength)),
                ),
            );
        }
        if lifted > 0.01 {
            let lens = body.expand(LENS_GROW * lifted);
            let ix = Interaction {
                hover: 1.0,
                proximity: 1.0,
                pointer: pointer.map(|at| at - lens.center()),
                ..Interaction::rest()
            };
            let _ =
                material::knob_lens(ui, id.with("lens"), lens, lens.height() * 0.5, lifted, &ix);
        }
    }
}

/// A plain control at `rect` with `ix`, on `layer`: lights the shared
/// highlight being gathered there, if any, rather than itself. Whether it
/// did.
pub(crate) fn share_highlight(
    ctx: &egui::Context,
    layer: LayerId,
    rect: Rect,
    ix: &Interaction,
) -> bool {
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
        d.get_temp_mut_or_default::<Vec<Lit>>(active.id.with("lit"))
            .push(Lit {
                rect,
                hover: ix.hover,
                press: ix.press.clamp(0.0, 1.0),
            });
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
            let ix = SharedHighlight::glass_interaction(ui.ctx(), id.with("highlight"), rect);
            let _ = Liquid::new(Glass::Standard).paint(ui, id, rect, &ix);
        }

        let inner = ui.allocate_ui_with_layout(
            Vec2::new(0.0, toolbar::HEIGHT),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_min_height(toolbar::HEIGHT);
                ui.spacing_mut().item_spacing.x = toolbar::GAP;
                ui.add_space(toolbar::PAD);
                let shared = SharedHighlight::begin(ui, id.with("highlight"));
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
