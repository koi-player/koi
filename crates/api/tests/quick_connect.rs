//! Integration tests for Quick Connect (`/QuickConnect/*` and
//! `AuthenticateWithQuickConnect`) against a mock server. Shapes checked
//! against the v12 server source (features/0011).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use api::{AuthContext, Client, Error};
use serde_json::json;
use wiremock::matchers::{body_json, header_regex, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const AUTH_RESULT: &str = include_str!("fixtures/authentication_result.json");

fn auth() -> AuthContext {
    AuthContext::new("JellyRS", "Test Device", "device-id", "0.1.0")
}

fn result(authenticated: bool) -> serde_json::Value {
    json!({
        "Authenticated": authenticated,
        "Secret": "s3cr3t",
        "Code": "123456",
        "DeviceId": "device-id",
        "DeviceName": "Test Device",
        "AppName": "JellyRS",
        "AppVersion": "0.1.0",
        "DateAdded": "2026-11-25T12:00:00Z"
    })
}

#[tokio::test]
async fn initiate_identifies_the_device_and_returns_the_code() {
    let server = MockServer::start().await;
    // The server reads the device from the Authorization header and refuses
    // a request without it.
    Mock::given(method("POST"))
        .and(path("/QuickConnect/Initiate"))
        .and(header_regex("authorization", r#"DeviceId="device-id""#))
        .respond_with(ResponseTemplate::new(200).set_body_json(result(false)))
        .mount(&server)
        .await;

    let client = Client::new(&server.uri(), auth()).unwrap();
    let started = client.quick_connect_initiate().await.unwrap();
    assert_eq!(started.code, "123456");
    assert_eq!(started.secret, "s3cr3t");
    assert!(!started.authenticated);
    assert!(
        !format!("{started:?}").contains("s3cr3t"),
        "secret redacted"
    );
}

#[tokio::test]
async fn polling_and_signing_in_use_the_secret() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/QuickConnect/Connect"))
        .and(query_param("secret", "s3cr3t"))
        .respond_with(ResponseTemplate::new(200).set_body_json(result(true)))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/Users/AuthenticateWithQuickConnect"))
        .and(body_json(json!({ "Secret": "s3cr3t" })))
        .respond_with(ResponseTemplate::new(200).set_body_string(AUTH_RESULT))
        .mount(&server)
        .await;

    let client = Client::new(&server.uri(), auth()).unwrap();
    assert!(
        client
            .quick_connect_state("s3cr3t")
            .await
            .unwrap()
            .authenticated
    );
    let signed_in = client
        .authenticate_with_quick_connect("s3cr3t")
        .await
        .unwrap();
    assert!(signed_in.access_token.is_some());
}

#[tokio::test]
async fn disabled_and_expired_are_told_apart() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/QuickConnect/Enabled"))
        .respond_with(ResponseTemplate::new(200).set_body_json(false))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/QuickConnect/Initiate"))
        .respond_with(ResponseTemplate::new(401))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/QuickConnect/Connect"))
        .respond_with(ResponseTemplate::new(404))
        .mount(&server)
        .await;

    let client = Client::new(&server.uri(), auth()).unwrap();
    assert!(!client.quick_connect_enabled().await.unwrap());
    assert!(matches!(
        client.quick_connect_initiate().await,
        Err(Error::Unauthorized)
    ));
    assert!(matches!(
        client.quick_connect_state("gone").await,
        Err(Error::Http { status: 404 })
    ));
}
