//! The accounts dialog (features/0021): every saved account with its
//! picture, its server and when it was last used — switch to one, sign one
//! out without switching to it, or add another.

use std::collections::HashMap;

use eframe::egui::{self, TextureId, Vec2};

use crate::config::Account;
use crate::splash::avatar::Avatar;
use crate::ui::components::{AvatarButton, Badge, Button, ButtonKind, Dialog, IconButton, ListRow};
use crate::ui::tokens::{Size, list, space};
use crate::widgets::icon::lucide;

/// The dialog's title — also how the tests find it.
pub(crate) const TITLE: &str = "Accounts";

/// What the user chose in the dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Choice {
    Switch(String),
    SignOut(String),
    Add,
}

/// The dialog's state, kept by the app.
#[derive(Debug, Default)]
pub(crate) struct AccountsDialog {
    pub(crate) open: bool,
    /// Each account's picture, by account id: on its way, then a texture.
    avatars: HashMap<String, Avatar>,
    pictures: HashMap<String, (TextureId, Vec2)>,
    /// The account whose sign-out button was pressed once: pressed again,
    /// it signs out.
    confirming: Option<String>,
}

impl AccountsDialog {
    /// Opens the dialog, starting to load the pictures it doesn't have yet
    /// (from the shared cache; none is fetched for an account not signed in
    /// here).
    pub(crate) fn open(
        &mut self,
        runtime: &tokio::runtime::Handle,
        cache_dir: &std::path::Path,
        accounts: &[Account],
        ctx: &egui::Context,
    ) {
        self.open = true;
        self.confirming = None;
        for account in accounts {
            if !self.avatars.contains_key(&account.id) {
                let avatar = Avatar::load(
                    runtime,
                    cache_dir,
                    None,
                    &account.user_id,
                    account.avatar_tag.as_deref(),
                    ctx,
                );
                self.avatars.insert(account.id.clone(), avatar);
            }
        }
    }

    /// Draws the dialog while it is open. `now` is the time in Unix
    /// seconds, for "last used".
    pub(crate) fn show(
        &mut self,
        ui: &egui::Ui,
        accounts: &[Account],
        active: Option<&str>,
        now: i64,
    ) -> Option<Choice> {
        for (id, avatar) in &mut self.avatars {
            if let Some(picture) = avatar.take_in(ui.ctx()) {
                self.pictures.insert(id.clone(), picture);
            }
        }
        // The account in this window first, then the most recently used.
        let mut sorted: Vec<&Account> = accounts.iter().collect();
        sorted.sort_by_key(|account| {
            (
                Some(account.id.as_str()) != active,
                std::cmp::Reverse(account.last_used.unwrap_or(0)),
            )
        });

        let buttons = [("Add account", ButtonKind::Plain), ("Done", ButtonKind::Tinted)];
        #[allow(clippy::cast_precision_loss, reason = "a handful of rows")]
        let height = sorted.len() as f32 * (list::ROW_TALL + space::XS);
        let mut chosen = None;
        let pictures = &self.pictures;
        let confirming = &mut self.confirming;
        let answer = Dialog::new(TITLE)
            .message("Switch to an account, or sign one out without switching to it.")
            .buttons(&buttons)
            .show_with(ui, &mut self.open, height, |ui| {
                for account in &sorted {
                    let current = Some(account.id.as_str()) == active;
                    if let Some(choice) = row(ui, account, current, pictures, confirming, now) {
                        chosen = Some(choice);
                    }
                    ui.add_space(space::XS);
                }
            });
        match answer {
            Some(0) => Some(Choice::Add),
            _ => chosen,
        }
    }
}

/// One account's row: its picture, its name, its server and when it was
/// last used, and what can be done with it.
fn row(
    ui: &mut egui::Ui,
    account: &Account,
    current: bool,
    pictures: &HashMap<String, (TextureId, Vec2)>,
    confirming: &mut Option<String>,
    now: i64,
) -> Option<Choice> {
    let mut chosen = None;
    let server = account
        .server_name
        .clone()
        .unwrap_or_else(|| crate::tasks::host_of(&account.server_url));
    let used = if current {
        "In this window".to_owned()
    } else {
        last_used(now, account.last_used)
    };
    let subtitle = format!("{server} · {used}");
    let switch_label = format!("Switch to {}", account.user_name);
    let sign_out_label = format!("Sign out {}", account.user_name);
    ui.horizontal(|ui| {
        let avatar = ui.add(
            AvatarButton::new(&account.user_name, &switch_label)
                .picture(pictures.get(&account.id).copied())
                .size(Size::Medium),
        );
        if avatar.clicked() && !current {
            chosen = Some(Choice::Switch(account.id.clone()));
        }
        ListRow::new(&account.user_name)
            .subtitle(&subtitle)
            .show_with(ui, |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if confirming.as_deref() == Some(account.id.as_str()) {
                        let sure = Button::new("Sign out")
                            .icon(lucide::LOG_OUT)
                            .kind(ButtonKind::Tinted)
                            .size(Size::Small);
                        if ui.add(sure).clicked() {
                            *confirming = None;
                            chosen = Some(Choice::SignOut(account.id.clone()));
                        }
                    } else if ui
                        .add(
                            IconButton::new(lucide::LOG_OUT, &sign_out_label)
                                .plain()
                                .size(Size::Small),
                        )
                        .clicked()
                    {
                        *confirming = Some(account.id.clone());
                    }
                    if current {
                        ui.add(Badge::new("Current"));
                    } else if ui
                        .add(Button::new("Switch").kind(ButtonKind::Plain).size(Size::Small))
                        .clicked()
                    {
                        chosen = Some(Choice::Switch(account.id.clone()));
                    }
                });
            });
    });
    chosen
}

/// "Used 5 min ago", "Used yesterday" — from Unix seconds.
fn last_used(now: i64, at: Option<i64>) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_used_reads_like_a_person_would_say_it() {
        let now = 1_000_000;
        assert_eq!(last_used(now, None), "Not used yet");
        assert_eq!(last_used(now, Some(now - 30)), "Used just now");
        assert_eq!(last_used(now, Some(now - 300)), "Used 5 min ago");
        assert_eq!(last_used(now, Some(now - 5_000)), "Used an hour ago");
        assert_eq!(last_used(now, Some(now - 90_000)), "Used yesterday");
        assert_eq!(last_used(now, Some(now - 3 * 86_400)), "Used 3 days ago");
    }
}
