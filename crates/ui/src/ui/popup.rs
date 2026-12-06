//! Everything that floats over the page: the glass panel a list, a popover,
//! a tooltip and a dialog are made of ([`panel`]), how such a panel comes and
//! goes ([`presence`]), where it is put, and — in `list` and `item` — the
//! list a [`Menu`] and a [`Select`] drop down.
//!
//! **The panel** is [`Glass::Regular`]: it carries words and floats over
//! other things, so it is never clearer than `menu::MIN_FROST` (words
//! behind a clearer list collide with its rows), and it dims what shows
//! through it as much as the page under it needs.
//!
//! **Where it goes.** A panel belongs to the control that opened it (its
//! *anchor*) and grows out of it — Apple: "buttons fluidly morph into menus
//! and popovers". It is placed once, when it opens; from then on it keeps
//! that place relative to its anchor, so it scrolls with the page, and it
//! closes once its anchor is out of sight. A panel beside its control
//! reaches from it towards the side with more room ([`place_beside`]).
//!
//! [`Menu`]: crate::ui::components::Menu
//! [`Select`]: crate::ui::components::Select

mod item;
mod list;

use eframe::egui::{self, Id, Rect, Vec2, pos2};

use super::material::{Body, Glass, Liquid};
use super::motion::{self, Preset};
use super::state::Interaction;
use super::tokens::{menu, popover};

pub use item::{Item, Rows};
#[cfg(test)]
pub use list::offset_of;
pub use list::{List, is_open, keep_arrows, set_open, show, show_arriving, show_beside, shown};

/// The body of anything that floats over the page with text on it — a
/// drop-down list, a popover, a tooltip, a dialog. `presence` is how far it
/// has arrived.
pub fn panel(
    ui: &mut egui::Ui,
    id: Id,
    rect: Rect,
    radius: f32,
    presence: motion::Presence,
) -> Body {
    Liquid::new(Glass::Regular)
        .radius(radius)
        .appear(presence.progress)
        .opacity(presence.opacity)
        // Dimmed for what is under it only once it has (nearly) arrived:
        // while it grows across the page, its few reads of what is under
        // it cross switches and pictures, and the whole panel would flash
        // darker and back.
        .adapting(ramp(presence.progress, 0.85, 1.0))
        .shadow(menu::SHADOW)
        .min_frost(menu::MIN_FROST)
        .paint(ui, id, rect, &Interaction::rest())
}

/// The layer anything floating is drawn on. Always this, never
/// `Area::new`: egui fades a new area in by itself, and glass under that
/// fade is drawn half see-through, so for its first frames the page's own
/// words show sharp through a frosted panel. Everything floating comes and
/// goes by its own presence instead.
#[expect(clippy::disallowed_methods, reason = "the one place an area is made")]
pub fn area(id: Id) -> egui::Area {
    egui::Area::new(id).fade_in(false)
}

/// How a floating panel comes and goes: it pops up quickly, and leaves
/// quicker still. Every popover and dialog asks here, so they all move
/// alike. (A list that opens from a button moves differently: see
/// [`morph`].)
#[must_use]
pub fn presence(ctx: &egui::Context, id: Id, open: bool) -> motion::Presence {
    arrival(ctx, id, open, Preset::Pop, Preset::FadeQuick)
}

/// How a list comes out of its button and goes back into it: the button
/// itself opens into the list, and the list closes back into the button,
/// on the same spring both ways — Apple's own for this, in iOS 26
/// ("buttons fluidly morph into menus"). The curve is Apple's published
/// `.snappy`; nothing shorter is published for menus.
#[must_use]
pub fn morph(ctx: &egui::Context, id: Id, open: bool) -> motion::Presence {
    arrival(ctx, id, open, Preset::Snappy, Preset::Snappy)
}

