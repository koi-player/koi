//! Async image → GPU-texture pipeline for poster/backdrop art (docs/15 §15.7).
//!
//! Art is fetched off the UI thread ([`api::Client::image_bytes`]), decoded on
//! the blocking pool (the `image` crate), and queued. The one step that has
//! to happen on the UI thread is the last: handing pixels to egui, which
//! uploads them to the GPU while painting. [`upload_ready`] does that once a
//! frame, a bounded amount at a time ([`UPLOAD_BUDGET_BYTES`]), so a screenful
//! of posters arriving together is spread over a few frames instead of
//! landing in one. The UI otherwise only *reads* the cache via [`texture`];
//! [`prefetch`] starts a load, and a placeholder shows until it arrives.
//!
//! [`texture`]: ImageStore::texture
//! [`prefetch`]: ImageStore::prefetch
//! [`upload_ready`]: ImageStore::upload_ready

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use tokio::runtime::Handle;
use tokio::sync::Semaphore;

use api::{Client, ImageType};

/// Cap on concurrent image *fetches* so loading a fresh home screen doesn't fire
/// ~50 requests at a small server at once (the rest queue and stream in). Decode
/// runs separately on tokio's blocking pool.
const CONCURRENT_FETCHES: usize = 8;

/// How much decoded pixel data is handed to egui per frame. Measured on the
/// dev machine (optimized build): uploads usually cost well under a
/// millisecond per megabyte, but the worst frame that took a full 2MB spent
/// 8ms in egui's pre-paint step — more than a whole frame at 144Hz — so the
/// share is half that: about one grid poster (320x480, 0.6MB) a frame. A
/// single image bigger than this still goes through on its own — it cannot
/// be split — which is the one case that can cost a frame (a 960-wide detail
/// poster is ~5.5MB).
const UPLOAD_BUDGET_BYTES: usize = 1024 * 1024;

/// Which endpoint an image comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum ImageSource {
    /// An item image: `GET /Items/{id}/Images/{kind}`.
    Item,
    /// A user avatar: `GET /Users/{id}/Images/Primary`. Unused since the
    /// account menu that showed it went with `shell.rs` (AGENTS.md §7,
    /// 2026-11-23) — kept for when it returns.
    #[allow(dead_code, reason = "see doc comment")]
    User,
}

/// What image to load, and at what (server-side) max width — the cache key. `id`
/// is an item id for [`ImageSource::Item`] or a user id for [`ImageSource::User`].
#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) struct ImageKey {
    pub(crate) source: ImageSource,
    pub(crate) id: String,
    pub(crate) kind: ImageType,
    pub(crate) max_width: u32,
}

impl ImageKey {
    /// An item image key.
    pub(crate) fn new(id: impl Into<String>, kind: ImageType, max_width: u32) -> Self {
        Self {
            source: ImageSource::Item,
            id: id.into(),
            kind,
            max_width,
        }
    }

    /// A user-avatar key (always the user's `Primary` image). Unused for the
    /// same reason as [`ImageSource::User`].
    #[allow(dead_code, reason = "see doc comment")]
    pub(crate) fn user(user_id: impl Into<String>, max_width: u32) -> Self {
        Self {
            source: ImageSource::User,
            id: user_id.into(),
            kind: ImageType::Primary,
            max_width,
        }
    }
}

/// One cache entry's lifecycle.
enum Slot {
    /// A background load is in flight, or decoded and waiting its turn in
    /// the upload queue.
    Loading,
    /// Handed to egui — ready to paint.
    Ready(TextureHandle),
    /// The load failed (missing image, network error, or undecodable bytes).
    Failed,
}

/// A shared cache of decoded textures keyed by [`ImageKey`]. Cheap to clone (an
/// `Arc` inside); the UI thread and the background load tasks share one store.
#[derive(Clone)]
pub(crate) struct ImageStore {
    inner: Arc<Mutex<Inner>>,
    /// Bounds concurrent network fetches (see [`CONCURRENT_FETCHES`]).
    limiter: Arc<Semaphore>,
}

#[derive(Default)]
struct Inner {
    slots: HashMap<ImageKey, Slot>,
    /// Decoded images waiting to be handed to egui, oldest first.
    decoded: VecDeque<Decoded>,
}

struct Decoded {
    key: ImageKey,
    name: String,
    image: ColorImage,
}

impl Decoded {
    fn bytes(&self) -> usize {
        self.image.pixels.len() * 4
    }
}

