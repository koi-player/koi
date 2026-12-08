//! View-model for the home screen — a UI-facing projection of `api::BaseItemDto`
//! so the rendering code never touches the wire DTOs directly.
//! Drawn by `crate::home`.

use api::BaseItemDto;

/// The art aspect a card prefers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shape {
    /// Portrait poster (≈2:3) — movies, series, libraries.
    Poster,
    /// Landscape tile (≈16:9) — episodes / continue-watching.
    Wide,
}

/// One media tile: everything a poster card needs, without re-touching the DTO.
#[derive(Debug, Clone)]
pub(crate) struct MediaCard {
    /// The item id — used to fetch art and (later) to open the item.
    pub(crate) item_id: String,
    /// Primary line (movie/series title).
    pub(crate) title: String,
    /// Secondary line (year, or `S2E1` for episodes).
    pub(crate) subtitle: String,
    /// Whose poster the card shows: the item's own, or — for an episode or
    /// a season — its series'.
    pub(crate) art_id: String,
    /// That poster's tag (cache-busting); `None` ⇒ no art.
    pub(crate) image_tag: Option<String>,
    /// The `Primary` image's `BlurHash`: shown blurred until it loads.
    pub(crate) blur: Option<String>,
    /// The landscape picture for a wide card: an episode's still, else the
    /// item's thumb or backdrop, else its poster.
    pub(crate) wide: Option<Art>,
    /// For an episode, its series — so a series appears once in a row.
    pub(crate) series_id: Option<String>,
    /// Preferred art aspect.
    pub(crate) shape: Shape,
    /// Played fraction `0.0..=1.0` (0 ⇒ no progress bar).
    pub(crate) progress: f32,
    /// Watched, as the server said when the card was made (a series: its own
    /// `Played`). What is shown follows [`crate::watched`].
    pub(crate) played: bool,
    /// Plot synopsis, for the expanded detail card. Empty when the server
    /// has none (or for a library tile, which never requests it).
    pub(crate) overview: String,
    /// The release year, when known — used by the detail view (the `subtitle`
    /// already folds this in for display, but the detail view needs it bare).
    pub(crate) year: Option<i32>,
    /// Genre names, when requested (empty for a library tile).
    pub(crate) genres: Vec<String>,
    /// The content rating (e.g. `"TV-MA"`), empty when the server has none.
    pub(crate) official_rating: String,
    /// The audience score out of 10 (IMDb's, with OMDb metadata), and the
    /// critics' score out of 100 (Rotten Tomatoes'), when the server has them.
    pub(crate) community_rating: Option<f32>,
    pub(crate) critic_rating: Option<f32>,
    /// Runtime in whole minutes, when known.
    pub(crate) runtime_minutes: Option<u32>,
    /// The transparent title-logo tag, if the item has one — fetched when a
    /// detail card or page opens, never prefetched for a whole row.
    pub(crate) logo_tag: Option<String>,
    /// The item's landscape backdrop tag, if it has one — the detail view's
    /// big background prefers this over the `Primary` poster: a poster is
    /// typically *designed* with the title baked into the art, which reads
    /// as duplicated once our own logo/title text sits on top of it, while
    /// a backdrop is normally textless promotional art made for exactly
    /// this "background behind other UI" use. Also fetched on-demand only.
    pub(crate) backdrop_tag: Option<String>,
    /// Every `RemoteTrailers` URL (almost always `YouTube`), if the server
    /// has any — the library has no `LocalTrailers` at all (confirmed
    /// against the real server), so this is
    /// currently the *only* possible trailer source. Kept as the full list,
    /// not just the first one: a given trailer upload is frequently
    /// geo-blocked for a specific region (confirmed live — most of this
    /// library's Hunger Games trailers 403 with "not available in your
    /// country", while e.g. "The Possession"'s does not), so
    /// `trailer::resolve_any` falls through the list rather than giving up
    /// on the first failure. Empty for a library tile (never requested).
    pub(crate) trailer_urls: Vec<String>,
}

