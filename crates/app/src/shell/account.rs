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

/// Another saved account, as the menu lists it (features/0021).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OtherAccount {
    pub(crate) id: String,
    pub(crate) name: String,
    /// The server's name, beside the user's.
    pub(crate) server: String,
}

/// The menu's rows after the other accounts.
const FIXED: [MenuItem<'static>; 6] = [
    MenuItem::new("Add account").icon(lucide::USER_PLUS),
    MenuItem::new("New window").icon(lucide::APP_WINDOW),
    MenuItem::Separator,
    MenuItem::new("Settings").icon(lucide::SETTINGS),
    MenuItem::Separator,
    MenuItem::new("Sign out")
        .icon(lucide::LOG_OUT)
        .destructive(),
];

/// The menu's rows: the other accounts (and a separator after them, if
/// there are any), then [`FIXED`].
fn items(others: &[OtherAccount]) -> Vec<MenuItem<'_>> {
    let mut items: Vec<MenuItem<'_>> = others
        .iter()
        .map(|other| {
            MenuItem::new(&other.name)
                .icon(lucide::CIRCLE_USER)
                .shortcut(&other.server)
        })
        .collect();
    if !items.is_empty() {
        items.push(MenuItem::Separator);
    }
    items.extend(FIXED);
    items
}

/// What was chosen from the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    /// Switch to the other account at this place in the list.
    Switch(usize),
    Add,
    NewWindow,
    Settings,
    SignOut,
}

impl Choice {
    /// The choice at `row` of [`items`], with `others` accounts listed.
    fn from_row(row: usize, others: usize) -> Option<Self> {
        if row < others {
            return Some(Self::Switch(row));
        }
        // The separator after the accounts (if any) is no choice.
        let fixed = row.checked_sub(others + usize::from(others > 0))?;
        match fixed {
            0 => Some(Self::Add),
            1 => Some(Self::NewWindow),
            3 => Some(Self::Settings),
            5 => Some(Self::SignOut),
            _ => None,
        }
    }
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
    others: &[OtherAccount],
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
    let items = items(others);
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
        choice: chosen.and_then(|row| Choice::from_row(row, others.len())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn other(name: &str) -> OtherAccount {
        OtherAccount {
            id: name.to_owned(),
            name: name.to_owned(),
            server: "Goofy".to_owned(),
        }
    }

    #[test]
    fn every_row_but_the_separators_is_a_choice() {
        let choices = |others: &[OtherAccount]| -> Vec<Option<Choice>> {
            (0..items(others).len())
                .map(|row| Choice::from_row(row, others.len()))
                .collect()
        };
        // Alone: no account rows, no separator before Add account.
        assert_eq!(
            choices(&[]),
            [
                Some(Choice::Add),
                Some(Choice::NewWindow),
                None,
                Some(Choice::Settings),
                None,
                Some(Choice::SignOut),
            ]
        );
        // Two others: their rows first, then a separator.
        let others = [other("Alex"), other("Sam")];
        assert_eq!(
            choices(&others)[..4],
            [
                Some(Choice::Switch(0)),
                Some(Choice::Switch(1)),
                None,
                Some(Choice::Add),
            ]
        );
        assert_eq!(choices(&others).last(), Some(&Some(Choice::SignOut)));
    }
}
