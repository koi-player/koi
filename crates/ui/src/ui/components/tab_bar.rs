//! Tab bar: the app's top-level places as a capsule of glass floating at
//! the top of the window — which opens into a sidebar and closes back into
//! the bar. This is iPadOS's navigation (its "sidebar adaptable" tab view).
//!
//! What is Apple's here, from the Human Interface Guidelines and the
//! `SwiftUI` documentation: the bar sits near the top, floating over the
//! content; a button at its leading end turns it into a sidebar on the
//! leading edge, and the same button turns it back; Apple describes the
//! change as the tab bar *morphing* into the sidebar; in a wide window a tab
//! shows its icon and its word side by side; the sidebar can show headed
//! groups, the bar only the places. Apple's advice that goes with it: few
//! tabs (five or fewer), one word each, and try a tab bar before a sidebar.
//! Not published, so ours: every measurement, the bar's capsule shape and
//! how the current tab is marked.
//!
//! The tabs are chosen from as a segmented control is: a pill sits on the
//! current one; press the bar and the pill swells into a clear glass lens;
//! keep holding and it follows the pointer along the bar, taking the width
//! of whichever tab it is over. **The choice is made by letting go.** With
//! keyboard focus, the left and right arrow keys move the choice, Home and
//! End go to the first and last place.
//!
//! One piece of glass does both jobs: its shape travels between the bar and
//! the sidebar while one set of contents fades out and the other fades in.
//! Everything on it is placed from the glass's own corner, so it travels
//! too, and the button — the one thing both shapes have — is drawn once and
//! never fades. The caller owns both the current place and whether the
//! sidebar is open, and draws its page through [`TabBar::show`], which puts
//! it under the glass and in the area the glass leaves free.

use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, FontId, Id, Layout, Rect, Role, Sense, UiBuilder,
    Vec2, WidgetInfo, lerp, pos2,
};

use super::icon_button::IconButton;
use super::segmented::{Move, as_slot, keyed, pill_on_glass};
use super::sidebar::{self, SidebarEntry};
use crate::ui::label;
use crate::ui::material::{self, Body, Glass, Liquid};
use crate::ui::motion::{self, Preset};
use crate::ui::state::{self, Interaction};
use crate::ui::tokens::{Size, color, liquid, radius, sidebar as side_tokens, tab_bar, text};
use crate::widgets::icon::{self, lucide};

/// A tab bar that can open into a sidebar.
///
/// ```ignore
/// TabBar::new(&mut place, &mut sidebar_open, &PLACES, "Main").show(ui, window, |ui| {
///     // …the page, in the area below the bar or beside the sidebar.
/// });
/// ```
///
/// `selected` counts the places only, headings skipped. The label names the
/// bar for accessibility and tests; it is not drawn.
///
/// The bar shows at most [`tab_bar::MOST_TABS`] places, fewer when the
/// window is narrow, the current one always among them; the sidebar lists
/// them all. With [`TabBar::more`] there is no such limit: the bar shows
/// as many as fit, and a button at its end is the way to the rest (Koi's
/// libraries, which can be many). Apple advises against an overflow tab;
/// this is a button, not a tab, pinned at the end as iPadOS pins Search.
#[must_use = "a TabBar does nothing until it is shown"]
pub struct TabBar<'a> {
    selected: &'a mut usize,
    open: &'a mut bool,
    entries: &'a [SidebarEntry<'a>],
    label: &'a str,
    reserve: f32,
    /// Set when the current place is chosen again — to leave a page shown
    /// on top of it (see [`TabBar::reselected`]).
    reselected: Option<&'a mut bool>,
    /// A page is shown over the current place's own (see [`TabBar::away`]).
    away: bool,
    /// Room for an action of its own beside the bar (see
    /// [`TabBar::action`]).
    action: bool,
    /// How many places, from the first, may have a tab (see
    /// [`TabBar::on_bar`]).
    on_bar: Option<usize>,
    /// The button at the bar's end, and what it reports (see
    /// [`TabBar::more`]).
    more: Option<(char, &'a str, &'a mut More)>,
}

/// How the bar fits its window this frame (see `TabBar::fitted`).
struct Fitted {
    shown: Vec<usize>,
    tabs: f32,
    bar: Rect,
    side: Rect,
    allowed: usize,
    /// The bar is easing to a new width.
    resizing: bool,
}

/// What the button at the bar's end ([`TabBar::more`]) leaves for the
/// caller, who opens what it shows (a popover) from it.
#[derive(Clone, Debug)]
pub struct More {
    /// The button, this frame, while the bar shows it.
    pub button: Option<egui::Response>,
    /// The bar it sits on: what a popover should open beside.
    pub bar: Rect,
    /// The places that have no tab of their own on the bar, in order: those
    /// the window has no room for, and those not allowed one. The current
    /// place may be among them even though the bar shows it for now.
    pub off_bar: Vec<usize>,
}

impl Default for More {
    fn default() -> Self {
        Self {
            button: None,
            bar: Rect::NOTHING,
            off_bar: Vec::new(),
        }
    }
}