impl MediaCard {
    /// A card with nothing but its item and title — for a film started
    /// without one (a group's, a search result's Play): what the player
    /// grows out of when there is no card to grow from.
    pub(crate) fn bare(item_id: &str, title: &str) -> Self {
        Self {
            item_id: item_id.to_owned(),
            title: title.to_owned(),
            subtitle: String::new(),
            art_id: item_id.to_owned(),
            image_tag: None,
            blur: None,
            wide: None,
            series_id: None,
            shape: Shape::Poster,
            progress: 0.0,
            played: false,
            overview: String::new(),
            year: None,
            genres: Vec::new(),
            official_rating: String::new(),
            community_rating: None,
            critic_rating: None,
            runtime_minutes: None,
            logo_tag: None,
            backdrop_tag: None,
            trailer_urls: Vec::new(),
        }
    }

    /// A "Continue Watching" / "Next Up" tile — wide, with resume progress
    /// and what is left ("23 min left"), or, for the next episode of a
    /// series, "Next up".
    pub(crate) fn continue_watching(item: &BaseItemDto, next_up: bool) -> Self {
        // An episode by its own name, its series and place under it.
        let (title, mut subtitle) = match (&item.series_name, &item.name) {
            (Some(series), Some(name)) if !name.trim().is_empty() => (
                name.clone(),
                episode_code(item.parent_index_number, item.index_number)
                    .map_or_else(|| series.clone(), |code| format!("{series} · {code}")),
            ),
            _ => title_and_subtitle(item),
        };
        let progress = progress_of(item);
        if next_up {
            subtitle = format!("Next up · {subtitle}");
        } else if let Some(left) = time_left(item) {
            subtitle = if subtitle.is_empty() {
                left
            } else {
                format!("{subtitle} · {left}")
            };
        }
        Self {
            item_id: id_of(item),
            title,
            subtitle,
            art_id: id_of(item),
            image_tag: primary_tag(item),
            blur: item.primary_blur_hash().map(str::to_owned),
            wide: wide_art(item),
            series_id: item.series_id.clone(),
            shape: Shape::Wide,
            progress,
            played: played_of(item),
            overview: item.overview.clone().unwrap_or_default(),
            year: item.production_year,
            genres: item.genres.clone(),
            official_rating: item.official_rating.clone().unwrap_or_default(),
            community_rating: item.community_rating,
            critic_rating: item.critic_rating,
            runtime_minutes: runtime_minutes_of(item),
            logo_tag: logo_tag(item),
            backdrop_tag: item.backdrop_image_tags.first().cloned(),
            trailer_urls: trailer_urls(item),
        }
    }

    /// A poster tile — portrait, with a year under the name. An episode or
    /// a season (what the server lists as newly added to a series library)
    /// shows its series instead: the series' poster and name, with
    /// "S1E3" or "Season 5" under it.
    pub(crate) fn poster(item: &BaseItemDto) -> Self {
        let kind = item.item_type.as_deref();
        let of_series = matches!(kind, Some("Episode" | "Season")) && item.series_name.is_some();
        let (title, subtitle) = if of_series {
            let under = if kind == Some("Season") {
                item.name.clone().unwrap_or_else(|| {
                    item.index_number
                        .map_or_default(|season| format!("Season {season}"))
                })
            } else {
                episode_subtitle(item)
            };
            (item.series_name.clone().unwrap_or_default(), under)
        } else {
            (item.name.clone().unwrap_or_default(), year_str(item))
        };
        // The series' poster, when it has one.
        let series_poster = of_series
            .then(|| {
                item.series_id
                    .clone()
                    .zip(item.series_primary_image_tag.clone())
            })
            .flatten();
        let (art_id, image_tag, blur) = match series_poster {
            Some((series, tag)) => (
                series,
                Some(tag.clone()),
                item.blur_hash(api::ImageType::Primary, &tag)
                    .map(str::to_owned),
            ),
            None => (
                id_of(item),
                primary_tag(item),
                item.primary_blur_hash().map(str::to_owned),
            ),
        };
        Self {
            item_id: id_of(item),
            title,
            subtitle,
            art_id,
            image_tag,
            blur,
            wide: wide_art(item),
            series_id: item.series_id.clone(),
            shape: Shape::Poster,
            progress: progress_of(item),
            played: played_of(item),
            overview: item.overview.clone().unwrap_or_default(),
            year: item.production_year,
            genres: item.genres.clone(),
            official_rating: item.official_rating.clone().unwrap_or_default(),
            community_rating: item.community_rating,
            critic_rating: item.critic_rating,
            runtime_minutes: runtime_minutes_of(item),
            logo_tag: logo_tag(item),
            backdrop_tag: item.backdrop_image_tags.first().cloned(),
            trailer_urls: trailer_urls(item),
        }
    }

