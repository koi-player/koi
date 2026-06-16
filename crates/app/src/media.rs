//! View-model for the home screen — a UI-facing projection of `api::BaseItemDto`
//! so the rendering code never touches the wire DTOs directly (docs/02 §2.5).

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
    /// Preferred art aspect.
    pub(crate) shape: Shape,
    /// Played fraction `0.0..=1.0` (0 ⇒ no progress bar).
    pub(crate) progress: f32,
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
            shape: Shape::Wide,
            progress: progress_of(item),
        }
    }

    /// A poster tile (movie / series) — portrait, with a year subtitle.
    pub(crate) fn poster(item: &BaseItemDto) -> Self {
        Self {
            item_id: id_of(item),
            title: item.name.clone().unwrap_or_default(),
            subtitle: year_str(item),
            image_tag: primary_tag(item),
            shape: Shape::Poster,
            progress: progress_of(item),
        }
    }

    /// A library tile (a user view) — portrait, no subtitle/progress.
    pub(crate) fn library(item: &BaseItemDto) -> Self {
        Self {
            item_id: id_of(item),
            title: item.name.clone().unwrap_or_default(),
            subtitle: String::new(),
            image_tag: primary_tag(item),
            shape: Shape::Poster,
            progress: 0.0,
        }
    }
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
    item.production_year
        .map(|year| year.to_string())
        .unwrap_or_default()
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