/// Where the bar and the sidebar are in `area`, for a bar `bar_width` wide
/// that keeps `reserve` clear at either end of the window: the bar centred
/// at the top, the sidebar down the leading edge.
#[must_use]
fn shapes(area: Rect, bar_width: f32, reserve: f32) -> (Rect, Rect) {
    let width = bar_width
        .min(area.width() - 2.0 * (tab_bar::MARGIN + reserve))
        .max(1.0);
    let bar = Rect::from_min_size(
        pos2(area.center().x - width * 0.5, area.top() + tab_bar::MARGIN),
        Vec2::new(width, tab_bar::HEIGHT),
    );
    let side = Rect::from_min_max(
        area.min + Vec2::splat(tab_bar::MARGIN),
        pos2(
            area.left() + tab_bar::MARGIN + tab_bar::SIDEBAR_WIDTH,
            area.bottom() - tab_bar::MARGIN,
        ),
    );
    (bar, side)
}

/// The glass part-way between the bar (`open` 0) and the sidebar (`open`
/// 1): its rectangle and its corner. A spring may carry `open` a little
/// past either end; the shape follows it.
#[must_use]
fn morph(bar: Rect, side: Rect, open: f32) -> Body {
    let t = open.clamp(-0.1, 1.1);
    Body {
        rect: Rect::from_min_max(bar.min.lerp(side.min, t), bar.max.lerp(side.max, t)),
        radius: lerp(bar.height() * 0.5..=radius::PANEL, t.clamp(0.0, 1.0)),
    }
}

/// The area left for the page at `open`: below the bar, or beside the
/// sidebar, or on its way from one to the other.
#[must_use]
fn page_area(area: Rect, bar: Rect, side: Rect, open: f32) -> Rect {
    let t = open.clamp(0.0, 1.0);
    Rect::from_min_max(
        pos2(
            lerp(area.left()..=side.right() + tab_bar::MARGIN, t),
            lerp(bar.bottom() + tab_bar::MARGIN..=area.top(), t),
        ),
        area.max,
    )
}

