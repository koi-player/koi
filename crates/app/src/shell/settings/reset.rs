//! Settings → About → Reset Koi: a row of its own at the end of the page,
//! and the warning it asks through before anything is erased
//! (`crate::reset`).

use eframe::egui;

use super::rows::button;
use super::{RESET, group};
use crate::ui::components::{ButtonKind, Dialog};
use crate::widgets::icon::lucide;

/// What the warning's go-ahead says.
const ERASE: &str = "Reset";

pub(super) fn show(ui: &mut egui::Ui, shown: &mut super::Shown) {
    // The main window only: a window Koi opened (`KOI_WINDOW`) is one of
    // several, and the others would save what it erased straight back.
    if std::env::var_os(crate::config::WINDOW_VAR).is_some() {
        return;
    }
    let id = ui.scope_id().with(RESET);
    let mut asking = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    group(ui, None, |ui| {
        if button(
            ui,
            RESET,
            "Sign out and erase everything Koi keeps",
            lucide::ROTATE_CCW,
            "Reset…",
        ) {
            asking = true;
        }
    });
    let buttons = [
        ("Cancel", ButtonKind::Glass),
        (ERASE, ButtonKind::Prominent),
    ];
    let answer = Dialog::new("Reset Koi?")
        .id_salt(RESET)
        .message(
            "Every account is signed out, and every setting, saved account, picture and \
             log on this computer is erased. Koi then starts again as if it were new. \
             This can't be undone. Close Koi's other windows first.",
        )
        .buttons(&buttons)
        .show(ui, &mut asking);
    if answer == Some(1) {
        shown.reset = true;
    }
    ui.data_mut(|d| d.insert_temp(id, asking));
}
