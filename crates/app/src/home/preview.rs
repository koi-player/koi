//! Made-up home data for the dev preview (`KOI_DEV_PREVIEW_SHELL`, a
//! scenario's preview data): every part of Home filled, with generated
//! pictures put straight into the image store, so the screen can be worked
//! on without a server. Debug builds only.

use api::ImageType;
use eframe::egui;

use super::{art_key, poster_key};
use crate::dev_art;
use crate::images::ImageStore;
use crate::media::{Art, HomeData, MediaCard, Shape, Shelf};
use crate::ui::tokens::home as tokens;

/// `BlurHash`'s own sample hashes: what a server's placeholders look like.
const BLURS: [&str; 4] = [
    "LEHV6nWB2yk8pyo0adR*.7kCMdnj",
    "LGF5]+Yk^6#M@-5c,1J5@[or[Q6.",
    "L6PZfSi_.AyE_3t7t7R**0o#DgR4",
    "LKO2:N%2Tw=w]~RBVZRi};RPxuwH",
];

const OVERVIEW: &str = "A made-up item for working on Home without a server. Its \
                        picture is generated; its words are these.";

/// The preview's home data, its pictures put into `images`.
pub(crate) fn data(ctx: &egui::Context, images: &ImageStore) -> HomeData {
    let views = crate::shell::preview_libraries();
    let mut hue = 0.0_f32;
    let mut next_hue = || {
        hue = (hue + 47.0) % 360.0;
        hue
    };

    let featured: Vec<MediaCard> = ["Glasswing", "Night City", "Drift", "Low Tide"]
        .iter()
        .enumerate()
        .map(|(n, title)| {
            let mut card = card(&format!("dev-hero-{n}"), title, "2026", n);
            let art = wide(n, ImageType::Backdrop);
            let image = dev_art::gradient_poster(96, 54, next_hue());
            images.insert_ready(
                ctx,
                art_key(&card.item_id, &art, tokens::BACKDROP_PX),
                image,
            );
            card.wide = Some(art);
            card.runtime_minutes = Some(112);
            card
        })
        .collect();

    let continue_watching: Vec<MediaCard> = [
        ("Woe's Hollow", "Severance · S2E4 · 23 min left", 0.6),
        ("Dune: Part Two", "1h 52m left", 0.3),
        ("A Dream of a Dream", "Next up · Shōgun · S1E7", 0.0),
        ("Tomorrow", "Next up · The Bear · S3E1", 0.0),
    ]
    .iter()
    .enumerate()
    .map(|(n, (title, subtitle, progress))| {
        let mut card = card(&format!("dev-continue-{n}"), title, subtitle, n);
        let art = wide(n + 1, ImageType::Primary);
        let image = dev_art::gradient_poster(64, 36, next_hue());
        images.insert_ready(ctx, art_key(&card.item_id, &art, tokens::WIDE_PX), image);
        card.wide = Some(art);
        card.shape = Shape::Wide;
        card.progress = *progress;
        card
    })
    .collect();

    let shelves: Vec<Shelf> = views
        .iter()
        .filter(|library| crate::media::has_shelf(library.kind))
        .map(|library| Shelf {
            library: library.clone(),
            items: (0..10)
                .map(|n| {
                    let card = card(
                        &format!("dev-{}-{n}", library.id),
                        &format!("{} {}", library.name, n + 1),
                        "2026",
                        n,
                    );
                    let image = dev_art::gradient_poster(24, 36, next_hue());
                    images.insert_ready(ctx, poster_key(&card.art_id), image);
                    card
                })
                .collect(),
        })
        .collect();
    let latest = shelves
        .iter()
        .flat_map(|shelf| shelf.items.clone())
        .collect();

    HomeData {
        featured,
        continue_watching,
        shelves,
        latest,
        libraries: Vec::new(),
        views,
    }
}

/// A sample picture of `kind`, with sample hash `n`.
fn wide(n: usize, kind: ImageType) -> Art {
    Art {
        kind,
        tag: "preview".to_owned(),
        blur: BLURS.get(n % BLURS.len()).map(|hash| (*hash).to_owned()),
    }
}