/// How visible the bar's contents and the sidebar's are at `open`: the
/// bar's are gone before the sidebar's begin, so the two never show at
/// once.
#[must_use]
fn fades(open: f32) -> (f32, f32) {
    let smooth = |t: f32| {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    (1.0 - smooth(open / 0.4), smooth((open - 0.6) / 0.4))
}

impl<'a> TabBar<'a> {
    pub fn new(
        selected: &'a mut usize,
        open: &'a mut bool,
        entries: &'a [SidebarEntry<'a>],
        label: &'a str,
    ) -> Self {
        Self {
            selected,
            open,
            entries,
            label,
            reserve: 0.0,
            reselected: None,
            away: false,
            action: false,
            on_bar: None,
            more: None,
        }
    }

    /// Only the first `count` places get a tab of their own; the others are
    /// in the sidebar (and behind [`TabBar::more`]'s button). The current
    /// place always shows on the bar, whichever it is.
    pub fn on_bar(mut self, count: usize) -> Self {
        self.on_bar = Some(count);
        self
    }

    /// A button at the bar's end, after a thin line, for the places with no
    /// tab on the bar. The bar then shows as many tabs as fit, with no
    /// limit of its own; a dot on the button says a place that may have a
    /// tab has no room for one. The caller opens what the button shows,
    /// from `more.button` (see [`More`]).
    pub fn more(mut self, icon: char, label: &'a str, more: &'a mut More) -> Self {
        self.more = Some((icon, label, more));
        self
    }

    /// Adds one action of its own beside the bar: a round piece of glass a
    /// short gap after it, the two centred together. Open as a sidebar,
    /// the action sits in the sidebar's trailing top corner instead. The
    /// bar only keeps room for it and reports where it goes
    /// ([`action_rect`]); the caller draws the glass and its button there,
    /// after the bar. One owner keeps it one piece of glass: Koi's search
    /// grows that same glass into its field and back, and lights it when
    /// pressed, which a circle drawn here under someone else's button
    /// could not.
    pub fn action(mut self) -> Self {
        self.action = true;
        self
    }

    /// With `away`, the page shown belongs to no place (the settings): no
    /// tab reads as chosen — the pill fades out, the sidebar marks no row —
    /// though the place is still remembered, and choosing it again goes
    /// back to it. A page opened from a place (an item's) is not away:
    /// tabs keep "the current navigation state within each section" (HIG
    /// Tab bars), so the bar still says which section it is in.
    pub fn away(mut self, away: bool) -> Self {
        self.away = away;
        self
    }

    /// Keeps `width` clear at both ends of the window, for the page's own
    /// controls beside the bar. The bar stays centred.
    pub fn reserve(mut self, width: f32) -> Self {
        self.reserve = width.max(0.0);
        self
    }

    /// Sets `again` when the current place is chosen again (a click on its
    /// tab or its row) — the choice doesn't change, but a page shown over
    /// the place's own (an item's, the settings) should go.
    pub fn reselected(mut self, again: &'a mut bool) -> Self {
        self.reselected = Some(again);
        self
    }

    fn chosen_again(&mut self) {
        if let Some(again) = self.reselected.as_deref_mut() {
            *again = true;
        }
    }

    /// The places, without the headings.
    fn places(&self) -> impl Iterator<Item = (char, &'a str)> + '_ {
        self.entries.iter().filter_map(|entry| match *entry {
            SidebarEntry::Item { icon, label } => Some((icon, label)),
            // A tab bar's places are tabs: a person has no tab.
            SidebarEntry::Header(_) | SidebarEntry::Person { .. } => None,
        })
    }

    /// Draws the page, and over it the bar — or the sidebar, or the glass
    /// on its way between them. `area` is the whole of the window's content
    /// area; `page` gets the part of it the glass leaves free. Returns
    /// whether the current place changed on this frame.
    pub fn show(mut self, ui: &mut egui::Ui, area: Rect, page: impl FnOnce(&mut egui::Ui)) -> bool {
        let id = ui.scope_id().with(("tab-bar", self.label));
        let ctx = ui.ctx().clone();
        let font = text::control(tab_bar::TEXT);
        let button = Size::Medium.height();

        let Fitted {
            shown,
            tabs,
            bar,
            side,
            allowed,
            resizing,
        } = self.fitted(ui, id, area, &font);
        let open = motion::animate(
            &ctx,
            id.with("open"),
            if *self.open { 1.0 } else { 0.0 },
            Preset::Expand,
        );
        let dim = window_dim(&ctx);

        // The page first: the glass floats over it, and shows it through.
        let mut under = ui.new_child(
            UiBuilder::new()
                .id_salt(id.with("page"))
                .max_rect(page_area(area, bar, side, open)),
        );
        page(&mut under);

        let body = morph(bar, side, open);
        let _ = Liquid::new(Glass::Regular)
            .radius(body.radius)
            .shadow(tab_bar::SHADOW)
            .paint(ui, id, body.rect, &Interaction::rest());

        // Everything on the glass is placed from the glass's corner. The
        // button is inset as the bar insets it at one end and as the
        // sidebar does at the other.
        let (bar_fade, side_fade) = fades(open);
        let clip = body.rect.intersect(ui.clip_rect());
        let bar_inset = Vec2::new(tab_bar::PAD, (tab_bar::HEIGHT - button) * 0.5);
        let inset = bar_inset + (Vec2::splat(side_tokens::PAD) - bar_inset) * open.clamp(0.0, 1.0);
        let mut changed = false;
        if bar_fade > 0.01 {
            let from = body.rect.min + Vec2::new(tab_bar::PAD + button + tab_bar::GAP, 0.0);
            let mut child = ui.new_child(
                UiBuilder::new()
                    .id_salt(id.with("bar"))
                    .max_rect(Rect::from_min_size(from, Vec2::new(tabs, tab_bar::HEIGHT)))
                    .layout(Layout::left_to_right(Align::Center)),
            );
            // Kept inside the glass while it changes shape. At rest a held
            // lens may swell a little past the bar's edge, as it does past
            // a segmented control's track.
            let changing = bar_fade < 0.99 || resizing;
            if changing {
                child.set_clip_rect(clip);
            }
            child.set_opacity(bar_fade * dim);
            changed |= self.bar_tabs(&mut child, id, &font, &shown, bar_fade < 0.99);
            // From the glass's end, so the button rides it as it eases.
            let line_x =
                body.rect.right() - tab_bar::PAD - button - tab_bar::MORE_GAP - tab_bar::MORE_LINE;
            let crowded = (0..allowed).any(|place| !shown.contains(&place));
            let fade = bar_fade * dim;
            self.more_button(ui, id, (body.rect, clip, changing), line_x, (fade, crowded));
        }
        if side_fade > 0.01 {
            let pad = side_tokens::PAD;
            let from = body.rect.min + Vec2::new(pad, pad + button + side_tokens::GAP);
            let room = side.size() - Vec2::new(2.0 * pad, 2.0 * pad + button + side_tokens::GAP);
            let mut child = ui.new_child(
                UiBuilder::new()
                    .id_salt(id.with("side"))
                    .max_rect(Rect::from_min_size(from, room.max(Vec2::ZERO)))
                    .layout(Layout::top_down(Align::Min)),
            );
            child.set_clip_rect(clip);
            child.set_opacity(side_fade * dim);
            child.spacing_mut().item_spacing.y = side_tokens::GAP;
            changed |= self.side_rows(&mut child, id);
        }

        // The button last, so it is on top: the one thing that is the same
        // in both shapes, in the glass's leading top corner throughout.
        let mut corner = ui.new_child(UiBuilder::new().id_salt(id.with("toggle")).max_rect(
            Rect::from_min_size(body.rect.min + inset, Vec2::splat(button)),
        ));
        corner.set_clip_rect(clip);
        corner.multiply_opacity(dim);
        if self.action {
            self.action_place(&ctx, bar, body.rect, open);
        }
        let words = if *self.open {
            "Hide sidebar"
        } else {
            "Show sidebar"
        };
        if corner
            .add(IconButton::plain(lucide::PANEL_LEFT, words))
            .clicked()
        {
            *self.open = !*self.open;
        }
        changed
    }

    /// Which tabs the bar shows in `area`, how wide they are together,
    /// where the bar and the sidebar go, and how many places may have a
    /// tab. Tells the button at the end (if any) what is behind it.
    fn fitted(&mut self, ui: &egui::Ui, id: Id, area: Rect, font: &FontId) -> Fitted {
        let button = Size::Medium.height();
        let widths: Vec<f32> = self
            .places()
            .map(|(_, words)| tab_width(ui, words, font))
            .collect();
        // The action's own round glass, a short gap after the bar; the two
        // are centred together.
        let beside = if self.action {
            tab_bar::ACTION_GAP + tab_bar::HEIGHT
        } else {
            0.0
        };
        // The button at the end: a line, then the button, a gap each side.
        let end = if self.more.is_some() {
            2.0 * tab_bar::MORE_GAP + tab_bar::MORE_LINE + button
        } else {
            0.0
        };
        let room = area.width()
            - 2.0 * (tab_bar::MARGIN + self.reserve + tab_bar::PAD)
            - button
            - beside
            - end;
        let allowed = self.on_bar.unwrap_or(widths.len()).min(widths.len());
        let most = if self.more.is_some() {
            usize::MAX
        } else {
            tab_bar::MOST_TABS
        };
        let shown = fit_among(&widths, *self.selected, room, allowed, most);
        let tabs: f32 = shown.iter().map(|&i| widths[i] + tab_bar::GAP).sum();
        let (mut bar, side) = shapes(
            area,
            2.0 * tab_bar::PAD + button + tabs + end + beside,
            self.reserve,
        );
        bar.max.x = (bar.max.x - beside).max(bar.min.x + 1.0);
        // A tab coming or going (a library put on the bar or taken off,
        // the window narrowed): the bar eases to its new width about its
        // middle, and what it gains or loses slides in or out under its
        // edge.
        let width = motion::animate(ui.ctx(), id.with("width"), bar.width(), Preset::Smooth);
        let resizing = (width - bar.width()).abs() > 0.5;
        let bar = Rect::from_center_size(bar.center(), Vec2::new(width, bar.height()));
        ui.ctx()
            .data_mut(|d| d.insert_temp(last_rect_id(self.label), bar));
        if let Some((_, _, more)) = self.more.as_mut() {
            more.button = None;
            more.bar = bar;
            more.off_bar = (0..widths.len())
                .filter(|place| *place >= allowed || !shown.contains(place))
                .collect();
        }
        Fitted {
            shown,
            tabs,
            bar,
            side,
            allowed,
            resizing,
        }
    }

    /// The button at the bar's end, after its thin line from `line_x`, on
    /// the glass `body` (clipped to `clip` while it changes shape), seen
    /// `fade`, with a dot when `crowded`: a place that may have a tab has
    /// no room for one.
    fn more_button(
        &mut self,
        ui: &mut egui::Ui,
        id: Id,
        (body, clip, changing): (Rect, Rect, bool),
        line_x: f32,
        (fade, crowded): (f32, bool),
    ) {
        let Some((icon, label, more)) = self.more.as_mut() else {
            return;
        };
        let button = Size::Medium.height();
        let y = body.center().y;
        let mut end = ui.new_child(UiBuilder::new().id_salt(id.with("more")).max_rect(
            Rect::from_min_size(
                pos2(
                    line_x + tab_bar::MORE_LINE + tab_bar::MORE_GAP,
                    y - button * 0.5,
                ),
                Vec2::splat(button),
            ),
        ));
        if changing {
            end.set_clip_rect(clip);
        }
        end.set_opacity(fade);
        let half = tab_bar::MORE_LINE_HEIGHT * 0.5;
        end.painter().with_clip_rect(clip).line_segment(
            [pos2(line_x, y - half), pos2(line_x, y + half)],
            egui::Stroke::new(tab_bar::MORE_LINE, color::separator()),
        );
        let response = end.add(IconButton::plain(*icon, label));
        // As the account button's dot for an update.
        if crowded {
            let inset = tab_bar::MORE_DOT + 2.0;
            let at = response.rect.right_top() + Vec2::new(-inset, inset);
            let painter = end.painter();
            painter.circle_filled(at, tab_bar::MORE_DOT + 1.5, color::page());
            painter.circle_filled(at, tab_bar::MORE_DOT, color::ACCENT);
        }
        more.button = Some(response);
    }

    /// Where the action's round glass goes, just after `bar`, and its
    /// button. As the sidebar opens the glass shrinks away into its own
    /// middle, and the button moves to the sidebar's trailing top corner
    /// (`body` is the glass on its way), fading out and back in.
    fn action_place(&self, ctx: &egui::Context, bar: Rect, body: Rect, open: f32) {
        let button = Size::Medium.height();
        let (bar_fade, side_fade) = fades(open);
        let full = Rect::from_min_size(
            pos2(bar.right() + tab_bar::ACTION_GAP, bar.top()),
            Vec2::splat(tab_bar::HEIGHT),
        );
        let on_bar = Rect::from_center_size(full.center(), Vec2::splat(button));
        let in_side = Rect::from_min_size(
            pos2(
                body.right() - side_tokens::PAD - button,
                body.top() + side_tokens::PAD,
            ),
            Vec2::splat(button),
        );
        let t = open.clamp(0.0, 1.0);
        let between =
            |a: Rect, b: Rect| Rect::from_min_max(a.min.lerp(b.min, t), a.max.lerp(b.max, t));
        let action = Action {
            button: between(on_bar, in_side),
            // In the sidebar the button sits on the sidebar's glass, with
            // none of its own.
            glass: Rect::from_center_size(full.center(), full.size() * bar_fade),
            shown: bar_fade + side_fade,
        };
        ctx.data_mut(|d| d.insert_temp(action_rect_id(self.label), action));
    }

    /// The places as tabs along the bar: one control, chosen from as a
    /// segmented control is. With `snap` the pill is simply on the current
    /// tab instead of sliding to it: the bar is only just appearing, and
    /// the choice may have been made in the sidebar. Returns whether the
    /// choice changed.
    fn bar_tabs(
        &mut self,
        ui: &mut egui::Ui,
        id: Id,
        font: &FontId,
        shown: &[usize],
        snap: bool,
    ) -> bool {
        let all: Vec<(char, &str)> = self.places().collect();
        let places: Vec<(char, &str)> = shown.iter().filter_map(|&i| all.get(i).copied()).collect();
        let widths: Vec<f32> = places
            .iter()
            .map(|&(_, words)| tab_width(ui, words, font))
            .collect();
        let gaps = tab_bar::GAP * as_slot(places.len().saturating_sub(1));
        let size = Vec2::new(widths.iter().sum::<f32>() + gaps, tab_bar::TAB_HEIGHT);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let id = id.with("tabs");
        let response = ui.interact(rect, id, Sense::click_and_drag());
        let enabled = ui.is_enabled();
        // How much the pill is shown: none while away — unless the bar is
        // held, when it comes up under the pointer as usual.
        let present = motion::animate(
            ui.ctx(),
            id.with("tabs-present"),
            if self.away { 0.0 } else { 1.0 },
            Preset::Fade,
        );
        let tabs = Tabs {
            strip: Strip::new(rect, &widths),
            places: &places,
            font,
            present,
        };
        // Counted along the bar from here on: the bar may not show every
        // place, but it always shows the current one.
        let before = shown
            .iter()
            .position(|&place| place == *self.selected)
            .unwrap_or(0);
        let mut selected = before.min(tabs.strip.last());

        // A press puts the pill on the tab pressed (where it is already, for
        // the current one); dragged, it goes with the pointer from there.
        // The choice is made when it is let go, under the pill.
        let hold = state::hold(ui, id, &response);
        let centre_of = |x: f32| tabs.strip.centre(tabs.strip.tab_at(x));
        if let Some(x) = hold.chosen_at(centre_of) {
            selected = tabs.strip.tab_at(x);
        }
        if enabled && response.has_focus() {
            state::keep_arrows(ui, id, false);
            if let Some(to) = Move::read(ui) {
                selected = keyed(selected, places.len(), to);
            }
        }
        let changed = selected != before;
        if changed && let Some(&place) = shown.get(selected) {
            *self.selected = place;
        }
        if !changed && hold.let_go_at.is_some() {
            self.chosen_again();
        }
        let chosen = places.get(selected).map_or("", |&(_, words)| words);
        let name = self.label;
        response.widget_info(|| {
            WidgetInfo::labeled(Role::RadioGroup, enabled, format!("{name}: {chosen}"))
        });

        let ix = Interaction::track(ui, id, rect, &response);
        if ui.is_rect_visible(rect.expand(16.0)) {
            let pill_at = hold.pill_centre(centre_of).map(|x| tabs.strip.slot_at(x));
            paint_tabs(ui, id, &tabs, &ix, selected, pill_at, snap);
        }
        let _ = state::cursor(ui, response, CursorIcon::PointingHand);
        changed
    }

    /// The places as rows down the sidebar, under their headings. Returns
    /// whether the choice changed.
    fn side_rows(&mut self, ui: &mut egui::Ui, id: egui::Id) -> bool {
        let mut changed = false;
        let mut again = false;
        egui::ScrollArea::vertical()
            .id_salt(id.with("rows"))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut place = 0_usize;
                for entry in self.entries {
                    match *entry {
                        SidebarEntry::Header(words) => sidebar::header(ui, words, place > 0),
                        SidebarEntry::Item { icon, label } => {
                            let current = place == *self.selected;
                            if sidebar::row(ui, icon, label, current && !self.away, false) {
                                if current {
                                    again = true;
                                } else {
                                    *self.selected = place;
                                    changed = true;
                                }
                            }
                            place += 1;
                        }
                        // Not a tab (see `places`).
                        SidebarEntry::Person { .. } => {}
                    }
                }
            });
        if again {
            self.chosen_again();
        }
        changed
    }
}

