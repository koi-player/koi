//! A list of rows to reorder by dragging (Settings → Browsing: the libraries
//! in the top bar; Settings → Ratings: the sites shown). Each row has a
//! grip at its end; a row picked up by it follows the pointer, a faint slot
//! shows where it will land, and the other rows slide out of the way. Each
//! row also has its on/off switch.

use eframe::egui::{self, Rect, Sense, Stroke, UiBuilder, Vec2, pos2};

use crate::ui::components::Toggle;
use crate::ui::components::list_row::Lead;
use crate::ui::label;
use crate::ui::motion::{self, Preset};
use crate::ui::tokens::{Size, color, list, radius};
use crate::widgets::icon::{self, lucide};

/// One row: what it is called, what leads it, and its switch.
pub(super) struct Row<'a> {
    pub(super) id: &'a str,
    pub(super) name: &'a str,
    pub(super) icon: Icon<'a>,
    pub(super) on: bool,
    /// Whether its switch can be turned now (a list may be full).
    pub(super) open: bool,
    /// Whether the row can be used at all: one that can't is dimmed, and
    /// neither moves nor switches.
    pub(super) enabled: bool,
}

/// What stands before a row's name.
pub(super) enum Icon<'a> {
    Glyph(char),
    /// A drawing this wide: a logo.
    Drawn(f32, Lead<'a>),
}

/// What the user did this frame.
#[derive(Default)]
pub(super) struct Done {
    /// The ids in their new order, once a row is dropped in a new place.
    pub(super) order: Option<Vec<String>>,
    /// A switch was turned: the row's id and whether it is on now.
    pub(super) switched: Option<(String, bool)>,
}

/// The row being dragged: its id, and how far down the row the pointer
/// took hold of it.
#[derive(Clone, Debug)]
struct Held {
    id: String,
    grab: f32,
    /// The slot it would land in, as of the last frame.
    slot: usize,
}

fn held_id() -> egui::Id {
    egui::Id::unique("settings-reorder-held")
}

/// How long after a drop the rows still slide into their places.
const SETTLE: f64 = 0.5;

fn dropped_id() -> egui::Id {
    egui::Id::unique("settings-reorder-dropped")
}

/// Whether a row was dropped less than [`SETTLE`] ago: the rows may still
/// be on their way to their places.
fn dropped_recently(ctx: &egui::Context) -> bool {
    let now = ctx.input(|i| i.time);
    ctx.data(|d| d.get_temp::<f64>(dropped_id()))
        .is_some_and(|at| now - at < SETTLE)
}

