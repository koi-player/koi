//! Integration tests for server discovery / `GET /System/Info/Public`, exercised
//! against a mock HTTP server (`wiremock`) with a representative fixture
//! (`docs/12 §12.4`). These hit the crate's public API only.
//!
//! NOTE: `fixtures/public_system_info.json` is shaped from the 10.11.11 spec;
//! replace it with a response captured from a real server during manual M0
//! verification.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use api::{AuthContext, Client, Error};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const PUBLIC_SYSTEM_INFO: &str = include_str!("fixtures/public_system_info.json");

fn auth() -> AuthContext {
    AuthContext::new("JellyRS", "Test Device", "device-id", "0.1.0")
}

/// Mount a single `GET /System/Info/Public` responder on a fresh mock server.
async fn mock_server(response: ResponseTemplate) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/System/Info/Public"))
        .respond_with(response)
        .mount(&server)
        .await;
    server
}

#[tokio::test]
async fn parses_public_system_info_and_ignores_unknown_fields() {
    let server = mock_server(ResponseTemplate::new(200).set_body_string(PUBLIC_SYSTEM_INFO)).await;

    let client = Client::new(&server.uri(), auth()).unwrap();
    let info = client.public_system_info().await.unwrap();

    assert_eq!(info.server_name.as_deref(), Some("My Jellyfin"));
    assert_eq!(info.version.as_deref(), Some("10.11.11"));
    assert!(info.id.is_some());
}

#[tokio::test]
async fn non_success_status_maps_to_http_error() {
    let server = mock_server(ResponseTemplate::new(404)).await;

    let client = Client::new(&server.uri(), auth()).unwrap();
    let err = client.public_system_info().await.unwrap_err();

    assert!(matches!(err, Error::Http { status: 404 }), "got: {err:?}");
}

#[tokio::test]
async fn unauthorized_status_maps_to_unauthorized() {
    let server = mock_server(ResponseTemplate::new(401)).await;

    let client = Client::new(&server.uri(), auth()).unwrap();
    let err = client.public_system_info().await.unwrap_err();

    assert!(matches!(err, Error::Unauthorized), "got: {err:?}");
}

#[tokio::test]
async fn malformed_body_maps_to_decode_error() {
    let server = mock_server(ResponseTemplate::new(200).set_body_string("not json")).await;

    let client = Client::new(&server.uri(), auth()).unwrap();
    let err = client.public_system_info().await.unwrap_err();

    assert!(matches!(err, Error::Decode(_)), "got: {err:?}");
}

#[tokio::test]
async fn connect_discovers_server_from_input() {
    let server = mock_server(ResponseTemplate::new(200).set_body_string(PUBLIC_SYSTEM_INFO)).await;

    // `server.uri()` is like `http://127.0.0.1:PORT` — an explicit scheme, so a
    // single candidate is probed (no slow https-then-http fallback in the test).
    let (client, info) = api::connect(&server.uri(), auth()).await.unwrap();

    assert_eq!(info.server_name.as_deref(), Some("My Jellyfin"));
    assert!(client.base_url().starts_with("http://"));
}
