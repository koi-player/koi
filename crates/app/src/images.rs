//! Async image → GPU-texture pipeline for poster/backdrop art.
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

use std::collections::{HashMap, HashSet, VecDeque};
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

/// How much picture data is kept on the graphics card before the ones drawn
/// longest ago are let go. Keeping every picture of a session grew to
/// gigabytes in a long one; letting go of pictures by time alone made Home
/// load its posters again after a minute in Settings. This is about 1,200
/// posters, or 90 full-width backdrops; under it, pictures go only when out
/// of sight for a while ([`AWAY_SECS`]). Asked for again, a picture comes
/// back from the disk.
const KEEP_BYTES: usize = 768 * 1024 * 1024;
/// A picture of any page but Home not drawn for this long, in seconds, is
/// let go whatever the total: a library or item page left behind is seldom
/// gone back to soon, and its posters would only crowd Home's out.
const AWAY_SECS: f64 = 120.0;
/// The same for Home's pictures. Home is where the app is left and
/// returned to, so a trip to Settings or a page and back finds them still
/// there; after a long stay elsewhere, they make room.
const HOME_AWAY_SECS: f64 = 600.0;
/// A picture this big (a backdrop, a detail poster, a scrubbing sheet) is
/// let go before the small ones once over [`KEEP_BYTES`], if it has not
/// been drawn for [`LARGE_GRACE_SECS`]: one of them frees as much as a dozen
/// posters, and far fewer are shown.
const LARGE_BYTES: usize = 3 * 1024 * 1024;
const LARGE_GRACE_SECS: f64 = 30.0;
/// A picture drawn this lately, in seconds, is on screen: never let go,
/// even over [`KEEP_BYTES`], or a full screen would load itself forever.
const ON_SCREEN_SECS: f64 = 2.0;
/// How long a picture loaded ahead of need ([`ImageStore::preview`]) is
/// kept, in seconds, if it is not drawn: long enough to decide on a card
/// under the pointer, short enough not to hoard a row run past.
const PREVIEW_SECS: f64 = 20.0;
/// How often the pictures to let go are looked for, in seconds.
const SWEEP_EVERY_SECS: f64 = 2.0;

/// Which endpoint an image comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum ImageSource {
    /// An item image: `GET /Items/{id}/Images/{kind}`.
    Item,
    /// A user avatar: `GET /Users/{id}/Images/Primary`. Currently
    /// unused.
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
    /// Let go to make room; loaded again when next asked for.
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
    /// When pictures were last looked over for letting go.
    swept_at: f64,
    /// Pictures loaded ahead of need, not drawn yet, with when they are let
    /// go unless drawn first.
    previews: HashMap<ImageKey, f64>,
    /// [`KEEP_BYTES`], smaller in tests.
    keep_bytes: usize,
    /// Home's pictures: kept [`HOME_AWAY_SECS`] unseen, where any other
    /// page's go after [`AWAY_SECS`].
    home: HashSet<ImageKey>,
    /// While the pages are covered: the pictures they were showing, or
    /// loading, as they were covered — kept until they show again.
    covered: Option<HashSet<ImageKey>>,
    /// How many pictures have been let go, and when the last was: for the
    /// dev tools' readout.
    let_go: u64,
    last_let_go: Option<f64>,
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

