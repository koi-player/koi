//! An item's audio and subtitle tracks and its picture quality, as the
//! detail card shows them and lets them be chosen (features/0014).
//!
//! Read from the item's first file (`MediaSources[0]`). The choice is kept
//! per item in egui's memory for the session; the server's own pick (the
//! user's language preferences) is the starting point. At Play it becomes
//! mpv's track numbers ([`Streams::pick`]).

use api::{BaseItemDto, MediaStreamDto};
use eframe::egui;

use crate::player::PlayOptions;

/// What the card shows for subtitles turned off.
pub(crate) const OFF: &str = "Off";

/// One track to choose.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Track {
    pub(crate) label: String,
    /// Short: the language, or the label.
    pub(crate) short: String,
    /// The server's index of the stream.
    index: i32,
    /// mpv's number for it among the embedded tracks of its kind (from 1);
    /// `None` for an external file.
    embedded: Option<usize>,
    codec: String,
    /// For audio: Atmos, 7.1, 5.1, Stereo.
    pub(crate) sound: Option<String>,
}

/// An item's tracks and quality.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Streams {
    source_id: String,
    pub(crate) audio: Vec<Track>,
    /// Subtitles, without "Off" (which [`Choice::subtitle`] 0 is).
    pub(crate) subtitles: Vec<Track>,
    /// "4K", "1080p", "720p", "SD".
    pub(crate) resolution: Option<&'static str>,
    /// "Dolby Vision", "HDR10+", "HDR10", "HLG".
    pub(crate) range: Option<&'static str>,
    default: Choice,
}

/// The tracks chosen: an index into [`Streams::audio`], and into "Off"
/// followed by [`Streams::subtitles`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Choice {
    pub(crate) audio: usize,
    pub(crate) subtitle: usize,
}

impl Streams {
    /// The item's streams; `None` for something with no file (a series).
    pub(crate) fn from_item(item: &BaseItemDto) -> Option<Self> {
        let source = item.media_sources.first()?;
        let mut streams: Vec<&MediaStreamDto> = source.media_streams.iter().collect();
        streams.sort_by_key(|s| s.index.unwrap_or(i32::MAX));
        let of = |kind: &str| -> Vec<&MediaStreamDto> {
            streams
                .iter()
                .copied()
                .filter(|s| s.kind.as_deref() == Some(kind))
                .collect()
        };
        let video = of("Video").into_iter().next();
        let audio = tracks(&of("Audio"));
        let subtitles = tracks(&of("Subtitle"));
        let position = |list: &[Track], index: Option<i32>| {
            index.and_then(|index| list.iter().position(|t| t.index == index))
        };
        let default = Choice {
            audio: position(&audio, source.default_audio_stream_index).unwrap_or(0),
            subtitle: position(&subtitles, source.default_subtitle_stream_index)
                .map_or(0, |at| at + 1),
        };
        Some(Self {
            source_id: source
                .id
                .clone()
                .unwrap_or_else(|| item.id.clone().unwrap_or_default()),
            audio,
            subtitles,
            resolution: video.and_then(resolution),
            range: video.and_then(range),
            default,
        })
    }

    /// The chosen tracks of `item_id`, or the server's pick.
    pub(crate) fn chosen(&self, ctx: &egui::Context, item_id: &str) -> Choice {
        let choice = ctx
            .data(|d| d.get_temp::<Choice>(key(item_id)))
            .unwrap_or(self.default);
        Choice {
            audio: choice.audio.min(self.audio.len().saturating_sub(1)),
            subtitle: choice.subtitle.min(self.subtitles.len()),
        }
    }

    /// The quality facts, as badges: resolution, range, the chosen audio's
    /// sound.
    pub(crate) fn badges(&self, choice: Choice) -> Vec<String> {
        let mut out: Vec<String> = self
            .resolution
            .into_iter()
            .chain(self.range)
            .map(str::to_owned)
            .collect();
        out.extend(self.audio.get(choice.audio).and_then(|t| t.sound.clone()));
        out
    }

    /// The choice in mpv's terms; `subtitle_url` makes an external file's
    /// address (source id, stream index, format).
    pub(crate) fn pick(
        &self,
        choice: Choice,
        subtitle_url: impl Fn(&str, i32, &str) -> String,
    ) -> PlayOptions {
        let audio = self
            .audio
            .get(choice.audio)
            .and_then(|t| t.embedded)
            .map_or_else(|| "auto".to_owned(), |n| n.to_string());
        let embedded_subs = self
            .subtitles
            .iter()
            .filter(|t| t.embedded.is_some())
            .count();
        let (subtitle, subtitle_file) = match choice
            .subtitle
            .checked_sub(1)
            .and_then(|i| self.subtitles.get(i))
        {
            None => ("no".to_owned(), None),
            Some(track) => match track.embedded {
                Some(n) => (n.to_string(), None),
                // Loaded beside the file: mpv numbers it after the embedded ones.
                None => (
                    (embedded_subs + 1).to_string(),
                    Some(subtitle_url(
                        &self.source_id,
                        track.index,
                        format(&track.codec),
                    )),
                ),
            },
        };
        PlayOptions {
            audio,
            subtitle,
            subtitle_file,
            start: None,
        }
    }
}

/// Remembers `choice` for `item_id`, for the session.
pub(crate) fn choose(ctx: &egui::Context, item_id: &str, choice: Choice) {
    ctx.data_mut(|d| d.insert_temp(key(item_id), choice));
}

fn key(item_id: &str) -> egui::Id {
    egui::Id::unique(("tracks-chosen", item_id))
}

