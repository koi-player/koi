//! The account menu: the signed-in user's avatar at the top of the window,
//! opening a menu of what concerns them. Who is signed in, at the top;
//! Switch account, whose saved accounts come out beside it
//! (features/0021); then updates, servers and settings; signing out last.
//!
//! Its rows are a menu's, compact: as tall settings rows, with every
//! account a row of its own, the menu was large and grew with each
//! account. The accounts are people, shown by their pictures. Signing an
//! account out without switching to it, and adding one, are on each
//! server's page in Settings → Servers too.

mod row;
mod switch;

use eframe::egui::{self, TextureId, UiBuilder, Vec2};

use crate::ui::components::{AvatarButton, Popover, popover};
use crate::ui::tokens::{account_menu as tokens, color, menu};
use crate::widgets::icon::lucide;
use row::{Row, header, line};

/// The avatar button's name.
pub(crate) const LABEL: &str = "Account";
/// The rows' names: what the tests and a screen reader find them by.
pub(crate) const SWITCH: &str = "Switch account";
pub(crate) const ADD_ACCOUNT: &str = "Add an account";
pub(crate) const CHECK_UPDATES: &str = "Check for updates";
/// The header, the person's name and picture: it opens their profile.
pub(crate) const PROFILE: &str = "Profile";
pub(crate) const SERVERS: &str = "Server settings";
pub(crate) const SETTINGS: &str = "Settings";
pub(crate) const NEW_WINDOW: &str = "New window";
pub(crate) const SIGN_OUT: &str = "Sign out";

/// A saved account, as the account menu and Settings → Servers show it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Saved {
    pub(crate) id: String,
    pub(crate) user: String,
    /// Its server's address, and the server's name (or its host).
    pub(crate) server: String,
    pub(crate) server_name: String,
    /// "In this window", "Used 5 min ago".
    pub(crate) used: String,
    /// The account in this window.
    pub(crate) current: bool,
    pub(crate) picture: Option<(TextureId, Vec2)>,
}

/// Something asked of the saved accounts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Ask {
    Switch(String),
    /// Sign this one out: the one in this window, or another without
    /// switching to it.
    SignOut(String),
    /// Sign in to another account, on this server or another.
    Add,
    /// Sign in to another account on the server at this address: the
    /// sign-in starts with it filled in.
    AddTo(String),
}

/// What was chosen from the menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    /// The menu opened: the shared list of accounts is read again, as
    /// another window may have changed it.
    Opened,
    Account(Ask),
    /// Look for an update now.
    CheckUpdates,
    /// Settings → Updates, from the row an update on offer puts there.
    Update,
    /// Settings → Profile, from the header.
    Profile,
    /// Settings → Servers.
    Servers,
    /// Another Koi window — a dev build's, for testing with two users.
    NewWindow,
    Settings,
    SignOut,
}

/// What showing the account menu gives back.
pub(crate) struct Shown {
    /// Whether its menu was open at the start of this frame — it has the
    /// keyboard then (Escape closes it).
    pub(crate) open: bool,
    /// What was chosen on this frame.
    pub(crate) choice: Option<Choice>,
}

/// What the menu shows.
pub(crate) struct Seen<'a> {
    /// The signed-in user's name and picture.
    pub(crate) name: &'a str,
    pub(crate) picture: Option<(TextureId, Vec2)>,
    /// Every saved account, the one in this window among them.
    pub(crate) accounts: &'a [Saved],
    pub(crate) update: &'a crate::update::View,
}

