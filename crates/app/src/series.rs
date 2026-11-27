//! A series as its detail card shows it (features/0014): its seasons, every
//! episode in them, and which one to watch next — fetched when a series'
//! card opens (`tasks::load_series`).

use api::{BaseItemDto, ImageType};

use crate::images::ImageKey;

/// How wide an episode's still is asked for, in pixels.
pub(crate) const STILL_PX: u32 = 480;

const TICKS_PER_SECOND: f64 = 10_000_000.0;

/// A season.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Season {
    pub(crate) id: String,
    pub(crate) name: String,
    /// Its number, when the server gave one.
    number: Option<i32>,
}

/// An episode.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Episode {
    pub(crate) id: String,
    pub(crate) season_id: String,
    pub(crate) season: Option<i32>,
    pub(crate) number: Option<i32>,
    pub(crate) name: String,
    pub(crate) overview: String,
    pub(crate) minutes: Option<u32>,
    /// How far it has been watched, 0 to 1.
    pub(crate) progress: f32,
    pub(crate) played: bool,
    /// Where it was left off, in seconds.
    pub(crate) resume: Option<f64>,
    image_tag: Option<String>,
    /// When it airs or aired, `YYYY-MM-DD`.
    pub(crate) airs: Option<String>,
    /// Not aired yet: shown, but not playable.
    pub(crate) upcoming: bool,
}

impl Episode {
    fn from_item(item: &BaseItemDto) -> Option<Self> {
        let data = item.user_data.as_ref();
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss,
            reason = "an episode's minutes; its ticks fit f64 exactly"
        )]
        let minutes = item
            .run_time_ticks
            .map(|ticks| (ticks as f64 / TICKS_PER_SECOND / 60.0).round() as u32);
        #[allow(
            clippy::cast_precision_loss,
            reason = "ticks of an episode fit f64 exactly"
        )]
        let resume = data
            .and_then(|d| d.playback_position_ticks)
            .filter(|ticks| *ticks > 0)
            .map(|ticks| ticks as f64 / TICKS_PER_SECOND);
        #[allow(clippy::cast_possible_truncation, reason = "a percentage")]
        let progress = data
            .and_then(|d| d.played_percentage)
            .map_or(0.0, |p| (p / 100.0) as f32);
        Some(Self {
            id: item.id.clone()?,
            season_id: item.season_id.clone().unwrap_or_default(),
            season: item.parent_index_number,
            number: item.index_number,
            name: item.name.clone().unwrap_or_default(),
            overview: item.overview.clone().unwrap_or_default(),
            minutes,
            progress,
            played: data.is_some_and(|d| d.played),
            resume,
            image_tag: item
                .image_tags
                .as_ref()
                .and_then(|tags| tags.primary.clone()),
            airs: item
                .premiere_date
                .as_deref()
                .and_then(|d| d.get(..10))
                .map(str::to_owned),
            upcoming: false,
        })
    }

    /// "S2 E5", or "E5", or nothing.
    pub(crate) fn code(&self) -> String {
        match (self.season, self.number) {
            (Some(s), Some(e)) => format!("S{s} E{e}"),
            (None, Some(e)) => format!("E{e}"),
            _ => String::new(),
        }
    }

    /// Its still, if it has one.
    pub(crate) fn image(&self) -> Option<(ImageKey, Option<String>)> {
        self.image_tag.as_ref().map(|tag| {
            (
                ImageKey::new(&self.id, ImageType::Primary, STILL_PX),
                Some(tag.clone()),
            )
        })
    }

    /// Its still's key, whether or not it has one.
    pub(crate) fn image_key(&self) -> ImageKey {
        ImageKey::new(&self.id, ImageType::Primary, STILL_PX)
    }
}

/// A series' seasons and episodes.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Series {
    pub(crate) seasons: Vec<Season>,
    pub(crate) episodes: Vec<Episode>,
    /// The episode to watch next, by its place in `episodes`.
    pub(crate) next: Option<usize>,
}

