//! Transcoding by the server (features/0009): `POST /Items/{id}/PlaybackInfo`
//! with what Koi can play, then the HLS address the server answers with,
//! its resolution and bit rate set to what was chosen; `DELETE
//! /Videos/ActiveEncodings` to stop one; and `GET /Playback/BitrateTest` to
//! measure the line to the server.

use std::time::{Duration, Instant};

use reqwest::Method;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::client::{Client, check, read_json};
use crate::error::{Error, Result};
use crate::server_url::endpoint_url;

/// 100-ns ticks per millisecond (Jellyfin's unit for positions).
const TICKS_PER_MS: i64 = 10_000;

/// What to ask the server to transcode, and how.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranscodeRequest {
    pub item_id: String,
    pub media_source_id: String,
    pub user_id: String,
    /// Where to start, in milliseconds.
    pub start_ms: i64,
    /// The server's index of the audio stream to play.
    pub audio_index: Option<i32>,
    /// Bits per second for the picture.
    pub bitrate: i64,
    /// The tallest and the widest the picture may be.
    pub max_height: i32,
    pub max_width: i32,
}

/// A transcode the server made ready.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transcode {
    /// The playlist, with the token, for mpv to open.
    pub url: String,
    /// What the server calls this playback: the reports carry it, and it
    /// ends the encoding.
    pub play_session_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", default)]
#[derive(Default)]
struct PlaybackInfoResponse {
    media_sources: Vec<MediaSource>,
    play_session_id: Option<String>,
    error_code: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct MediaSource {
    transcoding_url: Option<String>,
}

/// What Koi can take from the server when it has to transcode: HLS, H.264
/// video with AAC audio. (Everything else is played as it is, so nothing is
/// offered here for it.)
fn profile() -> Value {
    json!({
        "Name": "Koi",
        "MaxStreamingBitrate": 400_000_000,
        "DirectPlayProfiles": [],
        "TranscodingProfiles": [{
            "Container": "ts",
            "Type": "Video",
            "VideoCodec": "h264",
            "AudioCodec": "aac",
            "Protocol": "hls",
            "Context": "Streaming",
            "MaxAudioChannels": "6",
            "MinSegments": 1,
            "BreakOnNonKeyFrames": true,
            "EnableSubtitlesInManifest": false,
        }],
        "ContainerProfiles": [],
        "CodecProfiles": [],
        "ResponseProfiles": [],
        "SubtitleProfiles": [],
    })
}

/// `address` (the server's `TranscodingUrl`, from its root) as a full URL
/// for `base`, with the token, and `max_height`, `max_width` and the video
/// bit rate set as asked: the server picks the resolution itself unless it
/// is told (features/0009).
fn full_url(client: &Client, address: &str, request: &TranscodeRequest) -> String {
    let (path, query) = address.split_once('?').unwrap_or((address, ""));
    let path = if path.starts_with('/') {
        path.to_owned()
    } else {
        format!("/{path}")
    };
    let mut url = endpoint_url(client.base(), &path);
    let ours = ["maxheight", "maxwidth", "videobitrate"];
    let mut pairs: Vec<(String, String)> = url::form_urlencoded::parse(query.as_bytes())
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .filter(|(key, _)| !ours.contains(&key.to_lowercase().as_str()))
        .collect();
    if !pairs
        .iter()
        .any(|(key, _)| key.eq_ignore_ascii_case("api_key"))
    {
        let token = client
            .auth()
            .token()
            .map_or("", crate::AccessToken::expose_secret);
        pairs.push(("api_key".to_owned(), token.to_owned()));
    }
    pairs.push(("MaxHeight".to_owned(), request.max_height.to_string()));
    pairs.push(("MaxWidth".to_owned(), request.max_width.to_string()));
    pairs.push(("VideoBitrate".to_owned(), request.bitrate.to_string()));
    url.query_pairs_mut().clear().extend_pairs(pairs);
    url.into()
}

impl Client {
    /// Asks the server to transcode, and returns the address to play.
    ///
    /// # Errors
    /// The usual network and HTTP errors; [`Error::Http`]-like failure as
    /// [`Error::Protocol`] if the server answers but offers no transcode.
    pub async fn transcode(&self, request: &TranscodeRequest) -> Result<Transcode> {
        let mut body = json!({
            "UserId": request.user_id,
            "MediaSourceId": request.media_source_id,
            "StartTimeTicks": request.start_ms.max(0) * TICKS_PER_MS,
            "MaxStreamingBitrate": request.bitrate,
            "EnableDirectPlay": false,
            "EnableDirectStream": false,
            "EnableTranscoding": true,
            "AllowVideoStreamCopy": false,
            "AllowAudioStreamCopy": false,
            "AutoOpenLiveStream": false,
            "DeviceProfile": profile(),
        });
        if let Some(index) = request.audio_index {
            body["AudioStreamIndex"] = json!(index);
        }
        // No subtitles in the stream: with none named, the server picks the
        // user's default and, having no way to send them beside the video,
        // burns them in. Koi shows its own, over the picture, where they can
        // be moved and sized.
        body["SubtitleStreamIndex"] = json!(-1);
        let path = format!("/Items/{}/PlaybackInfo", request.item_id);
        let response = self.request(Method::POST, &path).json(&body).send().await?;
        let info: PlaybackInfoResponse = read_json(response).await?;
        if let Some(code) = info.error_code {
            return Err(Error::Unsupported(format!("it won't play it: {code}")));
        }
        let address = info
            .media_sources
            .into_iter()
            .find_map(|source| source.transcoding_url)
            .ok_or_else(|| Error::Unsupported("it offered no transcode".to_owned()))?;
        Ok(Transcode {
            url: full_url(self, &address, request),
            play_session_id: info.play_session_id.unwrap_or_default(),
        })
    }

    /// `DELETE /Videos/ActiveEncodings` — stops this device's encoding of
    /// `play_session_id`, so the server doesn't go on working for a stream
    /// nobody watches.
    ///
    /// # Errors
    /// The usual network and HTTP errors.
    pub async fn stop_encoding(&self, play_session_id: &str) -> Result<()> {
        let device = self.auth().device_id().to_owned();
        check(
            self.request_with_query(
                Method::DELETE,
                "/Videos/ActiveEncodings",
                &[
                    ("deviceId", device.as_str()),
                    ("playSessionId", play_session_id),
                ],
            )
            .send()
            .await?,
        )
        .await?;
        Ok(())
    }

    /// `GET /Playback/BitrateTest` — downloads `size` bytes from the server
    /// and returns the speed it came at, in bits per second.
    ///
    /// # Errors
    /// The usual network and HTTP errors.
    pub async fn bitrate_test(&self, size: u32) -> Result<i64> {
        let size_text = size.to_string();
        let started = Instant::now();
        let response = self
            .request_with_query(
                Method::GET,
                "/Playback/BitrateTest",
                &[("size", size_text.as_str())],
            )
            .send()
            .await?;
        let bytes = check(response).await?.bytes().await?;
        Ok(speed(bytes.len(), started.elapsed()))
    }
}

/// Bits per second for `bytes` in `taken`.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "a speed in bits per second, a few hundred million at most"
)]
fn speed(bytes: usize, taken: Duration) -> i64 {
    let seconds = taken.as_secs_f64().max(0.001);
    (bytes as f64 * 8.0 / seconds) as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_speed_is_bits_over_seconds() {
        // 10 MB in two seconds is 40 Mbps.
        assert_eq!(speed(10_000_000, Duration::from_secs(2)), 40_000_000);
    }
}
