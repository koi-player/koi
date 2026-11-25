//! The splash's poster cache: a couple of dozen small posters from the
//! user's own library, saved once the home screen has loaded and read back
//! at the next start — so the wall behind the splash's glass is their
//! library, and not grey cards. (The owner's idea, 2026-11-25.)
//!
//! The splash is up *before* the app has signed in, so it can only ever
//! show what an earlier run left behind: the very first start, and any
//! start after signing out, has grey cards. **Signing out clears the
//! cache** — otherwise one person's library would be on the next person's
//! sign-in screen.
//!
//! Nothing here touches the disk or the network on the UI thread
//! (ADR-0006). Saving is a background task; reading is a background task
//! that hands decoded pictures over a channel, and the UI thread takes one
//! a frame from it.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

use eframe::egui::{Color32, ColorImage, Context, TextureHandle, TextureId, TextureOptions, Vec2};
use tokio::runtime::Handle;

use api::{Client, ImageType};

use crate::media::{HomeData, Shape};

/// The folder in the app's cache directory.
const FOLDER: &str = "splash-posters";
/// The file in it that lists which posters the others are.
const INDEX: &str = "index.txt";
/// How many posters are kept. The wall shows about this many cards at once.
pub(crate) const COUNT: usize = 24;
/// How wide they are asked for, in pixels: a card on the wall is seldom
/// wider.
const WIDTH: u32 = 240;

fn folder(cache_dir: &Path) -> PathBuf {
    cache_dir.join(FOLDER)
}

/// Which posters to keep, of these cards — each a shape, an item id and its
/// image tag: portrait ones that have art, each once, the first [`COUNT`].
fn choose<'a>(
    cards: impl Iterator<Item = (Shape, &'a str, Option<&'a str>)>,
) -> Vec<(String, String)> {
    let mut chosen: Vec<(String, String)> = Vec::new();
    for (shape, id, tag) in cards {
        let Some(tag) = tag else { continue };
        if shape != Shape::Poster || id.is_empty() || chosen.iter().any(|(have, _)| have == id) {
            continue;
        }
        chosen.push((id.to_owned(), tag.to_owned()));
        if chosen.len() == COUNT {
            break;
        }
    }
    chosen
}

/// What the index file says for these posters: one line each, id and tag.
fn listing(chosen: &[(String, String)]) -> String {
    let mut lines = String::new();
    for (id, tag) in chosen {
        lines.push_str(id);
        lines.push(' ');
        lines.push_str(tag);
        lines.push('\n');
    }
    lines
}

/// Saves posters for the next start, from the home screen that has just
/// loaded. Does nothing if the cache already holds exactly these.
pub(crate) fn save(runtime: &Handle, client: &Client, home: &HomeData, cache_dir: &Path) {
    let cards = home.latest.iter().chain(&home.resume).chain(&home.next_up);
    let chosen =
        choose(cards.map(|card| (card.shape, card.item_id.as_str(), card.image_tag.as_deref())));
    if chosen.is_empty() {
        return;
    }
    let dir = folder(cache_dir);
    let client = client.clone();
    drop(runtime.spawn(async move {
        let wanted = listing(&chosen);
        let known = {
            let dir = dir.clone();
            tokio::task::spawn_blocking(move || read_index(&dir))
                .await
                .ok()
                .flatten()
        };
        if known.as_deref() == Some(wanted.as_str()) {
            return;
        }
        // One after another: these are for next time, and must not crowd
        // out the art the home screen is loading for now.
        let mut pictures = Vec::with_capacity(chosen.len());
        for (id, tag) in &chosen {
            if let Ok(bytes) = client
                .image_bytes(id, ImageType::Primary, Some(tag), WIDTH)
                .await
            {
                pictures.push(bytes);
            }
        }
        if pictures.len() == chosen.len() {
            let _ = tokio::task::spawn_blocking(move || write_all(&dir, &pictures, &wanted)).await;
        }
    }));
}

/// Throws the cache away — on signing out.
pub(crate) fn clear(runtime: &Handle, cache_dir: &Path) {
    let dir = folder(cache_dir);
    drop(runtime.spawn_blocking(move || {
        crate::ui_thread::must_not_block("clearing the splash's poster cache");
        if dir.exists()
            && let Err(error) = std::fs::remove_dir_all(&dir)
        {
            tracing::warn!(%error, "couldn't clear the splash's poster cache");
        }
    }));
}

