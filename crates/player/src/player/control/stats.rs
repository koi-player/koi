//! The playback info panel's numbers: read from mpv on the events thread,
//! about once a second and only while the panel shows, then copied out by
//! the UI ([`super::Control::stats`]).

use std::time::{Duration, Instant};

use libmpv2::Mpv;

/// How often the numbers are read while the panel shows.
const EVERY: Duration = Duration::from_secs(1);
/// A dropped frame this recent marks the count as rising.
const DROPS_RECENT: Duration = Duration::from_secs(5);

/// What is playing and how well, as mpv reports it. Each is `None` where
/// mpv (this build, or this file) doesn't say: a property that can't be read
/// is unknown, never an error.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stats {
    /// The demuxer's name for the container (`file-format`):
    /// `"matroska,webm"`, `"hls"` for a transcode.
    pub container: Option<String>,
    /// The video codec's short name (`video-format`): `"hevc"`.
    pub video_codec: Option<String>,
    /// Its profile, where mpv says (`"Main 10"`).
    pub video_profile: Option<String>,
    /// The decoded picture's size.
    pub width: Option<f64>,
    pub height: Option<f64>,
    /// The picture's pixel format: the one under a hardware surface
    /// (`hw-pixelformat`, `"p010"`) or the plain one (`"yuv420p10"`).
    pub pixel_format: Option<String>,
    /// The transfer (`"pq"`, `"hlg"`, `"bt.1886"`), and the primaries
    /// (`"bt.2020"`).
    pub gamma: Option<String>,
    pub primaries: Option<String>,
    /// The file's frame rate, and how many frames a second are being drawn.
    pub file_fps: Option<f64>,
    pub drawn_fps: Option<f64>,
    /// The video's bit rate right now, in bits a second.
    pub video_bitrate: Option<f64>,
    /// The audio codec's short name (`"eac3"`) and profile.
    pub audio_codec: Option<String>,
    pub audio_profile: Option<String>,
    /// The channel layout (`"5.1(side)"`) and count.
    pub channels: Option<String>,
    pub channel_count: Option<f64>,
    /// Samples a second.
    pub sample_rate: Option<f64>,
    /// The audio's bit rate right now, in bits a second.
    pub audio_bitrate: Option<f64>,
    /// Frames the decoder dropped, and frames the output dropped (too late
    /// to draw), since the file started.
    pub decoder_drops: Option<f64>,
    pub output_drops: Option<f64>,
    /// Frames drawn later than they were due.
    pub delayed: Option<f64>,
    /// How far the audio is ahead of the picture, in seconds.
    pub avsync: Option<f64>,
    /// How fast data is coming in, in bytes a second.
    pub download: Option<f64>,
    /// A frame was dropped in the last few seconds.
    pub dropping: bool,
}

/// The events thread's side: when to read, and what it read last.
#[derive(Default)]
pub(super) struct Reader {
    /// The UI's count of frames that wanted the numbers, as last seen.
    seen_want: u64,
    last_read: Option<Instant>,
    /// Both kinds of drop together, at the last read, and when that last
    /// went up.
    drops: Option<f64>,
    dropped_at: Option<Instant>,
}

impl Reader {
    /// Whether to read now: the panel has shown since the last read
    /// (`wanted` moved on), and a second has passed.
    pub(super) fn due(&mut self, wanted: u64) -> bool {
        if wanted == self.seen_want || self.last_read.is_some_and(|at| at.elapsed() < EVERY) {
            return false;
        }
        // The panel opened again after a while: count from now.
        if self.last_read.is_none_or(|at| at.elapsed() > 3 * EVERY) {
            self.drops = None;
        }
        self.seen_want = wanted;
        self.last_read = Some(Instant::now());
        true
    }

    /// Reads them all. Call on the events thread, never the UI's: each is
    /// a call into mpv's core.
    pub(super) fn read(&mut self, mpv: &Mpv) -> Stats {
        let text = |name: &str| {
            mpv.get_property::<String>(name)
                .ok()
                .filter(|s| !s.is_empty())
        };
        // Read as a double: mpv gives an integer property that way too. As
        // an integer when a build won't.
        #[allow(clippy::cast_precision_loss, reason = "counts and rates")]
        let number = |name: &str| {
            mpv.get_property::<f64>(name)
                .ok()
                .or_else(|| mpv.get_property::<i64>(name).ok().map(|n| n as f64))
                .filter(|n| n.is_finite())
        };
        let decoder_drops = number("decoder-frame-drop-count");
        let output_drops = number("frame-drop-count");
        let drops = decoder_drops.unwrap_or(0.0) + output_drops.unwrap_or(0.0);
        // The first read only sets where counting starts: drops from before
        // the panel opened are not "rising".
        if self.drops.is_some_and(|before| drops > before) {
            self.dropped_at = Some(Instant::now());
        }
        // (Lower after a new file: counted from there.)
        self.drops = Some(drops);
        Stats {
            container: text("file-format"),
            video_codec: text("video-format").or_else(|| text("current-tracks/video/codec")),
            video_profile: text("current-tracks/video/codec-profile"),
            width: number("video-params/w"),
            height: number("video-params/h"),
            pixel_format: text("video-params/hw-pixelformat")
                .or_else(|| text("video-params/pixelformat")),
            gamma: text("video-params/gamma"),
            primaries: text("video-params/primaries"),
            file_fps: number("container-fps"),
            drawn_fps: number("estimated-vf-fps"),
            video_bitrate: number("video-bitrate"),
            audio_codec: text("audio-codec-name").or_else(|| text("current-tracks/audio/codec")),
            audio_profile: text("current-tracks/audio/codec-profile"),
            channels: text("audio-params/hr-channels").or_else(|| text("audio-params/channels")),
            channel_count: number("audio-params/channel-count"),
            sample_rate: number("audio-params/samplerate"),
            audio_bitrate: number("audio-bitrate"),
            decoder_drops,
            output_drops,
            delayed: number("vo-delayed-frame-count"),
            avsync: number("avsync"),
            download: number("cache-speed"),
            dropping: self
                .dropped_at
                .is_some_and(|at| at.elapsed() < DROPS_RECENT),
        }
    }
}
