//! Integration tests for the login flow (`AuthenticateByName` + `Users/Me`)
//! against a mock HTTP server (`wiremock`). Public API only.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use api::{AccessToken, AuthContext, Client, Error};
use serde_json::json;
use wiremock::matchers::{body_json, header_regex, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const AUTH_RESULT: &str = include_str!("fixtures/authentication_result.json");
const USER_DTO: &str = include_str!("fixtures/user_dto.json");

fn auth() -> AuthContext {
    AuthContext::new("JellyRS", "Test Device", "device-id", "0.1.0")
}

#[tokio::test]
async fn authenticate_by_name_sends_pw_field_and_parses_result() {
    let server = MockServer::start().await;
    // The body matcher asserts the documented `Pw` field name (not `Password`):
    // a regression there fails to match, the mock 404s, and the call errors.
    Mock::given(method("POST"))
        .and(path("/Users/AuthenticateByName"))
        .and(body_json(json!({ "Username": "alice", "Pw": "hunter2" })))
        .respond_with(ResponseTemplate::new(200).set_body_string(AUTH_RESULT))
        .mount(&server)
        .await;

    let client = Client::new(&server.uri(), auth()).unwrap();
    let result = client
        .authenticate_by_name("alice", "hunter2")
        .await
        .unwrap();

    let token = result.access_token.expect("access token present");
    assert_eq!(token.expose_secret(), "fake-access-token-abc123");
    assert_eq!(result.user.and_then(|u| u.name).as_deref(), Some("alice"));
}

#[tokio::test]
async fn bad_credentials_map_to_unauthorized() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/Users/AuthenticateByName"))
        .respond_with(ResponseTemplate::new(401))
        .mount(&server)
        .await;

    let client = Client::new(&server.uri(), auth()).unwrap();
    let err = client
        .authenticate_by_name("alice", "wrong")
        .await
        .unwrap_err();

    assert!(matches!(err, Error::Unauthorized), "got: {err:?}");
}

#[tokio::test]
async fn current_user_sends_token_and_parses() {
    let server = MockServer::start().await;
    // Assert the active token is carried in the `Authorization` header.
    Mock::given(method("GET"))
        .and(path("/Users/Me"))
        .and(header_regex("authorization", r#"Token="session-token""#))
        .respond_with(ResponseTemplate::new(200).set_body_string(USER_DTO))
        .mount(&server)
        .await;

    let mut client = Client::new(&server.uri(), auth()).unwrap();
    client
        .auth_mut()
        .set_token(Some(AccessToken::new("session-token")));
    let user = client.current_user().await.unwrap();

    assert_eq!(user.name.as_deref(), Some("alice"));
    assert_eq!(user.id.as_deref(), Some("7e9b1c2d3e4f5a6b7c8d9e0f1a2b3c4d"));
}

#[tokio::test]
async fn logout_ends_the_session_with_the_token() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/Sessions/Logout"))
        .and(header_regex("authorization", r#"Token="session-token""#))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;

    let mut client = Client::new(&server.uri(), auth()).unwrap();
    client
        .auth_mut()
        .set_token(Some(AccessToken::new("session-token")));
    client.logout().await.unwrap();
}