/// The index file's text, if there is one.
#[expect(
    clippy::disallowed_methods,
    reason = "runs on the blocking pool; `must_not_block` below enforces it"
)]
fn read_index(dir: &Path) -> Option<String> {
    crate::ui_thread::must_not_block("reading the splash's poster index");
    std::fs::read_to_string(dir.join(INDEX)).ok()
}

/// Replaces the cache with these pictures. The index goes last, so a cache
/// cut short is one that does not match and is written again.
#[expect(
    clippy::disallowed_methods,
    reason = "runs on the blocking pool; `must_not_block` below enforces it"
)]
fn write_all(dir: &Path, pictures: &[Vec<u8>], index: &str) {
    crate::ui_thread::must_not_block("writing the splash's poster cache");
    let written = (|| -> std::io::Result<()> {
        if dir.exists() {
            std::fs::remove_dir_all(dir)?;
        }
        std::fs::create_dir_all(dir)?;
        for (number, bytes) in pictures.iter().enumerate() {
            std::fs::write(dir.join(format!("{number:02}.img")), bytes)?;
        }
        std::fs::write(dir.join(INDEX), index)
    })();
    match written {
        Ok(()) => tracing::info!(count = pictures.len(), "splash posters saved"),
        Err(error) => tracing::warn!(%error, "couldn't save the splash's posters"),
    }
}

/// A poster as the wall draws it and as the glass shows it: in grey, and in
/// its own colours.
type Pair = (ColorImage, ColorImage);

/// How much harder the grey posters' contrast is than the pictures' own.
const GREY_CONTRAST: f32 = 1.2;

/// `picture` in grey, a little harder in contrast: the wall behind the
/// splash is grey so that the colour seen through the glass stands out (the
/// owner's call), and flat grey would give the glass nothing to bend.
#[must_use]
fn greyed(picture: &ColorImage) -> ColorImage {
    let pixels = picture
        .pixels
        .iter()
        .map(|pixel| {
            let [r, g, b, a] = pixel.to_array();
            let light = 0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b);
            let harder = ((light - 128.0) * GREY_CONTRAST + 128.0).clamp(0.0, 255.0);
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "clamped to 0..=255 just above"
            )]
            let grey = harder.round() as u8;
            Color32::from_rgba_premultiplied(grey, grey, grey, a)
        })
        .collect();
    ColorImage::new(picture.size, pixels)
}

/// Reads and decodes every cached poster, sending each — in grey and in
/// colour — as it is ready and waking the UI for it. Says first how many
/// there are. Stops if nobody is listening any more.
#[expect(
    clippy::disallowed_methods,
    reason = "runs on the blocking pool; `must_not_block` below enforces it"
)]
fn read_all(dir: &Path, total: &AtomicUsize, to: &Sender<Pair>, ctx: &Context) {
    crate::ui_thread::must_not_block("reading the splash's poster cache");
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|kind| kind == "img"))
        .collect();
    files.sort();
    files.truncate(COUNT);
    total.store(files.len(), Ordering::Relaxed);
    for path in files {
        let Some(picture) = std::fs::read(&path)
            .ok()
            .and_then(|bytes| crate::images::decode(&bytes))
        else {
            continue;
        };
        if to.send((greyed(&picture), picture)).is_err() {
            return;
        }
        ctx.request_repaint();
    }
}

/// Asks the server for the user's newest films, then for each one's poster,
/// all at once; sends each — in grey and in colour — as it is decoded.
async fn fetch_all(
    client: &Client,
    user_id: &str,
    total: &AtomicUsize,
    to: &Sender<Pair>,
    ctx: &Context,
) {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "COUNT is a couple of dozen"
    )]
    let items = match client.latest_items(user_id, COUNT as u32).await {
        Ok(items) => items,
        Err(error) => {
            tracing::warn!(%error, "couldn't list posters for the sign-in wall");
            return;
        }
    };
    let chosen: Vec<(String, String)> = items
        .into_iter()
        .filter_map(|item| Some((item.id?, item.image_tags?.primary?)))
        .take(COUNT)
        .collect();
    total.store(chosen.len(), Ordering::Relaxed);
    ctx.request_repaint();

    let mut fetching = tokio::task::JoinSet::new();
    for (id, tag) in chosen {
        let client = client.clone();
        fetching.spawn(async move {
            let bytes = client
                .image_bytes(&id, ImageType::Primary, Some(&tag), WIDTH)
                .await
                .ok()?;
            tokio::task::spawn_blocking(move || {
                let picture = crate::images::decode(&bytes)?;
                Some((greyed(&picture), picture))
            })
            .await
            .ok()
            .flatten()
        });
    }
    while let Some(done) = fetching.join_next().await {
        match done {
            Ok(Some(pair)) => {
                if to.send(pair).is_err() {
                    // Nobody is waiting any more.
                    return;
                }
                ctx.request_repaint();
            }
            // That one won't come: the wall fills with the others.
            _ => {
                total.fetch_sub(1, Ordering::Relaxed);
            }
        }
    }
}

