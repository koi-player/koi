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
use super::segmented::{Move, PILL, as_slot, keyed};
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
/// When the places don't all fit on the bar, it shows as many as do — the
/// current one always among them — and ends in a "More" button that opens
/// the sidebar, which lists them all (features/0012).
#[must_use = "a TabBar does nothing until it is shown"]
pub(crate) struct TabBar<'a> {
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
}

/// The name of the button at the bar's end when not every place fits.
pub(crate) const MORE_LABEL: &str = "More places";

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
    pub(crate) fn new(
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
        }
    }

    /// With `away`, the page shown isn't the current place's own (an item's
    /// page, the settings): no tab reads as chosen — the pill fades out,
    /// the sidebar marks no row — though the place is still remembered, and
    /// choosing it again goes back to it.
    pub(crate) fn away(mut self, away: bool) -> Self {
        self.away = away;
        self
    }

    /// Keeps `width` clear at both ends of the window, for the page's own
    /// controls beside the bar. The bar stays centred.
    pub(crate) fn reserve(mut self, width: f32) -> Self {
        self.reserve = width.max(0.0);
        self
    }

    /// Sets `again` when the current place is chosen again (a click on its
    /// tab or its row) — the choice doesn't change, but a page shown over
    /// the place's own (an item's, the settings) should go.
    pub(crate) fn reselected(mut self, again: &'a mut bool) -> Self {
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
            SidebarEntry::Header(_) => None,
        })
    }

    /// Draws the page, and over it the bar — or the sidebar, or the glass
    /// on its way between them. `area` is the whole of the window's content
    /// area; `page` gets the part of it the glass leaves free. Returns
    /// whether the current place changed on this frame.
    pub(crate) fn show(
        mut self,
        ui: &mut egui::Ui,
        area: Rect,
        page: impl FnOnce(&mut egui::Ui),
    ) -> bool {
        let id = ui.scope_id().with(("tab-bar", self.label));
        let ctx = ui.ctx().clone();
        let font = text::control(tab_bar::TEXT);
        let button = Size::Medium.height();

        let widths: Vec<f32> = self
            .places()
            .map(|(_, words)| tab_width(ui, words, &font))
            .collect();
        let room = area.width() - 2.0 * (tab_bar::MARGIN + self.reserve + tab_bar::PAD) - button;
        let shown = fit(&widths, *self.selected, room, button);
        let more = shown.len() < widths.len();
        let tabs: f32 = shown.iter().map(|&i| widths[i] + tab_bar::GAP).sum();
        let end = if more { button } else { 0.0 };
        let (bar, side) = shapes(area, 2.0 * tab_bar::PAD + button + tabs + end, self.reserve);
        let open = motion::animate(
            &ctx,
            id.with("open"),
            if *self.open { 1.0 } else { 0.0 },
            Preset::Expand,
        );

        // The page first: the glass floats over it, and shows it through.
        let mut under = ui.new_child(
            UiBuilder::new()
                .id_salt(id.with("page"))
                .max_rect(page_area(area, bar, side, open)),
        );
        page(&mut under);

        let body = morph(bar, side, open);
        // On its way between the two shapes the glass is a different size
        // every frame: it is given room for the largest it will be.
        let target = if *self.open { 1.0 } else { 0.0 };
        let changing = motion::current(&ctx, id.with("open"))
            .is_some_and(|(at, speed)| (at - target).abs() > 1e-3 || speed.abs() > 1e-3);
        let room = if changing {
            bar.size().max(side.size())
        } else {
            Vec2::ZERO
        };
        let _ = Liquid::new(Glass::Bar)
            .room(room)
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
            let changing = bar_fade < 0.99;
            if changing {
                child.set_clip_rect(clip);
            }
            child.set_opacity(bar_fade);
            changed |= self.bar_tabs(&mut child, id, &font, &shown, changing);
            if more {
                let at = from + Vec2::new(tabs, (tab_bar::HEIGHT - button) * 0.5);
                let place = Rect::from_min_size(at, Vec2::splat(button));
                if more_button(ui, id, place, clip, bar_fade) {
                    *self.open = true;
                }
            }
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
            child.set_opacity(side_fade);
            child.spacing_mut().item_spacing.y = side_tokens::GAP;
            changed |= self.side_rows(&mut child, id);
        }

        // The button last, so it is on top: the one thing that is the same
        // in both shapes, in the glass's leading top corner throughout.
        let mut corner = ui.new_child(UiBuilder::new().id_salt(id.with("toggle")).max_rect(
            Rect::from_min_size(body.rect.min + inset, Vec2::splat(button)),
        ));
        corner.set_clip_rect(clip);
        let words = if *self.open {
            "Hide sidebar"
        } else {
            "Show sidebar"
        };
        if corner
            .add(IconButton::new(lucide::PANEL_LEFT, words).plain())
            .clicked()
        {
            *self.open = !*self.open;
        }
        changed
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
                            if sidebar::row(ui, icon, label, current && !self.away) {
                                if current {
                                    again = true;
                                } else {
                                    *self.selected = place;
                                    changed = true;
                                }
                            }
                            place += 1;
                        }
                    }
                }
            });
        if again {
            self.chosen_again();
        }
        changed
    }
}