/// How strong the bars' contents are: full while the window is in front,
/// [`tab_bar::INACTIVE`] while it is not, easing between. For everything
/// on the bars' line — the shell's toolbar and buttons as well as the tab
/// bar — so the whole row dims together.
#[must_use]
pub fn window_dim(ctx: &egui::Context) -> f32 {
    let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
    motion::animate(
        ctx,
        Id::unique("koi.tab_bar.window-dim"),
        if focused { 1.0 } else { tab_bar::INACTIVE },
        Preset::Fade,
    )
}

/// Which places the bar shows, given each one's width, the current place
/// and the `room` for tabs: the first ones, up to [`tab_bar::MOST_TABS`]
/// and as many as fit, with the current place in place of the last of them
/// when it would be left off. Never none: a bar too narrow for one tab
/// still shows the current place.
#[cfg(test)]
#[must_use]
fn fit(widths: &[f32], selected: usize, room: f32) -> Vec<usize> {
    fit_among(widths, selected, room, widths.len(), tab_bar::MOST_TABS)
}

/// As [`fit`], with only the first `allowed` places in line for a tab, and
/// at most `most` tabs. The current place still shows, allowed or not.
#[must_use]
fn fit_among(
    widths: &[f32],
    selected: usize,
    room: f32,
    allowed: usize,
    most: usize,
) -> Vec<usize> {
    let width = |places: &[usize]| -> f32 {
        places
            .iter()
            .filter_map(|&i| widths.get(i))
            .map(|w| w + tab_bar::GAP)
            .sum()
    };
    if widths.is_empty() {
        return Vec::new();
    }
    let mut shown: Vec<usize> = Vec::new();
    for (place, w) in widths.iter().enumerate().take(allowed.min(most)) {
        if width(&shown) + w + tab_bar::GAP > room {
            break;
        }
        shown.push(place);
    }
    let selected = selected.min(widths.len() - 1);
    if !shown.contains(&selected) {
        // Room for it from the end; it goes last, which keeps the order,
        // since every place still shown comes before it.
        let own = widths[selected] + tab_bar::GAP;
        while !shown.is_empty() && (width(&shown) + own > room || shown.len() >= most) {
            shown.pop();
        }
        shown.push(selected);
    }
    shown
}

