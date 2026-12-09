//! An item's audio and subtitle tracks and its picture quality, as the
//! detail card shows them and lets them be chosen.
//!
//! Read from the item's first file (`MediaSources[0]`). The choice is kept
//! per item in egui's memory for the session; the server's own pick (the
//! user's language preferences) is the starting point. At Play it becomes
//! mpv's track numbers ([`Streams::pick`]).

mod technical;

use api::{BaseItemDto, MediaStreamDto};
use eframe::egui;

use crate::player::PlayOptions;

/// What the card shows for subtitles turned off.
pub(crate) const OFF: &str = "Off";

/// One track to choose.
#[derive(Clone, Debug, PartialEq)]
#[allow(clippy::struct_excessive_bools, reason = "the stream's own flags")]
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
    /// The ISO 639-2 code, if the file says.
    language: Option<String>,
    /// The file marks it as its default.
    flagged: bool,
    /// Commentary or audio description: never chosen for you.
    extra: bool,
    /// Subtitles for the foreign parts only.
    forced: bool,
    /// Subtitles for the deaf and hard of hearing ([`is_sdh`]).
    sdh: bool,
    /// The stream's codec, layout, rate and bit rate in words (playback
    /// info); empty for subtitles.
    pub(crate) technical: String,
}

impl Track {
    /// How full the sound is: Atmos, 7.1, 5.1, stereo, unknown.
    fn richness(&self) -> u8 {
        match self.sound.as_deref() {
            Some("Atmos") => 4,
            Some("7.1") => 3,
            Some("5.1") => 2,
            Some("Stereo") => 1,
            _ => 0,
        }
    }

