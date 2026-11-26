//! Page-building helpers: the base logic a screen is assembled with.
//!
//! A screen should read as its structure — a page, sections, rows of
//! components — with spacing coming from the tokens, not from numbers
//! sprinkled through it.

use eframe::egui::{self, Align, Layout, Pos2, Rect, Vec2};

use super::label;
use super::tokens::{Size, color, space, text};

/// How many columns of at least `min_cell` fit in `available`, with `gap`
/// between them. Always at least one.
#[must_use]
#[allow(dead_code, reason = "for the first page built on the foundation")]
pub(crate) fn columns_for(available: f32, min_cell: f32, gap: f32) -> usize {
    let fit = ((available + gap) / (min_cell + gap).max(1.0)).floor();
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "floored and clamped to at least 1.0"
    )]
    let columns = fit.max(1.0) as usize;
    columns
}

/// A grid of equal cells that reflows with the available width — the layout
/// behind a poster grid.
#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(dead_code, reason = "for the first page built on the foundation")]
pub(crate) struct Grid {
    pub(crate) columns: usize,
    pub(crate) cell: Vec2,
    pub(crate) gap: Vec2,
}

#[allow(dead_code, reason = "for the first page built on the foundation")]
impl Grid {
    /// A grid of `cell`-sized cells filling `available` width.
    #[must_use]
    pub(crate) fn new(available: f32, cell: Vec2, gap: Vec2) -> Self {
        Self {
            columns: columns_for(available, cell.x, gap.x),
            cell,
            gap,
        }
    }

    /// Rows needed for `count` cells.
    #[must_use]
    pub(crate) fn rows(&self, count: usize) -> usize {
        count.div_ceil(self.columns.max(1))
    }

    /// Total height of `count` cells.
    #[must_use]
    pub(crate) fn height(&self, count: usize) -> f32 {
        let rows = self.rows(count);
        if rows == 0 {
            return 0.0;
        }
        #[allow(clippy::cast_precision_loss, reason = "row counts are small")]
        let rows = rows as f32;
        rows * self.cell.y + (rows - 1.0) * self.gap.y
    }

    /// Where cell `index` goes, with the grid's top-left at `origin`.
    #[must_use]
    pub(crate) fn cell_rect(&self, origin: Pos2, index: usize) -> Rect {
        let columns = self.columns.max(1);
        #[allow(clippy::cast_precision_loss, reason = "grid indices are small")]
        let (col, row) = ((index % columns) as f32, (index / columns) as f32);
        let offset = Vec2::new(
            col * (self.cell.x + self.gap.x),
            row * (self.cell.y + self.gap.y),
        );
        Rect::from_min_size(origin + offset, self.cell)
    }
}

/// A row of things, centred on one line, `gap` apart. The line is as tall
/// as a small control; use [`row_tall`] when it holds something taller.
pub(crate) fn row<R>(ui: &mut egui::Ui, gap: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    row_tall(ui, Size::Small.height(), gap, add)
}

/// A row `height` points tall, its contents centred on that line.
pub(crate) fn row_tall<R>(
    ui: &mut egui::Ui,
    height: f32,
    gap: f32,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), height),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
            add(ui)
        },
    )
    .inner
}

/// A row that wraps onto more lines when it runs out of width.
///
/// "Width" is what can be seen: the room the layout offers, or the visible
/// area if that is narrower. A page can be laid out wider than its window —
/// one long fixed row is enough to stretch it — and a wrapping row that
/// trusted the layout alone would then run off the edge instead of wrapping.
pub(crate) fn wrap<R>(ui: &mut egui::Ui, gap: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let width = wrap_width(
        ui.available_width(),
        ui.cursor().left(),
        ui.clip_rect().right(),
    );
    ui.allocate_ui_with_layout(
        Vec2::new(width, 0.0),
        Layout::left_to_right(Align::Center).with_main_wrap(true),
        |ui| {
            ui.set_max_width(width);
            ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
            add(ui)
        },
    )
    .inner
}

/// The width a wrapping row may use: what the layout offers from `left`,
/// but never past `visible_right`, and never nothing.
#[must_use]
fn wrap_width(available: f32, left: f32, visible_right: f32) -> f32 {
    available.min(visible_right - left).max(1.0)
}

/// A column of things, `gap` apart.
pub(crate) fn stack<R>(ui: &mut egui::Ui, gap: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
        add(ui)
    })
    .inner
}

/// A titled block of a page: heading, optional note, then its content.
#[allow(dead_code, reason = "for the first page built on the foundation")]
pub(crate) fn section<R>(
    ui: &mut egui::Ui,
    heading: &str,
    note: Option<&str>,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    ui.add_space(space::XL);
    label::show(ui, heading, text::heading(), color::TEXT);
    if let Some(note) = note {
        ui.add_space(space::XS);
        label::show(ui, note, text::caption(), color::TEXT_SECONDARY);
    }
    ui.add_space(space::M);
    stack(ui, space::M, add)
}

/// Scroll bars in `ui` that show while the pointer is over what scrolls —
/// hidden otherwise, thin and
/// light, brighter on the bar itself — so a page reads as scrollable when
/// the pointer is on it (without them, a page didn't look like it could
/// scroll). egui's own fade out while idle.
pub(crate) fn scroll_bar(ui: &mut egui::Ui) {
    use super::tokens::scroll;
    let mut style = egui::style::ScrollStyle::thin();
    style.bar_width = scroll::BAR;
    style.floating_width = scroll::BAR * 0.6;
    style.foreground_color = true;
    style.dormant_background_opacity = 0.0;
    style.active_background_opacity = 0.0;
    style.interact_background_opacity = 0.1;
    style.dormant_handle_opacity = scroll::DORMANT;
    style.active_handle_opacity = scroll::ACTIVE;
    style.interact_handle_opacity = scroll::HELD;
    ui.spacing_mut().scroll = style;
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{pos2, vec2};

    #[test]
    fn a_wrapping_row_stops_at_what_can_be_seen() {
        // The layout offers less than is visible: the layout decides.
        assert!((wrap_width(300.0, 20.0, 900.0) - 300.0).abs() < f32::EPSILON);
        // The page was stretched wider than its window: the window decides.
        assert!((wrap_width(1400.0, 20.0, 900.0) - 880.0).abs() < f32::EPSILON);
        // Starting beyond the visible edge: a sliver, never nothing or less.
        assert!((wrap_width(1400.0, 950.0, 900.0) - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn columns_fill_the_width_and_never_drop_to_zero() {
        assert_eq!(columns_for(150.0, 150.0, 18.0), 1);
        assert_eq!(columns_for(317.0, 150.0, 18.0), 1);
        assert_eq!(columns_for(318.0, 150.0, 18.0), 2);
        assert_eq!(columns_for(1000.0, 150.0, 18.0), 6);
        assert_eq!(columns_for(40.0, 150.0, 18.0), 1);
    }

    #[test]
    fn grid_places_cells_row_by_row() {
        let grid = Grid::new(500.0, vec2(150.0, 225.0), vec2(18.0, 60.0));
        assert_eq!(grid.columns, 3);
        assert_eq!(grid.rows(7), 3);
        assert!((grid.height(7) - (3.0 * 225.0 + 2.0 * 60.0)).abs() < 1e-3);
        assert!(grid.height(0).abs() < f32::EPSILON);
        let origin = pos2(10.0, 20.0);
        assert_eq!(grid.cell_rect(origin, 0).min, origin);
        assert_eq!(
            grid.cell_rect(origin, 4).min,
            pos2(10.0 + 168.0, 20.0 + 285.0)
        );
    }
}