/// A made-up item.
fn card(id: &str, title: &str, subtitle: &str, n: usize) -> MediaCard {
    MediaCard {
        item_id: id.to_owned(),
        title: title.to_owned(),
        subtitle: subtitle.to_owned(),
        art_id: id.to_owned(),
        image_tag: Some("preview".to_owned()),
        blur: BLURS.get(n % BLURS.len()).map(|hash| (*hash).to_owned()),
        wide: None,
        series_id: None,
        shape: Shape::Poster,
        progress: 0.0,
        played: n % 4 == 1,
        overview: OVERVIEW.to_owned(),
        year: Some(2026),
        genres: vec!["Drama".to_owned(), "Science Fiction".to_owned()],
        official_rating: "PG-13".to_owned(),
        community_rating: Some(7.8),
        critic_rating: Some(if n.is_multiple_of(3) { 42.0 } else { 92.0 }),
        runtime_minutes: Some(48),
        logo_tag: None,
        backdrop_tag: Some("preview".to_owned()),
        trailer_urls: Vec::new(),
    }
}

/// A made-up full item for `id` — tracks, cast, scenes, a resume point for
/// a Continue watching card — so the detail card can be worked on without
/// a server.
pub(crate) fn item(id: &str) -> Option<api::BaseItemDto> {
    let resume: i64 = if id.contains("continue") || id == "dev-hero-2" {
        31_000_000_000
    } else {
        0
    };
    let people: Vec<serde_json::Value> = [
        ("Ada Brightwell", "Captain Mara Vell"),
        ("Tomas Okafor", "Juno"),
        ("Lena Sørensen", "Dr. Ilse Varga"),
        ("Rui Matsuda", "The Pilot"),
        ("Nadia Ferreira", "Ines"),
        ("Will Hartley", "Officer Crane"),
        ("Priya Raman", "Archivist"),
        ("Jon Kesler", "Young Mara"),
    ]
    .iter()
    .enumerate()
    .map(|(n, (name, role))| {
        serde_json::json!({ "Name": name, "Id": format!("dev-person-{n}"), "Role": role, "Type": "Actor" })
    })
    .chain([
        serde_json::json!({ "Name": "Sofia Lindqvist", "Id": "dev-director", "Type": "Director" }),
        serde_json::json!({ "Name": "Marco Bellini", "Id": "dev-writer-1", "Type": "Writer" }),
        serde_json::json!({ "Name": "Sofia Lindqvist", "Id": "dev-writer-2", "Type": "Writer" }),
    ])
    .collect();
    let chapters: Vec<serde_json::Value> = [
        "Opening", "The Signal", "Departure", "Drift", "Low Tide", "The Archive", "Return", "Credits",
    ]
    .iter()
    .enumerate()
    .map(|(n, name)| {
        serde_json::json!({ "Name": name, "StartPositionTicks": i64::try_from(n).unwrap_or(0) * 9_000_000_000 })
    })
    .collect();
    if is_show(id) {
        return serde_json::from_value(serde_json::json!({
            "Id": id,
            "Type": "Series",
            "ChildCount": 3,
            "Status": "Continuing",
            "Taglines": ["Every tide brings something back."],
            "Studios": [{ "Name": "Northlight Television" }],
            "People": people,
        }))
        .ok();
    }
    let episode = episode_of(id);
    let mut streams = vec![
        serde_json::json!({ "Type": "Video", "Index": 0, "Width": 3840, "Height": 1608, "VideoRangeType": "DOVIWithHDR10" }),
        serde_json::json!({ "Type": "Audio", "Index": 1, "Language": "eng", "Channels": 8, "Profile": "Dolby TrueHD + Dolby Atmos", "DisplayTitle": "English - Dolby TrueHD 7.1 Atmos - Default" }),
        serde_json::json!({ "Type": "Audio", "Index": 2, "Language": "jpn", "Channels": 6, "DisplayTitle": "Japanese - DTS 5.1" }),
        serde_json::json!({ "Type": "Audio", "Index": 3, "Language": "eng", "Channels": 2, "Title": "Commentary", "DisplayTitle": "English - Commentary - AAC Stereo" }),
        serde_json::json!({ "Type": "Subtitle", "Index": 4, "Language": "eng", "Codec": "pgssub", "DisplayTitle": "English - PGS" }),
        serde_json::json!({ "Type": "Subtitle", "Index": 5, "Language": "dut", "Codec": "subrip", "IsExternal": true, "DisplayTitle": "Dutch - SRT - External" }),
    ];
    // The third slide has as many tracks as a big catalogue release (The
    // Sound of Music has dozens): the drop-downs must stay on screen.
    if id == "dev-hero-2" {
        let languages = [
            "eng", "dut", "ger", "fre", "spa", "ita", "jpn", "kor", "chi", "por", "rus",
        ];
        let mut index = 6;
        for (n, lang) in languages.iter().cycle().take(11).enumerate() {
            streams.push(serde_json::json!({ "Type": "Audio", "Index": index, "Language": lang, "Channels": 6, "Title": format!("Dubbed version {n} for theatrical release"), "DisplayTitle": format!("{lang} - Dubbed version {n} for theatrical release - Dolby Digital 5.1") }));
            index += 1;
        }
        for (n, lang) in languages.iter().cycle().take(30).enumerate() {
            streams.push(serde_json::json!({ "Type": "Subtitle", "Index": index, "Language": lang, "Codec": "subrip", "Title": format!("SDH for the deaf and hard of hearing {n}"), "DisplayTitle": format!("{lang} - SDH for the deaf and hard of hearing {n} - SRT") }));
            index += 1;
        }
    }
    // An episode of a made-up series (its card's rows play these): one of
    // its series, 44 minutes long, where the series says it was left off.
    if let Some(episode) = episode {
        return episode_item(id, episode, &chapters, &streams);
    }
    serde_json::from_value(serde_json::json!({
        "Id": id,
        "Type": "Movie",
        // 1h 52m, as its card says.
        "RunTimeTicks": 67_200_000_000_i64,
        "Taglines": ["Some signals are meant to be lost."],
        "Studios": [{ "Name": "Northlight Pictures" }],
        "UserData": { "PlaybackPositionTicks": resume },
        "People": people,
        "Chapters": chapters,
        "MediaSources": [{
            "Id": id,
            "DefaultAudioStreamIndex": 1,
            "DefaultSubtitleStreamIndex": -1,
            "MediaStreams": streams
        }]
    }))
    .ok()
}

