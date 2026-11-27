//! The list a [`Menu`] and a [`Select`] drop down: rows on a floating
//! glass panel.
//!
//! A list of actions drops below its button (above when there is no room).
//! A list with a current choice opens *over* its button with that choice
//! under the pointer, as a macOS pop-up button does. Choosing a row does not
//! move it. It closes when a row is chosen, when the pointer is pressed
//! anywhere else, and on Escape or Tab.
//!
//! While it is open the anchor keeps the keyboard: the arrow keys, Home and
//! End move the highlight (skipping separators and rows that are switched
//! off), typing a letter jumps to a row that starts with it, Enter or Space
//! chooses the highlighted row.
//!
//! What here is Apple's and what is ours is set out in features/0008
//! Appendix G: the behaviour above, the row layout (check mark, icon,
//! words, shortcut) and the accent-coloured highlight follow macOS; every
//! measurement is ours, because Apple publishes none.
//!
//! [`Menu`]: crate::ui::components::Menu
//! [`Select`]: crate::ui::components::Select

use eframe::egui::{
    self, Align2, Area, Color32, Event, EventFilter, FontId, Id, Key, Order, Pos2, Rect, Sense,
    Stroke, Vec2, pos2,
};

use super::item::{Item, Rows};
use super::{
    fade_of, grown, grown_radius, out_of_sight, panel, place, place_from, place_over, ramp,
    unrolled,
};
use crate::ui::label;
use crate::ui::motion::{self, Preset};
use crate::ui::tokens::{Size, color, menu, text};
use crate::widgets::icon::{self, lucide};

/// A list to drop down.
#[derive(Clone, Copy, Debug)]
pub(crate) struct List<'a> {
    pub(crate) rows: Rows<'a>,
    /// The row shown with a check mark — the current choice of a select.
    /// `None` for a menu of actions, which has no check column at all.
    pub(crate) checked: Option<usize>,
    /// How far in from its left edge the control's own words start — for a
    /// list that opens over its control (a select): the current choice's
    /// words are put exactly over the control's, so the control seems to
    /// open rather than be covered by something beside it.
    pub(crate) lead: Option<f32>,
}

impl<'a> List<'a> {
    /// A menu of actions: no check column.
    pub(crate) fn actions(rows: Rows<'a>) -> Self {
        Self {
            rows,
            checked: None,
            lead: None,
        }
    }
}

/// What a list remembers between frames.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct State {
    open: bool,
    /// The row the keyboard or the pointer is on.
    highlight: Option<usize>,
    /// Where the list is, measured from its anchor's corner — worked out
    /// once, when it opens, and kept until it has gone.
    offset: Option<Vec2>,
    /// How far a list taller than it shows is scrolled.
    scroll: f32,
    /// Where the pointer was when a click opened the list, until it moves
    /// away: a list out of its button lies over the button, and a second
    /// click in the same place — a double click, or the click that means
    /// "close it again" — must not press whatever row has come under it.
    origin: Option<Pos2>,
}

/// How far the pointer has to move from where it opened a list before a
/// click on a row counts as meant for the row.
const STILL: f32 = 4.0;

fn state(ctx: &egui::Context, id: Id) -> State {
    ctx.data(|d| d.get_temp::<State>(id.with("popup")))
        .unwrap_or_default()
}

fn set_state(ctx: &egui::Context, id: Id, state: State) {
    ctx.data_mut(|d| d.insert_temp(id.with("popup"), state));
}

/// Where the list of the anchor `id` sits, measured from the anchor's
/// corner — for tests.
#[cfg(test)]
pub(crate) fn offset_of(ctx: &egui::Context, id: Id) -> Option<Vec2> {
    state(ctx, id).offset
}

/// How much of the list of the control `id` is there, `0.0` none to
/// `1.0` all of it — for a control whose list opens over it, to hide its
/// own words as the list takes their place.
#[must_use]
pub(crate) fn shown(ctx: &egui::Context, id: Id) -> f32 {
    motion::current(ctx, id.with("popup-presence")).map_or(0.0, |(at, _)| at.clamp(0.0, 1.0))
}

/// Whether the list of the anchor `id` is open.
#[must_use]
pub(crate) fn is_open(ctx: &egui::Context, id: Id) -> bool {
    state(ctx, id).open
}

