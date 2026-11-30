//! What an item's detail card says about it beyond its card (features/0014):
//! its cast and crew, its scenes (chapters), where to resume, and a few
//! facts — read from the single item the app fetches for the card or page.
//!
//! Also where a "play from here" is left for the app to pick up: a scene
//! pressed, or Start over ([`play_from`], [`take_start`]).

use api::{BaseItemDto, ImageType};
use eframe::egui;

use crate::images::ImageKey;

/// How many of the cast are shown.
const CAST: usize = 16;
/// The widths asked for, in pixels: a face, a scene's still.
pub(crate) const FACE_PX: u32 = 240;
pub(crate) const SCENE_PX: u32 = 480;

const TICKS_PER_SECOND: f64 = 10_000_000.0;

/// Someone in the cast.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Person {
    pub(crate) id: String,
    pub(crate) name: String,
    /// The part played.
    pub(crate) role: String,
    pub(crate) image_tag: Option<String>,
}

impl Person {
    pub(crate) fn image(&self) -> ImageKey {
        ImageKey::new(&self.id, ImageType::Primary, FACE_PX)
    }
}

/// A chapter.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Scene {
    /// Its number, for its still.
    pub(crate) index: u16,
    pub(crate) name: String,
    pub(crate) start: f64,
    pub(crate) image_tag: Option<String>,
}

impl Scene {
    pub(crate) fn image(&self, item_id: &str) -> ImageKey {
        ImageKey::new(item_id, ImageType::Chapter(self.index), SCENE_PX)
    }

    /// Where it starts, as "1:02:03" or "2:03".
    pub(crate) fn at(&self) -> String {
        clock(self.start)
    }
}

/// The rest of what the card shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct About {
    pub(crate) cast: Vec<Person>,
    /// "Directed by …", "Written by …" — each a role and the names.
    pub(crate) crew: Vec<(&'static str, String)>,
    pub(crate) scenes: Vec<Scene>,
    /// Where it was left off, in seconds; `None` if not started.
    pub(crate) resume: Option<f64>,
    pub(crate) studio: Option<String>,
    pub(crate) tagline: Option<String>,
    /// For a series: "Continuing" or "Ended".
    pub(crate) status: Option<String>,
    /// For a series: how many seasons.
    pub(crate) seasons: Option<i32>,
    /// It is a series (its card lists its episodes).
    pub(crate) series: bool,
    /// How many times the user has played it, and the day they last did
    /// (`YYYY-MM-DD`).
    pub(crate) play_count: i64,
    pub(crate) last_played: Option<String>,
}

impl About {
    /// "Watched 3 times · last Fri 5 Dec", or nothing if it never was.
    pub(crate) fn history(&self, today: &str) -> Option<String> {
        let last = self
            .last_played
            .as_deref()
            .map(|day| format!("last {}", crate::series::when(day, today)));
        let times = (self.play_count > 0).then(|| match self.play_count {
            1 => "Watched once".to_owned(),
            n => format!("Watched {n} times"),
        });
        match (times, last) {
            (Some(times), Some(last)) => Some(format!("{times} · {last}")),
            (Some(only), None) => Some(only),
            (None, Some(last)) => Some(format!("Played {last}")),
            (None, None) => None,
        }
    }