/// Draws `rows` one under another, in the room they need.
#[allow(
    clippy::too_many_lines,
    reason = "one frame of a drag: place, draw, drop"
)]
pub(super) fn show(ui: &mut egui::Ui, rows: &[Row<'_>]) -> Done {
    let mut done = Done::default();
    let height = list::ROW;
    #[allow(clippy::cast_precision_loss, reason = "a handful of rows")]
    let total = height * rows.len() as f32;
    let (area, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), total), Sense::hover());
    let ctx = ui.ctx().clone();
    let held: Option<Held> = ctx.data(|d| d.get_temp(held_id()));
    // The button is up: whatever was held is dropped, wherever the pointer
    // is (the grip may not report it).
    let released = held.is_some() && !ctx.input(|i| i.pointer.any_down());
    let pointer_y = ctx.input(|i| i.pointer.interact_pos().map(|p| p.y));

    // Where the held row is, and the slot it would land in.
    let held_index = held
        .as_ref()
        .and_then(|h| rows.iter().position(|row| row.id == h.id));
    let held_top = held
        .as_ref()
        .zip(pointer_y)
        .map(|(h, y)| (y - h.grab).clamp(area.top(), (area.bottom() - height).max(area.top())));
    let last_slot = held.as_ref().map(|h| h.slot);
    let slot = held_top.map(|top| {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a row number"
        )]
        let at = ((top + height * 0.5 - area.top()) / height)
            .floor()
            .max(0.0) as usize;
        at.min(rows.len().saturating_sub(1))
    });
    // No pointer position this frame (it left the window): where it was.
    let slot = slot
        .or(last_slot)
        .map(|s| s.min(rows.len().saturating_sub(1)));

    // The order as it would be if dropped now.
    let mut shown: Vec<usize> = (0..rows.len()).collect();
    if let (Some(from), Some(to)) = (held_index, slot) {
        let moved = shown.remove(from);
        shown.insert(to, moved);
    }

    // The slot where the held row will go.
    if let (Some(_), Some(to)) = (held_index, slot) {
        #[allow(clippy::cast_precision_loss, reason = "a row number")]
        let top = area.top() + to as f32 * height;
        let slot_rect =
            Rect::from_min_size(pos2(area.left(), top), Vec2::new(area.width(), height))
                .shrink2(Vec2::new(0.0, 3.0));
        ui.painter()
            .rect_filled(slot_rect, radius::FIELD, color::wash(14));
        ui.painter().rect_stroke(
            slot_rect,
            radius::FIELD,
            Stroke::new(1.0, color::wash(46)),
            egui::StrokeKind::Inside,
        );
    }

    // Hairlines between the slots.
    let inset = list::tiled_inset();
    for k in 1..rows.len() {
        #[allow(clippy::cast_precision_loss, reason = "a row number")]
        let y = area.top() + k as f32 * height;
        ui.painter().hline(
            (area.left() + inset)..=(area.right() - list::PAD_X),
            y,
            Stroke::new(1.0, color::separator()),
        );
    }

    // The rows that stay in the list first, the held one over them.
    let mut order_of_drawing: Vec<usize> =
        (0..rows.len()).filter(|i| Some(*i) != held_index).collect();
    order_of_drawing.extend(held_index);
    let mut next_held = held.clone();
    if let (Some(h), Some(s)) = (next_held.as_mut(), slot) {
        h.slot = s;
    }
    let mut dropped = false;
    // Several lists can share a page, and one row is held at a time: only
    // the list it belongs to looks after it.
    let mut started = false;
    for index in order_of_drawing {
        let row = &rows[index];
        let is_held = Some(index) == held_index;
        // Animated as a place within the list, not on the screen: the list
        // itself moves as one piece with the page (scrolling, the section
        // rising in), and rows that chased it with a spring slid about
        // while nothing else did.
        let id = egui::Id::unique(("settings-reorder-row", row.id));
        let y = if let (true, Some(top)) = (is_held, held_top) {
            // Its animation follows it, so that when it is dropped it stays
            // where it is instead of sliding in from where it started.
            motion::set(&ctx, id, top - area.top());
            top
        } else {
            let at = shown.iter().position(|i| *i == index).unwrap_or(index);
            #[allow(clippy::cast_precision_loss, reason = "a row number")]
            let target = at as f32 * height;
            // Only a drag moves rows; otherwise they are where they belong.
            let offset = if held.is_some() || dropped_recently(&ctx) {
                motion::animate(&ctx, id, target, Preset::Smooth)
            } else {
                motion::set(&ctx, id, target);
                target
            };
            area.top() + offset
        };
        let rect = Rect::from_min_size(pos2(area.left(), y), Vec2::new(area.width(), height));
        if is_held {
            // Lifted: a fill of its own over the list.
            ui.painter()
                .rect_filled(rect, radius::FIELD, color::wash(28));
        }
        let mut child = ui.new_child(
            UiBuilder::new()
                .id_salt(("settings-reorder-ui", row.id))
                .max_rect(rect),
        );
        if !row.enabled {
            child.disable();
        }
        let titled = super::row(row.name);
        let titled = match row.icon {
            Icon::Glyph(glyph) => titled.icon(glyph),
            Icon::Drawn(width, draw) => titled.lead(width, draw),
        };
        let _ = titled.show_with(&mut child, |ui| {
            // From the right: the grip, then the switch.
            let (grip, response) =
                ui.allocate_exact_size(Vec2::splat(Size::Small.height()), Sense::drag());
            let name = format!("Move {}", row.name);
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
            let ink = if response.hovered() || response.dragged() {
                color::primary()
            } else {
                color::secondary()
            };
            label::draw_centred_ink(
                ui.painter(),
                grip.center(),
                &lucide::GRIP_VERTICAL.to_string(),
                icon::font(Size::Small.icon()),
                ink,
            );
            if response.hovered() || response.dragged() {
                ui.ctx().set_cursor_icon(if response.dragged() {
                    egui::CursorIcon::Grabbing
                } else {
                    egui::CursorIcon::Grab
                });
            }
            if response.drag_started()
                && let Some(pointer) = ui.ctx().input(|i| i.pointer.interact_pos())
            {
                next_held = Some(Held {
                    id: row.id.to_owned(),
                    grab: pointer.y - rect.top(),
                    slot: index,
                });
                started = true;
            }
            if response.drag_stopped() {
                dropped = true;
            }
            let mut on = row.on;
            if ui
                .add_enabled(row.open, Toggle::new(&mut on, row.name))
                .changed()
            {
                done.switched = Some((row.id.to_owned(), on));
            }
        });
    }

    if held_index.is_none() && !started {
        return done;
    }
    if dropped || released {
        if held_index.is_some() && shown != (0..rows.len()).collect::<Vec<_>>() {
            done.order = Some(shown.iter().map(|i| rows[*i].id.to_owned()).collect());
        }
        if held_index.is_some() {
            let now = ctx.input(|i| i.time);
            ctx.data_mut(|d| d.insert_temp(dropped_id(), now));
            ctx.request_repaint();
        }
        next_held = None;
    }
    ctx.data_mut(|d| match next_held {
        Some(h) => {
            d.insert_temp(held_id(), h);
        }
        None => d.remove::<Held>(held_id()),
    });
    if held.is_some() {
        ctx.request_repaint();
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Role;
    use egui_kittest::kittest::Queryable;

    /// Dragging a row by its grip moves it, and does so again and again:
    /// the second drag works as the first did.
    #[test]
    fn a_row_can_be_dragged_to_a_new_place_more_than_once() {
        let order: Vec<String> = ["Films", "Shows", "Music"].map(str::to_owned).to_vec();
        let mut harness = crate::ui_test::harness([500.0, 300.0], order, |ui, order| {
            let rows: Vec<Row<'_>> = order
                .iter()
                .map(|name| Row {
                    id: name,
                    name,
                    icon: Icon::Glyph(lucide::FILM),
                    on: true,
                    open: true,
                    enabled: true,
                })
                .collect();
            if let Some(new) = show(ui, &rows).order {
                *order = new;
            }
        });
        harness.run_steps(5);
        let drag = |harness: &mut egui_kittest::Harness<'_, Vec<String>>, name: &str, rows: f32| {
            let grip = harness
                .get_by_role_and_label(Role::Button, &format!("Move {name}"))
                .rect()
                .center();
            harness.hover_at(grip);
            harness.run_steps(2);
            harness.drag_at(grip);
            harness.run_steps(2);
            let to = grip + egui::vec2(0.0, rows * list::ROW);
            harness.hover_at(to);
            harness.run_steps(8);
            harness.drop_at(to);
            harness.run_steps(12);
        };
        drag(&mut harness, "Films", 2.0);
        assert_eq!(harness.state(), &["Shows", "Music", "Films"]);
        drag(&mut harness, "Films", -2.0);
        assert_eq!(harness.state(), &["Films", "Shows", "Music"]);
    }
}
