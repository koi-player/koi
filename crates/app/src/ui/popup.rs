//! A floating list of rows on frosted glass: what a [`Menu`] and a
//! [`Select`] drop down.
//!
//! The list belongs to the control that opened it (its *anchor*) and grows
//! out of it — Apple: "buttons fluidly morph into menus and popovers". A
//! list of actions drops below its button (above when there is no room). A
//! list with a current choice opens *over* its button with that choice
//! under the pointer, as a macOS pop-up button does. It closes when a row is
//! chosen, when the pointer is pressed anywhere else, and on Escape or Tab.
//! While it is open the anchor keeps the keyboard: the arrow keys, Home and
//! End move the highlight, typing a letter jumps to a row that starts with
//! it, Enter or Space chooses the highlighted row.
//!
//! What here is Apple's and what is ours is set out in features/0008
//! Appendix G: the behaviour above and the accent-coloured highlight follow
//! macOS; every measurement is ours, because Apple publishes none.
//!
//! The panel is the app's standard glass and follows the glass setting
//! (the owner's choice). Clear glass alone cannot keep text readable over
//! whatever happens to be behind it, so [`panel`] darkens what is behind a
//! clear panel; the more frosted the setting, the less it does.
//!
//! [`Menu`]: crate::ui::components::Menu
//! [`Select`]: crate::ui::components::Select

use eframe::egui::{
    self, Align2, Area, Color32, Event, EventFilter, Id, Key, Order, Rect, Sense, Vec2, pos2,
};

use super::label;
use super::material::{self, Body, Glass, Liquid};
use super::motion::{self, Preset};
use super::state::Interaction;
use super::tokens::{Size, color, menu, text};
use crate::widgets::icon::{self, lucide};

/// The body of anything that floats over the page with text on it — a
/// drop-down list, a popover, a tooltip, a dialog: the app's standard
/// glass, with a shadow, darkened behind for as long as the glass is clear.
/// `progress` and `opacity` are a [`motion::Presence`]'s.
pub(crate) fn panel(
    ui: &mut egui::Ui,
    id: Id,
    rect: Rect,
    radius: f32,
    presence: motion::Presence,
) -> Body {
    let body = Liquid::new(Glass::Standard)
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

/// How visible what is on a panel is, for its presence.
#[must_use]
pub(crate) fn fade_of(presence: motion::Presence) -> f32 {
    presence.opacity * presence.progress.clamp(0.0, 1.0)
}

/// What a list remembers between frames.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct State {
    open: bool,
    /// The row the keyboard or the pointer is on.
    highlight: Option<usize>,
}

fn state(ctx: &egui::Context, id: Id) -> State {
    ctx.data(|d| d.get_temp::<State>(id.with("popup")))
        .unwrap_or_default()
}

fn set_state(ctx: &egui::Context, id: Id, state: State) {
    ctx.data_mut(|d| d.insert_temp(id.with("popup"), state));
}

/// Whether the list of the anchor `id` is open.
#[must_use]
pub(crate) fn is_open(ctx: &egui::Context, id: Id) -> bool {
    state(ctx, id).open
}

/// Opens the list of the anchor `id` with `highlight` on a row, or closes it.
pub(crate) fn set_open(ctx: &egui::Context, id: Id, open: bool, highlight: Option<usize>) {
    set_state(
        ctx,
        id,
        State {
            open,
            highlight: highlight.filter(|_| open),
        },
    );
    ctx.request_repaint();
}

/// Keeps the up and down arrow keys for the focused anchor `id`, so that
/// pressing one opens its list rather than moving keyboard focus to the
/// control below. Call it on every frame the anchor has focus.
pub(crate) fn keep_arrows(ui: &egui::Ui, id: Id) {
    ui.memory_mut(|memory| {
        memory.set_focus_lock_filter(
            id,
            EventFilter {
                vertical_arrows: true,
                ..EventFilter::default()
            },
        );
    });
}

/// The rows of a list.
#[derive(Clone, Copy, Debug)]
pub(crate) struct List<'a> {
    pub(crate) items: &'a [&'a str],
    /// The row shown with a check mark — the current choice of a select.
    /// `None` for a menu of actions, which has no check column at all.
    pub(crate) checked: Option<usize>,
}

/// A key that acts on an open list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    Down,
    Up,
    First,
    Last,
    Choose,
    Close,
}

impl Act {
    fn read(ctx: &egui::Context) -> Option<Self> {
        ctx.input(|i| {
            [
                (Key::Escape, Self::Close),
                (Key::Tab, Self::Close),
                (Key::Enter, Self::Choose),
                (Key::Space, Self::Choose),
                (Key::ArrowDown, Self::Down),
                (Key::ArrowUp, Self::Up),
                (Key::Home, Self::First),
                (Key::End, Self::Last),
            ]
            .into_iter()
            .find_map(|(key, act)| i.key_pressed(key).then_some(act))
        })
    }
}

