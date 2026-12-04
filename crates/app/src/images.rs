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

mod disk;

/// How much artwork is kept on the disk at most (Settings → Storage says).
pub(crate) const DISK_MOST_BYTES: u64 = disk::MOST_BYTES;

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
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

/// A picture not drawn for this long, in seconds, is let go: its memory and
/// its texture on the graphics card. Without this, every poster, backdrop
/// and scrubbing sheet seen in a session stayed until the app closed —
/// gigabytes in a long one. Asked for again, it comes back from the disk.
const KEEP_UNDRAWN_SECS: f64 = 60.0;
/// How often the pictures not drawn for a while are looked for, in seconds.
const SWEEP_EVERY_SECS: f64 = 5.0;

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
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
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
    Ready {
        texture: TextureHandle,
        /// When it was last asked for (the clock's seconds); infinite for
        /// one put in by hand, which can't be loaded again.
        drawn: f64,
        /// Its tag, to load it again with once it has been let go.
        tag: Option<String>,
    },
    /// Let go after a while undrawn; loaded again when next asked for.
    Gone(Option<String>),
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
    /// Where pictures are kept between runs (`disk`); none keeps them in
    /// memory only.
    disk: Option<Arc<Path>>,
}

#[derive(Default)]
struct Inner {
    slots: HashMap<ImageKey, Slot>,
    /// Decoded images waiting to be handed to egui, oldest first.
    decoded: VecDeque<Decoded>,
    /// `BlurHash` placeholders by hash: decoded and uploaded, or not a hash.
    blurs: HashMap<String, Option<TextureHandle>>,
    /// How many placeholders have been decoded on frame `blur_pass` (egui's
    /// pass number) — counted here, so nothing else has to reset it.
    blurs_decoded: usize,
    blur_pass: u64,
    /// The clock's seconds as of this frame's [`ImageStore::upload_ready`].
    now: f64,
    /// When pictures not drawn for a while were last let go.
    swept_at: f64,
    /// What the last load was made with: to load a picture that was let go
    /// again (and, in a dev build, to load them all again).
    loader: Option<(Context, Handle, Client)>,
    /// Every load asked for, with its tag — so the dev tools can load them
    /// all again.
    #[cfg(debug_assertions)]
    asked: HashMap<ImageKey, Option<String>>,
    #[cfg(debug_assertions)]
    dev: DevArt,
}

/// The dev tools' hold on art loading (F5 in a dev build, or
/// `KOI_ART`): see `crate::dev_loading`.
#[cfg(debug_assertions)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct DevArt {
    /// Never show a loaded image: placeholders only.
    pub(crate) hold: bool,
    /// Wait this long before each fetch, in seconds.
    pub(crate) delay: f32,
    /// Show no placeholders: the plain grey, as before them.
    pub(crate) no_placeholders: bool,
}

/// How the art is doing, for the dev tools.
#[cfg(debug_assertions)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ArtCounts {
    pub(crate) loading: usize,
    pub(crate) ready: usize,
    pub(crate) failed: usize,
    pub(crate) placeholders: usize,
}