/// A made-up episode: of its series, 44 minutes long, where the series says
/// it was left off.
fn episode_item(
    id: &str,
    (series, season, number): (&str, i32, i32),
    chapters: &[serde_json::Value],
    streams: &[serde_json::Value],
) -> Option<api::BaseItemDto> {
    let found = self::series(series)?;
    let ep = found.episodes.iter().find(|e| e.id == id)?;
    #[allow(clippy::cast_possible_truncation, reason = "made-up seconds")]
    let resume = ep.resume.map_or(0, |s| (s * 10_000_000.0) as i64);
    serde_json::from_value(serde_json::json!({
        "Id": id,
        "Type": "Episode",
        "Name": ep.name,
        "SeriesId": series,
        "SeriesName": "Tidewater",
        "SeasonId": ep.season_id,
        "ParentIndexNumber": season,
        "IndexNumber": number,
        "RunTimeTicks": 26_400_000_000_i64,
        "UserData": { "PlaybackPositionTicks": resume },
        "Chapters": chapters,
        "MediaSources": [{
            "Id": id,
            "DefaultAudioStreamIndex": 1,
            "DefaultSubtitleStreamIndex": -1,
            "MediaStreams": streams
        }]
    }))
    .ok()
}

/// A made-up episode's series id, season and number, from its id
/// (`{series}-s{season}e{number}`).
fn episode_of(id: &str) -> Option<(&str, i32, i32)> {
    let (series, code) = id.rsplit_once("-s")?;
    let (season, number) = code.split_once('e')?;
    let season = season.parse().ok()?;
    let number = number.parse().ok()?;
    is_show(series).then_some((series, season, number))
}

