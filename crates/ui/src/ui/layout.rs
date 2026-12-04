//! Page-building helpers: the base logic a screen is assembled with.
//!
//! A screen should read as its structure — a page, sections, rows of
//! components — with spacing coming from the tokens, not from numbers
//! sprinkled through it.

use eframe::egui::{self, Align, Layout, Vec2};

use super::tokens::Size;

/// How many columns of at least `min_cell` fit in `available`, with `gap`
/// between them. Always at least one.
#[must_use]
pub fn columns_for(available: f32, min_cell: f32, gap: f32) -> usize {
    let fit = ((available + gap) / (min_cell + gap).max(1.0)).floor();
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "floored and clamped to at least 1.0"
    )]
    let columns = fit.max(1.0) as usize;
    columns
}

/// A row of things, centred on one line, `gap` apart. The line is as tall
/// as a small control; use [`row_tall`] when it holds something taller.
pub fn row<R>(ui: &mut egui::Ui, gap: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    row_tall(ui, Size::Small.height(), gap, add)
}

/// A row `height` points tall, its contents centred on that line.
pub fn row_tall<R>(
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
pub fn wrap<R>(ui: &mut egui::Ui, gap: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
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
pub fn stack<R>(ui: &mut egui::Ui, gap: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
        add(ui)
    })
    .inner
}

/// Scroll bars in `ui` that show while the pointer is over what scrolls —
/// hidden otherwise, thin and
/// light, brighter on the bar itself — so a page reads as scrollable when
/// the pointer is on it (without them, a page didn't look like it could
/// scroll). egui's own fade out while idle.
pub fn scroll_bar(ui: &mut egui::Ui) {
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

    #[test]
    fn columns_fill_the_width_and_never_drop_to_zero() {
        assert_eq!(columns_for(150.0, 150.0, 18.0), 1);
        assert_eq!(columns_for(317.0, 150.0, 18.0), 1);
        assert_eq!(columns_for(318.0, 150.0, 18.0), 2);
        assert_eq!(columns_for(1000.0, 150.0, 18.0), 6);
        assert_eq!(columns_for(40.0, 150.0, 18.0), 1);
    }
}