/// One poster, ready to draw: in grey and in colour, and its size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Poster {
    pub(crate) grey: TextureId,
    pub(crate) colour: TextureId,
    pub(crate) size: Vec2,
}

/// The posters for the wall, on this frame: how many the cache holds in
/// all — known before the first has been read, so that a card can be given
/// its poster's place from the start — and those ready so far, in order.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Wall {
    pub(crate) total: usize,
    pub(crate) ready: Vec<Poster>,
}

/// The cached posters, as far as they have been read and handed to egui.
pub(crate) struct Posters {
    total: Arc<AtomicUsize>,
    /// Set once the reading (or fetching) is over, however it went.
    finished: Arc<AtomicBool>,
    incoming: Option<Receiver<Pair>>,
    ready: Vec<(TextureHandle, TextureHandle)>,
}

/// No posters, and none coming: finished, so a wall waiting to be full
/// doesn't wait for it.
impl Default for Posters {
    fn default() -> Self {
        Self {
            total: Arc::default(),
            finished: Arc::new(AtomicBool::new(true)),
            incoming: None,
            ready: Vec::new(),
        }
    }
}

impl std::fmt::Debug for Posters {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Posters")
            .field("ready", &self.ready.len())
            .finish_non_exhaustive()
    }
}

impl Posters {
    /// Starts reading the cache, off this thread.
    pub(crate) fn load(runtime: &Handle, cache_dir: &Path, ctx: &Context) -> Self {
        let (to, incoming) = channel();
        let total = Arc::new(AtomicUsize::new(0));
        let finished = Arc::new(AtomicBool::new(false));
        let dir = folder(cache_dir);
        let ctx = ctx.clone();
        let (counted, done) = (total.clone(), finished.clone());
        drop(runtime.spawn_blocking(move || {
            read_all(&dir, &counted, &to, &ctx);
            done.store(true, Ordering::Release);
        }));
        Self {
            total,
            finished,
            incoming: Some(incoming),
            ready: Vec::new(),
        }
    }

    /// Fetches posters straight from the server — the user's newest films —
    /// for the wall behind signing in (features/0011): all at once, each
    /// handed over as soon as it is decoded. One that fails is taken off
    /// the total, so the wall still fills.
    pub(crate) fn fetch(runtime: &Handle, client: &Client, user_id: &str, ctx: &Context) -> Self {
        let (to, incoming) = channel();
        let total = Arc::new(AtomicUsize::new(0));
        let finished = Arc::new(AtomicBool::new(false));
        let (client, user_id, ctx) = (client.clone(), user_id.to_owned(), ctx.clone());
        let (counted, done) = (total.clone(), finished.clone());
        drop(runtime.spawn(async move {
            fetch_all(&client, &user_id, &counted, &to, &ctx).await;
            done.store(true, Ordering::Release);
            ctx.request_repaint();
        }));
        Self {
            total,
            finished,
            incoming: Some(incoming),
            ready: Vec::new(),
        }
    }

    /// Whether every poster there is going to be has been handed to egui.
    pub(crate) fn complete(&self) -> bool {
        self.finished.load(Ordering::Acquire)
            && self.ready.len() >= self.total.load(Ordering::Relaxed)
    }

    /// Whether this is over and there were none.
    pub(crate) fn empty(&self) -> bool {
        self.finished.load(Ordering::Acquire) && self.total.load(Ordering::Relaxed) == 0
    }

    /// Posters made from `pictures`, all there already — for tests.
    #[cfg(test)]
    pub(crate) fn from_pictures(ctx: &Context, pictures: &[ColorImage]) -> Self {
        let (to, incoming) = channel();
        for picture in pictures {
            let _ = to.send((greyed(picture), picture.clone()));
        }
        let posters = Self {
            total: Arc::new(AtomicUsize::new(pictures.len())),
            finished: Arc::new(AtomicBool::new(true)),
            incoming: Some(incoming),
            ready: Vec::new(),
        };
        ctx.request_repaint();
        posters
    }