/// Opens the list of the anchor `id` with `highlight` on a row, or closes it.
pub(crate) fn set_open(ctx: &egui::Context, id: Id, open: bool, highlight: Option<usize>) {
    let before = state(ctx, id);
    set_state(
        ctx,
        id,
        State {
            open,
            highlight: highlight.filter(|_| open),
            // Opening places it afresh; closing leaves it where it is
            // while it goes.
            offset: before.offset.filter(|_| !open),
            scroll: before.scroll,
            origin: if open && ctx.input(|i| i.pointer.any_click()) {
                ctx.pointer_latest_pos()
            } else {
                None
            },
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

/// Where the highlight goes for a movement key, among `count` rows of which
/// `choosable` says which can be chosen. Separators and rows that are
/// switched off are stepped over. It stops at the ends; from nowhere, Down
/// starts at the top and Up at the bottom.
fn moved(
    highlight: Option<usize>,
    count: usize,
    choosable: impl Fn(usize) -> bool,
    act: Act,
) -> Option<usize> {
    let first = (0..count).find(|row| choosable(*row));
    let last = (0..count).rev().find(|row| choosable(*row));
    match (act, highlight) {
        (Act::First, _) | (Act::Down, None) => first,
        (Act::Last, _) | (Act::Up, None) => last,
        (Act::Down, Some(row)) => (row + 1..count).find(|next| choosable(*next)).or(Some(row)),
        (Act::Up, Some(row)) => (0..row.min(count))
            .rev()
            .find(|previous| choosable(*previous))
            .or(Some(row)),
        (Act::Choose | Act::Close, row) => row,
    }
}

/// The row a typed letter jumps to: the next one after `highlight` that can
/// be chosen and whose words start with it, going round to the top; `None`
/// if no row does.
#[must_use]
fn type_select(rows: Rows<'_>, highlight: Option<usize>, typed: char) -> Option<usize> {
    let starts = |index: &usize| {
        rows.get(*index)
            .and_then(|item| item.choosable().map(|row| row.label))
            .and_then(|label| label.chars().next())
            .is_some_and(|first| first.to_lowercase().eq(typed.to_lowercase()))
    };
    let count = rows.len();
    let from = highlight.map_or(0, |row| row + 1).min(count);
    (from..count).chain(0..from).find(starts)
}

/// How a list's rows are laid out: how big it is, where each row starts,
/// and how wide its columns are.
struct Layout {
    /// What shows: at most `menu::MOST_TALL` high and `MOST_WIDE` wide.
    size: Vec2,
    /// How tall all the rows are; more than `size.y` and the list scrolls.
    full: f32,
    /// The top of each item, measured from the list's top.
    tops: Vec<f32>,
    /// Width of the check-mark column and of the icon column (each with its
    /// gap), or nothing when the list has none.
    mark: f32,
    icon: f32,
}

impl Layout {
    fn of(ui: &egui::Ui, list: &List<'_>, font: &FontId, min_width: f32) -> Self {
        let mut tops = Vec::with_capacity(list.rows.len());
        let mut y = menu::INSET;
        let (mut words, mut keys, mut any_icon) = (0.0_f32, 0.0_f32, false);
        for item in list.rows.iter() {
            tops.push(y);
            y += item.height();
            if let Item::Row(row) = item {
                words = words.max(label::measure(ui, row.label, font.clone()).x);
                any_icon |= row.icon.is_some();
                if let Some(shortcut) = row.shortcut {
                    keys = keys.max(label::measure(ui, shortcut, text::caption()).x);
                }
            }
        }
        let column = Size::Small.icon() + menu::MARK_GAP;
        let mark = list.checked.map_or(0.0, |_| column);
        let icon = if any_icon { column } else { 0.0 };
        let shortcut = if keys > 0.0 {
            keys + menu::SHORTCUT_GAP
        } else {
            0.0
        };
        let width = mark + icon + words + shortcut + 2.0 * (menu::PAD_X + menu::INSET);
        Self {
            size: Vec2::new(
                width.max(min_width).min(menu::MOST_WIDE.max(min_width)),
                (y + menu::INSET).min(menu::MOST_TALL),
            ),
            full: y + menu::INSET,
            tops,
            mark,
            icon,
        }
    }

    /// How far down the list the middle of row `row` is.
    fn row_centre(&self, row: usize) -> f32 {
        self.tops.get(row).copied().unwrap_or(menu::INSET) + menu::ROW * 0.5
    }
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
    layout: &Layout,
    font: &FontId,
    fade: f32,
    now: &mut State,
) -> Option<usize> {
    let pointer_moved = ui.input(|i| i.pointer.delta() != Vec2::ZERO);
    let painter = ui.painter().clone();
    let mut chosen = None;
    for (index, item) in list.rows.iter().enumerate() {
        let top = rect.top() + layout.tops.get(index).copied().unwrap_or_default();
        let area = Rect::from_min_size(
            pos2(rect.left() + menu::INSET, top),
            Vec2::new(rect.width() - 2.0 * menu::INSET, item.height()),
        );
        let Item::Row(row) = item else {
            // A hairline between groups, inset to line up with the words.
            painter.hline(
                area.left() + menu::PAD_X..=area.right() - menu::PAD_X,
                area.center().y,
                Stroke::new(1.0, color::SEPARATOR.gamma_multiply(2.0 * fade)),
            );
            continue;
        };
        if row.enabled {
            // A row is pressed, never focused: the anchor keeps focus.
            let response = ui.interact(area, id.with(("popup-row", index)), Sense::CLICK);
            // Named, as every control is: for a screen reader and the
            // scenarios.
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::Role::MenuItem,
                    true,
                    list.checked == Some(index),
                    row.label,
                )
            });
            if response.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                if pointer_moved {
                    now.highlight = Some(index);
                }
            }
            if response.clicked() {
                if now.origin.is_some() {
                    // The pointer has not moved since it opened the list:
                    // this click is for the button the list came out of.
                    now.open = false;
                } else {
                    chosen = Some(index);
                }
            }
        }
        let highlighted = row.enabled && now.highlight == Some(index);
        if highlighted {
            // A soft lift under the pointer; a row that destroys something
            // lifts in its own colour.
            let fill = if row.destructive {
                color::DESTRUCTIVE.gamma_multiply(1.6 * menu::HIGHLIGHT)
            } else {
                Color32::WHITE.gamma_multiply(menu::HIGHLIGHT)
            };
            painter.rect_filled(area, menu::HIGHLIGHT_RADIUS, fill.gamma_multiply(fade));
        }
        let ink = match (row.enabled, row.destructive) {
            (false, _) => color::TEXT_TERTIARY,
            (true, true) => color::DESTRUCTIVE,
            (true, false) => color::TEXT,
        }
        .gamma_multiply(fade);
        let x = marks(
            &painter,
            area,
            layout,
            list.checked == Some(index),
            row.icon,
            ink,
        );
        // Cut short with "…" in a list at its widest.
        let room = area.right() - menu::PAD_X - x;
        label::draw(
            &painter,
            pos2(x, area.center().y),
            Align2::LEFT_CENTER,
            &label::fit(ui, row.label, font, room),
            font.clone(),
            ink,
        );
        if let Some(shortcut) = row.shortcut {
            let quiet = if highlighted {
                color::TEXT_SECONDARY
            } else {
                color::TEXT_TERTIARY
            };
            label::draw(
                &painter,
                pos2(area.right() - menu::PAD_X, area.center().y),
                Align2::RIGHT_CENTER,
                shortcut,
                text::caption(),
                quiet.gamma_multiply(fade),
            );
        }
    }
    chosen
}

