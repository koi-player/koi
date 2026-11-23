//! A floating list of rows on frosted glass: what a [`Menu`] and a
//! [`Select`] drop down.
//!
//! The list belongs to the control that opened it (its *anchor*). It floats
//! above everything, below the anchor — or above it when there is no room
//! below. It closes when a row is chosen, when the pointer is pressed
//! anywhere else, and on Escape or Tab. While it is open the anchor keeps
//! the keyboard: the arrow keys, Home and End move a highlight, Enter or
//! Space chooses the highlighted row.
//!
//! The glass is frosted whatever the app's glass setting says — a panel
//! with text on it has to stay readable over anything (Apple's menus are
//! the same).
//!
//! [`Menu`]: crate::ui::components::Menu
//! [`Select`]: crate::ui::components::Select

use eframe::egui::{
    self, Align2, Area, Color32, EventFilter, Id, Key, Order, Rect, Sense, Vec2, pos2,
};

use super::label;
use super::material::{self, Glass, Liquid};
use super::motion::{self, Preset};
use super::state::Interaction;
use super::tokens::{Size, color, menu, text};
use crate::widgets::icon::{self, lucide};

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
                Color32::from_white_alpha(material::to_u8(menu::HIGHLIGHT * fade)),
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
    let rect = place(anchor, Vec2::new(width, height), ctx.content_rect());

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
            None => {}
        }
    }

    let pointer_moved = ctx.input(|i| i.pointer.delta() != Vec2::ZERO);
    let fade = presence.opacity * presence.progress.clamp(0.0, 1.0);
    let area = Area::new(id.with("popup-area"))
        .order(Order::Foreground)
        .fixed_pos(rect.min)
        .interactable(now.open)
        .show(&ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(rect.size(), Sense::hover());
            let _ = Liquid::new(Glass::Frosted)
                .radius(menu::RADIUS)
                .appear(presence.progress)
                .opacity(presence.opacity)
                .shadow(menu::SHADOW)
                .paint(ui, id.with("popup-glass"), rect, &Interaction::rest());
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
