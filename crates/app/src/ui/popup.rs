//! Everything that floats over the page: the glass panel a list, a popover,
//! a tooltip and a dialog are made of, and the list a [`Menu`] and a
//! [`Select`] drop down.
//!
//! **The panel** ([`panel`]) is [`Glass::Panel`]: glass that follows the
//! app's glass setting but is never perfectly clear, because it carries
//! text and floats over other text. A darkening is added while the setting
//! is near clear, and fades out as it nears frosted.
//!
//! **A list** belongs to the control that opened it (its *anchor*) and
//! grows out of it — Apple: "buttons fluidly morph into menus and
//! popovers". A list of actions drops below its button (above when there is
//! no room). A list with a current choice opens *over* its button with that
//! choice under the pointer, as a macOS pop-up button does. Where it opened
//! is where it stays, relative to its button: choosing a row does not move
//! it, and when the page scrolls it goes with its button — and closes once
//! the button is out of sight.
//!
//! It closes when a row is chosen, when the pointer is pressed anywhere
//! else, and on Escape or Tab. While it is open the anchor keeps the
//! keyboard: the arrow keys, Home and End move the highlight (skipping
//! separators and rows that are switched off), typing a letter jumps to a
//! row that starts with it, Enter or Space chooses the highlighted row.
//!
//! What here is Apple's and what is ours is set out in features/0008
//! Appendix G: the behaviour above, the row layout (check mark, icon,
//! words, shortcut) and the accent-coloured highlight follow macOS; every
//! measurement is ours, because Apple publishes none.
//!
//! [`Menu`]: crate::ui::components::Menu
//! [`Select`]: crate::ui::components::Select

use eframe::egui::{
    self, Align2, Area, Color32, Event, EventFilter, FontId, Id, Key, Order, Rect, Sense, Stroke,
    Vec2, pos2,
};

use super::label;
use super::material::{self, Body, Glass, Liquid};
use super::motion::{self, Preset};
use super::state::Interaction;
use super::tokens::{Size, color, menu, text};
use crate::widgets::icon::{self, lucide};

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
    let preset = if open { Preset::Pop } else { Preset::FadeQuick };
    motion::presence(ctx, id, open, preset)
}

/// How visible what is on a panel is, for its presence.
#[must_use]
pub(crate) fn fade_of(presence: motion::Presence) -> f32 {
    presence.opacity * presence.progress.clamp(0.0, 1.0)
}

/// One row of a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Row<'a> {
    label: &'a str,
    icon: Option<char>,
    shortcut: Option<&'a str>,
    enabled: bool,
    destructive: bool,
}

/// One thing in a list: a row, or a line between groups of rows.
///
/// ```ignore
/// const MORE: [Item; 4] = [
///     Item::new("Play next").icon(lucide::PLAY),
///     Item::new("Download").icon(lucide::DOWNLOAD).disabled(),
///     Item::Separator,
///     Item::new("Remove").icon(lucide::TRASH_2).destructive(),
/// ];
/// ```
///
/// Apple's rule for icons: every row of a group has one, or none does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Item<'a> {
    Row(Row<'a>),
    Separator,
}

impl<'a> Item<'a> {
    /// A plain row.
    #[must_use]
    pub(crate) const fn new(label: &'a str) -> Self {
        Self::Row(Row {
            label,
            icon: None,
            shortcut: None,
            enabled: true,
            destructive: false,
        })
    }

    /// Gives the row an icon, before its words.
    #[must_use]
    pub(crate) const fn icon(self, icon: char) -> Self {
        match self {
            Self::Row(row) => Self::Row(Row {
                icon: Some(icon),
                ..row
            }),
            Self::Separator => self,
        }
    }

    /// Shows the keys that do the same thing, at the row's end. The list
    /// only shows them: making the keys work is the screen's job.
    #[must_use]
    pub(crate) const fn shortcut(self, shortcut: &'a str) -> Self {
        match self {
            Self::Row(row) => Self::Row(Row {
                shortcut: Some(shortcut),
                ..row
            }),
            Self::Separator => self,
        }
    }

    /// Switches the row off: it is shown dimmed and cannot be chosen.
    #[must_use]
    pub(crate) const fn disabled(self) -> Self {
        match self {
            Self::Row(row) => Self::Row(Row {
                enabled: false,
                ..row
            }),
            Self::Separator => self,
        }
    }

    /// Marks the row as destroying something: it is shown in red. Put it
    /// last, after a separator.
    #[must_use]
    pub(crate) const fn destructive(self) -> Self {
        match self {
            Self::Row(row) => Self::Row(Row {
                destructive: true,
                ..row
            }),
            Self::Separator => self,
        }
    }

    /// The row's words; a separator has none.
    #[must_use]
    pub(crate) fn label(&self) -> Option<&'a str> {
        match self {
            Self::Row(row) => Some(row.label),
            Self::Separator => None,
        }
    }

    /// The row, if this is one that can be chosen.
    fn choosable(&self) -> Option<&Row<'a>> {
        match self {
            Self::Row(row) if row.enabled => Some(row),
            _ => None,
        }
    }

    fn height(&self) -> f32 {
        match self {
            Self::Row(_) => menu::ROW,
            Self::Separator => menu::SEPARATOR,
        }
    }
}