impl ImageStore {
    pub(crate) fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner::default())),
            limiter: Arc::new(Semaphore::new(CONCURRENT_FETCHES)),
        }
    }

    /// The ready texture for `key`, or `None` while it is loading, on failure, or
    /// before the first [`ImageStore::prefetch`].
    pub(crate) fn texture(&self, key: &ImageKey) -> Option<TextureHandle> {
        match self.lock().slots.get(key) {
            Some(Slot::Ready(texture)) => Some(texture.clone()),
            _ => None,
        }
    }

    /// How many images are still on their way (being fetched, decoded, or
    /// waiting their turn to be handed to egui) — what a scenario's
    /// `wait_for images_loaded` waits to reach zero.
    #[cfg(debug_assertions)]
    pub(crate) fn loading(&self) -> usize {
        self.lock()
            .slots
            .values()
            .filter(|slot| matches!(slot, Slot::Loading))
            .count()
    }

    /// Call once per frame, on the UI thread: hands egui the next images
    /// from the decoded queue, up to [`UPLOAD_BUDGET_BYTES`] (always at
    /// least one), and asks for another frame if any are left waiting.
    pub(crate) fn upload_ready(&self, ctx: &Context) {
        let mut spent = 0;
        loop {
            // The lock covers taking one image off the queue and nothing
            // else — never the hand-off to egui.
            let next = {
                let mut inner = self.lock();
                match inner.decoded.front() {
                    Some(first) if spent == 0 || spent + first.bytes() <= UPLOAD_BUDGET_BYTES => {
                        inner.decoded.pop_front()
                    }
                    Some(_) => {
                        ctx.request_repaint();
                        None
                    }
                    None => None,
                }
            };
            let Some(decoded) = next else {
                return;
            };
            spent += decoded.bytes();
            #[cfg(debug_assertions)]
            crate::dev_perf::texture_registered(decoded.bytes());
            let texture = ctx.load_texture(decoded.name, decoded.image, TextureOptions::LINEAR);
            self.lock().slots.insert(decoded.key, Slot::Ready(texture));
        }
    }

    /// Ensure `key` is being (or has been) loaded. The first call for a key spawns
    /// the fetch → decode task on `runtime`; later calls are no-ops.
    /// `tag` is the item's cache-busting image tag (from its `ImageTags`).
    pub(crate) fn prefetch(
        &self,
        ctx: &Context,
        runtime: &Handle,
        client: &Client,
        key: ImageKey,
        tag: Option<String>,
    ) {
        {
            let mut inner = self.lock();
            if inner.slots.contains_key(&key) {
                return;
            }
            inner.slots.insert(key.clone(), Slot::Loading);
        }

        let store = self.clone();
        let ctx = ctx.clone();
        let client = client.clone();
        let limiter = self.limiter.clone();
        runtime.spawn(async move {
            let loaded = load(&client, &key, tag.as_deref(), &limiter).await;
            {
                let mut inner = store.lock();
                match loaded {
                    Some(image) => {
                        let name = format!(
                            "art:{:?}:{}:{:?}:{}",
                            key.source, key.id, key.kind, key.max_width
                        );
                        inner.decoded.push_back(Decoded { key, name, image });
                    }
                    None => {
                        inner.slots.insert(key, Slot::Failed);
                    }
                }
            }
            // Wake the UI: its next frame takes this off the queue.
            ctx.request_repaint();
        });
    }

    /// Register a decoded image directly as `key`'s ready texture, bypassing
    /// fetch/decode entirely — for sources that already have pixels in hand
    /// (a locally-generated preview image; a future local-file import).
    pub(crate) fn insert_ready(&self, ctx: &Context, key: ImageKey, image: ColorImage) {
        let name = format!("art:preview:{}", key.id);
        let texture = ctx.load_texture(name, image, TextureOptions::LINEAR);
        self.lock().slots.insert(key, Slot::Ready(texture));
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        // A poisoned lock means a task panicked mid-write; the map is still
        // structurally sound, so recover the guard rather than propagate a panic.
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Fetch and decode one image. `None` on any failure (network, missing image,
/// an unsupported/corrupt encoding, or a decode-thread panic).
async fn load(
    client: &Client,
    key: &ImageKey,
    tag: Option<&str>,
    limiter: &Semaphore,
) -> Option<ColorImage> {
    let bytes = {
        // Hold a fetch permit only across the network call (see CONCURRENT_FETCHES).
        let _permit = limiter.acquire().await.ok()?;
        match key.source {
            ImageSource::Item => {
                client
                    .image_bytes(&key.id, key.kind, tag, key.max_width)
                    .await
            }
            ImageSource::User => client.user_image_bytes(&key.id, tag, key.max_width).await,
        }
        .ok()?
    };
    // Decoding is CPU-bound — keep it off the async worker threads.
    tokio::task::spawn_blocking(move || decode(&bytes))
        .await
        .ok()?
}

/// Decode encoded image `bytes` (JPEG/PNG/WebP) into an egui [`ColorImage`].
pub(crate) fn decode(bytes: &[u8]) -> Option<ColorImage> {
    crate::ui_thread::must_not_block("decoding an image");
    let decoded = image::load_from_memory(bytes).ok()?;
    let rgba = decoded.to_rgba8();
    let (width, height) = rgba.dimensions();
    let size = [usize::try_from(width).ok()?, usize::try_from(height).ok()?];
    Some(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Color32;

    fn queue(store: &ImageStore, id: &str, bytes: usize) -> ImageKey {
        let key = ImageKey::new(id, ImageType::Primary, 1);
        // One pixel is four bytes; 1024 wide keeps it inside egui's
        // texture-size limit whatever the byte count.
        let image = ColorImage::filled([1024, bytes / 4 / 1024 + 1], Color32::BLACK);
        store.lock().decoded.push_back(Decoded {
            key: key.clone(),
            name: id.to_owned(),
            image,
        });
        key
    }

    #[test]
    fn a_burst_of_decoded_images_is_spread_over_frames() {
        let ctx = Context::default();
        let store = ImageStore::new();
        // Each a little over half the budget: two don't fit in one frame.
        let size = UPLOAD_BUDGET_BYTES / 2 + 4096;
        let keys = [
            queue(&store, "a", size),
            queue(&store, "b", size),
            queue(&store, "c", size),
        ];
        let ready = |store: &ImageStore| keys.iter().filter(|k| store.texture(k).is_some()).count();

        store.upload_ready(&ctx);
        assert_eq!(ready(&store), 1);
        store.upload_ready(&ctx);
        store.upload_ready(&ctx);
        assert_eq!(ready(&store), 3);
    }

    #[test]
    fn an_image_bigger_than_the_budget_still_gets_through() {
        let ctx = Context::default();
        let store = ImageStore::new();
        let key = queue(&store, "poster", UPLOAD_BUDGET_BYTES * 3);

        store.upload_ready(&ctx);

        assert!(store.texture(&key).is_some());
    }
}
