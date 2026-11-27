//! Everything that floats over the page: the glass panel a list, a popover,
//! a tooltip and a dialog are made of ([`panel`]), how such a panel comes and
//! goes ([`presence`]), where it is put, and — in `list` and `item` — the
//! list a [`Menu`] and a [`Select`] drop down.
//!
//! **The panel** is [`Glass::Panel`]: glass that follows the app's glass
//! setting but is never perfectly clear, because it carries text and floats
//! over other text. A darkening is added while the setting is near clear,
//! and fades out as it nears frosted.
//!
//! **Where it goes.** A panel belongs to the control that opened it (its
//! *anchor*) and grows out of it — Apple: "buttons fluidly morph into menus
//! and popovers". It is placed once, when it opens; from then on it keeps
//! that place relative to its anchor, so it scrolls with the page, and it
//! closes once its anchor is out of sight.
//!
//! [`Menu`]: crate::ui::components::Menu
//! [`Select`]: crate::ui::components::Select

mod item;
mod list;

use eframe::egui::{self, Color32, Id, Rect, Vec2, pos2};

use super::material::{self, Body, Glass, Liquid};
use super::motion::{self, Preset};
use super::state::Interaction;
use super::tokens::menu;

pub(crate) use item::{Item, Rows};
#[cfg(test)]
pub(crate) use list::offset_of;
pub(crate) use list::{List, is_open, keep_arrows, set_open, show, show_arriving, show_beside};

/// The body of anything that floats over the page with text on it — a
/// drop-down list, a popover, a tooltip, a dialog. `presence` is how far it
/// has arrived.
pub(crate) fn panel(
    ui: &mut egui::Ui,
    id: Id,
    rect: Rect,
    radius: f32,
    presence: motion::Presence,
) -> Body {
    let body = Liquid::new(Glass::Panel)
        .radius(radius)
        .appear(presence.progress)
        .opacity(presence.opacity)
        .shadow(menu::SHADOW)
        .paint(ui, id, rect, &Interaction::rest());
    let clear = 1.0 - material::glassiness(ui.ctx());
    let dim = menu::CLEAR_DIM * clear * fade_of(presence);
    if dim > 0.0 {
        // Inside the rim, so the hairline of light on the edge stays.
        ui.painter().rect_filled(
            body.rect.shrink(1.0),
            (body.radius - 1.0).max(0.0),
            Color32::from_black_alpha(material::to_u8(255.0 * dim)),
        );
    }
    body
}

/// How a floating panel comes and goes: it pops up quickly, and leaves
/// quicker still — something dismissed should be gone at once. Every list,
/// popover and dialog asks here, so they all move alike.
#[must_use]
pub(crate) fn presence(ctx: &egui::Context, id: Id, open: bool) -> motion::Presence {
    arrival(ctx, id, open, Preset::Pop)
}

/// Like [`presence`], arriving on `arrive` — [`Preset::PopQuick`] for a
/// menu that opens at the pointer.
#[must_use]
pub(crate) fn arrival(ctx: &egui::Context, id: Id, open: bool, arrive: Preset) -> motion::Presence {
    let preset = if open { arrive } else { Preset::FadeQuick };
    motion::presence(ctx, id, open, preset)
}

/// How visible what is on a panel is, for its presence.
#[must_use]
pub(crate) fn fade_of(presence: motion::Presence) -> f32 {
    presence.opacity * presence.progress.clamp(0.0, 1.0)
}

/// Where a panel `size` big goes for an anchor at `anchor` on a screen
/// `screen`: below the anchor and lined up with its left edge; above it when
/// there is no room below but there is above; and always inside the screen.
#[must_use]
fn place(anchor: Rect, size: Vec2, screen: Rect) -> Rect {
    let below = anchor.bottom() + menu::GAP;
    let above = anchor.top() - menu::GAP - size.y;
    let fits_below = below + size.y <= screen.bottom() - menu::MARGIN;
    let top = if fits_below || above < screen.top() + menu::MARGIN {
        below
    } else {
        above
    };
    let left = anchor
        .left()
        .min(screen.right() - menu::MARGIN - size.x)
        .max(screen.left() + menu::MARGIN);
    Rect::from_min_size(pos2(left, top), size)
}

/// Where a list `size` big goes so that the point `row_centre` down from
/// its top lies over the middle of `anchor` — how a pop-up button opens,
/// with the current choice where the pointer already is. Kept inside the
/// screen.
#[must_use]
fn place_over(anchor: Rect, size: Vec2, screen: Rect, row_centre: f32) -> Rect {
    let top = (anchor.center().y - row_centre)
        .min(screen.bottom() - menu::MARGIN - size.y)
        .max(screen.top() + menu::MARGIN);
    let left = anchor
        .left()
        .min(screen.right() - menu::MARGIN - size.x)
        .max(screen.left() + menu::MARGIN);
    Rect::from_min_size(pos2(left, top), size)
}

/// Like [`place`], with the panel centred on its anchor rather than lined
/// up with its left edge — for a popover or a tooltip.
#[must_use]
pub(crate) fn place_centred(anchor: Rect, size: Vec2, screen: Rect) -> Rect {
    let centred = Rect::from_min_max(
        pos2(anchor.center().x - size.x * 0.5, anchor.top()),
        pos2(anchor.center().x + size.x * 0.5, anchor.bottom()),
    );
    place(centred, size, screen)
}

/// The panel part-way through growing out of its anchor: the anchor's own
/// rectangle at `progress` 0, the whole panel at 1.
#[must_use]
pub(crate) fn grown(anchor: Rect, full: Rect, progress: f32) -> Rect {
    let t = progress.clamp(0.0, 1.0);
    Rect::from_min_max(anchor.min.lerp(full.min, t), anchor.max.lerp(full.max, t))
}