impl Series {
    /// From the server's seasons and episodes; `missing` are the episodes
    /// it knows of without a file, of which those airing after `today`
    /// (`YYYY-MM-DD`) are added as upcoming — in their season, which is
    /// added too when it has nothing else yet.
    pub(crate) fn new(
        seasons: &[BaseItemDto],
        episodes: &[BaseItemDto],
        missing: &[BaseItemDto],
        next: Option<&BaseItemDto>,
        today: &str,
    ) -> Self {
        let mut seasons: Vec<Season> = seasons
            .iter()
            .filter_map(|s| {
                Some(Season {
                    id: s.id.clone()?,
                    name: s.name.clone().unwrap_or_default(),
                    number: s.index_number,
                })
            })
            .collect();
        let mut episodes: Vec<Episode> = episodes.iter().filter_map(Episode::from_item).collect();
        for item in missing {
            let Some(mut episode) = Episode::from_item(item) else {
                continue;
            };
            if episode.airs.as_deref().is_none_or(|airs| airs <= today) {
                continue;
            }
            episode.upcoming = true;
            if !seasons.iter().any(|s| s.id == episode.season_id) {
                let name = item.season_name.clone().unwrap_or_else(|| {
                    episode
                        .season
                        .map_or_else(|| "Upcoming".to_owned(), |n| format!("Season {n}"))
                });
                seasons.push(Season {
                    id: episode.season_id.clone(),
                    name,
                    number: episode.season,
                });
            }
            episodes.push(episode);
        }
        // In order: by season, then by number (an upcoming one in among
        // the rest of its season).
        episodes.sort_by_key(|e| (e.season.unwrap_or(i32::MAX), e.number.unwrap_or(i32::MAX)));
        // An episode without a season id goes in the season of its number.
        for episode in episodes.iter_mut().filter(|e| e.season_id.is_empty()) {
            if let Some(season) = seasons
                .iter()
                .find(|s| s.number.is_some() && s.number == episode.season)
            {
                episode.season_id.clone_from(&season.id);
            }
        }
        // An episode in a season the server didn't list gets one; a season
        // with nothing in it is not offered (the server lists seasons it
        // has no episodes for — an empty "Season 1" for a show whose files
        // carry no season).
        for episode in &episodes {
            if !seasons.iter().any(|s| s.id == episode.season_id) {
                seasons.push(Season {
                    id: episode.season_id.clone(),
                    name: episode
                        .season
                        .map_or_else(|| "Episodes".to_owned(), |n| format!("Season {n}")),
                    number: episode.season,
                });
            }
        }
        seasons.retain(|s| episodes.iter().any(|e| e.season_id == s.id));
        // By number, whichever way each season came — Specials (season 0)
        // and seasons without a number last.
        seasons.sort_by_key(|s| match s.number {
            Some(0) => i32::MAX - 1,
            Some(n) => n,
            None => i32::MAX,
        });
        let next = next
            .and_then(|n| n.id.as_deref())
            .and_then(|id| episodes.iter().position(|e| e.id == id))
            // Nothing from the server's Next Up (it leaves out a show not
            // watched for a while — "max days in Next Up"): where the
            // user's own watching left off.
            .or_else(|| left_off(&episodes))
            // Nothing watched at all: the first that can be played.
            .or_else(|| episodes.iter().position(|e| !e.upcoming));
        Self {
            seasons,
            episodes,
            next,
        }
    }

    /// The episodes of season `season` (by its place in `seasons`).
    pub(crate) fn in_season(&self, season: usize) -> impl Iterator<Item = &Episode> {
        let id = self.seasons.get(season).map(|s| s.id.clone());
        self.episodes
            .iter()
            .filter(move |e| id.as_deref().is_some_and(|id| e.season_id == id))
    }

    /// The season the next episode is in, by its place in `seasons`.
    pub(crate) fn next_season(&self) -> usize {
        self.next
            .and_then(|at| self.episodes.get(at))
            .and_then(|e| self.seasons.iter().position(|s| s.id == e.season_id))
            .unwrap_or(0)
    }

    /// The first episode still to air, if the server knows of one.
    pub(crate) fn next_airing(&self) -> Option<&Episode> {
        self.episodes
            .iter()
            .filter(|e| e.upcoming)
            .min_by(|a, b| a.airs.cmp(&b.airs))
    }

    pub(crate) fn next_episode(&self) -> Option<&Episode> {
        self.next.and_then(|at| self.episodes.get(at))
    }

    /// Season `season`'s episodes that are out, and how much of them has
    /// been watched, 0 to 1: a watched one counts whole, a started one by
    /// how far it got.
    pub(crate) fn watched(&self, season: usize) -> (usize, f32) {
        let out: Vec<&Episode> = self.in_season(season).filter(|e| !e.upcoming).collect();
        if out.is_empty() {
            return (0, 0.0);
        }
        let done: f32 = out
            .iter()
            .map(|e| {
                if e.played {
                    1.0
                } else {
                    e.progress.clamp(0.0, 1.0)
                }
            })
            .sum();
        #[allow(clippy::cast_precision_loss, reason = "a season's episodes")]
        let whole = done / out.len() as f32;
        (out.len(), whole)
    }
}