/// The "More" button at the bar's end, at `place`, faded with the bar's
/// contents. Returns whether it was pressed.
fn more_button(ui: &mut egui::Ui, id: Id, place: Rect, clip: Rect, fade: f32) -> bool {
    let mut end = ui.new_child(UiBuilder::new().id_salt(id.with("more")).max_rect(place));
    end.set_clip_rect(clip);
    end.set_opacity(fade);
    end.add(IconButton::new(lucide::ELLIPSIS, MORE_LABEL).plain())
        .clicked()
}

/// Which places the bar shows, given each one's width, the current place
/// and the `room` for tabs: all of them if they fit; otherwise the first
/// few that fit beside a "More" button `more` wide — with the current
/// place in place of the last of them when it would be left off. Never
/// none: a bar too narrow for one tab still shows the current place.
#[must_use]
fn fit(widths: &[f32], selected: usize, room: f32, more: f32) -> Vec<usize> {
    let width = |places: &[usize]| -> f32 {
        places
            .iter()
            .filter_map(|&i| widths.get(i))
            .map(|w| w + tab_bar::GAP)
            .sum()
    };
    let all: Vec<usize> = (0..widths.len()).collect();
    if widths.is_empty() || width(&all) <= room {
        return all;
    }
    let room = room - more;
    let mut shown: Vec<usize> = Vec::new();
    for (place, w) in widths.iter().enumerate() {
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
        while !shown.is_empty() && width(&shown) + own > room {
            shown.pop();
        }
        shown.push(selected);
    }
    shown
}