    /// The same language as `other`, or one of them does not say.
    fn speaks_like(&self, other: &Self) -> bool {
        let known = |t: &Self| t.language.clone().filter(|l| l != "und");
        match (known(self), known(other)) {
            (Some(a), Some(b)) => a == b,
            _ => true,
        }
    }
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
    /// The container, video and picture in words (playback info).
    pub(crate) file: Vec<(&'static str, String)>,
    /// The picture's size, and the whole file's bit rate, if the server
    /// said: what quality options can be offered (`quality.rs`).
    size: Option<(i32, i32)>,
    bitrate: Option<i64>,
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
            audio: best_audio(&audio, position(&audio, source.default_audio_stream_index)),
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
            file: technical::file_lines(source, video),
            size: video.and_then(|v| v.width.zip(v.height)),
            bitrate: source.bitrate,
            default,
        })
    }

    /// What of this file quality choices are made from, if its picture's
    /// size is known.
    pub(crate) fn quality_source(&self) -> Option<crate::quality::Source> {
        let (width, height) = self.size?;
        Some(crate::quality::Source {
            resolution: crate::quality::Resolution::of_source(width, height),
            bitrate: self.bitrate,
        })
    }

    /// The server's number of the subtitle stream `choice` picks, if it is
    /// one that is images (it can only be burned into a transcoded picture).
    pub(crate) fn burn_in(&self, choice: Choice) -> Option<i32> {
        let track = choice
            .subtitle
            .checked_sub(1)
            .and_then(|at| self.subtitles.get(at))?;
        matches!(
            track.codec.as_str(),
            "pgssub" | "pgs" | "dvdsub" | "dvbsub" | "xsub"
        )
        .then_some(track.index)
    }

    /// `choice` in mpv's terms for a transcoded stream: the server sends one
    /// audio track, with no subtitles in it, so the subtitles of a text
    /// kind are loaded as files, embedded or not (the server extracts them),
    /// and images are burned in by the server.
    pub(crate) fn pick_transcoded(
        &self,
        choice: Choice,
        subtitle_url: impl Fn(&str, i32, &str) -> String,
    ) -> PlayOptions {
        let track = choice
            .subtitle
            .checked_sub(1)
            .and_then(|at| self.subtitles.get(at))
            .filter(|_| self.burn_in(choice).is_none());
        let (subtitle, subtitle_file) = match track {
            Some(track) => (
                // After the (no) embedded ones.
                "1".to_owned(),
                Some(subtitle_url(
                    &self.source_id,
                    track.index,
                    format(&track.codec),
                )),
            ),
            None => ("no".to_owned(), None),
        };
        PlayOptions {
            audio: "auto".to_owned(),
            subtitle,
            subtitle_file,
            start: None,
        }
    }

    /// The id of the file, for the server's calls.
    pub(crate) fn source_id(&self) -> &str {
        &self.source_id
    }

    /// The place in the audio tracks of the stream the server numbers
    /// `index` (what a remote control says).
    pub(crate) fn audio_place(&self, index: i32) -> Option<usize> {
        self.audio.iter().position(|t| t.index == index)
    }

    /// The place in "Off, then the subtitles" of the stream numbered `index`
    /// by the server; a negative one is "Off".
    pub(crate) fn subtitle_place(&self, index: i32) -> Option<usize> {
        if index < 0 {
            return Some(0);
        }
        self.subtitles
            .iter()
            .position(|t| t.index == index)
            .map(|at| at + 1)
    }

    /// The server's numbers of the audio and subtitle streams `choice`
    /// picks, for what the server is told is playing.
    pub(crate) fn server_indices(&self, choice: Choice) -> (Option<i32>, Option<i32>) {
        let audio = self.audio.get(choice.audio).map(|t| t.index);
        let subtitle = choice
            .subtitle
            .checked_sub(1)
            .and_then(|at| self.subtitles.get(at))
            .map(|t| t.index);
        (audio, subtitle)
    }

    /// The chosen tracks of `item_id`; or the server's pick, with the
    /// audio language and the subtitles Settings asks for.
    pub(crate) fn chosen(&self, ctx: &egui::Context, item_id: &str) -> Choice {
        let choice = ctx
            .data(|d| d.get_temp::<Choice>(key(item_id)))
            .unwrap_or_else(|| {
                let choice = self.preferred(preference(ctx));
                Choice {
                    audio: self.in_language(audio_language(ctx), choice.audio),
                    ..choice
                }
            });
        Choice {
            audio: choice.audio.min(self.audio.len().saturating_sub(1)),
            subtitle: choice.subtitle.min(self.subtitles.len()),
        }
    }

    /// The choice in these tracks most like `chosen` in `from` — the next
    /// episode, after one where English 5.1 and Dutch subtitles were picked:
    /// the audio in the same language with the same sound (else the
    /// fullest in that language, else this file's own default), and
    /// subtitles in the same language, forced or not as before — or off,
    /// if they were.
    pub(crate) fn like(&self, from: &Self, chosen: Choice) -> Choice {
        let audio = from
            .audio
            .get(chosen.audio)
            .map_or(self.default.audio, |was| {
                let same_language: Vec<usize> = self
                    .audio
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| !t.extra && t.language.is_some() && t.language == was.language)
                    .map(|(at, _)| at)
                    .collect();
                same_language
                    .iter()
                    .copied()
                    .find(|at| self.audio[*at].sound == was.sound)
                    .or_else(|| {
                        same_language
                            .iter()
                            .copied()
                            .max_by_key(|at| self.audio[*at].richness())
                    })
                    .unwrap_or(self.default.audio)
            });
        let subtitle = match chosen
            .subtitle
            .checked_sub(1)
            .and_then(|i| from.subtitles.get(i))
        {
            None => 0,
            Some(was) => self
                .subtitles
                .iter()
                .position(|t| t.language == was.language && t.forced == was.forced)
                .or_else(|| {
                    self.subtitles
                        .iter()
                        .position(|t| t.language == was.language)
                })
                .map_or(self.default.subtitle, |at| at + 1),
        };
        Choice { audio, subtitle }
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

/// What Settings → Subtitles says, for an item nothing was chosen for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Preference {
    /// The server's pick.
    #[default]
    Server,
    /// The first full (not forced) subtitles in this language of
    /// `config::LANGUAGES` — with `sdh`, ones for the deaf and hard of
    /// hearing before the others; the server's pick when there are none.
    Language {
        language: usize,
        sdh: bool,
    },
    Off,
}

impl Streams {
    /// The server's pick, changed as `preference` says.
    fn preferred(&self, preference: Preference) -> Choice {
        let subtitle = match preference {
            Preference::Server => self.default.subtitle,
            Preference::Off => 0,
            Preference::Language { language, sdh } => {
                let codes = crate::config::LANGUAGES
                    .get(language)
                    .map_or(&[][..], |(_, codes)| codes);
                let in_language = |track: &&Track| {
                    !track.forced
                        && track
                            .language
                            .as_deref()
                            .is_some_and(|code| codes.contains(&code.to_ascii_lowercase().as_str()))
                };
                let first = |want_sdh: Option<bool>| {
                    self.subtitles.iter().position(|track| {
                        in_language(&track) && want_sdh.is_none_or(|want| track.sdh == want)
                    })
                };
                // SDH first when asked for; otherwise plain ones first,
                // as the descriptions of sounds are in the way of those who
                // can hear them.
                first(Some(sdh))
                    .or_else(|| first(None))
                    .map_or(self.default.subtitle, |at| at + 1)
            }
        };
        Choice {
            subtitle,
            ..self.default
        }
    }
}