/// Draws the avatar button with its right edge at `right` (the middle of
/// its right side), and the menu when it is open. With an update on offer
/// the avatar has a dot, and the menu a row to it: a nudge, not a dialog
/// over what the user is doing.
pub(crate) fn show(ui: &mut egui::Ui, right: egui::Pos2, seen: &Seen<'_>) -> Shown {
    let rect = super::toolbar_button(right);
    let mut child = ui.new_child(UiBuilder::new().id_salt("shell-account").max_rect(rect));
    // The button stays while its menu is open: it used to fade as the menu
    // took its place, which read as the avatar going.
    let response = child.add(
        AvatarButton::new(seen.name, LABEL)
            .picture(seen.picture)
            .size(super::TOOLBAR_BUTTON)
            .plain(),
    );
    let ctx = ui.ctx().clone();
    let was_open = popover::is_open(&ctx, response.id);
    let update = seen.update.nudge();
    if update.is_some() {
        // A dot at the avatar's top right, ringed in the page's colour so
        // it stands off the picture in either mode.
        use crate::ui::tokens::toolbar;
        let inset = toolbar::NUDGE + 2.0;
        let at = response.rect.right_top() + Vec2::new(-inset, inset);
        let painter = ui.painter();
        painter.circle_filled(at, toolbar::NUDGE + 1.5, color::page());
        painter.circle_filled(at, toolbar::NUDGE, color::ACCENT);
    }

    // The accounts beside the menu first, where Switch account was last
    // frame: a click in them must be theirs before the menu, which closes
    // on a click outside itself, has gone.
    let switch_id = response.id.with("account-switch");
    let mut switching = switch::state(&ctx, switch_id);
    if !was_open {
        switching.open = false;
    }
    let mut choice = switching
        .row
        .and_then(|row| switch::show(&ctx, switch_id, row, seen.accounts));

    // The menu is as tall as its rows were last frame.
    let measured = response.id.with("account-menu-height");
    let height = ctx
        .data(|d| d.get_temp::<f32>(measured))
        .unwrap_or(tokens::GUESS);
    let open = Popover::new(Vec2::new(tokens::WIDTH, height + 2.0 * menu::INSET))
        .pad(menu::INSET)
        .around(super::on_toolbar(response.rect))
        .show(&child, &response, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let picked = rows(ui, seen, update, &mut switching);
            choice = choice.take().or(picked);
            let used = ui.min_rect().height();
            if (used - height).abs() > 0.5 {
                ui.data_mut(|d| d.insert_temp(measured, used));
                ui.ctx().request_repaint();
            }
        });
    if choice.is_some() {
        popover::set_open(&ctx, response.id, false);
        switching.open = false;
    } else if open && !was_open {
        choice = Some(Choice::Opened);
    }
    if !open {
        switching.open = false;
    }
    switch::set_state(&ctx, switch_id, switching);
    Shown {
        open: was_open,
        choice,
    }
}

/// The menu's rows, top to bottom. What was chosen. Switch account opens
/// the accounts beside it when the pointer comes onto it (or it is
/// clicked); the pointer on another row closes them.
fn rows(
    ui: &mut egui::Ui,
    seen: &Seen<'_>,
    update: Option<&str>,
    switching: &mut switch::State,
) -> Option<Choice> {
    let current = seen.accounts.iter().find(|account| account.current);
    let server = current.map_or("", |account| account.server_name.as_str());
    let person = header(ui, PROFILE, seen.name, seen.picture, server);
    line(ui);

    let switch = Row::new(SWITCH)
        .icon(lucide::USERS)
        .chevron()
        .lit(switching.open)
        .show(ui);
    if switch.hovered() || switch.clicked() {
        switching.open = true;
    }
    switching.row = Some(switch.rect);
    line(ui);

    let mut chosen = None;
    let mut pick = |response: egui::Response, choice: Choice| {
        if response.hovered() {
            switching.open = false;
        }
        if response.clicked() {
            chosen = Some(choice);
        }
    };
    pick(person, Choice::Profile);

    // An update on offer leads to it; otherwise, look for one.
    let version = update.map(|version| format!("Update to Koi {version}"));
    if let Some(words) = &version {
        let row = Row::new(words).icon(lucide::CIRCLE_ARROW_DOWN).show(ui);
        pick(row, Choice::Update);
    } else {
        let row = Row::new(CHECK_UPDATES)
            .icon(lucide::REFRESH_CW)
            .value(checked(seen.update))
            .show(ui);
        pick(row, Choice::CheckUpdates);
    }
    pick(
        Row::new(SERVERS).icon(lucide::SERVER).show(ui),
        Choice::Servers,
    );
    pick(
        Row::new(SETTINGS).icon(lucide::SETTINGS).show(ui),
        Choice::Settings,
    );
    if cfg!(debug_assertions) {
        pick(
            Row::new(NEW_WINDOW).icon(lucide::APP_WINDOW).show(ui),
            Choice::NewWindow,
        );
    }
    line(ui);
    pick(
        Row::new(SIGN_OUT)
            .icon(lucide::LOG_OUT)
            .destructive()
            .show(ui),
        Choice::SignOut,
    );
    chosen
}

/// What the last check found, beside Check for updates.
fn checked(update: &crate::update::View) -> Option<&'static str> {
    use crate::update::Status;
    match update.status {
        Status::Checking => Some("Checking…"),
        Status::UpToDate => Some("Up to date"),
        Status::Unreachable => Some("Couldn't check"),
        Status::Unchecked | Status::Off | Status::Available => None,
    }
}

/// "Used 5 min ago", "Used yesterday" — from Unix seconds.
pub(crate) fn last_used(now: i64, at: Option<i64>) -> String {
    let Some(at) = at else {
        return "Not used yet".to_owned();
    };
    let ago = (now - at).max(0);
    match ago {
        0..60 => "Used just now".to_owned(),
        60..3_600 => format!("Used {} min ago", ago / 60),
        3_600..7_200 => "Used an hour ago".to_owned(),
        7_200..86_400 => format!("Used {} hours ago", ago / 3_600),
        86_400..172_800 => "Used yesterday".to_owned(),
        _ => format!("Used {} days ago", ago / 86_400),
    }
}