/// The corner radius to go with [`grown`]: the anchor's capsule at 0, the
/// panel's own corner at 1.
#[must_use]
pub(crate) fn grown_radius(anchor: Rect, radius: f32, progress: f32) -> f32 {
    let t = progress.clamp(0.0, 1.0);
    let capsule = anchor.height() * 0.5;
    capsule + (radius - capsule) * t
}

/// Whether a floating panel should give up because the control it belongs
/// to can no longer be seen — scrolled out of the visible area `visible`.
#[must_use]
pub(crate) fn out_of_sight(anchor: Rect, visible: Rect) -> bool {
    !visible.intersects(anchor)
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::vec2;

    /// A half-second menu felt slow. What pops up is nearly
    /// there in a tenth of a second, and gone a fifth of a second after it
    /// is dismissed.
    #[test]
    fn a_floating_panel_arrives_quickly_and_leaves_quicker() {
        use crate::ui::testing::Stage;
        let mut stage = Stage::new();
        let id = Id::unique("popup-test");
        // Sixty frames a second: seven frames is a little over a tenth.
        let mut arriving = presence(&stage.ctx, id, false);
        for _ in 0..7 {
            arriving = stage.frame(vec![], |ui| presence(ui.ctx(), id, true));
        }
        assert!(arriving.progress > 0.75, "{arriving:?}");
        for _ in 0..30 {
            stage.frame(vec![], |ui| presence(ui.ctx(), id, true));
        }
        // Dismissed: not a trace left a fifth of a second later.
        let mut leaving = arriving;
        for _ in 0..12 {
            leaving = stage.frame(vec![], |ui| presence(ui.ctx(), id, false));
        }
        assert!(!leaving.visible, "{leaving:?}");
    }

    #[test]
    fn a_list_drops_below_its_anchor_unless_only_above_has_room() {
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
        let size = vec2(160.0, 200.0);
        let high = Rect::from_min_size(pos2(100.0, 50.0), vec2(120.0, 28.0));
        let placed = place(high, size, screen);
        assert!((placed.top() - (high.bottom() + menu::GAP)).abs() < 1e-3);
        assert!((placed.left() - high.left()).abs() < 1e-3);

        // Near the bottom of the window: above the anchor instead.
        let low = Rect::from_min_size(pos2(100.0, 540.0), vec2(120.0, 28.0));
        let placed = place(low, size, screen);
        assert!((placed.bottom() - (low.top() - menu::GAP)).abs() < 1e-3);

        // Near the right edge: pulled back inside.
        let right = Rect::from_min_size(pos2(740.0, 50.0), vec2(50.0, 28.0));
        let placed = place(right, size, screen);
        assert!(placed.right() <= screen.right() - menu::MARGIN + 1e-3);

        // No room either way (a very short window): below, as a default.
        let short = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 120.0));
        let anchor = Rect::from_min_size(pos2(100.0, 40.0), vec2(120.0, 28.0));
        assert!(place(anchor, size, short).top() > anchor.bottom());
    }

    #[test]
    fn a_list_with_a_current_choice_opens_with_that_row_over_its_button() {
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
        let anchor = Rect::from_min_size(pos2(100.0, 300.0), vec2(160.0, 36.0));
        let size = vec2(180.0, 4.0 * menu::ROW + 2.0 * menu::INSET);
        for row in [0.0_f32, 1.0, 2.0, 3.0] {
            let row_centre = menu::INSET + (row + 0.5) * menu::ROW;
            let placed = place_over(anchor, size, screen, row_centre);
            assert!((placed.top() + row_centre - anchor.center().y).abs() < 1e-3);
        }
        // Near the top of the window the list cannot go that high: it
        // stays on screen instead.
        let high = Rect::from_min_size(pos2(100.0, 10.0), vec2(160.0, 36.0));
        let low_row = menu::INSET + 3.5 * menu::ROW;
        assert!(place_over(high, size, screen, low_row).top() >= screen.top());
    }

    #[test]
    fn a_panel_grows_from_its_button_to_its_own_shape() {
        let anchor = Rect::from_min_size(pos2(100.0, 100.0), vec2(120.0, 36.0));
        let full = Rect::from_min_size(pos2(100.0, 142.0), vec2(180.0, 122.0));
        assert_eq!(grown(anchor, full, 0.0), anchor);
        assert_eq!(grown(anchor, full, 1.0), full);
        assert_eq!(
            grown(anchor, full, 1.4),
            full,
            "no overshoot past its shape"
        );
        let half = grown(anchor, full, 0.5);
        assert!(half.width() > anchor.width() && half.width() < full.width());
        assert!((grown_radius(anchor, menu::RADIUS, 0.0) - 18.0).abs() < 1e-3);
        assert!((grown_radius(anchor, menu::RADIUS, 1.0) - menu::RADIUS).abs() < 1e-3);
    }

    #[test]
    fn a_control_scrolled_away_is_out_of_sight_and_a_half_hidden_one_is_not() {
        let visible = Rect::from_min_size(pos2(0.0, 100.0), vec2(800.0, 400.0));
        let inside = Rect::from_min_size(pos2(50.0, 200.0), vec2(160.0, 36.0));
        let half = Rect::from_min_size(pos2(50.0, 80.0), vec2(160.0, 36.0));
        let gone = Rect::from_min_size(pos2(50.0, 20.0), vec2(160.0, 36.0));
        assert!(!out_of_sight(inside, visible));
        assert!(!out_of_sight(half, visible));
        assert!(out_of_sight(gone, visible));
    }
}