impl Streams {
    /// The audio track in `language` (a place in `config::LANGUAGES`): the
    /// server's pick if it is in it, else the fullest sound in it — never
    /// commentary or audio description. `pick` when there is none, or no
    /// language was chosen.
    fn in_language(&self, language: Option<usize>, pick: usize) -> usize {
        let Some((_, codes)) = language.and_then(|at| crate::config::LANGUAGES.get(at)) else {
            return pick;
        };
        let speaks = |track: &Track| {
            !track.extra
                && track
                    .language
                    .as_deref()
                    .is_some_and(|code| codes.contains(&code.to_ascii_lowercase().as_str()))
        };
        if self.audio.get(pick).is_some_and(speaks) {
            return pick;
        }
        self.audio
            .iter()
            .enumerate()
            .filter(|(_, track)| speaks(track))
            // The first of the fullest: `max_by_key` keeps the last.
            .rev()
            .max_by_key(|(_, track)| track.richness())
            .map_or(pick, |(at, _)| at)
    }
}

/// Keeps Settings → Audio's language (a place in `config::LANGUAGES`, or
/// `None` for the server's pick) where [`Streams::chosen`] reads it.
pub(crate) fn set_audio_language(ctx: &egui::Context, language: Option<usize>) {
    ctx.data_mut(|d| d.insert_temp(audio_language_key(), language));
}

fn audio_language(ctx: &egui::Context) -> Option<usize> {
    ctx.data(|d| d.get_temp::<Option<usize>>(audio_language_key()))
        .flatten()
}

fn audio_language_key() -> egui::Id {
    egui::Id::unique("tracks-audio-language")
}

/// Keeps Settings' subtitle preference where [`Streams::chosen`] reads it.
pub(crate) fn set_preference(ctx: &egui::Context, preference: Preference) {
    ctx.data_mut(|d| d.insert_temp(preference_key(), preference));
}

fn preference(ctx: &egui::Context) -> Preference {
    ctx.data(|d| d.get_temp::<Preference>(preference_key()))
        .unwrap_or_default()
}

fn preference_key() -> egui::Id {
    egui::Id::unique("tracks-subtitle-preference")
}

fn key(item_id: &str) -> egui::Id {
    egui::Id::unique(("tracks-chosen", item_id))
}

/// Whether tracks were chosen for `item_id` itself (this session).
pub(crate) fn has_choice(ctx: &egui::Context, item_id: &str) -> bool {
    ctx.data(|d| d.get_temp::<Choice>(key(item_id)).is_some())
}

fn series_key(series_id: &str) -> egui::Id {
    egui::Id::unique(("tracks-for-series", series_id))
}

/// Remembers `choice` among an episode's `streams` as how series
/// `series_id` is watched (this session): its other episodes start on the
/// like of it ([`Streams::like`]) — Japanese audio and English subtitles
/// chosen once, for every episode.
pub(crate) fn choose_for_series(
    ctx: &egui::Context,
    series_id: &str,
    streams: &Streams,
    choice: Choice,
) {
    ctx.data_mut(|d| d.insert_temp(series_key(series_id), (streams.clone(), choice)));
}

/// The tracks for an episode of series `series_id` that nothing was chosen
/// for itself: the like of those chosen for the series, if any were.
pub(crate) fn for_series(
    ctx: &egui::Context,
    series_id: &str,
    streams: &Streams,
) -> Option<Choice> {
    let (from, chosen) = ctx.data(|d| d.get_temp::<(Streams, Choice)>(series_key(series_id)))?;
    Some(streams.like(&from, chosen))
}

/// The audio to start with: the server's pick (the user's language
/// preference), or the file's default, upgraded to the fullest sound in the
/// same language — a film with an English 5.1 track first and an English
/// Atmos track after it starts on Atmos. Commentary and audio description are
/// never picked over a real track.
fn best_audio(audio: &[Track], server: Option<usize>) -> usize {
    let start = server
        .or_else(|| audio.iter().position(|t| t.flagged))
        .unwrap_or(0);
    let Some(base) = audio.get(start) else {
        return 0;
    };
    audio
        .iter()
        .enumerate()
        .filter(|(at, t)| *at == start || (!t.extra && t.speaks_like(base)))
        .max_by_key(|(at, t)| {
            (
                !t.extra || base.extra,
                t.richness(),
                t.flagged,
                *at == start,
            )
        })
        .map_or(start, |(at, _)| at)
}