/// What can be skipped in a made-up item: in an episode, a recap, an intro
/// after a cold open (where the started episode was left off, so the
/// button is on screen when it plays), and credits to the end.
pub(crate) fn segments(id: &str) -> Vec<crate::segments::Segment> {
    use api::SegmentKind::{Intro, Outro, Recap};
    if episode_of(id).is_none() {
        return Vec::new();
    }
    [
        (Recap, 0.0, 60.0),
        (Intro, 1040.0, 1130.0),
        (Outro, 2560.0, 2640.0),
    ]
    .into_iter()
    .map(|(kind, start, end)| crate::segments::Segment { kind, start, end })
    .collect()
}

/// Whether the preview item `id` is in one of the preview's show libraries
/// (Shows and Anime, `shell::preview_libraries`), or the second slide of
/// the hero (so a scenario can reach one without scrolling).
fn is_show(id: &str) -> bool {
    id == "dev-hero-1"
        || id.starts_with("dev-preview-library-1-")
        || id.starts_with("dev-preview-library-3-")
}

/// A made-up series' seasons and episodes: three seasons of eight, the
/// first watched, the second started.
pub(crate) fn series(id: &str) -> Option<crate::series::Series> {
    if !is_show(id) {
        return None;
    }
    let seasons: Vec<serde_json::Value> = (1..=3)
        .map(|s| serde_json::json!({ "Id": format!("{id}-s{s}"), "Name": format!("Season {s}"), "IndexNumber": s }))
        .collect();
    let names = [
        "Pilot",
        "The Long Night",
        "Undertow",
        "Signals",
        "Low Water",
        "The Lighthouse",
        "Ebb",
        "What the Sea Kept",
    ];
    let episodes: Vec<serde_json::Value> = (1..=3)
        .flat_map(|s| {
            names.iter().enumerate().map(move |(e, name)| {
                let watched = s == 1 || (s == 2 && e < 2);
                let started = s == 2 && e == 2;
                serde_json::json!({
                    "Id": format!("{id}-s{s}e{}", e + 1),
                    "SeasonId": format!("{id}-s{s}"),
                    "ParentIndexNumber": s,
                    "IndexNumber": e + 1,
                    "Name": name,
                    "Overview": "A made-up episode for working on the series card without a server. The tide goes out, something is found on the sand, and nobody agrees on what it means.",
                    "RunTimeTicks": 2_640_000_000_i64 * 10,
                    "UserData": {
                        "Played": watched,
                        "PlayedPercentage": if started { 40.0 } else { 0.0 },
                        "PlaybackPositionTicks": if started { 10_560_000_000_i64 } else { 0 },
                    },
                })
            })
        })
        .collect();
    let seasons: Vec<api::BaseItemDto> =
        serde_json::from_value(serde_json::Value::Array(seasons)).ok()?;
    let episodes: Vec<api::BaseItemDto> =
        serde_json::from_value(serde_json::Value::Array(episodes)).ok()?;
    let next = episodes.get(8 + 2);
    // Still to air, next year: two at the end of season 3, and a fourth
    // season the server knows of only from its metadata.
    let today = crate::tasks::today_utc();
    let next_year = today
        .get(..4)
        .and_then(|y| y.parse::<i32>().ok())
        .unwrap_or(2026)
        + 1;
    let upcoming: Vec<serde_json::Value> = [(3, 9, "03-06"), (3, 10, "03-13"), (4, 1, "09-18")]
        .iter()
        .map(|(s, e, date)| {
            serde_json::json!({
                "Id": format!("{id}-s{s}e{e}"),
                "SeasonId": format!("{id}-s{s}"),
                "SeasonName": format!("Season {s}"),
                "ParentIndexNumber": s,
                "IndexNumber": e,
                "Name": format!("Untitled episode {e}"),
                "PremiereDate": format!("{next_year}-{date}T00:00:00Z"),
            })
        })
        .collect();
    let upcoming: Vec<api::BaseItemDto> =
        serde_json::from_value(serde_json::Value::Array(upcoming)).ok()?;
    Some(crate::series::Series::new(
        &seasons, &episodes, &upcoming, next, &today,
    ))
}
