//! View-model for the home screen — a UI-facing projection of `api::BaseItemDto`
//! so the rendering code never touches the wire DTOs directly (docs/02 §2.5).
//!
//! The current card screen (`crate::library`) only renders `HomeData::latest`
//! (and only its id/title/subtitle/overview) — the rest of this view-model
//! (hero, resume, next up, libraries, shape, progress) is kept as-is from
//! before the 2026-11-23 UI reset, ready for the Home screen rebuild that
//! follows the card-interaction work.
#![allow(
    dead_code,
    reason = "the full browse view-model; only partially consumed until \
              Home is rebuilt on top of the new card screen"
)]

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
    /// Secondary line (year, or `S2 · E1` for episodes).
    pub(crate) subtitle: String,
    /// The item's `Primary` image tag (cache-busting); `None` ⇒ no art.
    pub(crate) image_tag: Option<String>,
    /// The `Primary` image's `BlurHash`: shown blurred until it loads.
    pub(crate) blur: Option<String>,
    /// Preferred art aspect.
    pub(crate) shape: Shape,
    /// Played fraction `0.0..=1.0` (0 ⇒ no progress bar).
    pub(crate) progress: f32,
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
    /// Runtime in whole minutes, when known.
    pub(crate) runtime_minutes: Option<u32>,
    /// The transparent title-logo tag, if the item has one — fetched
    /// on-demand only when a detail view opens (`crate::library`), never
    /// prefetched for the whole grid.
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
    /// against the real server, features/0006 "Session 5"), so this is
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
    /// A "Continue Watching" / "Next Up" tile — wide, with resume progress.
    pub(crate) fn continue_watching(item: &BaseItemDto) -> Self {
        let (title, subtitle) = title_and_subtitle(item);
        Self {
            item_id: id_of(item),
            title,
            subtitle,
            image_tag: primary_tag(item),
            blur: item.primary_blur_hash().map(str::to_owned),
            shape: Shape::Wide,
            progress: progress_of(item),
            overview: item.overview.clone().unwrap_or_default(),
            year: item.production_year,
            genres: item.genres.clone(),
            official_rating: item.official_rating.clone().unwrap_or_default(),
            runtime_minutes: runtime_minutes_of(item),
            logo_tag: logo_tag(item),
            backdrop_tag: item.backdrop_image_tags.first().cloned(),
            trailer_urls: trailer_urls(item),
        }
    }

    /// A poster tile (movie / series) — portrait, with a year subtitle.
    pub(crate) fn poster(item: &BaseItemDto) -> Self {
        Self {
            item_id: id_of(item),
            title: item.name.clone().unwrap_or_default(),
            subtitle: year_str(item),
            image_tag: primary_tag(item),
            blur: item.primary_blur_hash().map(str::to_owned),
            shape: Shape::Poster,
            progress: progress_of(item),
            overview: item.overview.clone().unwrap_or_default(),
            year: item.production_year,
            genres: item.genres.clone(),
            official_rating: item.official_rating.clone().unwrap_or_default(),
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
            image_tag: primary_tag(item),
            blur: item.primary_blur_hash().map(str::to_owned),
            shape: Shape::Poster,
            progress: 0.0,
            overview: String::new(),
            year: None,
            genres: Vec::new(),
            official_rating: String::new(),
            runtime_minutes: None,
            logo_tag: None,
            backdrop_tag: None,
            trailer_urls: Vec::new(),
        }
    }
}

/// Every `RemoteTrailers` URL (see `MediaCard::trailer_urls`'s doc).
fn trailer_urls(item: &BaseItemDto) -> Vec<String> {
    item.remote_trailers
        .iter()
        .filter_map(|t| t.url.clone())
        .collect()
}

/// The single large featured item at the top of the home screen.
#[derive(Debug, Clone)]
pub(crate) struct Hero {
    pub(crate) item_id: String,
    pub(crate) title: String,
    pub(crate) subtitle: String,
    /// Landscape backdrop tag, if the item has one (preferred for the hero).
    pub(crate) backdrop_tag: Option<String>,
    /// Fallback `Primary` tag when there's no backdrop.
    pub(crate) primary_tag: Option<String>,
    pub(crate) progress: f32,
    /// Whether to label the action "Resume" (vs "Play").
    pub(crate) resume: bool,
}

impl Hero {
    fn from_item(item: &BaseItemDto, resume: bool) -> Self {
        let (title, subtitle) = title_and_subtitle(item);
        Self {
            item_id: id_of(item),
            title,
            subtitle,
            backdrop_tag: item.backdrop_image_tags.first().cloned(),
            primary_tag: primary_tag(item),
            progress: progress_of(item),
            resume,
        }
    }
}

/// The assembled home screen: a hero plus the four content rows.
#[derive(Debug, Clone, Default)]
pub(crate) struct HomeData {
    pub(crate) hero: Option<Hero>,
    pub(crate) resume: Vec<MediaCard>,
    pub(crate) next_up: Vec<MediaCard>,
    pub(crate) latest: Vec<MediaCard>,
    pub(crate) libraries: Vec<MediaCard>,
    /// The same libraries, as the shell's menu lists them (features/0012).
    pub(crate) views: Vec<crate::shell::nav::Library>,
}

impl HomeData {
    /// Project the raw browse results into the view-model. The hero is the first
    /// resume item if any (so the user lands on "pick up where you left off"),
    /// else the newest addition.
    pub(crate) fn build(
        resume: &[BaseItemDto],
        next_up: &[BaseItemDto],
        latest: &[BaseItemDto],
        libraries: &[BaseItemDto],
    ) -> Self {
        let hero = if let Some(item) = resume.first() {
            Some(Hero::from_item(item, true))
        } else {
            latest.first().map(|item| Hero::from_item(item, false))
        };
        Self {
            hero,
            resume: resume.iter().map(MediaCard::continue_watching).collect(),
            next_up: next_up.iter().map(MediaCard::continue_watching).collect(),
            latest: latest.iter().map(MediaCard::poster).collect(),
            libraries: libraries.iter().map(MediaCard::library).collect(),
            views: crate::shell::nav::Library::from_views(libraries),
        }
    }

    /// True when there's nothing to show (a fresh account, or every row failed).
    pub(crate) fn is_empty(&self) -> bool {
        self.hero.is_none()
            && self.resume.is_empty()
            && self.next_up.is_empty()
            && self.latest.is_empty()
            && self.libraries.is_empty()
    }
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

/// Title/subtitle for an item: series + `S2 · E1` for episodes, else name + year.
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
    match (item.parent_index_number, item.index_number) {
        (Some(season), Some(episode)) => format!("S{season} · E{episode}"),
        (None, Some(episode)) => format!("Episode {episode}"),
        _ => item.name.clone().unwrap_or_default(),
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
    let ticks = item.run_time_ticks?;
    let minutes = ticks / 10_000_000 / 60;
    u32::try_from(minutes).ok()
}

fn logo_tag(item: &BaseItemDto) -> Option<String> {
    item.image_tags.as_ref().and_then(|tags| tags.logo.clone())
}