/// How wide a tab with these words is.
fn tab_width(ui: &egui::Ui, words: &str, font: &FontId) -> f32 {
    tab_bar::ICON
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
            label::draw(
                painter,
                at,
                Align2::LEFT_CENTER,
                &glyph.to_string(),
                icon::font(tab_bar::ICON),
                ink,
            );
            label::draw(
                painter,
                at + Vec2::new(tab_bar::ICON + tab_bar::ICON_GAP, 0.0),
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
                Color32::from_white_alpha(material::to_u8(side_tokens::HOVER * ix.hover)),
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
                color::TEXT_SECONDARY.gamma_multiply(opacity),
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
        material::knob_fill(&faded, pill, pill_radius, lifted, PILL, &pill_ix);
    }
    tabs.draw(
        &painter.with_clip_rect(pill),
        color::TEXT_SECONDARY
            .lerp_to_gamma(color::TEXT, present)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::testing::{Stage, button, key, moved};
    use eframe::egui::{Key, vec2};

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
                SidebarEntry::Header(_) => None,
            })
            .sum();
        shapes(area, 2.0 * tab_bar::PAD + Size::Medium.height() + tabs, 0.0).0
    }

    #[test]
    fn the_bar_is_centred_at_the_top_and_the_sidebar_runs_down_the_leading_edge() {
        let (bar, side) = shapes(area(), 300.0, 0.0);
        assert!((bar.center().x - 300.0).abs() < 1e-3);
        assert!((bar.top() - tab_bar::MARGIN).abs() < 1e-3);
        assert!((bar.height() - tab_bar::HEIGHT).abs() < 1e-3);
        assert!((side.left() - tab_bar::MARGIN).abs() < 1e-3);
        assert!((side.width() - tab_bar::SIDEBAR_WIDTH).abs() < 1e-3);
        assert!((side.bottom() - (400.0 - tab_bar::MARGIN)).abs() < 1e-3);
        // A bar too wide for the window is held inside it.
        let (wide, _) = shapes(area(), 5000.0, 0.0);
        assert!(wide.left() >= tab_bar::MARGIN - 1e-3 && wide.right() <= 600.0 - tab_bar::MARGIN);
        // And clear of what is kept free at the window's ends, still centred.
        let (kept, _) = shapes(area(), 5000.0, 100.0);
        assert!(kept.left() >= 100.0 + tab_bar::MARGIN - 1e-3);
        assert!(kept.right() <= 500.0 - tab_bar::MARGIN + 1e-3);
        assert!((kept.center().x - 300.0).abs() < 1e-3);
    }

    #[test]
    fn places_that_dont_fit_are_left_to_the_sidebar_but_the_current_one_never_is() {
        let widths = [100.0, 100.0, 100.0, 100.0, 100.0];
        let each = 100.0 + tab_bar::GAP;
        assert_eq!(fit(&widths, 0, 5.0 * each, 36.0), [0, 1, 2, 3, 4]);
        // Room for three beside the More button.
        let room = 36.0 + 3.0 * each + 1.0;
        assert_eq!(fit(&widths, 1, room, 36.0), [0, 1, 2]);
        // The current place is the fifth: it takes the third's spot.
        assert_eq!(fit(&widths, 4, room, 36.0), [0, 1, 4]);
        // Too narrow for anything: still the current place.
        assert_eq!(fit(&widths, 3, 10.0, 36.0), [3]);
        assert_eq!(fit(&[], 0, 10.0, 36.0), Vec::<usize>::new());
    }

    #[test]
    fn the_glass_is_the_bar_at_one_end_and_the_sidebar_at_the_other() {
        let (bar, side) = shapes(area(), 300.0, 0.0);
        let closed = morph(bar, side, 0.0);
        assert_eq!(closed.rect, bar);
        assert!(
            (closed.radius - tab_bar::HEIGHT * 0.5).abs() < 1e-3,
            "a capsule"
        );
        let opened = morph(bar, side, 1.0);
        assert_eq!(opened.rect, side);
        assert!((opened.radius - radius::PANEL).abs() < 1e-3);
        let between = morph(bar, side, 0.5);
        assert!(between.rect.height() > bar.height() && between.rect.height() < side.height());
    }

    #[test]
    fn the_two_sets_of_contents_never_show_at_once() {
        assert_eq!(fades(0.0), (1.0, 0.0));
        assert_eq!(fades(1.0), (0.0, 1.0));
        for step in 0..=20_u8 {
            let (bar, side) = fades(f32::from(step) / 20.0);
            assert!(bar.min(side) < 1e-6, "at step {step}: {bar} and {side}");
        }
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

    #[test]
    fn arrows_move_the_choice_along_a_focused_bar() {
        let mut stage = Stage::new();
        let (mut selected, mut open) = (0_usize, false);
        let area = area();
        let mut show = |stage: &mut Stage, events: Vec<egui::Event>| {
            stage.frame(events, |ui| {
                let id = ui.scope_id().with(("tab-bar", "Main")).with("tabs");
                let _ =
                    TabBar::new(&mut selected, &mut open, &PLACES, "Main").show(ui, area, |_| {});
                (id, selected)
            })
        };
        let (id, _) = show(&mut stage, vec![]);
        stage.ctx.memory_mut(|m| m.request_focus(id));
        show(&mut stage, vec![]);
        show(&mut stage, vec![]);
        let (_, place) = show(&mut stage, vec![key(Key::ArrowRight, true)]);
        assert_eq!(place, 1);
        assert!(
            stage.ctx.memory(|m| m.has_focus(id)),
            "the arrow moved the choice, not the focus"
        );
        show(&mut stage, vec![key(Key::ArrowRight, false)]);
        let (_, place) = show(&mut stage, vec![key(Key::End, true)]);
        assert_eq!(place, 2);
    }

    #[test]
    fn its_button_opens_it_into_a_sidebar_and_back_and_a_row_changes_the_place() {
        let mut stage = Stage::new();
        let (mut selected, mut open) = (0_usize, false);
        let area = area();
        let mut show = |stage: &mut Stage, events: Vec<egui::Event>| {
            stage.frame(events, |ui| {
                let mut page = Rect::NOTHING;
                let changed =
                    TabBar::new(&mut selected, &mut open, &PLACES, "Main")
                        .show(ui, area, |ui| page = ui.max_rect());
                ((changed, page), selected, open)
            })
        };
        // Closed: one piece of glass, and the page begins below the bar.
        for _ in 0..3 {
            show(&mut stage, vec![]);
        }
        let ((_, page), ..) = show(&mut stage, vec![]);
        assert_eq!(stage.glass.len(), 1);
        assert!(page.top() > tab_bar::HEIGHT && page.left().abs() < 1e-3);
        let bar = stage.frame(vec![], |ui| bar_in(ui, area));

        // The button at the bar's leading end.
        let button_at = pos2(
            bar.left() + tab_bar::PAD + 18.0,
            tab_bar::MARGIN + tab_bar::HEIGHT * 0.5,
        );
        show(&mut stage, vec![moved(button_at)]);
        show(&mut stage, vec![button(button_at, true)]);
        let (_, _, opened) = show(&mut stage, vec![button(button_at, false)]);
        assert!(opened, "the button opens the sidebar");
        for _ in 0..90 {
            show(&mut stage, vec![]);
        }
        let ((_, page), ..) = show(&mut stage, vec![]);
        assert_eq!(stage.glass.len(), 1, "still one piece of glass");
        assert!(stage.glass[0].height() > 300.0, "now the sidebar's shape");
        assert!(
            page.left() > tab_bar::SIDEBAR_WIDTH,
            "the page is beside it"
        );
        assert!((page.top() - area.top()).abs() < 1e-3);

        // The third place — "Favourites" — under its heading: below the
        // button, two rows, the gap above the heading and the heading.
        let row_y = tab_bar::MARGIN
            + side_tokens::PAD
            + Size::Medium.height()
            + side_tokens::GAP
            + 2.0 * (side_tokens::ROW + side_tokens::GAP)
            + side_tokens::GROUP_GAP
            + side_tokens::GAP
            + side_tokens::HEADER
            + side_tokens::GAP
            + side_tokens::ROW * 0.5;
        let row_at = pos2(tab_bar::MARGIN + 100.0, row_y);
        show(&mut stage, vec![moved(row_at)]);
        show(&mut stage, vec![button(row_at, true)]);
        let ((changed, _), place, _) = show(&mut stage, vec![button(row_at, false)]);
        assert_eq!(place, 2);
        assert!(changed);

        // The same button, now at the sidebar's top, closes it again.
        let close_at = pos2(
            tab_bar::MARGIN + side_tokens::PAD + 18.0,
            tab_bar::MARGIN + side_tokens::PAD + 18.0,
        );
        show(&mut stage, vec![moved(close_at)]);
        show(&mut stage, vec![button(close_at, true)]);
        let (_, _, opened) = show(&mut stage, vec![button(close_at, false)]);
        assert!(!opened, "and closes it again");
    }
}