struct Decoded {
    key: ImageKey,
    name: String,
    image: ColorImage,
    tag: Option<String>,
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
            disk: None,
        }
    }

    /// A store that keeps pictures in `dir` between runs, and trims the
    /// folder to [`disk::MOST_BYTES`] now, in the background.
    pub(crate) fn with_disk(dir: PathBuf, runtime: &Handle) -> Self {
        let prune = dir.clone();
        drop(runtime.spawn_blocking(move || disk::prune(&prune, disk::MOST_BYTES)));
        Self {
            disk: Some(dir.into()),
            ..Self::new()
        }
    }

    /// The ready texture for `key`, or `None` while it is loading, on failure, or
    /// before the first [`ImageStore::prefetch`]. Asking counts as drawing it;
    /// one let go after a while undrawn starts loading again.
    pub(crate) fn texture(&self, key: &ImageKey) -> Option<TextureHandle> {
        let (tag, loader) = {
            let mut inner = self.lock();
            #[cfg(debug_assertions)]
            if inner.dev.hold {
                return None;
            }
            let now = inner.now;
            let loader = inner.loader.clone();
            let slot = inner.slots.get_mut(key)?;
            match slot {
                Slot::Ready { texture, drawn, .. } => {
                    *drawn = drawn.max(now);
                    return Some(texture.clone());
                }
                Slot::Gone(tag) => {
                    let loader = loader?;
                    let tag = tag.take();
                    *slot = Slot::Loading;
                    (tag, loader)
                }
                Slot::Loading | Slot::Failed => return None,
            }
        };
        let (ctx, runtime, client) = loader;
        self.spawn_load(&ctx, &runtime, &client, key.clone(), tag);
        None
    }

    /// Whether `key` was asked for and could not be had (missing on the
    /// server, a network error, bytes that do not decode): for a caller
    /// with another picture to fall back on.
    pub(crate) fn failed(&self, key: &ImageKey) -> bool {
        matches!(self.lock().slots.get(key), Some(Slot::Failed))
    }

    /// Up to `count` posters that are already loaded (`Primary` art,
    /// `max_width` wide, taller than wide), the same ones every frame (by
    /// id) — real art for Settings' poster-size example, fetching nothing.
    pub(crate) fn loaded_posters(&self, max_width: u32, count: usize) -> Vec<TextureHandle> {
        let inner = self.lock();
        let mut found: Vec<(&str, &TextureHandle)> = inner
            .slots
            .iter()
            .filter_map(|(key, slot)| match slot {
                Slot::Ready { texture, .. }
                    if key.kind == ImageType::Primary
                        && key.max_width == max_width
                        && key.source == ImageSource::Item
                        && texture.size()[1] > texture.size()[0] =>
                {
                    Some((key.id.as_str(), texture))
                }
                _ => None,
            })
            .collect();
        found.sort_unstable_by_key(|(id, _)| *id);
        found
            .into_iter()
            .take(count)
            .map(|(_, texture)| texture.clone())
            .collect()
    }

    /// The blurred likeness that `hash` (a `BlurHash`) describes, to show
    /// until the real image arrives; `None` if it isn't a hash, or its turn
    /// to be decoded hasn't come yet this frame ([`tokens::art::BLURS_A_FRAME`]
    /// at most — another frame is asked for).
    ///
    /// [`tokens::art::BLURS_A_FRAME`]: crate::ui::tokens::art::BLURS_A_FRAME
    pub(crate) fn placeholder(&self, ctx: &Context, hash: &str) -> Option<TextureHandle> {
        {
            let mut inner = self.lock();
            #[cfg(debug_assertions)]
            if inner.dev.no_placeholders {
                return None;
            }
            if let Some(known) = inner.blurs.get(hash) {
                return known.clone();
            }
            let pass = ctx.cumulative_pass_nr();
            if inner.blur_pass != pass {
                inner.blur_pass = pass;
                inner.blurs_decoded = 0;
            }
            if inner.blurs_decoded >= crate::ui::tokens::art::BLURS_A_FRAME {
                ctx.request_repaint();
                return None;
            }
            inner.blurs_decoded += 1;
        }
        // A few dozen cosines over 32×32 pixels: well under a millisecond,
        // done outside the lock.
        let texture = crate::blurhash::decode(hash)
            .map(|image| ctx.load_texture(format!("blur:{hash}"), image, TextureOptions::LINEAR));
        self.lock().blurs.insert(hash.to_owned(), texture.clone());
        texture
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
        let now = ctx.input(|i| i.time);
        // Dropped outside the lock: the last handle to a texture frees it.
        let _let_go = self.sweep(now);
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
            let ready = Slot::Ready {
                texture,
                drawn: now,
                tag: decoded.tag,
            };
            self.lock().slots.insert(decoded.key, ready);
        }
    }

    /// Takes `now` as this frame's time and, every [`SWEEP_EVERY_SECS`],
    /// lets go of the pictures not drawn in [`KEEP_UNDRAWN_SECS`]. Returns
    /// their textures, for the caller to drop once the lock is released.
    fn sweep(&self, now: f64) -> Vec<TextureHandle> {
        let mut inner = self.lock();
        inner.now = now;
        if now - inner.swept_at < SWEEP_EVERY_SECS {
            return Vec::new();
        }
        inner.swept_at = now;
        let mut let_go = Vec::new();
        for slot in inner.slots.values_mut() {
            if let Slot::Ready { drawn, tag, .. } = slot
                && now - *drawn > KEEP_UNDRAWN_SECS
            {
                let tag = tag.take();
                if let Slot::Ready { texture, .. } = std::mem::replace(slot, Slot::Gone(tag)) {
                    let_go.push(texture);
                }
            }
        }
        let_go
    }

    /// Asks for pictures from the middle of drawing a screen, where there is
    /// no client to fetch them with: they are queued in `ctx`, and the app
    /// fetches them once the frame's UI is done ([`take_wanted`]). Asking
    /// again for one already loaded or loading costs nothing.
    pub(crate) fn want(
        ctx: &Context,
        wanted: impl IntoIterator<Item = (ImageKey, Option<String>)>,
    ) {
        ctx.data_mut(|d| {
            d.get_temp_mut_or_default::<Vec<(ImageKey, Option<String>)>>(wanted_id())
                .extend(wanted);
        });
    }

    /// The pictures [`want`](Self::want)ed this frame, taken.
    pub(crate) fn take_wanted(ctx: &Context) -> Vec<(ImageKey, Option<String>)> {
        ctx.data_mut(|d| {
            std::mem::take(
                d.get_temp_mut_or_default::<Vec<(ImageKey, Option<String>)>>(wanted_id()),
            )
        })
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
            inner.loader = Some((ctx.clone(), runtime.clone(), client.clone()));
            if inner
                .slots
                .get(&key)
                .is_some_and(|slot| !matches!(slot, Slot::Gone(_)))
            {
                return;
            }
            inner.slots.insert(key.clone(), Slot::Loading);
            #[cfg(debug_assertions)]
            inner.asked.insert(key.clone(), tag.clone());
        }
        self.spawn_load(ctx, runtime, client, key, tag);
    }

    fn spawn_load(
        &self,
        ctx: &Context,
        runtime: &Handle,
        client: &Client,
        key: ImageKey,
        tag: Option<String>,
    ) {
        let store = self.clone();
        let ctx = ctx.clone();
        let client = client.clone();
        let limiter = self.limiter.clone();
        let disk = self.disk.clone();
        #[cfg(debug_assertions)]
        let delay = self.lock().dev.delay;
        runtime.spawn(async move {
            #[cfg(debug_assertions)]
            if delay > 0.0 {
                tokio::time::sleep(std::time::Duration::from_secs_f32(delay)).await;
            }
            let loaded = load(&client, &key, tag.as_deref(), (&limiter, disk.as_deref())).await;
            {
                let mut inner = store.lock();
                match loaded {
                    Some(image) => {
                        let name = format!(
                            "art:{:?}:{}:{:?}:{}",
                            key.source, key.id, key.kind, key.max_width
                        );
                        inner.decoded.push_back(Decoded {
                            key,
                            name,
                            image,
                            tag,
                        });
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
    #[cfg_attr(
        not(debug_assertions),
        allow(dead_code, reason = "used by the dev tools only")
    )]
    pub(crate) fn insert_ready(&self, ctx: &Context, key: ImageKey, image: ColorImage) {
        let name = format!("art:preview:{}", key.id);
        let texture = ctx.load_texture(name, image, TextureOptions::LINEAR);
        // Never let go: nothing could load it again.
        let ready = Slot::Ready {
            texture,
            drawn: f64::INFINITY,
            tag: None,
        };
        self.lock().slots.insert(key, ready);
    }

    /// The dev tools' hold on art loading.
    #[cfg(debug_assertions)]
    pub(crate) fn dev(&self) -> DevArt {
        self.lock().dev
    }

    #[cfg(debug_assertions)]
    pub(crate) fn set_dev(&self, dev: DevArt) {
        self.lock().dev = dev;
    }

    /// How many images are loading, shown, failed; how many placeholders.
    #[cfg(debug_assertions)]
    pub(crate) fn counts(&self) -> ArtCounts {
        let inner = self.lock();
        let mut counts = ArtCounts {
            placeholders: inner.blurs.values().filter(|blur| blur.is_some()).count(),
            ..ArtCounts::default()
        };
        for slot in inner.slots.values() {
            match slot {
                Slot::Loading => counts.loading += 1,
                Slot::Ready { .. } => counts.ready += 1,
                Slot::Failed => counts.failed += 1,
                Slot::Gone(_) => {}
            }
        }
        counts
    }

    /// Forgets every image loaded from the server and loads them all again
    /// (with the dev delay, if one is set) — to watch them arrive. Images
    /// put in by hand ([`ImageStore::insert_ready`]) and placeholders stay.
    #[cfg(debug_assertions)]
    pub(crate) fn reload(&self, ctx: &Context) {
        let (asked, loader) = {
            let mut inner = self.lock();
            let asked = inner.asked.clone();
            for key in asked.keys() {
                inner.slots.insert(key.clone(), Slot::Loading);
            }
            inner
                .decoded
                .retain(|decoded| !asked.contains_key(&decoded.key));
            (asked, inner.loader.clone())
        };
        let Some((_, runtime, client)) = loader else {
            return;
        };
        for (key, tag) in asked {
            self.spawn_load(ctx, &runtime, &client, key, tag);
        }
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
    (limiter, disk): (&Semaphore, Option<&Path>),
) -> Option<ColorImage> {
    let bytes = match key.source {
        ImageSource::Item => item_bytes(client, key, tag, (limiter, disk)).await?,
        ImageSource::User => {
            // Hold a fetch permit only across the network call (see CONCURRENT_FETCHES).
            let _permit = limiter.acquire().await.ok()?;
            client
                .user_image_bytes(&key.id, tag, key.max_width)
                .await
                .ok()?
        }
    };
    // Decoding is CPU-bound — keep it off the async worker threads.
    tokio::task::spawn_blocking(move || decode(&bytes))
        .await
        .ok()?
}

/// An item picture's bytes: from the disk when the same tag was kept,
/// confirmed with the server when there is no tag (`ETag`), fetched when
/// new or changed — and the kept copy when the server can't be reached.
async fn item_bytes(
    client: &Client,
    key: &ImageKey,
    tag: Option<&str>,
    (limiter, disk): (&Semaphore, Option<&Path>),
) -> Option<Vec<u8>> {
    let name = format!(
        "{:?}|{}|{:?}|{}",
        key.source, key.id, key.kind, key.max_width
    );
    let kept = match disk {
        Some(dir) => {
            let (dir, name) = (dir.to_owned(), name.clone());
            tokio::task::spawn_blocking(move || disk::read(&dir, &name))
                .await
                .ok()
                .flatten()
        }
        None => None,
    };
    // The same tag is the same picture: nothing to ask. Marked as used, so
    // trimming the folder takes the pictures not seen lately, not these.
    if kept
        .as_ref()
        .is_some_and(|k| tag.is_some() && k.tag.as_deref() == tag)
    {
        if let Some(dir) = disk {
            let dir = dir.to_owned();
            drop(tokio::task::spawn_blocking(move || {
                disk::touch(&dir, &name);
            }));
        }
        return kept.map(|k| k.bytes);
    }
    // With no tag to tell, ask whether it changed.
    let known = kept
        .as_ref()
        .filter(|_| tag.is_none())
        .map(|k| &k.validators);
    let fetched = {
        // Hold a fetch permit only across the network call (see CONCURRENT_FETCHES).
        let _permit = limiter.acquire().await.ok()?;
        client
            .image_if_changed(&key.id, key.kind, tag, key.max_width, known)
            .await
    };
    match fetched {
        Ok(api::ImageFetch::Fresh { bytes, validators }) => {
            if let Some(dir) = disk {
                let (dir, name, tag, copy) =
                    (dir.to_owned(), name, tag.map(str::to_owned), bytes.clone());
                // Not waited for: the picture is on its way to the screen.
                drop(tokio::task::spawn_blocking(move || {
                    disk::write(&dir, &name, &copy, tag.as_deref(), &validators);
                }));
            }
            Some(bytes)
        }
        Ok(api::ImageFetch::NotModified) => {
            if let Some(dir) = disk {
                let dir = dir.to_owned();
                let name = name.clone();
                drop(tokio::task::spawn_blocking(move || {
                    disk::touch(&dir, &name);
                }));
            }
            kept.map(|k| k.bytes)
        }
        // Unreachable or missing: what was kept still beats a blank.
        Err(_) => kept.map(|k| k.bytes),
    }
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

fn wanted_id() -> eframe::egui::Id {
    eframe::egui::Id::unique("images-wanted")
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
            tag: Some("tag".to_owned()),
        });
        key
    }

    /// A picture drawn lately stays; one not drawn for a while is let go,
    /// keeping its tag to be loaded again with.
    #[test]
    fn pictures_not_drawn_for_a_while_are_let_go() {
        let ctx = Context::default();
        let store = ImageStore::new();
        let (seen, unseen) = (queue(&store, "seen", 4), queue(&store, "unseen", 4));
        store.upload_ready(&ctx);

        let _ = store.sweep(30.0);
        assert!(store.texture(&seen).is_some());
        let let_go = store.sweep(30.0 + KEEP_UNDRAWN_SECS);

        assert_eq!(let_go.len(), 1);
        assert!(store.texture(&seen).is_some());
        assert!(matches!(
            store.lock().slots.get(&unseen),
            Some(Slot::Gone(Some(tag))) if tag == "tag"
        ));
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
