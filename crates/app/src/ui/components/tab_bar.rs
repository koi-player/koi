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
//! One piece of glass does both jobs: its shape travels between the bar and
//! the sidebar while one set of contents fades out and the other fades in.
//! Everything on it is placed from the glass's own corner, so it travels
//! too, and the button — the one thing both shapes have — is drawn once and
//! never fades. The caller owns both the current place and whether the
//! sidebar is open, and draws its page through [`TabBar::show`], which puts
//! it under the glass and in the area the glass leaves free.

use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, FontId, Layout, Rect, Role, Shape, UiBuilder, Vec2,
    WidgetInfo, lerp, pos2,
};

use super::icon_button::IconButton;
use super::sidebar::{self, SidebarEntry};
use crate::ui::label;
use crate::ui::material::{self, Body, Glass, Liquid};
use crate::ui::motion::{self, Preset};
use crate::ui::state::{self, Interaction};
use crate::ui::tokens::{Size, color, radius, sidebar as side_tokens, tab_bar, text};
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
#[must_use = "a TabBar does nothing until it is shown"]
pub(crate) struct TabBar<'a> {
    selected: &'a mut usize,
    open: &'a mut bool,
    entries: &'a [SidebarEntry<'a>],
    label: &'a str,
}

/// Where the bar and the sidebar are in `area`, for a bar `bar_width` wide:
/// the bar centred at the top, the sidebar down the leading edge.
#[must_use]
fn shapes(area: Rect, bar_width: f32) -> (Rect, Rect) {
    let width = bar_width.min(area.width() - 2.0 * tab_bar::MARGIN).max(1.0);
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

        let tabs: f32 = self
            .places()
            .map(|(_, words)| tab_width(ui, words, &font) + tab_bar::GAP)
            .sum();
        let (bar, side) = shapes(area, 2.0 * tab_bar::PAD + button + tabs);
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
        let _ = Liquid::new(Glass::Panel)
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
            child.set_clip_rect(clip);
            child.set_opacity(bar_fade);
            child.spacing_mut().item_spacing.x = tab_bar::GAP;
            changed |= self.bar_tabs(&mut child, id, &font, bar_fade < 0.99);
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

    /// The places as tabs along the bar, with a pill behind the current
    /// one that slides when the choice changes — or, with `snap`, is simply
    /// there: the bar is only just appearing, and the choice may have been
    /// made in the sidebar. Returns whether the choice changed.
    fn bar_tabs(&mut self, ui: &mut egui::Ui, id: egui::Id, font: &FontId, snap: bool) -> bool {
        // The pill goes under the tabs, but where it goes is known only
        // once they are laid out: keep its place in the drawing order.
        let origin = ui.max_rect().left();
        let pill_slot = ui.painter().add(Shape::Noop);
        let mut changed = false;
        let mut current_rect = None;
        let places: Vec<(char, &str)> = self.places().collect();
        for (place, (glyph, words)) in places.into_iter().enumerate() {
            let current = place == *self.selected;
            let (pressed, rect) = tab(ui, glyph, words, font, current);
            if current {
                current_rect = Some(rect);
            }
            if pressed && !current {
                *self.selected = place;
                changed = true;
            }
        }
        if let Some(rect) = current_rect {
            // Measured from the bar's own edge, so the pill travels with it.
            let ctx = ui.ctx().clone();
            let slide = |name: &str, to: f32| {
                if snap {
                    motion::set(&ctx, id.with(name), to);
                    to
                } else {
                    motion::animate(&ctx, id.with(name), to, Preset::Snappy)
                }
            };
            let centre = slide("pill-x", rect.center().x - origin);
            let width = slide("pill-w", rect.width());
            let pill = Rect::from_center_size(
                pos2(origin + centre, rect.center().y),
                Vec2::new(width, rect.height()),
            );
            ui.painter().set(
                pill_slot,
                Shape::rect_filled(
                    pill,
                    pill.height() * 0.5,
                    Color32::from_white_alpha(material::to_u8(side_tokens::CURRENT)),
                ),
            );
        }
        changed
    }

    /// The places as rows down the sidebar, under their headings. Returns
    /// whether the choice changed.
    fn side_rows(&mut self, ui: &mut egui::Ui, id: egui::Id) -> bool {
        let mut changed = false;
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
                            if sidebar::row(ui, icon, label, current) && !current {
                                *self.selected = place;
                                changed = true;
                            }
                            place += 1;
                        }
                    }
                }
            });
        changed
    }
}

