//! The account menu: the signed-in user's avatar at the top of the window,
//! dropping down what concerns them — settings, switching server or user,
//! and signing out. A [`Menu`](crate::ui::components::Menu)'s list under an
//! [`AvatarButton`] instead of a labelled button.

use eframe::egui::{self, Key, Rect, TextureId, UiBuilder, Vec2};

use crate::ui::components::{AvatarButton, MenuItem};
use crate::ui::popup::{self, List, Rows};
use crate::widgets::icon::lucide;

/// The avatar button's name.
pub(crate) const LABEL: &str = "Account";

/// What was chosen from the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    /// The accounts dialog: switch, add, sign out (features/0021).
    Accounts,
    /// Another Koi window — a dev build's, for testing with two users.
    NewWindow,
    Settings,
    SignOut,
}

/// The menu's rows, each with what choosing it means (`None`: a separator).
fn rows() -> Vec<(MenuItem<'static>, Option<Choice>)> {
    let mut rows = vec![(
        MenuItem::new("Accounts…").icon(lucide::USERS),
        Some(Choice::Accounts),
    )];
    if cfg!(debug_assertions) {
        rows.push((
            MenuItem::new("New window").icon(lucide::APP_WINDOW),
            Some(Choice::NewWindow),
        ));
    }
    rows.extend([
        (MenuItem::Separator, None),
        (
            MenuItem::new("Settings").icon(lucide::SETTINGS),
            Some(Choice::Settings),
        ),
        (MenuItem::Separator, None),
        (
            MenuItem::new("Sign out")
                .icon(lucide::LOG_OUT)
                .destructive(),
            Some(Choice::SignOut),
        ),
    ]);
    rows
}

/// What showing the account menu gives back.
pub(crate) struct Shown {
    /// Where the avatar button is.
    pub(crate) rect: Rect,
    /// Whether its menu was open at the start of this frame — it has the
    /// keyboard then (Escape closes it).
    pub(crate) open: bool,
    /// What was chosen on this frame.
    pub(crate) choice: Option<Choice>,
}

/// Draws the avatar button with its right edge at `right` (the middle of
/// its right side), and the menu when it is open.
pub(crate) fn show(
    ui: &mut egui::Ui,
    right: egui::Pos2,
    name: &str,
    picture: Option<(TextureId, Vec2)>,
) -> Shown {
    let side = crate::ui::tokens::tab_bar::CONTROLS.height();
    let rect = Rect::from_min_size(right - Vec2::new(side, side * 0.5), Vec2::splat(side));
    let mut child = ui.new_child(UiBuilder::new().id_salt("shell-account").max_rect(rect));
    // The button opens into its menu: it goes as the menu takes its place
    // (by how much of the menu there was a frame ago: the button's name is
    // not known until it has been drawn).
    let covered = egui::Id::unique("shell-account: how much of its menu is there");
    let was_shown = ui.data(|d| d.get_temp::<f32>(covered)).unwrap_or(0.0);
    child.set_opacity(1.0 - popup::ramp(was_shown, 0.0, 0.3));
    let response = child.add(
        AvatarButton::new(name, LABEL)
            .picture(picture)
            .size(crate::ui::tokens::tab_bar::CONTROLS)
            .glass(crate::ui::material::Glass::Bar),
    );
    let id = response.id;
    let ctx = ui.ctx().clone();

    let was_open = popup::is_open(&ctx, id);
    if response.has_focus() {
        popup::keep_arrows(&child, id);
    }
    let rows = rows();
    let items: Vec<MenuItem<'static>> = rows.iter().map(|(item, _)| *item).collect();
    let list = List {
        rows: Rows::Items(&items),
        checked: None,
        lead: None,
    };
    let chosen = popup::show(&child, id, response.rect, &list);
    // Asked before the write below, not inside it: asking reads egui's
    // memory, and reading it while it is held for writing never returns.
    let now_shown = popup::shown(&ctx, id);
    ui.data_mut(|d| d.insert_temp(covered, now_shown));
    let arrow = !was_open
        && response.has_focus()
        && ui.input(|i| i.key_pressed(Key::ArrowDown) || i.key_pressed(Key::ArrowUp));
    if response.clicked() || arrow {
        popup::set_open(&ctx, id, !was_open, None);
    }
    Shown {
        rect,
        open: was_open,
        choice: chosen.and_then(|row| rows.get(row).and_then(|(_, choice)| *choice)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_but_the_separators_is_a_choice() {
        let choices: Vec<Option<Choice>> = rows().into_iter().map(|(_, choice)| choice).collect();
        // Tests run as a dev build: New window is there.
        assert_eq!(
            choices,
            [
                Some(Choice::Accounts),
                Some(Choice::NewWindow),
                None,
                Some(Choice::Settings),
                None,
                Some(Choice::SignOut),
            ]
        );
    }
}