/// Where watching left off, in `episodes` (in order): the last episode
/// started or watched — itself if it was left part-way, else the first
/// unwatched one after it. `None` when nothing was watched, or everything
/// after the last one watched has been.
fn left_off(episodes: &[Episode]) -> Option<usize> {
    let last = episodes
        .iter()
        .rposition(|e| !e.upcoming && (e.played || e.resume.is_some()))?;
    if !episodes[last].played {
        return Some(last);
    }
    episodes
        .iter()
        .enumerate()
        .skip(last + 1)
        .find(|(_, e)| !e.upcoming && !e.played)
        .map(|(at, _)| at)
}

/// A date `YYYY-MM-DD` for people: "Fri 5 Dec", with the year when it is
/// not this one (`today`, also `YYYY-MM-DD`).
pub(crate) fn when(date: &str, today: &str) -> String {
    const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let mut parts = date.splitn(3, '-').map(|p| p.parse::<i64>().ok());
    let (Some(Some(y)), Some(Some(m)), Some(Some(d))) = (parts.next(), parts.next(), parts.next())
    else {
        return date.to_owned();
    };
    // Sakamoto's day of the week.
    let shift = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let year = if m < 3 { y - 1 } else { y };
    let month = usize::try_from(m - 1).unwrap_or(0).min(11);
    let weekday = (year + year / 4 - year / 100 + year / 400 + shift[month] + d).rem_euclid(7);
    let day = DAYS[usize::try_from(weekday).unwrap_or(0)];
    let this_year = today.get(..4) == date.get(..4);
    if this_year {
        format!("{day} {d} {}", MONTHS[month])
    } else {
        format!("{day} {d} {} {y}", MONTHS[month])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(value: serde_json::Value) -> Vec<BaseItemDto> {
        serde_json::from_value(value).expect("items")
    }

    #[test]
    fn the_next_episode_and_its_season_are_found_and_episodes_go_by_season() {
        let seasons = items(serde_json::json!([
            { "Id": "s1", "Name": "Season 1" },
            { "Id": "s2", "Name": "Season 2" }
        ]));
        let episodes = items(serde_json::json!([
            { "Id": "e1", "SeasonId": "s1", "ParentIndexNumber": 1, "IndexNumber": 1 },
            { "Id": "e2", "SeasonId": "s1", "ParentIndexNumber": 1, "IndexNumber": 2 },
            { "Id": "e3", "SeasonId": "s2", "ParentIndexNumber": 2, "IndexNumber": 1 }
        ]));
        let series = Series::new(&seasons, &episodes, &[], episodes.get(2), "2026-11-26");
        assert_eq!(series.next_season(), 1);
        assert_eq!(
            series.next_episode().map(Episode::code).as_deref(),
            Some("S2 E1")
        );
        assert_eq!(series.in_season(0).count(), 2);
        // Nothing next and nothing watched: the first episode.
        assert_eq!(
            Series::new(&seasons, &episodes, &[], None, "2026-11-26").next,
            Some(0)
        );
    }

    /// The server's Next Up leaves out a show not watched for a while; then
    /// it goes on from where the user's watching left off, not from S1 E1.
    /// The seasons page's figure: a watched episode counts whole, a started
    /// one by how far it got.
    #[test]
    fn a_season_is_as_watched_as_its_episodes() {
        let seasons = items(serde_json::json!([{ "Id": "s1", "Name": "Season 1" }]));
        let episode = |n: i32, data: serde_json::Value| serde_json::json!({ "Id": format!("e{n}"), "SeasonId": "s1", "ParentIndexNumber": 1, "IndexNumber": n, "UserData": data });
        let episodes = items(serde_json::json!([
            episode(1, serde_json::json!({ "Played": true })),
            episode(2, serde_json::json!({ "PlayedPercentage": 50.0 })),
            episode(3, serde_json::json!({})),
            episode(4, serde_json::json!({})),
        ]));
        let series = Series::new(&seasons, &episodes, &[], None, "2026-11-27");
        let (count, watched) = series.watched(0);
        assert_eq!(count, 4);
        assert!((watched - 1.5 / 4.0).abs() < 1e-6, "{watched}");
    }

    #[test]
    fn without_next_up_it_goes_on_from_where_watching_left_off() {
        let seasons = items(serde_json::json!([{ "Id": "s1", "Name": "Season 1" }]));
        let episode = |n: i32, data: serde_json::Value| serde_json::json!({ "Id": format!("e{n}"), "SeasonId": "s1", "ParentIndexNumber": 1, "IndexNumber": n, "UserData": data });
        // E2 left part-way: E2.
        let part_way = items(serde_json::json!([
            episode(1, serde_json::json!({ "Played": true })),
            episode(
                2,
                serde_json::json!({ "PlaybackPositionTicks": 6_000_000_000_i64 })
            ),
            episode(3, serde_json::json!({}))
        ]));
        let series = Series::new(&seasons, &part_way, &[], None, "2026-11-26");
        assert_eq!(series.next_episode().map(|e| e.id.as_str()), Some("e2"));
        // E2 watched to the end: E3.
        let finished = items(serde_json::json!([
            episode(1, serde_json::json!({ "Played": true })),
            episode(2, serde_json::json!({ "Played": true })),
            episode(3, serde_json::json!({}))
        ]));
        let series = Series::new(&seasons, &finished, &[], None, "2026-11-26");
        assert_eq!(series.next_episode().map(|e| e.id.as_str()), Some("e3"));
    }

    /// Of the episodes the server has no file for, only those still to air
    /// are added — in a season of their own when it is new — and they are
    /// never what plays next.
    #[test]
    fn unaired_episodes_are_upcoming_and_never_next() {
        let seasons = items(serde_json::json!([{ "Id": "s1", "Name": "Season 1" }]));
        let episodes = items(serde_json::json!([
            { "Id": "e1", "SeasonId": "s1", "ParentIndexNumber": 1, "IndexNumber": 1 }
        ]));
        let missing = items(serde_json::json!([
            { "Id": "old", "SeasonId": "s1", "ParentIndexNumber": 1, "IndexNumber": 2, "PremiereDate": "2020-01-01T00:00:00Z" },
            { "Id": "new", "SeasonId": "s2", "SeasonName": "Season 2", "ParentIndexNumber": 2, "IndexNumber": 1, "PremiereDate": "2026-12-04T00:00:00Z" }
        ]));
        let series = Series::new(&seasons, &episodes, &missing, None, "2026-11-26");
        let ids: Vec<&str> = series.episodes.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["e1", "new"], "the aired missing one is left out");
        assert_eq!(series.seasons.len(), 2);
        assert_eq!(series.next_episode().map(|e| e.id.as_str()), Some("e1"));
        assert_eq!(series.next_airing().map(|e| e.id.as_str()), Some("new"));
        assert_eq!(when("2026-12-04", "2026-11-26"), "Fri 4 Dec");
        assert_eq!(when("2027-01-01", "2026-11-26"), "Fri 1 Jan 2027");
    }

    /// Seen on a real server (Dr. Stone): the server lists a season with
    /// nothing in it, while the episodes carry no season id. The episodes
    /// go in the season of their number; an empty season is not offered.
    #[test]
    fn empty_seasons_are_dropped_and_seasonless_episodes_found_a_home() {
        let seasons = items(serde_json::json!([
            { "Id": "s1", "Name": "Season 1", "IndexNumber": 1 },
            { "Id": "s2", "Name": "Season 2", "IndexNumber": 2 },
            { "Id": "s9", "Name": "Season 9", "IndexNumber": 9 }
        ]));
        // Season 1's episodes name a season the server didn't list (so
        // theirs is made from them, after the listed ones — then sorted).
        let episodes = items(serde_json::json!([
            { "Id": "e1", "SeasonId": "elsewhere", "ParentIndexNumber": 1, "IndexNumber": 1 },
            { "Id": "e2", "SeasonId": "elsewhere", "ParentIndexNumber": 1, "IndexNumber": 2 },
            { "Id": "e3", "SeasonId": "s2", "ParentIndexNumber": 2, "IndexNumber": 1 }
        ]));
        let series = Series::new(&seasons, &episodes, &[], None, "2026-11-26");
        let names: Vec<&str> = series.seasons.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(
            names,
            ["Season 1", "Season 2"],
            "in order, the empty ones gone"
        );
        assert_eq!(series.in_season(0).count(), 2);
    }
}