/// Draws a row's check (when it is `checked`) and its icon in their
/// columns at the left of `area`. Returns where its words start.
fn marks(
    painter: &egui::Painter,
    area: Rect,
    layout: &Layout,
    checked: bool,
    symbol: Option<char>,
    ink: egui::Color32,
) -> f32 {
    let glyph = Size::Small.icon();
    let mut x = area.left() + menu::PAD_X;
    if checked {
        label::draw(
            painter,
            pos2(x, area.center().y),
            Align2::LEFT_CENTER,
            &lucide::CHECK.to_string(),
            icon::font(glyph),
            ink,
        );
    }
    x += layout.mark;
    if let Some(symbol) = symbol {
        label::draw(
            painter,
            pos2(x, area.center().y),
            Align2::LEFT_CENTER,
            &symbol.to_string(),
            icon::font(glyph),
            ink,
        );
    }
    x + layout.icon
}

/// Scrolls an open list at `rect` that is too long to show whole: the wheel
/// over it, and a row the keyboard moved to (from `keyed_from`) brought
/// into view.
fn scroll(
    ctx: &egui::Context,
    rect: Rect,
    layout: &Layout,
    keyed_from: Option<usize>,
    now: &mut State,
) {
    let most_scroll = (layout.full - layout.size.y).max(0.0);
    // The wheel over the list scrolls it, and nothing under it.
    if ctx.pointer_hover_pos().is_some_and(|p| rect.contains(p)) {
        let wheel = ctx.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta).y);
        now.scroll -= wheel;
    }
    // A row the keyboard moves to is brought into view (only then:
    // done every frame, it would undo the wheel).
    if now.highlight != keyed_from
        && let Some(row) = now.highlight
    {
        let top = layout.tops.get(row).copied().unwrap_or_default();
        let bottom = top + menu::ROW;
        if top - menu::INSET < now.scroll {
            now.scroll = top - menu::INSET;
        } else if bottom + menu::INSET > now.scroll + layout.size.y {
            now.scroll = bottom + menu::INSET - layout.size.y;
        }
    }
    now.scroll = now.scroll.clamp(0.0, most_scroll);
}

