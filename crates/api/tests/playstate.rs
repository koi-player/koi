//! Playback reports against a mock server: what the server is told, in its
//! units (100-ns ticks).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use api::playstate::{PlayState, ProgressEvent};
use api::{AccessToken, AuthContext, Client};
use serde_json::json;
use wiremock::matchers::{body_partial_json, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn state(paused: bool) -> PlayState {
    PlayState {
        item_id: "film".to_owned(),
        media_source_id: "film".to_owned(),
        position_ms: 61_500,
        duration_ms: 0,
        paused,
        muted: false,
        volume: 80,
        audio_index: Some(1),
        subtitle_index: None,
        play_session_id: "session".to_owned(),
        transcoding: false,
    }
}

#[tokio::test]
async fn start_progress_and_stop_tell_the_server_where_it_is_in_ticks() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/Sessions/Playing"))
        .and(body_partial_json(json!({
            "ItemId": "film",
            "PositionTicks": 615_000_000_i64,
            "IsPaused": false,
            "PlayMethod": "DirectPlay",
        })))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/Sessions/Playing/Progress"))
        .and(body_partial_json(
            json!({ "IsPaused": true, "EventName": "Pause" }),
        ))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/Sessions/Playing/Stopped"))
        .and(body_partial_json(
            json!({ "ItemId": "film", "PositionTicks": 615_000_000_i64 }),
        ))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;

    let mut client = Client::new(
        &server.uri(),
        AuthContext::new("Koi", "Test Device", "device-id", "0.1.0"),
    )
    .unwrap();
    client.auth_mut().set_token(Some(AccessToken::new("token")));
    client.report_playing(&state(false)).await.unwrap();
    client
        .report_progress(&state(true), ProgressEvent::Pause)
        .await
        .unwrap();
    client.report_stopped(&state(true)).await.unwrap();
}
