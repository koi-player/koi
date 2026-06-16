//! Async image → GPU-texture pipeline for poster/backdrop art (docs/15 §15.7).
//!
//! Art is fetched off the UI thread ([`api::Client::image_bytes`]), decoded on
//! the blocking pool (the `image` crate), uploaded to an egui texture, and cached
//! by [`ImageKey`]. The UI thread only ever *reads* the cache via [`texture`];
//! the first read of a missing key kicks off the background load (via
//! [`prefetch`]) and shows a placeholder until the texture arrives.
//!
//! [`texture`]: ImageStore::texture
//! [`prefetch`]: ImageStore::prefetch

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use tokio::runtime::Handle;
use tokio::sync::Semaphore;

use api::{Client, ImageType};

/// Cap on concurrent image *fetches* so loading a fresh home screen doesn't fire
/// ~50 requests at a small server at once (the rest queue and stream in). Decode
/// runs separately on tokio's blocking pool.
const CONCURRENT_FETCHES: usize = 8;

/// Which endpoint an image comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum ImageSource {
    /// An item image: `GET /Items/{id}/Images/{kind}`.
    Item,
    /// A user avatar: `GET /Users/{id}/Images/Primary`.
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

    /// A user-avatar key (always the user's `Primary` image).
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
    /// A background load is in flight.
    Loading,
    /// Decoded and uploaded — ready to paint.
    Ready(TextureHandle),
    /// The load failed (missing image, network error, or undecodable bytes).
    Failed,
}

/// A shared cache of decoded textures keyed by [`ImageKey`]. Cheap to clone (an
/// `Arc` inside); the UI thread and the background load tasks share one store.
#[derive(Clone)]
pub(crate) struct ImageStore {
    inner: Arc<Mutex<HashMap<ImageKey, Slot>>>,
    /// Bounds concurrent network fetches (see [`CONCURRENT_FETCHES`]).
    limiter: Arc<Semaphore>,
}

impl ImageStore {
    pub(crate) fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(HashMap::new())),
            limiter: Arc::new(Semaphore::new(CONCURRENT_FETCHES)),
        }
    }

    /// The ready texture for `key`, or `None` while it is loading, on failure, or
    /// before the first [`ImageStore::prefetch`].
    pub(crate) fn texture(&self, key: &ImageKey) -> Option<TextureHandle> {
        match self.lock().get(key) {
            Some(Slot::Ready(texture)) => Some(texture.clone()),
            _ => None,
        }
    }

    /// Ensure `key` is being (or has been) loaded. The first call for a key spawns
    /// the fetch → decode → upload task on `runtime`; later calls are no-ops.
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
            let mut map = self.lock();
            if map.contains_key(&key) {
                return;
            }
            map.insert(key.clone(), Slot::Loading);
        }

        let store = self.clone();
        let ctx = ctx.clone();
        let client = client.clone();
        let limiter = self.limiter.clone();
        runtime.spawn(async move {
            let slot = match load(&client, &key, tag.as_deref(), &ctx, &limiter).await {
                Some(texture) => Slot::Ready(texture),
                None => Slot::Failed,
            };
            store.lock().insert(key, slot);
            // Wake the UI so it repaints with the freshly-decoded texture.
            ctx.request_repaint();
        });
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<ImageKey, Slot>> {
        // A poisoned lock means a task panicked mid-write; the map is still
        // structurally sound, so recover the guard rather than propagate a panic.
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Fetch, decode, and upload one image. `None` on any failure (network, missing
/// image, an unsupported/corrupt encoding, or a decode-thread panic).
async fn load(
    client: &Client,
    key: &ImageKey,
    tag: Option<&str>,
    ctx: &Context,
    limiter: &Semaphore,
) -> Option<TextureHandle> {
    // Hold a permit only across the network fetch; decode + upload don't count
    // against the fetch budget.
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
    let image = tokio::task::spawn_blocking(move || decode(&bytes))
        .await
        .ok()??;
    let name = format!(
        "art:{:?}:{}:{:?}:{}",
        key.source, key.id, key.kind, key.max_width
    );
    Some(ctx.load_texture(name, image, TextureOptions::LINEAR))
}

/// Decode encoded image `bytes` (JPEG/PNG/WebP) into an egui [`ColorImage`].
fn decode(bytes: &[u8]) -> Option<ColorImage> {
    let decoded = image::load_from_memory(bytes).ok()?;
    let rgba = decoded.to_rgba8();
    let (width, height) = rgba.dimensions();
    let size = [usize::try_from(width).ok()?, usize::try_from(height).ok()?];
    Some(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
}
