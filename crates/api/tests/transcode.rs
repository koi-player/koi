//! Transcoding against a mock server: what the server is asked for, and the
//! address Koi plays (features/0009).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use api::transcode::TranscodeRequest;
use api::{AccessToken, AuthContext, Client};
use serde_json::json;
use wiremock::matchers::{body_partial_json, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn client(server: &MockServer) -> Client {
    let mut client = Client::new(
        &server.uri(),
        AuthContext::new("Koi", "Test Device", "device-id", "0.1.0"),
    )
    .unwrap();
    client.auth_mut().set_token(Some(AccessToken::new("token")));
    client
}

fn request(bitrate: i64, max_height: i32, max_width: i32) -> TranscodeRequest {
    TranscodeRequest {
        item_id: "film".to_owned(),
        media_source_id: "film".to_owned(),
        user_id: "me".to_owned(),
        start_ms: 60_000,
        audio_index: Some(2),
        bitrate,
        max_height,
        max_width,
    }
}

/// The server's own address for the stream is used, but the resolution and
/// the bit rate are the ones chosen, not the ones the server picked.
#[tokio::test]
async fn the_transcode_address_has_the_resolution_and_bit_rate_that_were_asked_for() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/Items/film/PlaybackInfo"))
        .and(body_partial_json(json!({
            "MaxStreamingBitrate": 8_000_000_i64,
            "EnableDirectPlay": false,
            "EnableTranscoding": true,
            "StartTimeTicks": 600_000_000_i64,
            "AudioStreamIndex": 2,
            // Never burned in: the server is told there are none.
            "SubtitleStreamIndex": -1,
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "PlaySessionId": "play-1",
            "MediaSources": [{
                "Id": "film",
                "TranscodingUrl": "/videos/film/master.m3u8?MediaSourceId=film&VideoBitrate=99&MaxHeight=2160&PlaySessionId=play-1"
            }]
        })))
        .expect(1)
        .mount(&server)
        .await;
    let transcode = client(&server)
        .transcode(&request(8_000_000, 1080, 1920))
        .await
        .unwrap();
    assert_eq!(transcode.play_session_id, "play-1");
    let url = url::Url::parse(&transcode.url).unwrap();
    assert_eq!(url.path(), "/videos/film/master.m3u8");
    let pairs: Vec<(String, String)> = url
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    let all = |key: &str| -> Vec<&str> {
        pairs
            .iter()
            .filter(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.as_str())
            .collect()
    };
    // Set once each, to what was asked.
    assert_eq!(all("MaxHeight"), ["1080"]);
    assert_eq!(all("MaxWidth"), ["1920"]);
    assert_eq!(all("VideoBitrate"), ["8000000"]);
    assert_eq!(all("api_key"), ["token"]);
    assert_eq!(all("MediaSourceId"), ["film"]);
}

#[tokio::test]
async fn a_server_that_offers_no_transcode_is_an_error() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/Items/film/PlaybackInfo"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "MediaSources": [{ "Id": "film" }]
        })))
        .mount(&server)
        .await;
    let result = client(&server)
        .transcode(&request(4_000_000, 720, 1280))
        .await;
    assert!(result.is_err());
}