/// A commentary or audio-description track, by its name.
fn is_extra(s: &MediaStreamDto) -> bool {
    [s.title.as_deref(), s.display_title.as_deref()]
        .into_iter()
        .flatten()
        .map(str::to_lowercase)
        .any(|name| {
            ["comment", "descript", "narrat"]
                .iter()
                .any(|word| name.contains(word))
        })
}

/// Subtitles for the deaf and hard of hearing: marked so by the server
/// (10.9 and later), or named so in the file ("SDH", "Hearing impaired",
/// "CC"), which is all an older server passes on.
fn is_sdh(s: &MediaStreamDto) -> bool {
    s.is_hearing_impaired
        || [s.title.as_deref(), s.display_title.as_deref()]
            .into_iter()
            .flatten()
            .any(|name| {
                let lower = name.to_lowercase();
                lower.contains("hearing")
                    || lower
                        .split(|c: char| !c.is_alphanumeric())
                        .any(|word| matches!(word, "sdh" | "cc"))
            })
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
                language: s.language.clone(),
                flagged: s.is_default,
                extra: is_extra(s),
                forced: s.is_forced,
                sdh: is_sdh(s),
                technical: if s.kind.as_deref() == Some("Audio") {
                    technical::audio_line(s)
                } else {
                    String::new()
                },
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
    crate::languages::name(code)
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

    /// Japanese audio and Dutch subtitles picked in one episode: the next
    /// starts on them too, though its tracks are in another order.
    #[test]
    fn the_next_episode_gets_the_like_of_the_tracks_chosen() {
        let episode = |streams: serde_json::Value| {
            Streams::from_item(&item(serde_json::json!({
                "Id": "e",
                "MediaSources": [{ "Id": "e", "DefaultAudioStreamIndex": 1, "MediaStreams": streams }]
            })))
            .expect("streams")
        };
        let first = episode(serde_json::json!([
            { "Type": "Audio", "Index": 1, "Language": "eng", "Channels": 6 },
            { "Type": "Audio", "Index": 2, "Language": "jpn", "Channels": 2 },
            { "Type": "Subtitle", "Index": 3, "Language": "eng" },
            { "Type": "Subtitle", "Index": 4, "Language": "dut" }
        ]));
        let next = episode(serde_json::json!([
            { "Type": "Audio", "Index": 1, "Language": "jpn", "Channels": 2 },
            { "Type": "Audio", "Index": 2, "Language": "eng", "Channels": 6 },
            { "Type": "Subtitle", "Index": 3, "Language": "dut" },
            { "Type": "Subtitle", "Index": 4, "Language": "eng" }
        ]));
        let chosen = Choice {
            audio: 1,
            subtitle: 2,
        };
        assert_eq!(
            next.like(&first, chosen),
            Choice {
                audio: 0,
                subtitle: 1
            }
        );
        let off = Choice {
            audio: 0,
            subtitle: 0,
        };
        assert_eq!(next.like(&first, off).subtitle, 0, "off stays off");

        // Chosen once for the series (on its card): any episode of it
        // without a choice of its own gets the like of it; another series
        // doesn't.
        let ctx = egui::Context::default();
        choose_for_series(&ctx, "show", &first, chosen);
        assert_eq!(
            for_series(&ctx, "show", &next),
            Some(Choice {
                audio: 0,
                subtitle: 1
            })
        );
        assert_eq!(for_series(&ctx, "other show", &next), None);
    }

    /// The Sound of Music: the server picks the first English track, a 5.1
    /// one; the Atmos track after it is what should play. Not the
    /// commentary, however many channels it has, nor another language.
    #[test]
    fn it_starts_on_the_fullest_sound_in_the_chosen_language() {
        let film = item(serde_json::json!({
            "Id": "f",
            "MediaSources": [{
                "Id": "src",
                "DefaultAudioStreamIndex": 1,
                "MediaStreams": [
                    { "Type": "Video", "Index": 0, "Width": 3840, "Height": 2160 },
                    { "Type": "Audio", "Index": 1, "Language": "eng", "Channels": 6, "IsDefault": true },
                    { "Type": "Audio", "Index": 2, "Language": "fre", "Channels": 8, "Profile": "Dolby TrueHD + Dolby Atmos" },
                    { "Type": "Audio", "Index": 3, "Language": "eng", "Channels": 8, "Profile": "Dolby TrueHD + Dolby Atmos" },
                    { "Type": "Audio", "Index": 4, "Language": "eng", "Channels": 8, "Profile": "Dolby TrueHD + Dolby Atmos", "Title": "Commentary by Julie Andrews" }
                ]
            }]
        }));
        let streams = Streams::from_item(&film).expect("streams");
        assert_eq!(streams.default.audio, 2, "English Atmos");
    }
}