/// A thin bar at the right of the list at `rect` that says it scrolls, and
/// how far (`scrolled`, 0..=1).
fn scroll_bar(ui: &egui::Ui, rect: Rect, layout: &Layout, scrolled: f32, fade: f32) {
    let track = rect.shrink(menu::RADIUS * 0.6);
    let part = rect.height() / layout.full;
    let tall = (track.height() * part).max(menu::ROW);
    let top = track.top() + (track.height() - tall) * scrolled;
    let bar = Rect::from_min_size(
        pos2(rect.right() - menu::BAR_INSET - menu::BAR, top),
        Vec2::new(menu::BAR, tall),
    );
    ui.painter().rect_filled(
        bar,
        menu::BAR * 0.5,
        color::TEXT.gamma_multiply(menu::BAR_FILL * fade),
    );
}

/// What the keyboard does to an open list on this frame. Returns the row
/// chosen, if one was.
fn keys(ctx: &egui::Context, list: &List<'_>, now: &mut State) -> Option<usize> {
    let rows = list.rows;
    match Act::read(ctx) {
        Some(Act::Close) => now.open = false,
        Some(Act::Choose) => return now.highlight.filter(|row| rows.choosable(*row)),
        Some(act) => {
            now.highlight = moved(now.highlight, rows.len(), |row| rows.choosable(row), act);
        }
        None => {
            // A typed letter jumps to a row that starts with it.
            let typed = ctx.input(|i| {
                i.events.iter().find_map(|event| match event {
                    Event::Text(text) => text.chars().next().filter(|c| !c.is_whitespace()),
                    _ => None,
                })
            });
            if let Some(row) = typed.and_then(|c| type_select(rows, now.highlight, c)) {
                now.highlight = Some(row);
            }
        }
    }
    None
}

/// Draws the list of the anchor `id` (occupying `anchor`) while it is open
/// or closing, and handles its keys and clicks. Returns the row chosen on
/// this frame; the list has then been closed.
pub(crate) fn show(ui: &egui::Ui, id: Id, anchor: Rect, list: &List<'_>) -> Option<usize> {
    show_as(ui, id, anchor, list, How::FromButton)
}

/// Like [`show`], for a list that opens at the pointer and not out of a
/// button (a right-click menu): it grows from that point, arriving on
/// `arrive` — [`Preset::PopQuick`].
pub(crate) fn show_arriving(
    ui: &egui::Ui,
    id: Id,
    anchor: Rect,
    list: &List<'_>,
    arrive: Preset,
) -> Option<usize> {
    show_as(ui, id, anchor, list, How::AtPointer(arrive))
}

/// Like [`show`], but the list opens beside its anchor (below it, or above
/// it where there is no room) and never over it, ticked row or not: for a
/// button in a bar of controls the list must not cover. It unrolls from
/// its edge nearest the button, and rolls back up when it goes.
pub(crate) fn show_beside(ui: &egui::Ui, id: Id, anchor: Rect, list: &List<'_>) -> Option<usize> {
    show_as(ui, id, anchor, list, How::Beside)
}

/// How a list comes to be where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum How {
    /// Out of the button that opened it, and over it: the button opens
    /// into the list ([`super::morph`]).
    FromButton,
    /// Beside its button, never over it.
    Beside,
    /// At the pointer, where there is no button: it grows from the point,
    /// arriving on this preset.
    AtPointer(Preset),
}