    /// A library tile (a user view) — portrait, no subtitle/progress.
    pub(crate) fn library(item: &BaseItemDto) -> Self {
        Self {
            item_id: id_of(item),
            title: item.name.clone().unwrap_or_default(),
            subtitle: String::new(),
            art_id: id_of(item),
            image_tag: primary_tag(item),
            blur: item.primary_blur_hash().map(str::to_owned),
            wide: wide_art(item),
            series_id: item.series_id.clone(),
            shape: Shape::Poster,
            progress: 0.0,
            played: false,
            overview: String::new(),
            year: None,
            genres: Vec::new(),
            official_rating: String::new(),
            community_rating: None,
            critic_rating: None,
            runtime_minutes: None,
            logo_tag: None,
            backdrop_tag: None,
            trailer_urls: Vec::new(),
        }
    }
}

/// Whether the item is marked watched (a series: its own flag).
fn played_of(item: &BaseItemDto) -> bool {
    item.user_data.as_ref().is_some_and(|data| data.played)
}

/// Every `RemoteTrailers` URL (see `MediaCard::trailer_urls`'s doc).
fn trailer_urls(item: &BaseItemDto) -> Vec<String> {
    item.remote_trailers
        .iter()
        .filter_map(|t| t.url.clone())
        .collect()
}

/// One picture of an item: which of its images, that image's tag, and its
/// `BlurHash`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Art {
    pub(crate) kind: api::ImageType,
    pub(crate) tag: String,
    pub(crate) blur: Option<String>,
}

/// A row of the home screen for one library: what was added to it lately.
#[derive(Debug, Clone)]
pub(crate) struct Shelf {
    pub(crate) library: crate::shell::nav::Library,
    pub(crate) items: Vec<MediaCard>,
}

/// What the server answered for the home screen, before it is shaped.
#[derive(Debug, Default)]
pub(crate) struct Loaded {
    /// The newest films by release date, with a backdrop: the hero.
    pub(crate) featured: Vec<BaseItemDto>,
    pub(crate) resume: Vec<BaseItemDto>,
    pub(crate) next_up: Vec<BaseItemDto>,
    pub(crate) libraries: Vec<BaseItemDto>,
    /// The latest of each library given a shelf, by library id.
    pub(crate) shelves: Vec<(String, Vec<BaseItemDto>)>,
    /// Each library's cover, by library id: whether its picture is its
    /// own, and the latest few of a library with no shelf (a shelf's
    /// items serve the rest).
    pub(crate) covers: Vec<(String, bool, Vec<BaseItemDto>)>,
}