/// What a list is made from: plain words, or items with their extras.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Rows<'a> {
    Words(&'a [&'a str]),
    Items(&'a [Item<'a>]),
}

impl<'a> Rows<'a> {
    fn len(&self) -> usize {
        match self {
            Self::Words(words) => words.len(),
            Self::Items(items) => items.len(),
        }
    }

    fn get(&self, index: usize) -> Option<Item<'a>> {
        match self {
            Self::Words(words) => words.get(index).map(|word| Item::new(word)),
            Self::Items(items) => items.get(index).copied(),
        }
    }

    fn iter(&self) -> impl Iterator<Item = Item<'a>> + '_ {
        (0..self.len()).filter_map(|index| self.get(index))
    }

    fn choosable(&self, index: usize) -> bool {
        self.get(index)
            .is_some_and(|item| item.choosable().is_some())
    }
}

/// A list to drop down.
#[derive(Clone, Copy, Debug)]
pub(crate) struct List<'a> {
    pub(crate) rows: Rows<'a>,
    /// The row shown with a check mark — the current choice of a select.
    /// `None` for a menu of actions, which has no check column at all.
    pub(crate) checked: Option<usize>,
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
}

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

/// How a list's rows are laid out: how big it is, where each row starts,
/// and how wide its columns are.
struct Layout {
    size: Vec2,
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
            size: Vec2::new(width.max(min_width), y + menu::INSET),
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
    let glyph = Size::Small.icon();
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
            if response.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                if pointer_moved {
                    now.highlight = Some(index);
                }
            }
            if response.clicked() {
                chosen = Some(index);
            }
        }
        let highlighted = row.enabled && now.highlight == Some(index);
        if highlighted {
            let fill = if row.destructive {
                color::DESTRUCTIVE
            } else {
                color::ACCENT
            };
            painter.rect_filled(area, menu::HIGHLIGHT_RADIUS, fill.gamma_multiply(fade));
        }
        let ink = match (row.enabled, highlighted, row.destructive) {
            (false, ..) => color::TEXT_TERTIARY,
            (true, false, true) => color::DESTRUCTIVE,
            _ => color::TEXT,
        }
        .gamma_multiply(fade);
        let mut x = area.left() + menu::PAD_X;
        if list.checked == Some(index) {
            label::draw(
                &painter,
                pos2(x, area.center().y),
                Align2::LEFT_CENTER,
                &lucide::CHECK.to_string(),
                icon::font(glyph),
                ink,
            );
        }
        x += layout.mark;
        if let Some(symbol) = row.icon {
            label::draw(
                &painter,
                pos2(x, area.center().y),
                Align2::LEFT_CENTER,
                &symbol.to_string(),
                icon::font(glyph),
                ink,
            );
        }
        x += layout.icon;
        label::draw(
            &painter,
            pos2(x, area.center().y),
            Align2::LEFT_CENTER,
            row.label,
            font.clone(),
            ink,
        );
        if let Some(shortcut) = row.shortcut {
            let quiet = if highlighted {
                color::TEXT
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
    let ctx = ui.ctx().clone();
    let mut now = state(&ctx, id);
    let before = now;
    // Scrolled out of sight with its list open: the list goes too, rather
    // than hang in the air or stick to the edge of the window.
    if now.open && out_of_sight(anchor, ui.clip_rect()) {
        now.open = false;
    }
    let presence = presence(&ctx, id.with("popup-presence"), now.open);
    if !presence.visible {
        if now != before {
            set_state(&ctx, id, now);
        }
        return None;
    }

    let font = text::body();
    let layout = Layout::of(ui, list, &font, anchor.width());
    // Placed once, when it opens, and from then on carried with its anchor:
    // choosing a row does not move the list, and scrolling moves it with
    // the button it belongs to.
    let offset = *now.offset.get_or_insert_with(|| {
        let screen = ctx.content_rect();
        let placed = match list.checked {
            Some(row) => place_over(anchor, layout.size, screen, layout.row_centre(row)),
            None => place(anchor, layout.size, screen),
        };
        placed.min - anchor.min
    });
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
        chosen = keys(&ctx, list, &mut now);
    }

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
            if let Some(row) = rows(ui, id, rect, list, &layout, &font, fade, &mut now) {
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

    const ITEMS: [Item<'static>; 6] = [
        Item::new("Play next"),
        Item::new("Download").disabled(),
        Item::Separator,
        Item::new("Play from start"),
        Item::Separator,
        Item::new("Remove").destructive(),
    ];

    /// The owner found the half-second menu slow. What pops up is nearly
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

    #[test]
    fn items_keep_what_they_are_given_and_a_separator_takes_nothing() {
        let row = Item::new("Remove").icon('x').shortcut("Del").destructive();
        let Item::Row(remove) = row else {
            panic!("a row");
        };
        assert_eq!(remove.icon, Some('x'));
        assert_eq!(remove.shortcut, Some("Del"));
        assert!(remove.destructive && remove.enabled);
        assert!(row.choosable().is_some());
        assert!(Item::new("x").disabled().choosable().is_none());
        assert_eq!(Item::Separator.icon('x').disabled(), Item::Separator);
        assert!(Item::Separator.height() < Item::new("x").height());
    }
}