/// Lays the list out and, when it is opening, decides where it goes and
/// how far it is scrolled — once: from then on it is carried with its
/// anchor. Returns the layout and how far the list can scroll.
fn place_once(
    ui: &egui::Ui,
    anchor: Rect,
    list: &List<'_>,
    font: &FontId,
    how: How,
    now: &mut State,
) -> (Layout, f32) {
    // A list over its control is moved left until its words are over the
    // control's, and made that much wider so it still covers the control.
    let lead = list.lead.filter(|_| how == How::FromButton);
    let gutter = lead.map_or(0.0, |lead| {
        let column = list
            .checked
            .map_or(0.0, |_| Size::Small.icon() + menu::MARK_GAP);
        (menu::INSET + menu::PAD_X + column - lead).max(0.0)
    });
    let layout = Layout::of(ui, list, font, anchor.width() + gutter);
    let over = anchor.translate(Vec2::new(-gutter, 0.0));
    // Placed once, when it opens, and from then on carried with its anchor:
    // choosing a row does not move the list, and scrolling moves it with
    // the button it belongs to.
    let most_scroll = (layout.full - layout.size.y).max(0.0);
    if now.offset.is_none() {
        // Opening: a long list is scrolled to show its current choice in
        // its middle, and placed with that choice over the control.
        now.scroll = list
            .checked
            .map_or(0.0, |row| layout.row_centre(row) - layout.size.y * 0.5)
            .clamp(0.0, most_scroll);
        let screen = ui.ctx().content_rect();
        let placed = match list.checked.filter(|_| how == How::FromButton) {
            Some(row) => place_over(
                over,
                layout.size,
                screen,
                layout.row_centre(row) - now.scroll,
            ),
            // Out of its button: over it, from its corner. Otherwise
            // beside the button, or the point.
            None if how == How::FromButton => place_from(anchor, layout.size, screen),
            None => place(anchor, layout.size, screen),
        };
        now.offset = Some(placed.min - anchor.min);
    }
    (layout, most_scroll)
}

impl How {
    /// How far a list that comes this way has arrived, or gone.
    fn presence(self, ctx: &egui::Context, id: Id, open: bool) -> motion::Presence {
        match self {
            Self::FromButton => super::morph(ctx, id, open),
            Self::Beside => super::presence(ctx, id, open),
            Self::AtPointer(arrive) => super::arrival(ctx, id, open, arrive, Preset::FadeQuick),
        }
    }

    /// How visible its rows are. Out of a button, they are not there while
    /// the button is still turning into the list, and are the first thing
    /// to go when it turns back: the panel changes shape with nothing on it
    /// to be cut off by its edge.
    fn rows(self, presence: motion::Presence, open: bool) -> f32 {
        if self != Self::FromButton {
            return fade_of(presence);
        }
        let grown_to = presence.progress.clamp(0.0, 1.0);
        let arrived = if open {
            ramp(grown_to, 0.3, 0.8)
        } else {
            ramp(grown_to, 0.75, 1.0)
        };
        presence.opacity * arrived
    }
}