/// How wide a tab with these words is.
fn tab_width(ui: &egui::Ui, words: &str, font: &FontId) -> f32 {
    text::symbol(tab_bar::ICON)
        + tab_bar::ICON_GAP
        + label::measure(ui, words, font.clone()).x
        + 2.0 * tab_bar::TAB_PAD_X
}

/// Where the tabs are along the bar. Unlike a segmented control's, they are
/// each as wide as their own word.
struct Strip {
    rect: Rect,
    /// Each tab's left edge and its width.
    spans: Vec<(f32, f32)>,
}

impl Strip {
    /// Tabs of these widths, one after another from `rect`'s left edge.
    fn new(rect: Rect, widths: &[f32]) -> Self {
        let mut left = rect.left();
        let spans = widths
            .iter()
            .map(|&width| {
                let span = (left, width);
                left += width + tab_bar::GAP;
                span
            })
            .collect();
        Self { rect, spans }
    }

    /// The last tab's index.
    fn last(&self) -> usize {
        self.spans.len().saturating_sub(1)
    }

    /// The left edge and the width of tab `index` — of the last one, for an
    /// index past the end.
    fn span(&self, index: usize) -> (f32, f32) {
        self.spans
            .get(index.min(self.last()))
            .copied()
            .unwrap_or((self.rect.left(), 0.0))
    }

