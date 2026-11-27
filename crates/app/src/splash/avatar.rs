//! The signed-in user's avatar, for the splash's badge (features/0011):
//! read from a small cache in the app's cache folder, or fetched from the
//! server and saved there — so the next start greets the user with it
//! straight away, before the session is even restored. Then handed to egui as a texture. Empty for a user who
//! has none.
//!
//! The cache holds one picture, named by the user and the avatar's tag, so
//! a changed avatar is a different file. **Signing out clears it**, like the
//! poster cache: one person's face must not greet the next. Nothing here
//! touches the disk or the network on the UI thread (ADR-0006).

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};

use eframe::egui::{ColorImage, Context, TextureHandle, TextureId, TextureOptions, Vec2};
use tokio::runtime::Handle;

use crate::ui::tokens::splash;

/// The folder in the app's cache directory.
const FOLDER: &str = "splash-avatar";

/// The user's picture: on its way, then a texture.
#[derive(Default)]
pub(crate) struct Avatar {
    incoming: Option<Receiver<ColorImage>>,
    texture: Option<TextureHandle>,
}

impl std::fmt::Debug for Avatar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Avatar")
            .field("ready", &self.texture.is_some())
            .finish_non_exhaustive()
    }
}

/// The cached picture's file, for this user and avatar tag. Only letters
/// and digits go into the name.
fn file_for(cache_dir: &Path, user_id: &str, tag: &str) -> PathBuf {
    let clean =
        |text: &str| -> String { text.chars().filter(char::is_ascii_alphanumeric).collect() };
    cache_dir
        .join(FOLDER)
        .join(format!("{}-{}.img", clean(user_id), clean(tag)))
}

/// Throws the cached avatar away — on signing out.
pub(crate) fn clear(runtime: &Handle, cache_dir: &Path) {
    let dir = cache_dir.join(FOLDER);
    drop(runtime.spawn_blocking(move || remove(&dir)));
}

/// Removes the avatar's folder; on the blocking pool.
fn remove(dir: &Path) {
    crate::ui_thread::must_not_block("clearing the cached avatar");
    if dir.exists()
        && let Err(error) = std::fs::remove_dir_all(dir)
    {
        tracing::warn!(%error, "couldn't clear the cached avatar");
    }
}

/// The cached picture's bytes, if there are some.
#[expect(
    clippy::disallowed_methods,
    reason = "runs on the blocking pool; `must_not_block` below enforces it"
)]
fn read_cached(file: &Path) -> Option<Vec<u8>> {
    crate::ui_thread::must_not_block("reading the cached avatar");
    std::fs::read(file).ok()
}

/// Keeps `bytes` as the one cached avatar, replacing any other.
#[expect(
    clippy::disallowed_methods,
    reason = "runs on the blocking pool; `must_not_block` below enforces it"
)]
fn write_cached(file: &Path, bytes: &[u8]) {
    crate::ui_thread::must_not_block("saving the avatar");
    let Some(dir) = file.parent() else { return };
    let written = (|| -> std::io::Result<()> {
        if dir.exists() {
            std::fs::remove_dir_all(dir)?;
        }
        std::fs::create_dir_all(dir)?;
        std::fs::write(file, bytes)
    })();
    if let Err(error) = written {
        tracing::warn!(%error, "couldn't save the avatar");
    }
}

/// Decodes `bytes` and hands the picture over, waking the UI for it.
async fn hand_over(bytes: Vec<u8>, to: &Sender<ColorImage>, ctx: &Context) -> bool {
    let picture = tokio::task::spawn_blocking(move || crate::images::decode(&bytes))
        .await
        .ok()
        .flatten();
    let Some(picture) = picture else {
        return false;
    };
    let sent = to.send(picture).is_ok();
    if sent {
        ctx.request_repaint();
    }
    sent
}

