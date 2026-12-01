//! The playback info panel's numbers in words: mpv's raw values (bits a
//! second, `"5.1(side)"`, `"p010"`, `"pq"`) as a viewer reads them
//! ("42.1 Mbps", "5.1", "10-bit 4:2:0", "HDR10"). Pure, so they are tested.

/// "42.1 Mbps", "118 Mbps" (a tenth means nothing past 100), "640 kbps".
pub(super) fn bitrate(bits: f64) -> String {
    let bits = bits.max(0.0);
    if bits >= 1_000_000.0 {
        let mbps = bits / 1_000_000.0;
        if mbps >= 99.95 {
            format!("{mbps:.0} Mbps")
        } else {
            format!("{mbps:.1} Mbps")
        }
    } else {
        format!("{:.0} kbps", bits / 1000.0)
    }
}

/// A download speed, from bytes a second: in bits, as a line is sold.
pub(super) fn speed(bytes: f64) -> String {
    bitrate(bytes * 8.0)
}

/// "23.976 fps", "24 fps": the file's rate, to as many places as it has.
pub(super) fn fps(value: f64) -> String {
    let text = format!("{value:.3}");
    format!("{} fps", text.trim_end_matches('0').trim_end_matches('.'))
}

/// "23.9 fps": a measured rate, to a tenth, so it doesn't flicker.
pub(super) fn measured_fps(value: f64) -> String {
    format!("{value:.1} fps")
}

/// "18 s ahead", "3 min ahead".
pub(super) fn ahead(seconds: f64) -> String {
    let seconds = seconds.max(0.0);
    if seconds >= 120.0 {
        format!("{:.0} min ahead", seconds / 60.0)
    } else {
        format!("{seconds:.0} s ahead")
    }
}

/// "+4 ms", "−12 ms" (a true minus, as the subtitle delay writes it).
pub(super) fn sync(seconds: f64) -> String {
    let ms = (seconds * 1000.0).round();
    if ms.abs() < 0.5 {
        "0 ms".to_owned()
    } else if ms > 0.0 {
        format!("+{ms:.0} ms")
    } else {
        format!("\u{2212}{:.0} ms", -ms)
    }
}

/// A count of frames: "12".
pub(super) fn count(n: f64) -> String {
    format!("{:.0}", n.max(0.0))
}

/// "3840 × 2160".
pub(super) fn size(width: f64, height: f64) -> String {
    format!("{width:.0} × {height:.0}")
}

/// "48 kHz", "44.1 kHz".
pub(super) fn sample_rate(hz: f64) -> String {
    let text = format!("{:.1}", hz / 1000.0);
    format!("{} kHz", text.trim_end_matches(".0"))
}

/// A channel layout as it is usually written: `"5.1(side)"` is "5.1",
/// `"stereo"` "Stereo". With no layout, the count.
pub(super) fn channels(layout: Option<&str>, count: Option<f64>) -> Option<String> {
    let named = layout.map(|layout| {
        let bare = layout.split('(').next().unwrap_or(layout).trim();
        match bare {
            "stereo" => "Stereo".to_owned(),
            "mono" => "Mono".to_owned(),
            other => other.to_owned(),
        }
    });
    // A layout mpv has no name for comes as "unknown8" or the like.
    let named = named.filter(|n| !n.is_empty() && !n.starts_with("unknown"));
    named.or_else(|| count.map(|n| format!("{n:.0} channels")))
}

/// The container as it is usually written: `"matroska,webm"` is "MKV".
pub(super) fn container(name: &str) -> String {
    let first = name.split(',').next().unwrap_or(name);
    match first {
        "matroska" => "MKV".to_owned(),
        "mov" | "mp4" => "MP4".to_owned(),
        "hls" | "applehttp" => "HLS".to_owned(),
        "mpegts" => "MPEG-TS".to_owned(),
        other => other.to_uppercase(),
    }
}