    fn centre(&self, index: usize) -> f32 {
        let (left, width) = self.span(index);
        left + width * 0.5
    }

    /// Which tab a horizontal position is on: the nearer one in the gap
    /// between two, the end one past either end.
    fn tab_at(&self, x: f32) -> usize {
        self.spans
            .iter()
            .position(|&(left, width)| x < left + width + tab_bar::GAP * 0.5)
            .unwrap_or(self.last())
    }

    /// Where along the bar a pill centred on `x` sits, in tabs — a fraction
    /// while it is between two, kept on the bar.
    fn slot_at(&self, x: f32) -> f32 {
        for index in 0..self.last() {
            let (from, to) = (self.centre(index), self.centre(index + 1));
            if x <= to {
                return as_slot(index) + ((x - from) / (to - from).max(1.0)).clamp(0.0, 1.0);
            }
        }
        as_slot(self.last())
    }

    /// The pill at the (possibly fractional) slot `slot`: between two tabs
    /// it is part-way between their places and between their widths.
    fn slot(&self, slot: f32) -> Rect {
        let slot = slot.clamp(0.0, as_slot(self.last()));
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped to 0.0 or above, and to a handful of tabs"
        )]
        let from = slot.floor() as usize;
        let part = slot - slot.floor();
        let ((left, width), (next_left, next_width)) = (self.span(from), self.span(from + 1));
        Rect::from_min_size(
            pos2(lerp(left..=next_left, part), self.rect.top()),
            Vec2::new(lerp(width..=next_width, part), self.rect.height()),
        )
    }
}

/// The tabs of the bar, laid out.
struct Tabs<'a> {
    strip: Strip,
    places: &'a [(char, &'a str)],
    font: &'a FontId,
    /// How much the current tab reads as chosen, 0–1 ([`TabBar::away`]).
    present: f32,
}

impl Tabs<'_> {
    /// Draws every tab — its icon and its word side by side — in `ink`.
    fn draw(&self, painter: &egui::Painter, ink: Color32) {
        for (index, &(glyph, words)) in self.places.iter().enumerate() {
            let (left, _) = self.strip.span(index);
            let at = pos2(left + tab_bar::TAB_PAD_X, self.strip.rect.center().y);
            let side = text::symbol(tab_bar::ICON);
            label::draw(
                painter,
                at + Vec2::new(side * 0.5, 0.0),
                Align2::CENTER_CENTER,
                &glyph.to_string(),
                icon::font(side),
                ink,
            );
            label::draw(
                painter,
                at + Vec2::new(side + tab_bar::ICON_GAP, 0.0),
                Align2::LEFT_CENTER,
                words,
                self.font.clone(),
                ink,
            );
        }
    }
}

