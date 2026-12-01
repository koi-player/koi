//! A file's technical facts in words, for the player's playback info:
//! container, codec, size, frame rate, colour, bit rates, sound.

use api::{MediaSourceInfo, MediaStreamDto};

/// The container, the video, and its colour, as `(name, value)` lines. A
/// line with nothing known is left out.
pub(super) fn file_lines(
    source: &MediaSourceInfo,
    video: Option<&MediaStreamDto>,
) -> Vec<(&'static str, String)> {
    let mut lines = Vec::new();
    let container = source.container.as_deref().map(container);
    let size = source.size.map(gigabytes);
    let whole = source.bitrate.map(mbps);
    push(&mut lines, "Container", [container, whole, size]);
    if let Some(video) = video {
        let dimensions = video
            .width
            .zip(video.height)
            .map(|(w, h)| format!("{w}×{h}"));
        let rate = video
            .average_frame_rate
            .or(video.real_frame_rate)
            .filter(|fps| *fps > 0.0)
            .map(|fps| format!("{} fps", trimmed(fps)));
        push(
            &mut lines,
            "Video",
            [
                video.codec.as_deref().map(codec),
                video.profile.clone(),
                dimensions,
                rate,
            ],
        );
        push(
            &mut lines,
            "Picture",
            [
                video.bit_depth.map(|bits| format!("{bits}-bit")),
                video.pixel_format.clone(),
                video.color_space.clone(),
                video.video_range_type.clone(),
                video.bit_rate.map(mbps),
            ],
        );
    }
    lines
}

/// One audio stream: codec and profile, layout, rate, depth, bit rate.
pub(super) fn audio_line(s: &MediaStreamDto) -> String {
    let layout = s
        .channel_layout
        .clone()
        .or_else(|| s.channels.map(|n| format!("{n} ch")));
    join([
        s.codec.as_deref().map(codec),
        s.profile.clone(),
        layout,
        s.sample_rate
            .map(|hz| format!("{} kHz", trimmed_f64(f64::from(hz) / 1000.0))),
        s.bit_depth.map(|bits| format!("{bits}-bit")),
        s.bit_rate.map(mbps),
    ])
}

fn push(
    lines: &mut Vec<(&'static str, String)>,
    name: &'static str,
    parts: impl IntoIterator<Item = Option<String>>,
) {
    let value = join(parts);
    if !value.is_empty() {
        lines.push((name, value));
    }
}

/// The parts that are there, with dots between.
fn join(parts: impl IntoIterator<Item = Option<String>>) -> String {
    parts
        .into_iter()
        .flatten()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// A codec as it is usually written.
fn codec(name: &str) -> String {
    match name.to_lowercase().as_str() {
        "hevc" | "h265" => "HEVC".to_owned(),
        "h264" | "avc" => "H.264".to_owned(),
        "av1" => "AV1".to_owned(),
        "vp9" => "VP9".to_owned(),
        "mpeg2video" => "MPEG-2".to_owned(),
        "eac3" => "E-AC-3".to_owned(),
        "ac3" => "AC-3".to_owned(),
        "dts" => "DTS".to_owned(),
        "truehd" => "TrueHD".to_owned(),
        "aac" => "AAC".to_owned(),
        "flac" => "FLAC".to_owned(),
        "opus" => "Opus".to_owned(),
        "mp3" => "MP3".to_owned(),
        other => other.to_uppercase(),
    }
}

fn container(name: &str) -> String {
    let first = name.split(',').next().unwrap_or(name);
    match first {
        "matroska" => "MKV".to_owned(),
        "mov" | "mp4" => "MP4".to_owned(),
        other => other.to_uppercase(),
    }
}

#[allow(clippy::cast_precision_loss, reason = "a bit rate, to a tenth")]
fn mbps(bits: i64) -> String {
    format!("{:.1} Mbps", bits as f64 / 1_000_000.0)
}

#[allow(clippy::cast_precision_loss, reason = "a file size, to a tenth")]
fn gigabytes(bytes: i64) -> String {
    format!("{:.1} GB", bytes as f64 / 1_073_741_824.0)
}

/// 23.976 as it is, 24.0 as "24".
fn trimmed(value: f32) -> String {
    trimmed_f64(f64::from(value))
}

fn trimmed_f64(value: f64) -> String {
    let text = format!("{value:.3}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_read_the_way_they_are_usually_written() {
        assert_eq!(trimmed(23.976), "23.976");
        assert_eq!(trimmed(24.0), "24");
        assert_eq!(mbps(14_300_000), "14.3 Mbps");
        assert_eq!(codec("hevc"), "HEVC");
        assert_eq!(container("matroska,webm"), "MKV");
    }
}