/// The assembled home screen: the hero's slides (the newest
/// films by release date), Continue watching (with Next up folded in), and
/// a shelf per library.
#[derive(Debug, Clone, Default)]
pub(crate) struct HomeData {
    /// The hero's slides.
    pub(crate) featured: Vec<MediaCard>,
    /// What the user is part way through, then the next episode of each
    /// series they follow — each series once.
    pub(crate) continue_watching: Vec<MediaCard>,
    pub(crate) shelves: Vec<Shelf>,
    /// Every shelf's items in one list, for the splash's poster wall.
    pub(crate) latest: Vec<MediaCard>,
    pub(crate) libraries: Vec<MediaCard>,
    /// The same libraries, as the shell's menu lists them.
    pub(crate) views: Vec<crate::shell::nav::Library>,
}

/// How many slides the hero has at most.
pub(crate) const SLIDES: usize = 6;

impl HomeData {
    /// Shapes what the server answered into the screen's rows.
    pub(crate) fn build(loaded: &Loaded) -> Self {
        let views: Vec<_> = crate::shell::nav::Library::from_views(&loaded.libraries)
            .into_iter()
            .map(|library| {
                let shelf = loaded.shelves.iter().find(|(id, _)| *id == library.id);
                let cover = loaded.covers.iter().find(|(id, ..)| *id == library.id);
                // Unknown (the question failed): the server's picture stays.
                let own = cover.is_none_or(|(_, own, _)| *own);
                let items = shelf
                    .map(|(_, items)| items)
                    .or(cover.map(|(.., items)| items))
                    .map_or(&[][..], Vec::as_slice);
                library.with_cover(own, items)
            })
            .collect();

        // The hero: the newest films, those with a backdrop to show.
        let featured: Vec<MediaCard> = loaded
            .featured
            .iter()
            .filter_map(|item| {
                let tag = item.backdrop_image_tags.first()?.clone();
                let mut card = MediaCard::poster(item);
                card.wide = Some(Art {
                    blur: item
                        .blur_hash(api::ImageType::Backdrop, &tag)
                        .map(str::to_owned),
                    kind: api::ImageType::Backdrop,
                    tag,
                });
                Some(card)
            })
            .take(SLIDES)
            .collect();

        // Continue watching, then Next up — a series only once.
        let mut continue_watching: Vec<MediaCard> = loaded
            .resume
            .iter()
            .map(|item| MediaCard::continue_watching(item, false))
            .collect();
        for item in &loaded.next_up {
            let card = MediaCard::continue_watching(item, true);
            let seen = continue_watching.iter().any(|other| {
                other.item_id == card.item_id
                    || (card.series_id.is_some() && other.series_id == card.series_id)
            });
            if !seen {
                continue_watching.push(card);
            }
        }

        let shelves: Vec<Shelf> = views
            .iter()
            .filter_map(|library| {
                let (_, items) = loaded.shelves.iter().find(|(id, _)| *id == library.id)?;
                let items: Vec<MediaCard> = items.iter().map(MediaCard::poster).collect();
                (!items.is_empty()).then(|| Shelf {
                    library: library.clone(),
                    items,
                })
            })
            .collect();
        let latest = shelves
            .iter()
            .flat_map(|shelf| shelf.items.clone())
            .collect();

        Self {
            featured,
            continue_watching,
            shelves,
            latest,
            libraries: loaded.libraries.iter().map(MediaCard::library).collect(),
            views,
        }
    }

    /// True when there's nothing to show (a fresh account, or every row failed).
    pub(crate) fn is_empty(&self) -> bool {
        self.featured.is_empty()
            && self.continue_watching.is_empty()
            && self.shelves.is_empty()
            && self.libraries.is_empty()
    }
}

/// Which libraries get a shelf on Home: those of films, series and music.
pub(crate) fn has_shelf(kind: crate::shell::nav::Kind) -> bool {
    use crate::shell::nav::Kind;
    matches!(
        kind,
        Kind::Movies | Kind::Shows | Kind::Music | Kind::MusicVideos | Kind::HomeVideos
    )
}