/// Paints the tabs and the pill — as the segmented control paints its own,
/// on the bar's glass instead of a track.
fn paint_tabs(
    ui: &mut egui::Ui,
    id: Id,
    tabs: &Tabs<'_>,
    ix: &Interaction,
    selected: usize,
    pill_at: Option<f32>,
    snap: bool,
) {
    let ctx = ui.ctx().clone();
    let opacity = ix.opacity();
    let strip = &tabs.strip;

    // Held: the pill keeps up with the pointer on a quick spring. Otherwise
    // it slides to the current tab — or is put there, with `snap`. It is
    // kept in tabs, not in points, so it travels with the bar.
    let slot_id = id.with("pill");
    let slot = match pill_at {
        Some(target) => motion::animate(&ctx, slot_id, target, Preset::Press),
        None if snap => {
            motion::set(&ctx, slot_id, as_slot(selected));
            as_slot(selected)
        }
        None => motion::animate(&ctx, slot_id, as_slot(selected), Preset::Snappy),
    };
    let lifted = ix.press.clamp(0.0, 1.0);
    let grow = 1.0 + (liquid::PILL_GROW - 1.0) * lifted * motion::elasticity(&ctx);
    // The pill moves along the bar only — never up or down.
    let pill = strip.slot(slot).scale_from_center(grow);
    let pill_radius = pill.height() * 0.5;

    // Away, the pill is gone — but a press brings it up as usual.
    let present = tabs.present.max(lifted);
    let painter = ui.painter().clone();
    if let Some(pointer) = ix.pointer.filter(|_| ix.hover > 0.01 && lifted < 0.01) {
        let index = strip.tab_at(strip.rect.center().x + pointer.x);
        if index != selected || present < 0.5 {
            painter.rect_filled(
                strip.slot(as_slot(index)),
                pill_radius,
                color::wash(material::to_u8(side_tokens::HOVER * ix.hover)),
            );
        }
    }
    // Quiet tabs beside the pill, the current tab's colour inside it — so
    // whatever the pill is over reads as chosen, mid-slide too. Both are
    // drawn before the lens, which is what lets the lens bend them.
    let beside = [
        Rect::from_min_max(strip.rect.min, pos2(pill.left(), strip.rect.bottom())),
        Rect::from_min_max(pos2(pill.right(), strip.rect.top()), strip.rect.max),
    ];
    for side in beside {
        if side.is_positive() {
            tabs.draw(
                &painter.with_clip_rect(side),
                color::secondary().gamma_multiply(opacity),
            );
        }
    }
    let pill_ix = Interaction {
        pointer: ix
            .pointer
            .map(|p| p - (pill.center() - strip.rect.center())),
        ..*ix
    };
    if present > 0.001 {
        let mut faded = painter.clone();
        faded.multiply_opacity(present);
        material::knob_fill(&faded, pill, pill_radius, lifted, pill_on_glass(), &pill_ix);
    }
    tabs.draw(
        &painter.with_clip_rect(pill),
        color::secondary()
            .lerp_to_gamma(color::primary(), present)
            .gamma_multiply(opacity),
    );

    // The lens: clear glass over all of that while the bar is held.
    let _ = material::knob_lens(
        ui,
        id.with("pill-lens"),
        pill,
        pill_radius,
        lifted,
        &pill_ix,
    );

    material::focus_ring(
        &painter,
        Body {
            rect: strip.slot(as_slot(selected)),
            radius: strip.rect.height() * 0.5,
        },
        ix.focus,
    );
}

/// Where the bar named `label` was drawn last — for something that points
/// at it (the welcome tour's spotlight).
#[must_use]
pub fn last_rect(ctx: &egui::Context, label: &str) -> Option<Rect> {
    ctx.data(|d| d.get_temp::<Rect>(last_rect_id(label)))
}

fn last_rect_id(label: &str) -> egui::Id {
    egui::Id::unique(("koi.tab_bar.rect", label))
}

/// Where a bar's action is on this frame (see [`TabBar::action`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Action {
    /// Where its plain button goes.
    pub button: Rect,
    /// The shape of its glass: what anything the button turns into should
    /// leave from and land on.
    pub glass: Rect,
    /// How visible the button is: it fades out and back in while the bar
    /// turns into the sidebar.
    pub shown: f32,
}

/// Where the action of the bar named `label` is on this frame. `None`
/// before the bar is first drawn.
#[must_use]
pub fn action_rect(ctx: &egui::Context, label: &str) -> Option<Action> {
    ctx.data(|d| d.get_temp::<Action>(action_rect_id(label)))
}