    /// Hands one more decoded poster to egui, if one has arrived — one a
    /// frame, which keeps the upload inside a frame — and returns the wall
    /// as it now stands.
    pub(crate) fn take_in(&mut self, ctx: &Context) -> Wall {
        if let Some(incoming) = &self.incoming
            && let Ok((grey, colour)) = incoming.try_recv()
        {
            let number = self.ready.len();
            let load =
                |name: String, picture| ctx.load_texture(name, picture, TextureOptions::LINEAR);
            self.ready.push((
                load(format!("splash-poster:{number}:grey"), grey),
                load(format!("splash-poster:{number}"), colour),
            ));
            // There may be another waiting.
            ctx.request_repaint();
        }
        Wall {
            total: self.total.load(Ordering::Relaxed),
            ready: self
                .ready
                .iter()
                .map(|(grey, colour)| Poster {
                    grey: grey.id(),
                    colour: colour.id(),
                    size: colour.size_vec2(),
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_keeps_portrait_cards_with_art_each_once_and_no_more_than_its_fill() {
        let cards = [
            (Shape::Poster, "a", Some("1")),
            (Shape::Wide, "b", Some("2")),
            (Shape::Poster, "c", None),
            (Shape::Poster, "a", Some("1")),
            (Shape::Poster, "", Some("3")),
            (Shape::Poster, "d", Some("4")),
        ];
        let chosen = choose(cards.into_iter());
        assert_eq!(
            chosen,
            vec![
                ("a".to_owned(), "1".to_owned()),
                ("d".to_owned(), "4".to_owned())
            ]
        );
        assert_eq!(listing(&chosen), "a 1\nd 4\n");

        let ids: Vec<String> = (0..COUNT * 2).map(|n| format!("item-{n}")).collect();
        let many = ids.iter().map(|id| (Shape::Poster, id.as_str(), Some("t")));
        assert_eq!(choose(many).len(), COUNT);
    }

    /// A small picture, encoded as the server would send one.
    fn picture(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = Vec::new();
        image::DynamicImage::ImageRgba8(image::RgbaImage::new(width, height))
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Png,
            )
            .unwrap();
        bytes
    }

    #[test]
    fn what_is_saved_is_read_back_and_clearing_removes_it() {
        let dir =
            std::env::temp_dir().join(format!("jellyrs-splash-posters-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        write_all(&dir, &[picture(2, 3), picture(4, 6)], "a 1\nb 2\n");
        assert_eq!(read_index(&dir).as_deref(), Some("a 1\nb 2\n"));

        let (to, incoming) = channel();
        let total = AtomicUsize::new(0);
        read_all(&dir, &total, &to, &Context::default());
        assert_eq!(total.load(Ordering::Relaxed), 2);
        let sizes: Vec<[usize; 2]> = incoming
            .try_iter()
            .map(|(grey, colour)| {
                assert_eq!(grey.size, colour.size);
                colour.size
            })
            .collect();
        assert_eq!(sizes, vec![[2, 3], [4, 6]], "in the order they were saved");

        // A later save replaces what was there; it does not add to it.
        write_all(&dir, &[picture(1, 1)], "c 3\n");
        let (to, incoming) = channel();
        read_all(&dir, &total, &to, &Context::default());
        assert_eq!(incoming.try_iter().count(), 1);
        assert_eq!(total.load(Ordering::Relaxed), 1);

        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(read_index(&dir), None);
    }

    #[test]
    fn a_greyed_poster_has_no_colour_and_keeps_light_from_dark() {
        let picture = ColorImage::new(
            [3, 1],
            vec![
                Color32::from_rgb(200, 30, 30),
                Color32::from_rgb(20, 20, 20),
                Color32::from_rgb(240, 240, 240),
            ],
        );
        let grey = greyed(&picture);
        assert_eq!(grey.size, picture.size);
        for pixel in &grey.pixels {
            assert!(
                pixel.r() == pixel.g() && pixel.g() == pixel.b(),
                "{pixel:?}"
            );
        }
        // Darker is darker and lighter is lighter than before: more
        // contrast, not less.
        assert!(grey.pixels[1].r() < 20 && grey.pixels[2].r() > 240);
    }
}