/// How wide a tab with these words is.
fn tab_width(ui: &egui::Ui, words: &str, font: &FontId) -> f32 {
    tab_bar::ICON
        + tab_bar::ICON_GAP
        + label::measure(ui, words, font.clone()).x
        + 2.0 * tab_bar::TAB_PAD_X
}

/// One tab of the bar: its icon and its word side by side. Returns whether
/// it was pressed, and where it is.
fn tab(ui: &mut egui::Ui, glyph: char, words: &str, font: &FontId, current: bool) -> (bool, Rect) {
    let size = Vec2::new(tab_width(ui, words, font), tab_bar::TAB_HEIGHT);
    let (rect, response) = state::pressable(ui, size);
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(Role::Tab, enabled, current, words));
    let ix = Interaction::track_pressable(ui, response.id, rect, &response);
    if ui.is_rect_visible(rect) {
        let opacity = ix.opacity();
        let painter = ui.painter();
        if !current {
            let lift =
                side_tokens::HOVER * ix.hover + side_tokens::PRESS * ix.press.clamp(0.0, 1.0);
            painter.rect_filled(
                rect,
                rect.height() * 0.5,
                Color32::from_white_alpha(material::to_u8(lift * opacity)),
            );
        }
        material::focus_ring(
            painter,
            Body {
                rect,
                radius: rect.height() * 0.5,
            },
            ix.focus,
        );
        let ink = if current {
            color::TEXT
        } else {
            color::TEXT_SECONDARY
        }
        .gamma_multiply(opacity);
        let left = rect.left() + tab_bar::TAB_PAD_X;
        label::draw(
            painter,
            pos2(left, rect.center().y),
            Align2::LEFT_CENTER,
            &glyph.to_string(),
            icon::font(tab_bar::ICON),
            ink,
        );
        label::draw(
            painter,
            pos2(left + tab_bar::ICON + tab_bar::ICON_GAP, rect.center().y),
            Align2::LEFT_CENTER,
            words,
            font.clone(),
            ink,
        );
    }
    let pressed = response.clicked();
    let _ = state::cursor(ui, response, CursorIcon::PointingHand);
    (pressed, rect)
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

    #[test]
    fn the_bar_is_centred_at_the_top_and_the_sidebar_runs_down_the_leading_edge() {
        let (bar, side) = shapes(area(), 300.0);
        assert!((bar.center().x - 300.0).abs() < 1e-3);
        assert!((bar.top() - tab_bar::MARGIN).abs() < 1e-3);
        assert!((bar.height() - tab_bar::HEIGHT).abs() < 1e-3);
        assert!((side.left() - tab_bar::MARGIN).abs() < 1e-3);
        assert!((side.width() - tab_bar::SIDEBAR_WIDTH).abs() < 1e-3);
        assert!((side.bottom() - (400.0 - tab_bar::MARGIN)).abs() < 1e-3);
        // A bar too wide for the window is held inside it.
        let (wide, _) = shapes(area(), 5000.0);
        assert!(wide.left() >= tab_bar::MARGIN - 1e-3 && wide.right() <= 600.0 - tab_bar::MARGIN);
    }

    #[test]
    fn the_glass_is_the_bar_at_one_end_and_the_sidebar_at_the_other() {
        let (bar, side) = shapes(area(), 300.0);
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
        let bar_glass = stage.glass[0];

        // The button at the bar's leading end. The bar is as wide as its
        // tabs, which the glass that was drawn for it tells.
        let button_at = pos2(
            bar_glass.left() + tab_bar::PAD + 18.0,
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