impl Avatar {
    /// The avatar of `user_id` — if `tag` says there is one: from the cache
    /// if it is there, otherwise, given a `client`, from the server, saving
    /// it for next time. With no client and nothing cached it comes to
    /// nothing (and says so at once, so nothing waits for it).
    pub(crate) fn load(
        runtime: &Handle,
        cache_dir: &Path,
        client: Option<&api::Client>,
        user_id: &str,
        tag: Option<&str>,
        ctx: &Context,
    ) -> Self {
        let Some(tag) = tag.map(str::to_owned) else {
            return Self::default();
        };
        let (to, incoming) = channel();
        let file = file_for(cache_dir, user_id, &tag);
        let (client, user_id, ctx) = (client.cloned(), user_id.to_owned(), ctx.clone());
        drop(runtime.spawn(async move {
            let cached = {
                let file = file.clone();
                tokio::task::spawn_blocking(move || read_cached(&file))
                    .await
                    .ok()
                    .flatten()
            };
            if let Some(bytes) = cached
                && hand_over(bytes, &to, &ctx).await
            {
                return;
            }
            let Some(client) = client else { return };
            let bytes = match client
                .user_image_bytes(&user_id, Some(&tag), splash::AVATAR_PX)
                .await
            {
                Ok(bytes) => bytes,
                Err(error) => {
                    tracing::warn!(%error, "couldn't fetch the avatar for the splash");
                    return;
                }
            };
            let saved = bytes.clone();
            drop(tokio::task::spawn_blocking(move || {
                write_cached(&file, &saved);
            }));
            let _ = hand_over(bytes, &to, &ctx).await;
        }));
        Self {
            incoming: Some(incoming),
            texture: None,
        }
    }

    /// The picture, if it has been taken in — without taking anything
    /// new in.
    pub(crate) fn picture(&self) -> Option<(TextureId, Vec2)> {
        self.texture
            .as_ref()
            .map(|texture| (texture.id(), texture.size_vec2()))
    }

    /// Whether the picture is on screen already.
    pub(crate) fn shown(&self) -> bool {
        self.texture.is_some()
    }

    /// An avatar that is already here — for tests.
    #[cfg(test)]
    pub(crate) fn ready(picture: ColorImage) -> Self {
        let (to, incoming) = channel();
        let _ = to.send(picture);
        Self {
            incoming: Some(incoming),
            texture: None,
        }
    }

    /// Whether a picture is on its way and hasn't arrived yet.
    pub(crate) fn pending(&self) -> bool {
        self.incoming.is_some() && self.texture.is_none()
    }

    /// An avatar that arrives only when the test sends it — for tests.
    #[cfg(test)]
    pub(crate) fn later() -> (Self, std::sync::mpsc::Sender<ColorImage>) {
        let (to, incoming) = channel();
        (
            Self {
                incoming: Some(incoming),
                texture: None,
            },
            to,
        )
    }

    /// Hands the picture to egui once it has arrived; its texture and size.
    pub(crate) fn take_in(&mut self, ctx: &Context) -> Option<(TextureId, Vec2)> {
        if self.texture.is_none()
            && let Some(incoming) = &self.incoming
        {
            match incoming.try_recv() {
                Ok(picture) => {
                    self.texture =
                        Some(ctx.load_texture("splash-avatar", picture, TextureOptions::LINEAR));
                    self.incoming = None;
                }
                // The fetch gave up: nothing is coming, so nothing to wait
                // for.
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.incoming = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        self.texture
            .as_ref()
            .map(|texture| (texture.id(), texture.size_vec2()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A saved avatar is read back; a user or tag with odd characters
    /// can't reach outside the folder; clearing removes it.
    #[test]
    fn what_is_saved_is_read_back_and_clearing_removes_it() {
        let dir = std::env::temp_dir().join(format!("koi-avatar-{}", std::process::id()));
        let file = file_for(&dir, "../user 1", "tag/../2");
        assert!(file.starts_with(dir.join(FOLDER)));
        assert_eq!(
            file.file_name().and_then(|n| n.to_str()),
            Some("user1-tag2.img")
        );

        write_cached(&file, b"picture");
        assert_eq!(read_cached(&file).as_deref(), Some(&b"picture"[..]));
        // Another user's picture replaces it: one is kept.
        let other = file_for(&dir, "user2", "tag");
        write_cached(&other, b"other");
        assert_eq!(read_cached(&file), None);

        remove(&dir.join(FOLDER));
        assert!(!dir.join(FOLDER).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