fn tracks(streams: &[&MediaStreamDto]) -> Vec<Track> {
    let mut embedded = 0;
    streams
        .iter()
        .map(|s| {
            let number = (!s.is_external).then(|| {
                embedded += 1;
                embedded
            });
            let label = label(s);
            // "English", "English 5.1", "English · Commentary", "English · Forced".
            let mut short = s
                .language
                .as_deref()
                .and_then(language)
                .map_or_else(|| label.clone(), str::to_owned);
            if let Some(name) = s
                .title
                .as_deref()
                .filter(|t| !t.is_empty() && t.len() <= 20)
            {
                short = format!("{short} · {name}");
            } else if s.is_forced {
                short.push_str(" · Forced");
            } else if let Some(sound) = sound(s).filter(|_| s.kind.as_deref() == Some("Audio")) {
                short = format!("{short} {sound}");
            }
            Track {
                label,
                short,
                index: s.index.unwrap_or(-1),
                embedded: number,
                codec: s.codec.clone().unwrap_or_default().to_lowercase(),
                sound: sound(s),
            }
        })
        .collect()
}

/// The server's name for a stream, without the "- Default" it adds.
fn label(s: &MediaStreamDto) -> String {
    let words = s
        .display_title
        .as_deref()
        .or(s.title.as_deref())
        .or(s.language.as_deref())
        .unwrap_or("Unknown");
    words
        .trim_end_matches(" - Default")
        .trim_end_matches(" - External")
        .to_owned()
}

/// A few common ISO 639-2 codes in words.
fn language(code: &str) -> Option<&'static str> {
    Some(match code {
        "eng" => "English",
        "dut" | "nld" => "Dutch",
        "jpn" => "Japanese",
        "ger" | "deu" => "German",
        "fre" | "fra" => "French",
        "spa" => "Spanish",
        "ita" => "Italian",
        "kor" => "Korean",
        "chi" | "zho" => "Chinese",
        "por" => "Portuguese",
        "rus" => "Russian",
        _ => return None,
    })
}

fn sound(s: &MediaStreamDto) -> Option<String> {
    let said = format!(
        "{} {}",
        s.profile.as_deref().unwrap_or(""),
        s.display_title.as_deref().unwrap_or("")
    );
    if said.contains("Atmos") {
        return Some("Atmos".to_owned());
    }
    match s.channels? {
        8.. => Some("7.1".to_owned()),
        6 | 7 => Some("5.1".to_owned()),
        2 => Some("Stereo".to_owned()),
        _ => None,
    }
}

fn resolution(video: &MediaStreamDto) -> Option<&'static str> {
    let (w, h) = (video.width?, video.height?);
    Some(if w >= 3200 || h >= 2000 {
        "4K"
    } else if w >= 1800 || h >= 1000 {
        "1080p"
    } else if w >= 1200 || h >= 700 {
        "720p"
    } else {
        "SD"
    })
}

fn range(video: &MediaStreamDto) -> Option<&'static str> {
    let kind = video.video_range_type.as_deref()?;
    Some(if kind.starts_with("DOVI") {
        "Dolby Vision"
    } else if kind == "HDR10Plus" {
        "HDR10+"
    } else if kind == "HDR10" {
        "HDR10"
    } else if kind == "HLG" {
        "HLG"
    } else {
        return None;
    })
}

/// The file format to ask the server for an external subtitle in.
fn format(codec: &str) -> &str {
    match codec {
        "subrip" | "srt" => "srt",
        "ass" | "ssa" => "ass",
        "webvtt" | "vtt" => "vtt",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(value: serde_json::Value) -> BaseItemDto {
        serde_json::from_value(value).expect("an item")
    }

    /// The case that matters: mpv's numbers are per kind and embedded-first,
    /// not the server's stream indexes — and an external subtitle is loaded
    /// beside the file and numbered after the embedded ones.
    #[test]
    fn a_choice_becomes_mpvs_track_numbers() {
        let film = item(serde_json::json!({
            "Id": "f",
            "MediaSources": [{
                "Id": "src",
                "DefaultAudioStreamIndex": 2,
                "DefaultSubtitleStreamIndex": -1,
                "MediaStreams": [
                    { "Type": "Video", "Index": 0, "Width": 3840, "Height": 1600, "VideoRangeType": "DOVIWithHDR10" },
                    { "Type": "Audio", "Index": 1, "Language": "jpn", "Channels": 2 },
                    { "Type": "Audio", "Index": 2, "Language": "eng", "Channels": 8, "Profile": "Dolby TrueHD + Dolby Atmos" },
                    { "Type": "Subtitle", "Index": 3, "Language": "eng", "Codec": "pgssub" },
                    { "Type": "Subtitle", "Index": 4, "Language": "dut", "Codec": "subrip", "IsExternal": true }
                ]
            }]
        }));
        let streams = Streams::from_item(&film).expect("streams");
        let default = streams.default;
        assert_eq!(
            default,
            Choice {
                audio: 1,
                subtitle: 0
            }
        );
        assert_eq!(streams.badges(default), ["4K", "Dolby Vision", "Atmos"]);

        let url = |source: &str, index: i32, format: &str| format!("{source}/{index}.{format}");
        let off = streams.pick(default, url);
        assert_eq!((off.audio.as_str(), off.subtitle.as_str()), ("2", "no"));
        let dutch = streams.pick(
            Choice {
                audio: 0,
                subtitle: 2,
            },
            url,
        );
        assert_eq!((dutch.audio.as_str(), dutch.subtitle.as_str()), ("1", "2"));
        assert_eq!(dutch.subtitle_file.as_deref(), Some("src/4.srt"));
    }
}