/// Like [`presence`], arriving on `arrive` and leaving on `leave`. Leaving
/// is arriving run backwards — the panel goes back into what it came out
/// of — at its own pace.
#[must_use]
pub fn arrival(
    ctx: &egui::Context,
    id: Id,
    open: bool,
    arrive: Preset,
    leave: Preset,
) -> motion::Presence {
    motion::presence(ctx, id, open, if open { arrive } else { leave })
}

/// `value` as a part of the way from `from` to `to`, eased at both ends.
#[must_use]
pub fn ramp(value: f32, from: f32, to: f32) -> f32 {
    let t = ((value - from) / (to - from).max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How visible what is on a panel is, for its presence: there in full by
/// the time the panel is half grown, so that what the growing panel
/// uncovers is already itself and not still fading up.
#[must_use]
pub fn fade_of(presence: motion::Presence) -> f32 {
    presence.opacity * ramp(presence.progress, 0.0, 0.5)
}

/// Where a panel `size` big goes that opens at the point `anchor` on a
/// screen `screen` (a right-click menu): below the point and reaching right
/// from it; above it when there is no room below but there is above; and
/// always inside the screen.
#[must_use]
fn place(anchor: Rect, size: Vec2, screen: Rect) -> Rect {
    place_keeping(anchor, size, screen, menu::MARGIN, anchor.left())
}

/// Where a panel `size` big goes that opens beside the control `anchor` —
/// a menu under its button, a popover: below it (above it when only above
/// has room), keeping `margin` from the screen's edges, and reaching out
/// from the control towards the side of the screen with more room. A
/// control in the right half has the panel's right edge on its own and
/// the panel reaching left; one in the left half, the left edges lined up.
/// Lined up with the left edge alone, a panel from a control near the
/// right edge (the toolbar's, a library's Filter chip) was pushed back
/// against the window's edge and no longer seemed to come from its control.
#[must_use]
pub fn place_beside(anchor: Rect, size: Vec2, screen: Rect, margin: f32) -> Rect {
    let left = if anchor.center().x > screen.center().x {
        anchor.right() - size.x
    } else {
        anchor.left()
    };
    place_keeping(anchor, size, screen, margin, left)
}

/// A panel `size` big below `anchor` (above it when only above has room),
/// its left edge at `left` as far as `margin` from the screen's edges
/// allows.
#[must_use]
fn place_keeping(anchor: Rect, size: Vec2, screen: Rect, margin: f32, left: f32) -> Rect {
    let below = anchor.bottom() + menu::GAP;
    let above = anchor.top() - menu::GAP - size.y;
    let fits_below = below + size.y <= screen.bottom() - margin;
    let top = if fits_below || above < screen.top() + margin {
        below
    } else {
        above
    };
    let left = left
        .min(screen.right() - margin - size.x)
        .max(screen.left() + margin);
    Rect::from_min_size(pos2(left, top), size)
}

/// Where a list `size` big goes that opens out of its button: over the
/// button, with the button's corner for its own — its top left, or, with
/// no room to the right or below, whichever corner there is room from.
/// Kept inside the screen.
#[must_use]
fn place_from(anchor: Rect, size: Vec2, screen: Rect) -> Rect {
    let left = if anchor.left() + size.x <= screen.right() - menu::MARGIN {
        anchor.left()
    } else {
        anchor.right() - size.x
    };
    let top = if anchor.top() + size.y <= screen.bottom() - menu::MARGIN {
        anchor.top()
    } else {
        anchor.bottom() - size.y
    };
    Rect::from_min_size(
        pos2(
            left.min(screen.right() - menu::MARGIN - size.x)
                .max(screen.left() + menu::MARGIN),
            top.min(screen.bottom() - menu::MARGIN - size.y)
                .max(screen.top() + menu::MARGIN),
        ),
        size,
    )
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

/// Like [`place`], with the panel centred on its anchor — for a tooltip,
/// which is small enough to sit centred under its control.
#[must_use]
pub fn place_centred(anchor: Rect, size: Vec2, screen: Rect) -> Rect {
    let left = anchor.center().x - size.x * 0.5;
    place_keeping(anchor, size, screen, popover::MARGIN, left)
}

/// The panel part-way through growing out of its anchor: the anchor's own
/// rectangle at `progress` 0, the whole panel at 1.
#[must_use]
pub fn grown(anchor: Rect, full: Rect, progress: f32) -> Rect {
    let t = progress.clamp(0.0, 1.0);
    Rect::from_min_max(anchor.min.lerp(full.min, t), anchor.max.lerp(full.max, t))
}

/// The panel part-way through unrolling from the edge of it that is next
/// to its anchor — for a panel that opens *beside* what opened it (a menu
/// under its button, a popover), where [`grown`] would carry it across the
/// button on its way. It starts as a line as wide as the anchor, on the
/// panel's near edge, and grows away from the anchor and out to its width.
#[must_use]
pub fn unrolled(anchor: Rect, full: Rect, progress: f32) -> Rect {
    let t = progress.clamp(0.0, 1.0);
    let lerp = |a: f32, b: f32| a + (b - a) * t;
    let width = anchor.width().min(full.width());
    let start = anchor.left().min(full.right() - width).max(full.left());
    let (left, right) = (lerp(start, full.left()), lerp(start + width, full.right()));
    let height = full.height() * t;
    if full.center().y >= anchor.center().y {
        Rect::from_min_max(pos2(left, full.top()), pos2(right, full.top() + height))
    } else {
        Rect::from_min_max(
            pos2(left, full.bottom() - height),
            pos2(right, full.bottom()),
        )
    }
}

/// The corner radius to go with [`grown`]: the anchor's capsule at 0, the
/// panel's own corner at 1.
#[must_use]
pub fn grown_radius(anchor: Rect, radius: f32, progress: f32) -> f32 {
    let t = progress.clamp(0.0, 1.0);
    let capsule = anchor.height() * 0.5;
    capsule + (radius - capsule) * t
}

/// Whether a floating panel should give up because the control it belongs
/// to can no longer be seen — scrolled out of the visible area `visible`.
#[must_use]
pub fn out_of_sight(anchor: Rect, visible: Rect) -> bool {
    !visible.intersects(anchor)
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::vec2;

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

        // At the pointer near the right edge: pulled back inside.
        let right = Rect::from_min_size(pos2(740.0, 50.0), vec2(50.0, 28.0));
        let placed = place(right, size, screen);
        assert!(placed.right() <= screen.right() - menu::MARGIN + 1e-3);

        // No room either way (a very short window): below, as a default.
        let short = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 120.0));
        let anchor = Rect::from_min_size(pos2(100.0, 40.0), vec2(120.0, 28.0));
        assert!(place(anchor, size, short).top() > anchor.bottom());
    }

    #[test]
    fn a_panel_beside_its_control_reaches_from_it_towards_the_room() {
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
        let size = vec2(300.0, 200.0);
        // A control at the top right (the toolbar's): the panel's right
        // edge on the control's, reaching left — not pushed to the
        // window's edge.
        let right = Rect::from_min_size(pos2(700.0, 12.0), vec2(36.0, 44.0));
        let placed = place_beside(right, size, screen, menu::MARGIN);
        assert!((placed.right() - right.right()).abs() < 1e-3);
        assert!((placed.top() - (right.bottom() + menu::GAP)).abs() < 1e-3);
        // One at the left: the left edges lined up.
        let left = Rect::from_min_size(pos2(40.0, 12.0), vec2(36.0, 44.0));
        let placed = place_beside(left, size, screen, menu::MARGIN);
        assert!((placed.left() - left.left()).abs() < 1e-3);
        // Hard against an edge: kept the margin from it.
        let edge = Rect::from_min_size(pos2(780.0, 12.0), vec2(20.0, 44.0));
        let placed = place_beside(edge, size, screen, menu::MARGIN);
        assert!(placed.right() <= screen.right() - menu::MARGIN + 1e-3);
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