fn action_rect_id(label: &str) -> egui::Id {
    egui::Id::unique(("koi.tab_bar.action", label))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::testing::{Stage, button, moved};
    use eframe::egui::vec2;

    const PLACES: [SidebarEntry<'static>; 4] = [
        SidebarEntry::Item {
            icon: lucide::HOUSE,
            label: "Home",
        },
        SidebarEntry::Item {
            icon: lucide::FILM,
            label: "Films",
        },
        SidebarEntry::Header("YOU"),
        SidebarEntry::Item {
            icon: lucide::HEART,
            label: "Favourites",
        },
    ];

    fn area() -> Rect {
        Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 400.0))
    }

    /// Where the bar for `PLACES` is in `area`.
    fn bar_in(ui: &egui::Ui, area: Rect) -> Rect {
        let font = text::control(tab_bar::TEXT);
        let tabs: f32 = PLACES
            .iter()
            .filter_map(|entry| match *entry {
                SidebarEntry::Item { label, .. } => {
                    Some(tab_width(ui, label, &font) + tab_bar::GAP)
                }
                SidebarEntry::Header(_) | SidebarEntry::Person { .. } => None,
            })
            .sum();
        shapes(area, 2.0 * tab_bar::PAD + Size::Medium.height() + tabs, 0.0).0
    }

    #[test]
    fn places_that_dont_fit_are_left_to_the_sidebar_but_the_current_one_never_is() {
        let widths = [100.0; 5];
        let each = 100.0 + tab_bar::GAP;
        assert_eq!(fit(&widths, 0, 5.0 * each,), [0, 1, 2, 3, 4]);
        // Room for three.
        let room = 3.0 * each + 1.0;
        assert_eq!(fit(&widths, 1, room), [0, 1, 2]);
        // The current place is the fifth: it takes the third's spot.
        assert_eq!(fit(&widths, 4, room), [0, 1, 4]);
        // Too narrow for anything: still the current place.
        assert_eq!(fit(&widths, 3, 10.0), [3]);
        assert_eq!(fit(&[], 0, 10.0), Vec::<usize>::new());
    }

    /// Apple: five or fewer tabs, and no overflow tab. However wide the
    /// window, the bar holds five; the current place, if later, takes the
    /// fifth's spot.
    #[test]
    fn the_bar_holds_at_most_five_places() {
        let widths = [80.0; 11];
        assert_eq!(fit(&widths, 0, 10_000.0), [0, 1, 2, 3, 4]);
        assert_eq!(fit(&widths, 8, 10_000.0), [0, 1, 2, 3, 8]);
    }

    #[test]
    fn with_a_more_button_only_the_allowed_places_get_tabs_and_as_many_as_fit() {
        let widths = [10.0; 9];
        let each = 10.0 + tab_bar::GAP;
        // No limit of five: all six allowed ones fit.
        assert_eq!(
            fit_among(&widths, 0, 100.0 * each, 6, usize::MAX),
            [0, 1, 2, 3, 4, 5]
        );
        // The current place shows though it may not have a tab of its own.
        assert_eq!(
            fit_among(&widths, 7, 100.0 * each, 3, usize::MAX),
            [0, 1, 2, 7]
        );
        // Narrow: the last ones give way, the current one stays.
        assert_eq!(fit_among(&widths, 7, 3.0 * each, 6, usize::MAX), [0, 1, 7]);
    }

    #[test]
    fn a_held_pill_takes_the_place_and_the_width_of_the_tab_it_is_over() {
        // Two tabs, 60 and 100 wide, from x = 100: centres at 130 and,
        // after the gap, 212 + the gap.
        let rect = Rect::from_min_size(pos2(100.0, 0.0), vec2(162.0 + tab_bar::GAP, 36.0));
        let strip = Strip::new(rect, &[60.0, 100.0]);
        let (first, second) = (130.0, 210.0 + tab_bar::GAP);
        assert!(strip.slot_at(first).abs() < 1e-4);
        assert!((strip.slot_at(second) - 1.0).abs() < 1e-4);
        assert!((strip.slot_at(f32::midpoint(first, second)) - 0.5).abs() < 1e-4);
        // Dragged past either end: held at the ends.
        assert!(strip.slot_at(-400.0).abs() < f32::EPSILON);
        assert!((strip.slot_at(9000.0) - 1.0).abs() < f32::EPSILON);
        // Half-way, the pill is half-way between the two widths as well.
        let between = strip.slot(0.5);
        assert!((between.width() - 80.0).abs() < 1e-4);
        assert!((between.center().x - f32::midpoint(first, second)).abs() < 1e-4);
        assert!((strip.slot(1.0).width() - 100.0).abs() < 1e-4);
        // Letting go chooses the tab under the pointer; the nearer one in
        // the gap, the end one past either end.
        assert_eq!(strip.tab_at(120.0), 0);
        assert_eq!(strip.tab_at(160.0 + tab_bar::GAP * 0.25), 0);
        assert_eq!(strip.tab_at(160.0 + tab_bar::GAP * 0.75), 1);
        assert_eq!(strip.tab_at(-50.0), 0);
        assert_eq!(strip.tab_at(9000.0), 1);
    }

    /// As on the segmented control: holding the bar and moving over the
    /// tabs changes nothing yet; the choice is made by letting go.
    #[test]
    fn a_tab_is_chosen_by_letting_go_and_the_pill_is_a_lens_while_held() {
        let mut stage = Stage::new();
        let (mut selected, mut open) = (0_usize, false);
        let area = area();
        let mut show = |stage: &mut Stage, events: Vec<egui::Event>| {
            stage.frame(events, |ui| {
                let changed =
                    TabBar::new(&mut selected, &mut open, &PLACES, "Main").show(ui, area, |_| {});
                (changed, selected)
            })
        };
        for _ in 0..3 {
            show(&mut stage, vec![]);
        }
        assert_eq!(stage.glass.len(), 1, "at rest the pill is not glass");
        let bar = stage.frame(vec![], |ui| bar_in(ui, area));
        let y = bar.center().y;
        let first = pos2(
            bar.left() + tab_bar::PAD + Size::Medium.height() + tab_bar::GAP + 10.0,
            y,
        );
        let last = pos2(bar.right() - tab_bar::PAD - 10.0, y);

        show(&mut stage, vec![moved(last)]);
        let (changed, place) = show(&mut stage, vec![button(last, true)]);
        assert_eq!(place, 0, "pressed on the last tab: nothing yet");
        assert!(!changed);
        // Pulled well below the bar: the lens stays on the bar's line.
        show(&mut stage, vec![moved(pos2(last.x, y + 120.0))]);
        for _ in 0..30 {
            show(&mut stage, vec![]);
        }
        assert_eq!(stage.glass.len(), 2, "the bar and the held lens");
        for glass in &stage.glass {
            assert!((glass.center().y - y).abs() < 0.01, "{glass:?}");
        }
        show(&mut stage, vec![moved(last)]);
        let (changed, place) = show(&mut stage, vec![button(last, false)]);
        assert_eq!(place, 2, "let go over the last tab: chosen");
        assert!(changed);

        // A plain click, without moving, chooses too.
        show(&mut stage, vec![moved(first)]);
        show(&mut stage, vec![button(first, true)]);
        let (_, place) = show(&mut stage, vec![button(first, false)]);
        assert_eq!(place, 0);
    }
}