    pub(crate) fn from_item(item: &BaseItemDto) -> Self {
        let cast = item
            .people
            .iter()
            .filter(|p| matches!(p.kind.as_deref(), Some("Actor" | "GuestStar")))
            .filter_map(|p| {
                Some(Person {
                    id: p.id.clone()?,
                    name: p.name.clone()?,
                    role: p.role.clone().unwrap_or_default(),
                    image_tag: p.primary_image_tag.clone(),
                })
            })
            .take(CAST)
            .collect();
        let names = |kind: &str| -> Option<String> {
            let all: Vec<&str> = item
                .people
                .iter()
                .filter(|p| p.kind.as_deref() == Some(kind))
                .filter_map(|p| p.name.as_deref())
                .take(3)
                .collect();
            (!all.is_empty()).then(|| all.join(", "))
        };
        let crew = [("Director", "Director"), ("Writer", "Writer")]
            .into_iter()
            .filter_map(|(kind, words)| names(kind).map(|who| (words, who)))
            .collect();
        let scenes = item
            .chapters
            .iter()
            .enumerate()
            .filter_map(|(at, chapter)| {
                Some(Scene {
                    index: u16::try_from(at).ok()?,
                    name: chapter.name.clone().unwrap_or_default(),
                    #[allow(
                        clippy::cast_precision_loss,
                        reason = "ticks of a film fit f64 exactly"
                    )]
                    start: chapter.start_position_ticks as f64 / TICKS_PER_SECOND,
                    image_tag: chapter.image_tag.clone(),
                })
            })
            .collect();
        #[allow(
            clippy::cast_precision_loss,
            reason = "ticks of a film fit f64 exactly"
        )]
        let resume = item
            .user_data
            .as_ref()
            .and_then(|data| data.playback_position_ticks)
            .filter(|ticks| *ticks > 0)
            .map(|ticks| ticks as f64 / TICKS_PER_SECOND);
        Self {
            cast,
            crew,
            scenes,
            resume,
            studio: item.studios.first().and_then(|s| s.name.clone()),
            tagline: item.taglines.first().cloned().filter(|t| !t.is_empty()),
            status: item.status.clone(),
            seasons: item.child_count,
            series: item.item_type.as_deref() == Some("Series"),
            play_count: item.user_data.as_ref().map_or(0, |data| data.play_count),
            last_played: item
                .user_data
                .as_ref()
                .and_then(|data| data.last_played_date.as_deref())
                .and_then(|date| date.get(..10))
                .map(str::to_owned),
        }
    }

    /// The pictures it shows, for the app to fetch: the faces and the
    /// scenes that have one.
    pub(crate) fn images(&self, item_id: &str) -> Vec<(ImageKey, Option<String>)> {
        let faces = self
            .cast
            .iter()
            .filter(|p| p.image_tag.is_some())
            .map(|p| (p.image(), p.image_tag.clone()));
        let scenes = self
            .scenes
            .iter()
            .filter(|s| s.image_tag.is_some())
            .map(|s| (s.image(item_id), s.image_tag.clone()));
        faces.chain(scenes).collect()
    }
}

/// "1:02:03" or "2:03".
pub(crate) fn clock(seconds: f64) -> String {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a film's length"
    )]
    let whole = seconds.max(0.0) as u64;
    let (h, m, s) = (whole / 3600, whole / 60 % 60, whole % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

fn start_key(item_id: &str) -> egui::Id {
    egui::Id::unique(("play-from", item_id))
}

/// Asks for `item_id`'s next Play to start `seconds` in (a scene; 0 is
/// Start over).
pub(crate) fn play_from(ctx: &egui::Context, item_id: &str, seconds: f64) {
    ctx.data_mut(|d| d.insert_temp(start_key(item_id), seconds));
}

/// Where Play for `item_id` was asked to start, once.
pub(crate) fn take_start(ctx: &egui::Context, item_id: &str) -> Option<f64> {
    ctx.data_mut(|d| d.remove_temp::<f64>(start_key(item_id)))
}

fn instead_key(item_id: &str) -> egui::Id {
    egui::Id::unique(("play-instead", item_id))
}

/// Asks for the card of `item_id` (a series) to play another item when its
/// Play goes through: an episode, `(id, title)`.
pub(crate) fn play_instead(ctx: &egui::Context, item_id: &str, episode: (String, String)) {
    ctx.data_mut(|d| d.insert_temp(instead_key(item_id), episode));
}

/// What the card of `item_id` was asked to play instead, once.
pub(crate) fn take_instead(ctx: &egui::Context, item_id: &str) -> Option<(String, String)> {
    ctx.data_mut(|d| d.remove_temp::<(String, String)>(instead_key(item_id)))
}
