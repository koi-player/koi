//! `GET /MediaSegments/{id}` against a mock server (features/0017).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use api::{AccessToken, AuthContext, Client, SegmentKind};
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn client(server: &MockServer) -> Client {
    let auth = AuthContext::new("JellyRS", "Test Device", "device-id", "0.1.0")
        .with_token(AccessToken::new("token".to_owned()));
    Client::new(&server.uri(), auth).unwrap()
}

/// The server's answer as Intro Skipper's segments show up in it — with a
/// kind this client doesn't know yet, which must not break the rest.
#[tokio::test]
async fn segments_come_typed_and_an_unknown_kind_is_kept_apart() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/MediaSegments/ep1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "Items": [
                { "Id": "a", "ItemId": "ep1", "Type": "Intro", "StartTicks": 300_000_000_i64, "EndTicks": 900_000_000_i64 },
                { "Id": "b", "ItemId": "ep1", "Type": "Outro", "StartTicks": 25_000_000_000_i64, "EndTicks": 26_000_000_000_i64 },
                { "Id": "c", "ItemId": "ep1", "Type": "Interlude", "StartTicks": 1, "EndTicks": 2 }
            ],
            "TotalRecordCount": 3
        })))
        .mount(&server)
        .await;

    let segments = client(&server).media_segments("ep1").await.unwrap();
    let kinds: Vec<SegmentKind> = segments.iter().map(|s| s.kind).collect();
    assert_eq!(
        kinds,
        [SegmentKind::Intro, SegmentKind::Outro, SegmentKind::Unknown]
    );
    assert_eq!(segments[0].start_ticks, 300_000_000);
}

/// A server older than 10.10 has no such endpoint: nothing to skip, not an
/// error.
#[tokio::test]
async fn a_server_without_segments_has_none() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/MediaSegments/ep1"))
        .respond_with(ResponseTemplate::new(404))
        .mount(&server)
        .await;
    assert!(
        client(&server)
            .media_segments("ep1")
            .await
            .unwrap()
            .is_empty()
    );
}