/// Where the highlight goes for a movement key in a list of `count` rows.
/// It stops at the ends; from nowhere, Down starts at the top and Up at the
/// bottom.
fn moved(highlight: Option<usize>, count: usize, act: Act) -> Option<usize> {
    let last = count.checked_sub(1)?;
    Some(match (act, highlight) {
        (Act::First, _) | (Act::Down, None) => 0,
        (Act::Last, _) | (Act::Up, None) => last,
        (Act::Down, Some(row)) => (row + 1).min(last),
        (Act::Up, Some(row)) => row.saturating_sub(1),
        (Act::Choose | Act::Close, row) => return row,
    })
}

/// Where a list `size` big goes for an anchor at `anchor` on a screen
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

/// Where a list `size` big goes so that its row `row` lies over `anchor` —
/// how a pop-up button opens, with the current choice where the pointer
/// already is. Kept inside the screen.
#[must_use]
fn place_over(anchor: Rect, size: Vec2, screen: Rect, row: usize) -> Rect {
    #[allow(clippy::cast_precision_loss, reason = "a handful of rows")]
    let row_centre = menu::INSET + (row as f32 + 0.5) * menu::ROW;
    let top = (anchor.center().y - row_centre)
        .min(screen.bottom() - menu::MARGIN - size.y)
        .max(screen.top() + menu::MARGIN);
    let left = anchor
        .left()
        .min(screen.right() - menu::MARGIN - size.x)
        .max(screen.left() + menu::MARGIN);
    Rect::from_min_size(pos2(left, top), size)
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

/// The row a typed letter jumps to: the next one after `highlight` whose
/// words start with it, going round to the top; `None` if no row does.
#[must_use]
fn type_select(items: &[&str], highlight: Option<usize>, typed: char) -> Option<usize> {
    let starts = |item: &&str| {
        item.chars()
            .next()
            .is_some_and(|first| first.to_lowercase().eq(typed.to_lowercase()))
    };
    let from = highlight.map_or(0, |row| row + 1);
    (from..items.len())
        .chain(0..from.min(items.len()))
        .find(|index| items.get(*index).is_some_and(starts))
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

/// Draws the rows of a list inside `rect` and takes the pointer's part in
/// it: the row under a moving pointer is highlighted, a pressed row is
/// returned as chosen.
#[allow(
    clippy::too_many_arguments,
    reason = "one list's worth of layout and state, passed once"
)]
fn rows(
    ui: &egui::Ui,
    id: Id,
    rect: Rect,
    list: &List<'_>,
    font: &egui::FontId,
    fade: f32,
    pointer_moved: bool,
    now: &mut State,
) -> Option<usize> {
    let mark = list
        .checked
        .map_or(0.0, |_| Size::Small.icon() + menu::MARK_GAP);
    let painter = ui.painter().clone();
    let ink = color::TEXT.gamma_multiply(fade);
    let mut chosen = None;
    for (index, item) in list.items.iter().enumerate() {
        #[allow(clippy::cast_precision_loss, reason = "a handful of rows")]
        let top = rect.top() + menu::INSET + index as f32 * menu::ROW;
        let row = Rect::from_min_size(
            pos2(rect.left() + menu::INSET, top),
            Vec2::new(rect.width() - 2.0 * menu::INSET, menu::ROW),
        );
        // A row is pressed, never focused: the anchor keeps focus.
        let response = ui.interact(row, id.with(("popup-row", index)), Sense::CLICK);
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            if pointer_moved {
                now.highlight = Some(index);
            }
        }
        if response.clicked() {
            chosen = Some(index);
        }
        if now.highlight == Some(index) {
            painter.rect_filled(
                row,
                menu::HIGHLIGHT_RADIUS,
                color::ACCENT.gamma_multiply(fade),
            );
        }
        if list.checked == Some(index) {
            label::draw(
                &painter,
                pos2(row.left() + menu::PAD_X, row.center().y),
                Align2::LEFT_CENTER,
                &lucide::CHECK.to_string(),
                icon::font(Size::Small.icon()),
                ink,
            );
        }
        label::draw(
            &painter,
            pos2(row.left() + menu::PAD_X + mark, row.center().y),
            Align2::LEFT_CENTER,
            item,
            font.clone(),
            ink,
        );
    }
    chosen
}

