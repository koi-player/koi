//! Switch account: the saved accounts in a menu of their own, coming out
//! of the account menu's row beside it, as a macOS submenu does. In the
//! menu itself every account was a tall row, and the menu grew with each.

use eframe::egui::{self, Area, Id, Order, Rect, Sense, UiBuilder, Vec2, pos2};

use super::row::{Row, line};
use super::{ADD_ACCOUNT, Ask, Choice, Saved};
use crate::ui::popup;
use crate::ui::tokens::{account_menu as tokens, menu};
use crate::widgets::icon::lucide;

/// Where the row that opens it was last frame, and whether it is open.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct State {
    pub(super) open: bool,
    pub(super) row: Option<Rect>,
}

pub(super) fn state(ctx: &egui::Context, id: Id) -> State {
    ctx.data(|d| d.get_temp::<State>(id)).unwrap_or_default()
}

pub(super) fn set_state(ctx: &egui::Context, id: Id, state: State) {
    ctx.data_mut(|d| d.insert_temp(id, state));
}

/// Draws the accounts menu beside `row`, the Switch account row, while it
/// is open or going. What was chosen in it.
pub(super) fn show(ctx: &egui::Context, id: Id, row: Rect, accounts: &[Saved]) -> Option<Choice> {
    let open = state(ctx, id).open;
    let presence = popup::presence(ctx, id.with("presence"), open);
    if !presence.visible {
        return None;
    }
    let others: Vec<&Saved> = accounts.iter().filter(|a| !a.current).collect();
    // One row an account, and Add an account under a line.
    let gap = if others.is_empty() {
        0.0
    } else {
        menu::SEPARATOR
    };
    let height =
        others.iter().map(|_| menu::row()).sum::<f32>() + menu::row() + gap + 2.0 * menu::INSET;
    let size = Vec2::new(tokens::SWITCH_WIDTH, height);
    let rect = placed(row, size, ctx.content_rect());

    let mut chosen = None;
    let area = Area::new(id.with("area"))
        .order(Order::Foreground)
        .fixed_pos(rect.min)
        .interactable(open)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            // It unrolls from beside its row.
            let body = popup::unrolled(row, rect, presence.progress);
            let _ = popup::panel(ui, id.with("glass"), body, menu::RADIUS, presence);
            ui.set_clip_rect(body);
            let mut content = ui.new_child(
                UiBuilder::new()
                    .max_rect(rect.shrink(menu::INSET))
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            content.set_opacity(popup::fade_of(presence));
            content.spacing_mut().item_spacing.y = 0.0;
            for account in &others {
                let clicked = Row::new(&account.user)
                    .face(&account.user, account.picture)
                    .value(Some(&account.server_name))
                    .show(&mut content)
                    .clicked();
                if clicked {
                    chosen = Some(Choice::Account(Ask::Switch(account.id.clone())));
                }
            }
            if !others.is_empty() {
                line(&mut content);
            }
            if Row::new(ADD_ACCOUNT)
                .icon(lucide::USER_PLUS)
                .show(&mut content)
                .clicked()
            {
                chosen = Some(Choice::Account(Ask::Add));
            }
        });
    ctx.move_to_top(area.response.layer_id);
    chosen
}

/// Beside the menu that `row` is in, its first row level with `row`: to the
/// menu's left where there is room (the menu hangs from the window's top
/// right), otherwise to its right. Kept inside the window.
fn placed(row: Rect, size: Vec2, screen: Rect) -> Rect {
    let (menu_left, menu_right) = (row.left() - menu::INSET, row.right() + menu::INSET);
    let left = menu_left - tokens::GAP - size.x;
    let x = if left >= screen.left() + menu::MARGIN {
        left
    } else {
        menu_right + tokens::GAP
    };
    let y = (row.top() - menu::INSET)
        .min(screen.bottom() - menu::MARGIN - size.y)
        .max(screen.top() + menu::MARGIN);
    Rect::from_min_size(pos2(x, y), size)
}