/// The landscape picture for a wide card (see [`MediaCard::wide`]).
fn wide_art(item: &BaseItemDto) -> Option<Art> {
    use api::ImageType;
    let tags = item.image_tags.as_ref();
    let episode = item.item_type.as_deref() == Some("Episode");
    let pick = if episode {
        tags.and_then(|tags| tags.primary.clone())
            .map(|tag| (ImageType::Primary, tag))
    } else {
        tags.and_then(|tags| tags.thumb.clone())
            .map(|tag| (ImageType::Thumb, tag))
            .or_else(|| {
                item.backdrop_image_tags
                    .first()
                    .map(|tag| (ImageType::Backdrop, tag.clone()))
            })
            .or_else(|| {
                tags.and_then(|tags| tags.primary.clone())
                    .map(|tag| (ImageType::Primary, tag))
            })
    };
    pick.map(|(kind, tag)| Art {
        blur: item.blur_hash(kind, &tag).map(str::to_owned),
        kind,
        tag,
    })
}

/// "23 min left", "1h 52m left" — what is left of something part watched.
fn time_left(item: &BaseItemDto) -> Option<String> {
    let total = item.run_time_ticks?;
    let at = item.user_data.as_ref()?.playback_position_ticks?;
    // Down, not to the nearest: "0 min left" would not show a minute too few.
    let minutes = api::time::ticks_to_ms((total - at).max(0)) / 60_000;
    (at > 0).then(|| match (minutes / 60, minutes % 60) {
        (0, minutes) => format!("{minutes} min left"),
        (hours, 0) => format!("{hours}h left"),
        (hours, minutes) => format!("{hours}h {minutes}m left"),
    })
}

fn id_of(item: &BaseItemDto) -> String {
    item.id.clone().unwrap_or_default()
}

fn primary_tag(item: &BaseItemDto) -> Option<String> {
    item.image_tags
        .as_ref()
        .and_then(|tags| tags.primary.clone())
}

fn year_str(item: &BaseItemDto) -> String {
    item.production_year.map_or_default(|year| year.to_string())
}

/// Title/subtitle for an item: series + `S2E1` for episodes, else name + year.
fn title_and_subtitle(item: &BaseItemDto) -> (String, String) {
    if item.series_name.is_some() {
        (
            item.series_name.clone().unwrap_or_default(),
            episode_subtitle(item),
        )
    } else {
        (item.name.clone().unwrap_or_default(), year_str(item))
    }
}

fn episode_subtitle(item: &BaseItemDto) -> String {
    episode_code(item.parent_index_number, item.index_number)
        .unwrap_or_else(|| item.name.clone().unwrap_or_default())
}

/// Where an episode is in its series, written the one way Koi writes it
/// everywhere: "S1E2", or "E2" without a season.
pub(crate) fn episode_code(season: Option<i32>, episode: Option<i32>) -> Option<String> {
    match (season, episode) {
        (Some(season), Some(episode)) => Some(format!("S{season}E{episode}")),
        (None, Some(episode)) => Some(format!("E{episode}")),
        _ => None,
    }
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "a server 0–100 percentage → 0.0–1.0 fraction; f32 is ample for a progress bar"
)]
fn progress_of(item: &BaseItemDto) -> f32 {
    item.user_data
        .as_ref()
        .and_then(|data| data.played_percentage)
        .map_or(0.0, |percent| (percent / 100.0) as f32)
        .clamp(0.0, 1.0)
}

/// `run_time_ticks` (100-ns ticks) to whole minutes, for the detail view's
/// "1h 42m" line.
fn runtime_minutes_of(item: &BaseItemDto) -> Option<u32> {
    item.run_time_ticks.map(api::time::ticks_to_minutes)
}

fn logo_tag(item: &BaseItemDto) -> Option<String> {
    item.image_tags.as_ref().and_then(|tags| tags.logo.clone())
}

/// `minutes` as "1h 42m", "1h" or "42m".
pub(crate) fn format_runtime(minutes: u32) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m}m"),
        (h, 0) => format!("{h}h"),
        (h, m) => format!("{h}h {m}m"),
    }
}