/// What the pictures hold on the graphics card, for the dev tools. Each
/// pair is a count of pictures and their bytes.
#[cfg(debug_assertions)]
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ArtMemory {
    /// Under [`LARGE_BYTES`] each: posters, stills, logos.
    pub(crate) small: (usize, usize),
    /// Backdrops, detail posters, scrubbing sheets.
    pub(crate) large: (usize, usize),
    /// Of those, Home's (kept longer unseen than other pages').
    pub(crate) home: (usize, usize),
    /// Of those, the ones drawn in the last couple of seconds.
    pub(crate) on_screen: (usize, usize),
    /// Of those, the ones loaded ahead of need and not drawn yet.
    pub(crate) previews: (usize, usize),
    /// Of those, the ones kept for the pages under the player.
    pub(crate) covered: (usize, usize),
    pub(crate) placeholders: (usize, usize),
    /// What is kept before the longest undrawn are let go.
    pub(crate) keep_bytes: usize,
    pub(crate) loading: usize,
    /// Let go, waiting to be asked for again.
    pub(crate) gone: usize,
    /// Pictures let go since the app started.
    pub(crate) let_go: u64,
    /// Seconds since the last was let go.
    pub(crate) last_let_go: Option<f64>,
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
        let inner = Inner {
            keep_bytes: KEEP_BYTES,
            ..Inner::default()
        };
        Self {
            inner: Arc::new(Mutex::new(inner)),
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
    /// before the first [`ImageStore::prefetch`]. Asking counts as drawing it
    /// (a preview drawn is kept like any other picture); one let go to make
    /// room starts loading again.
    pub(crate) fn texture(&self, key: &ImageKey) -> Option<TextureHandle> {
        let (tag, loader) = {
            let mut inner = self.lock();
            #[cfg(debug_assertions)]
            if inner.dev.hold {
                return None;
            }
            if !inner.previews.is_empty() {
                inner.previews.remove(key);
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
    /// lets go of the previews whose time is up and, over [`KEEP_BYTES`],
    /// of the pictures drawn longest ago (big ones first). Returns their
    /// textures, for the caller to drop once the lock is released.
    fn sweep(&self, now: f64) -> Vec<TextureHandle> {
        let mut guard = self.lock();
        let inner = &mut *guard;
        inner.now = now;
        if now - inner.swept_at < SWEEP_EVERY_SECS {
            return Vec::new();
        }
        inner.swept_at = now;
        let mut let_go = Vec::new();
        // Previews not drawn in time. One still loading waits for its next
        // look: it is let go once it has arrived.
        let slots = &mut inner.slots;
        inner.previews.retain(|key, until| {
            if now <= *until {
                return true;
            }
            match slots.get_mut(key) {
                Some(Slot::Loading) => true,
                Some(slot) => {
                    let_go_of(slot, &mut let_go);
                    false
                }
                None => false,
            }
        });
        // Pictures out of sight for a while: another page's sooner than
        // Home's.
        let covered = |key: &ImageKey| inner.covered.as_ref().is_some_and(|c| c.contains(key));
        for (key, slot) in &mut inner.slots {
            if covered(key) {
                continue;
            }
            if let Slot::Ready { drawn, .. } = slot {
                let away = if inner.home.contains(key) {
                    HOME_AWAY_SECS
                } else {
                    AWAY_SECS
                };
                if now - *drawn > away {
                    let_go_of(slot, &mut let_go);
                }
            }
        }
        let mut held = 0;
        let mut spare = Vec::new();
        for (key, slot) in &inner.slots {
            if let Slot::Ready { texture, drawn, .. } = slot {
                let bytes = texture.byte_size();
                held += bytes;
                let age = now - drawn;
                if age > ON_SCREEN_SECS && !covered(key) {
                    let home = inner.home.contains(key);
                    let later = !(bytes >= LARGE_BYTES && age > LARGE_GRACE_SECS);
                    spare.push(((home, later), *drawn, bytes, key.clone()));
                }
            }
        }
        if held > inner.keep_bytes {
            // Other pages' pictures before Home's; within each, big ones
            // out of sight for a while first, then the rest, each the
            // longest undrawn first.
            spare.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
            for (_, _, bytes, key) in spare {
                if held <= inner.keep_bytes {
                    break;
                }
                if let Some(slot) = inner.slots.get_mut(&key) {
                    let_go_of(slot, &mut let_go);
                    held -= bytes;
                }
            }
        }
        if !let_go.is_empty() {
            inner.let_go += let_go.len() as u64;
            inner.last_let_go = Some(now);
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

    /// Whether the pages are covered this frame — by the player, or
    /// anything else drawn in their place. Call once a frame, after
    /// [`upload_ready`](Self::upload_ready) and before drawing.
    ///
    /// As they are covered, what they show (or are loading) is kept, out
    /// of reach of the time and memory limits: it is one screenful, and
    /// what the user comes back to. As they show again, those pictures
    /// count as just seen, so a long film doesn't make them old.
    pub(crate) fn set_covered(&self, covered: bool) {
        let mut guard = self.lock();
        let inner = &mut *guard;
        let now = inner.now;
        match (covered, inner.covered.take()) {
            (true, None) => {
                let showing = inner
                    .slots
                    .iter()
                    .filter(|(key, slot)| match slot {
                        Slot::Ready { drawn, .. } => now - drawn <= ON_SCREEN_SECS,
                        Slot::Loading => !inner.previews.contains_key(*key),
                        Slot::Gone(_) | Slot::Failed => false,
                    })
                    .map(|(key, _)| key.clone())
                    .collect();
                inner.covered = Some(showing);
            }
            (true, kept @ Some(_)) => inner.covered = kept,
            (false, Some(kept)) => {
                for key in kept {
                    if let Some(Slot::Ready { drawn, .. }) = inner.slots.get_mut(&key) {
                        *drawn = drawn.max(now);
                    }
                }
            }
            (false, None) => {}
        }
    }

    /// Says which pictures are Home's ([`AWAY_SECS`]), in place of those
    /// said before.
    pub(crate) fn keep_home(&self, keys: impl IntoIterator<Item = ImageKey>) {
        self.lock().home = keys.into_iter().collect();
    }

    /// Like [`want`](Self::want), for pictures that may soon be shown (the
    /// detail card of the card under the pointer): fetched with
    /// [`preview`](Self::preview), so they go again if never drawn.
    pub(crate) fn want_preview(
        ctx: &Context,
        wanted: impl IntoIterator<Item = (ImageKey, Option<String>)>,
    ) {
        ctx.data_mut(|d| {
            d.get_temp_mut_or_default::<Vec<(ImageKey, Option<String>)>>(previewed_id())
                .extend(wanted);
        });
    }

    /// The pictures [`want_preview`](Self::want_preview)ed this frame, taken.
    pub(crate) fn take_previews(ctx: &Context) -> Vec<(ImageKey, Option<String>)> {
        ctx.data_mut(|d| {
            std::mem::take(
                d.get_temp_mut_or_default::<Vec<(ImageKey, Option<String>)>>(previewed_id()),
            )
        })
    }

    /// Loads `key` ahead of need: kept [`PREVIEW_SECS`] from the last time
    /// it was asked for this way, and let go then unless drawn meanwhile.
    /// A picture already kept for being drawn stays as it is.
    pub(crate) fn preview(
        &self,
        ctx: &Context,
        runtime: &Handle,
        client: &Client,
        key: ImageKey,
        tag: Option<String>,
    ) {
        {
            let mut inner = self.lock();
            let until = inner.now + PREVIEW_SECS;
            let fresh = matches!(inner.slots.get(&key), None | Some(Slot::Gone(_)));
            if fresh || inner.previews.contains_key(&key) {
                inner.previews.insert(key.clone(), until);
            }
            if !fresh {
                return;
            }
        }
        self.prefetch(ctx, runtime, client, key, tag);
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

    /// What the pictures hold on the graphics card, for the dev tools'
    /// readout.
    #[cfg(debug_assertions)]
    pub(crate) fn memory(&self) -> ArtMemory {
        let inner = self.lock();
        let mut memory = ArtMemory {
            keep_bytes: inner.keep_bytes,
            let_go: inner.let_go,
            last_let_go: inner.last_let_go.map(|at| inner.now - at),
            ..ArtMemory::default()
        };
        for (key, slot) in &inner.slots {
            match slot {
                Slot::Ready { texture, drawn, .. } => {
                    let bytes = texture.byte_size();
                    let group = if bytes >= LARGE_BYTES {
                        &mut memory.large
                    } else {
                        &mut memory.small
                    };
                    group.0 += 1;
                    group.1 += bytes;
                    if inner.now - drawn <= ON_SCREEN_SECS {
                        memory.on_screen.0 += 1;
                        memory.on_screen.1 += bytes;
                    }
                    if inner.home.contains(key) {
                        memory.home.0 += 1;
                        memory.home.1 += bytes;
                    }
                    if inner.previews.contains_key(key) {
                        memory.previews.0 += 1;
                        memory.previews.1 += bytes;
                    }
                    if inner.covered.as_ref().is_some_and(|c| c.contains(key)) {
                        memory.covered.0 += 1;
                        memory.covered.1 += bytes;
                    }
                }
                Slot::Loading => memory.loading += 1,
                Slot::Gone(_) => memory.gone += 1,
                Slot::Failed => {}
            }
        }
        for blur in inner.blurs.values().flatten() {
            memory.placeholders.0 += 1;
            memory.placeholders.1 += blur.byte_size();
        }
        memory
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

fn previewed_id() -> eframe::egui::Id {
    eframe::egui::Id::unique("images-previewed")
}

/// Lets go of `slot`'s texture into `let_go`, keeping its tag to load it
/// again with.
fn let_go_of(slot: &mut Slot, let_go: &mut Vec<TextureHandle>) {
    if let Slot::Ready { tag, .. } = slot {
        let tag = tag.take();
        if let Slot::Ready { texture, .. } = std::mem::replace(slot, Slot::Gone(tag)) {
            let_go.push(texture);
        }
    }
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

    fn gone(store: &ImageStore, key: &ImageKey) -> bool {
        matches!(store.lock().slots.get(key), Some(Slot::Gone(Some(tag))) if tag == "tag")
    }

    /// Under the limit Home's pictures stay through a stay elsewhere (in
    /// Settings, say); over it, the longest undrawn goes first and keeps
    /// its tag to be loaded again with.
    #[test]
    fn home_pictures_stay_until_room_is_needed() {
        let ctx = Context::default();
        let store = ImageStore::new();
        let (old, new) = (queue(&store, "old", 4), queue(&store, "new", 4));
        store.keep_home([old.clone(), new.clone()]);
        store.upload_ready(&ctx);
        let _ = store.sweep(10.0);
        assert!(store.texture(&new).is_some());

        assert!(store.sweep(HOME_AWAY_SECS - 10.0).is_empty());

        let per = store.lock().slots.get(&old).map_or(0, |slot| match slot {
            Slot::Ready { texture, .. } => texture.byte_size(),
            _ => 0,
        });
        store.lock().keep_bytes = per;
        assert_eq!(store.sweep(HOME_AWAY_SECS - 5.0).len(), 1);
        assert!(gone(&store, &old));
        assert!(!gone(&store, &new));
    }

    /// Another page's picture goes once out of sight a while, under the
    /// limit too; Home's stays.
    #[test]
    fn other_pages_pictures_go_after_a_while_unseen() {
        let ctx = Context::default();
        let store = ImageStore::new();
        let (home, page) = (queue(&store, "home", 4), queue(&store, "page", 4));
        store.keep_home([home.clone()]);
        store.upload_ready(&ctx);

        let _ = store.sweep(AWAY_SECS + SWEEP_EVERY_SECS);

        assert!(gone(&store, &page));
        assert!(!gone(&store, &home));
    }

    /// A preview never drawn goes when its time is up; one drawn stays.
    #[test]
    fn a_preview_goes_unless_drawn() {
        let ctx = Context::default();
        let store = ImageStore::new();
        let (passed, opened) = (queue(&store, "passed", 4), queue(&store, "opened", 4));
        store.upload_ready(&ctx);
        for key in [&passed, &opened] {
            store.lock().previews.insert(key.clone(), PREVIEW_SECS);
        }
        assert!(store.texture(&opened).is_some());

        let _ = store.sweep(PREVIEW_SECS + SWEEP_EVERY_SECS);

        assert!(gone(&store, &passed));
        assert!(!gone(&store, &opened));
    }

    /// What showed as the player covered the page stays through a long
    /// film and over the limit, and is not old when the page shows again;
    /// what didn't show goes as usual.
    #[test]
    fn a_covered_page_keeps_its_pictures() {
        let ctx = Context::default();
        let store = ImageStore::new();
        let (shown, left) = (queue(&store, "shown", 4), queue(&store, "left", 4));
        store.upload_ready(&ctx);
        let _ = store.sweep(10.0);
        assert!(store.texture(&shown).is_some());
        store.set_covered(true);

        store.lock().keep_bytes = 0;
        let _ = store.sweep(10.0 + 2.0 * 3600.0);
        assert!(!gone(&store, &shown));
        assert!(gone(&store, &left));

        store.lock().keep_bytes = KEEP_BYTES;
        store.set_covered(false);
        let _ = store.sweep(10.0 + 2.0 * 3600.0 + SWEEP_EVERY_SECS);
        assert!(!gone(&store, &shown));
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