/// Draws the list of the anchor `id` (occupying `anchor`) while it is open
/// or closing, and handles its keys and clicks. Returns the row chosen on
/// this frame; the list has then been closed.
pub(crate) fn show(ui: &egui::Ui, id: Id, anchor: Rect, list: &List<'_>) -> Option<usize> {
    let ctx = ui.ctx().clone();
    let mut now = state(&ctx, id);
    let before = now;
    let presence = motion::presence(&ctx, id.with("popup-presence"), now.open, Preset::Snappy);
    if !presence.visible {
        return None;
    }

    let font = text::body();
    let widest = list
        .items
        .iter()
        .map(|item| label::measure(ui, item, font.clone()).x)
        .fold(0.0_f32, f32::max);
    let mark = list
        .checked
        .map_or(0.0, |_| Size::Small.icon() + menu::MARK_GAP);
    let width = (widest + mark + 2.0 * (menu::PAD_X + menu::INSET)).max(anchor.width());
    #[allow(clippy::cast_precision_loss, reason = "a handful of rows")]
    let height = list.items.len() as f32 * menu::ROW + 2.0 * menu::INSET;
    let size = Vec2::new(width, height);
    let rect = match list.checked {
        Some(row) => place_over(anchor, size, ctx.content_rect(), row),
        None => place(anchor, size, ctx.content_rect()),
    };

    let mut chosen = None;
    if now.open {
        // The anchor keeps the keyboard while its list is open.
        ui.memory_mut(|memory| {
            memory.set_focus_lock_filter(
                id,
                EventFilter {
                    vertical_arrows: true,
                    escape: true,
                    ..EventFilter::default()
                },
            );
        });
        match Act::read(&ctx) {
            Some(Act::Close) => now.open = false,
            Some(Act::Choose) => chosen = now.highlight,
            Some(act) => now.highlight = moved(now.highlight, list.items.len(), act),
            None => {
                // A typed letter jumps to a row that starts with it.
                let typed = ctx.input(|i| {
                    i.events.iter().find_map(|event| match event {
                        Event::Text(text) => text.chars().next().filter(|c| !c.is_whitespace()),
                        _ => None,
                    })
                });
                if let Some(row) = typed.and_then(|c| type_select(list.items, now.highlight, c)) {
                    now.highlight = Some(row);
                }
            }
        }
    }

    let pointer_moved = ctx.input(|i| i.pointer.delta() != Vec2::ZERO);
    let fade = fade_of(presence);
    let area = Area::new(id.with("popup-area"))
        .order(Order::Foreground)
        .fixed_pos(rect.min)
        .interactable(now.open)
        .show(&ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(rect.size(), Sense::hover());
            // The panel grows out of the control that opened it; the rows
            // are where they will end up, and come into view as it grows.
            let body = grown(anchor, rect, presence.progress);
            let corner = grown_radius(anchor, menu::RADIUS, presence.progress);
            let _ = panel(ui, id.with("popup-glass"), body, corner, presence);
            ui.set_clip_rect(body);
            if let Some(row) = rows(ui, id, rect, list, &font, fade, pointer_moved, &mut now) {
                chosen = Some(row);
            }
        });

    // Pressed anywhere else: closed. A press on the anchor itself is the
    // anchor's to handle (it closes an open list too).
    if now.open && area.response.clicked_elsewhere() && !ui.rect_contains_pointer(anchor) {
        now.open = false;
    }
    if chosen.is_some() {
        now.open = false;
    }
    if now != before {
        set_state(&ctx, id, now);
        ctx.request_repaint();
    }
    chosen
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::vec2;

    #[test]
    fn the_highlight_moves_through_the_rows_and_stops_at_the_ends() {
        assert_eq!(moved(None, 3, Act::Down), Some(0));
        assert_eq!(moved(None, 3, Act::Up), Some(2));
        assert_eq!(moved(Some(0), 3, Act::Down), Some(1));
        assert_eq!(moved(Some(2), 3, Act::Down), Some(2), "no wrapping round");
        assert_eq!(moved(Some(0), 3, Act::Up), Some(0));
        assert_eq!(moved(Some(1), 3, Act::First), Some(0));
        assert_eq!(moved(Some(1), 3, Act::Last), Some(2));
        assert_eq!(moved(None, 0, Act::Down), None, "an empty list");
    }

    #[test]
    fn a_list_with_a_current_choice_opens_with_that_row_over_its_button() {
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
        let anchor = Rect::from_min_size(pos2(100.0, 300.0), vec2(160.0, 36.0));
        let size = vec2(180.0, 4.0 * menu::ROW + 2.0 * menu::INSET);
        for row in 0..4_usize {
            let placed = place_over(anchor, size, screen, row);
            #[allow(clippy::cast_precision_loss, reason = "four rows")]
            let row_centre = placed.top() + menu::INSET + (row as f32 + 0.5) * menu::ROW;
            assert!((row_centre - anchor.center().y).abs() < 1e-3, "row {row}");
        }
        // Near the top of the window the list cannot go that high: it
        // stays on screen instead.
        let high = Rect::from_min_size(pos2(100.0, 10.0), vec2(160.0, 36.0));
        assert!(place_over(high, size, screen, 3).top() >= screen.top() + menu::MARGIN - 1e-3);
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
    fn a_typed_letter_jumps_to_the_next_row_that_starts_with_it() {
        let items = ["English", "Dutch", "Danish", "Estonian"];
        assert_eq!(type_select(&items, None, 'd'), Some(1));
        assert_eq!(type_select(&items, Some(1), 'D'), Some(2), "the next one");
        assert_eq!(
            type_select(&items, Some(2), 'd'),
            Some(1),
            "round to the top"
        );
        assert_eq!(type_select(&items, Some(0), 'e'), Some(3));
        assert_eq!(type_select(&items, None, 'x'), None);
        assert_eq!(type_select(&[], None, 'a'), None);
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
}