/// Shows the list of the anchor `id` at `anchor`, come to be there `how`.
fn show_as(ui: &egui::Ui, id: Id, anchor: Rect, list: &List<'_>, how: How) -> Option<usize> {
    let ctx = ui.ctx().clone();
    let mut now = state(&ctx, id);
    let before = now;
    // Scrolled out of sight with its list open: the list goes too, rather
    // than hang in the air or stick to the edge of the window.
    if now.open && out_of_sight(anchor, ui.clip_rect()) {
        now.open = false;
    }
    // The pointer has moved on from where it opened the list: from now on
    // a click on a row is for the row.
    if let (Some(from), Some(at)) = (now.origin, ctx.pointer_latest_pos())
        && from.distance(at) > STILL
    {
        now.origin = None;
    }
    let presence = how.presence(&ctx, id.with("popup-presence"), now.open);
    if !presence.visible {
        if now != before {
            set_state(&ctx, id, now);
        }
        return None;
    }

    let font = text::body();
    let (layout, most_scroll) = place_once(ui, anchor, list, &font, how, &mut now);
    let offset = now.offset.unwrap_or_default();
    let rect = Rect::from_min_size(anchor.min + offset, layout.size);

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
        let keyed_from = now.highlight;
        chosen = keys(&ctx, list, &mut now);
        if most_scroll > 0.0 {
            scroll(&ctx, rect, &layout, keyed_from, &mut now);
        }
    }

    let grown_to = presence.progress.clamp(0.0, 1.0);
    let fade = how.rows(presence, now.open);
    let area = Area::new(id.with("popup-area"))
        .order(Order::Foreground)
        .fixed_pos(rect.min)
        .interactable(now.open)
        .show(&ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(rect.size(), Sense::hover());
            // The panel grows out of the control that opened it — the
            // control's own shape at first — and the rows are where they
            // will end up, uncovered as it grows.
            // (One beside its button unrolls from the edge next to it,
            // and never lies across the button.)
            let body = if how == How::Beside {
                unrolled(anchor, rect, presence.progress)
            } else {
                grown(anchor, rect, presence.progress)
            };
            let corner = grown_radius(anchor, menu::RADIUS, presence.progress);
            // At the button's own size it is the button: it takes the
            // button's place over the first moment rather than all at once.
            let arriving = if how == How::FromButton {
                ramp(grown_to, 0.0, 0.12)
            } else {
                1.0
            };
            let glass = motion::Presence {
                opacity: presence.opacity * arriving,
                ..presence
            };
            let _ = panel(ui, id.with("popup-glass"), body, corner, glass);
            ui.set_clip_rect(body);
            // All the rows, moved up by the scroll; the panel shows a part.
            let all = Rect::from_min_size(
                rect.min - Vec2::new(0.0, now.scroll),
                Vec2::new(rect.width(), layout.full),
            );
            if let Some(row) = rows(ui, id, all, list, &layout, &font, fade, &mut now) {
                chosen = Some(row);
            }
            // Shown while the pointer is over the list, as every scroll bar.
            if most_scroll > 0.0 && ctx.pointer_hover_pos().is_some_and(|p| rect.contains(p)) {
                scroll_bar(ui, rect, &layout, now.scroll / most_scroll, fade);
            }
        });

    // Always over what it opened from: a click on the window it belongs to
    // (the quick switcher, a dialog — on the same layer) would otherwise
    // raise that window over the list.
    ctx.move_to_top(area.response.layer_id);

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

    const ITEMS: [Item<'static>; 6] = [
        Item::new("Play next"),
        Item::new("Download").disabled(),
        Item::Separator,
        Item::new("Play from start"),
        Item::Separator,
        Item::new("Remove").destructive(),
    ];

    #[test]
    fn the_highlight_moves_through_the_rows_and_stops_at_the_ends() {
        let all = |_| true;
        assert_eq!(moved(None, 3, all, Act::Down), Some(0));
        assert_eq!(moved(None, 3, all, Act::Up), Some(2));
        assert_eq!(moved(Some(0), 3, all, Act::Down), Some(1));
        assert_eq!(moved(Some(2), 3, all, Act::Down), Some(2), "no wrapping");
        assert_eq!(moved(Some(0), 3, all, Act::Up), Some(0));
        assert_eq!(moved(Some(1), 3, all, Act::First), Some(0));
        assert_eq!(moved(Some(1), 3, all, Act::Last), Some(2));
        assert_eq!(moved(None, 0, all, Act::Down), None, "an empty list");
    }

    #[test]
    fn the_highlight_steps_over_separators_and_rows_that_are_switched_off() {
        let rows = Rows::Items(&ITEMS);
        let ok = |row| rows.choosable(row);
        // From the first row, Down passes the disabled row and the line.
        assert_eq!(moved(Some(0), 6, ok, Act::Down), Some(3));
        assert_eq!(moved(Some(3), 6, ok, Act::Down), Some(5));
        assert_eq!(moved(Some(5), 6, ok, Act::Up), Some(3));
        assert_eq!(moved(Some(3), 6, ok, Act::Up), Some(0));
        assert_eq!(moved(None, 6, ok, Act::Last), Some(5));
        // A list with nothing to choose has no highlight.
        let dead = [Item::Separator, Item::new("x").disabled()];
        let none = Rows::Items(&dead);
        assert_eq!(moved(None, 2, |row| none.choosable(row), Act::Down), None);
    }

    #[test]
    fn a_typed_letter_jumps_to_the_next_row_that_starts_with_it() {
        let words = ["English", "Dutch", "Danish", "Estonian"];
        let rows = Rows::Words(&words);
        assert_eq!(type_select(rows, None, 'd'), Some(1));
        assert_eq!(type_select(rows, Some(1), 'D'), Some(2), "the next one");
        assert_eq!(type_select(rows, Some(2), 'd'), Some(1), "round to the top");
        assert_eq!(type_select(rows, Some(0), 'e'), Some(3));
        assert_eq!(type_select(rows, None, 'x'), None);
        assert_eq!(type_select(Rows::Words(&[]), None, 'a'), None);
        // It never lands on a row that cannot be chosen.
        assert_eq!(type_select(Rows::Items(&ITEMS), None, 'd'), None);
        assert_eq!(type_select(Rows::Items(&ITEMS), Some(0), 'p'), Some(3));
    }
}
