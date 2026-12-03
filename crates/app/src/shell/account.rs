//! The account menu: the signed-in user's avatar at the top of the window,
//! dropping down what concerns them — settings, switching server or user,
//! and signing out. A [`Menu`](crate::ui::components::Menu)'s list under an
//! [`AvatarButton`] instead of a labelled button.

use eframe::egui::{self, Key, TextureId, UiBuilder, Vec2};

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
    /// Settings → Updates, from the row an update on offer adds.
    Update,
    SignOut,
}

/// The menu's rows, each with what choosing it means (`None`: a separator).
/// `update` is the row an update on offer adds at the top, if one is.
fn rows(update: Option<&str>) -> Vec<(MenuItem<'_>, Option<Choice>)> {
    let mut rows = Vec::new();
    if let Some(update) = update {
        rows.extend([
            (
                MenuItem::new(update).icon(lucide::CIRCLE_ARROW_DOWN),
                Some(Choice::Update),
            ),
            (MenuItem::Separator, None),
        ]);
    }
    rows.push((
        MenuItem::new("Accounts…").icon(lucide::CIRCLE_USER),
        Some(Choice::Accounts),
    ));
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
    /// Whether its menu was open at the start of this frame — it has the
    /// keyboard then (Escape closes it).
    pub(crate) open: bool,
    /// What was chosen on this frame.
    pub(crate) choice: Option<Choice>,
}

/// Draws the avatar button with its right edge at `right` (the middle of
/// its right side), and the menu when it is open. With `update` (the
/// version of an update on offer) the avatar has a dot, and the menu a row
/// to it at the top: a nudge, not a dialog over what the user is doing.
pub(crate) fn show(
    ui: &mut egui::Ui,
    right: egui::Pos2,
    name: &str,
    picture: Option<(TextureId, Vec2)>,
    update: Option<&str>,
) -> Shown {
    let rect = super::toolbar_button(right);
    let mut child = ui.new_child(UiBuilder::new().id_salt("shell-account").max_rect(rect));
    // The button stays while its menu is open: it used
    // to fade as the menu took its place, which read as the avatar going.
    let response = child.add(
        AvatarButton::new(name, LABEL)
            .picture(picture)
            .size(super::TOOLBAR_BUTTON)
            .plain(),
    );
    let id = response.id;
    let ctx = ui.ctx().clone();

    let was_open = popup::is_open(&ctx, id);
    if response.has_focus() {
        popup::keep_arrows(&child, id);
    }
    if update.is_some() {
        // A dot at the avatar's top right, ringed in the page's colour so
        // it stands off the picture in either mode.
        use crate::ui::tokens::{color, toolbar};
        let inset = toolbar::NUDGE + 2.0;
        let at = response.rect.right_top() + Vec2::new(-inset, inset);
        let painter = ui.painter();
        painter.circle_filled(at, toolbar::NUDGE + 1.5, color::page());
        painter.circle_filled(at, toolbar::NUDGE, color::ACCENT);
    }
    let update_row = update.map(|version| format!("Update to Koi {version}"));
    let rows = rows(update_row.as_deref());
    let items: Vec<MenuItem<'_>> = rows.iter().map(|(item, _)| *item).collect();
    let list = List {
        rows: Rows::Items(&items),
        checked: None,
        lead: None,
    };
    // A real menu under the avatar, not over it: the avatar stays seen. It
    // opens below the toolbar's glass, not just below the avatar.
    let chosen = popup::show_beside(&child, id, super::on_toolbar(response.rect), &list);
    let arrow = !was_open
        && response.has_focus()
        && ui.input(|i| i.key_pressed(Key::ArrowDown) || i.key_pressed(Key::ArrowUp));
    if response.clicked() || arrow {
        popup::set_open(&ctx, id, !was_open, None);
    }
    Shown {
        open: was_open,
        choice: chosen.and_then(|row| rows.get(row).and_then(|(_, choice)| *choice)),
    }
}
