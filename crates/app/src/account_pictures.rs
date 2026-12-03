//! Each saved account's picture, for the account menu and Settings →
//! Servers (features/0021): read from the shared cache as accounts appear.
//! None is fetched for an account not signed in in this window.

use std::collections::HashMap;

use eframe::egui::{self, TextureId, Vec2};

use crate::config::Account;
use crate::splash::avatar::Avatar;

/// The pictures, by account id: on their way, then textures.
#[derive(Default)]
pub(crate) struct Pictures {
    coming: HashMap<String, Avatar>,
    ready: HashMap<String, (TextureId, Vec2)>,
}

impl Pictures {
    /// Starts loading the pictures of `accounts` not asked for yet, and
    /// takes in those that have arrived.
    pub(crate) fn update(
        &mut self,
        runtime: &tokio::runtime::Handle,
        cache_dir: &std::path::Path,
        accounts: &[Account],
        ctx: &egui::Context,
    ) {
        for account in accounts {
            if !self.coming.contains_key(&account.id) {
                let avatar = Avatar::load(
                    runtime,
                    cache_dir,
                    None,
                    &account.user_id,
                    account.avatar_tag.as_deref(),
                    ctx,
                );
                self.coming.insert(account.id.clone(), avatar);
            }
        }
        for (id, avatar) in &mut self.coming {
            if let Some(picture) = avatar.take_in(ctx) {
                self.ready.insert(id.clone(), picture);
            }
        }
    }

    /// The account `id`'s picture changed: `avatar` is the new one, on its
    /// way. The old one shows no more.
    pub(crate) fn replace(&mut self, id: &str, avatar: Avatar) {
        self.ready.remove(id);
        self.coming.insert(id.to_owned(), avatar);
    }

    /// The account `id`'s picture, once it is here.
    pub(crate) fn get(&self, id: &str) -> Option<(TextureId, Vec2)> {
        self.ready.get(id).copied()
    }
}