/// A codec as it is usually written: `"hevc"` is "HEVC", `"eac3"` "E-AC-3".
pub(super) fn codec(name: &str) -> String {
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

/// The codec with its profile: "HEVC Main 10", and a profile that names the
/// codec itself on its own ("DTS-HD MA", not "DTS DTS-HD MA").
pub(super) fn with_profile(codec_name: &str, profile: Option<&str>) -> String {
    let codec = codec(codec_name);
    match profile.filter(|p| !p.is_empty()) {
        Some(profile) if profile.to_lowercase().starts_with(&codec.to_lowercase()) => {
            profile.to_owned()
        }
        Some(profile) => format!("{codec} {profile}"),
        None => codec,
    }
}

/// The picture's depth and chroma from its pixel format: `"p010"` and
/// `"yuv420p10"` are "10-bit 4:2:0". A format this doesn't know is shown
/// as mpv names it.
pub(super) fn picture(format: &str) -> String {
    let name = format.to_lowercase();
    let (depth, chroma) = match name.as_str() {
        "nv12" | "nv21" | "yuv420p" | "yuvj420p" => (8, "4:2:0"),
        "p010" => (10, "4:2:0"),
        "p016" => (16, "4:2:0"),
        "p210" => (10, "4:2:2"),
        "p410" => (10, "4:4:4"),
        _ => {
            // "yuv420p10", "yuv444p12le", "yuv422p".
            let Some(rest) = name.strip_prefix("yuv") else {
                return format.to_owned();
            };
            let chroma = match rest.get(..3) {
                Some("420") => "4:2:0",
                Some("422") => "4:2:2",
                Some("444") => "4:4:4",
                _ => return format.to_owned(),
            };
            let digits: String = rest
                .get(4..)
                .unwrap_or("")
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            (digits.parse().unwrap_or(8), chroma)
        }
    };
    format!("{depth}-bit {chroma}")
}

/// The dynamic range and primaries: "HDR10 · BT.2020", "SDR · BT.709".
/// mpv knows the transfer of what it draws, the truth for a transcode too
/// (one tone-mapped by the server is SDR). It can't tell Dolby Vision or
/// HDR10+ from HDR10 by the transfer alone, so for a PQ picture the
/// server's name for the range (`server`) is kept when it says one of those.
pub(super) fn colour(
    gamma: Option<&str>,
    primaries: Option<&str>,
    server: Option<&str>,
) -> Option<String> {
    let range = match gamma {
        Some("pq") => Some(
            server
                .filter(|r| matches!(*r, "Dolby Vision" | "HDR10+"))
                .unwrap_or("HDR10")
                .to_owned(),
        ),
        Some("hlg") => Some("HLG".to_owned()),
        Some(_) => Some("SDR".to_owned()),
        None => server.map(str::to_owned),
    };
    let primaries = primaries.map(|p| match p {
        "bt.2020" => "BT.2020".to_owned(),
        "bt.709" => "BT.709".to_owned(),
        "display-p3" => "P3".to_owned(),
        other => other.to_uppercase(),
    });
    let parts: Vec<String> = range.into_iter().chain(primaries).collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_read_with_their_units() {
        assert_eq!(bitrate(42_130_000.0), "42.1 Mbps");
        assert_eq!(bitrate(118_400_000.0), "118 Mbps");
        assert_eq!(bitrate(640_000.0), "640 kbps");
        // Bytes a second, shown in bits.
        assert_eq!(speed(6_750_000.0), "54.0 Mbps");
        assert_eq!(fps(23.976), "23.976 fps");
        assert_eq!(fps(24.0), "24 fps");
        assert_eq!(ahead(18.4), "18 s ahead");
        assert_eq!(sync(-0.012), "\u{2212}12 ms");
        assert_eq!(sample_rate(44_100.0), "44.1 kHz");
        assert_eq!(sample_rate(48_000.0), "48 kHz");
    }

    #[test]
    fn mpv_names_become_the_usual_ones() {
        assert_eq!(
            channels(Some("5.1(side)"), Some(6.0)).as_deref(),
            Some("5.1")
        );
        assert_eq!(channels(Some("stereo"), None).as_deref(), Some("Stereo"));
        assert_eq!(
            channels(Some("unknown8"), Some(8.0)).as_deref(),
            Some("8 channels")
        );
        assert_eq!(picture("p010"), "10-bit 4:2:0");
        assert_eq!(picture("yuv444p12le"), "12-bit 4:4:4");
        assert_eq!(picture("yuv420p"), "8-bit 4:2:0");
        assert_eq!(picture("rgb24"), "rgb24");
        assert_eq!(with_profile("hevc", Some("Main 10")), "HEVC Main 10");
        assert_eq!(with_profile("dts", Some("DTS-HD MA")), "DTS-HD MA");
        assert_eq!(container("matroska,webm"), "MKV");
    }

    #[test]
    fn the_range_is_what_mpv_draws_with_the_servers_name_for_pq() {
        // A Dolby Vision file played as it is.
        assert_eq!(
            colour(Some("pq"), Some("bt.2020"), Some("Dolby Vision")).as_deref(),
            Some("Dolby Vision · BT.2020")
        );
        // The same file tone-mapped to SDR by the server: mpv is right.
        assert_eq!(
            colour(Some("bt.1886"), Some("bt.709"), Some("Dolby Vision")).as_deref(),
            Some("SDR · BT.709")
        );
        assert_eq!(colour(None, None, None), None);
    }
}
