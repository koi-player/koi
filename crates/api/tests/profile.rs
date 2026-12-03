//! The user's own profile (features/0036): their picture and password, as
//! Jellyfin reads them, against a mock HTTP server (`wiremock`).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use api::{AuthContext, Client, Error};
use wiremock::matchers::{body_json, body_string, header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn client(server: &MockServer) -> Client {
    Client::new(
        &server.uri(),
        AuthContext::new("Koi", "Test Device", "device-id", "0.1.0"),
    )
    .unwrap()
}

/// The picture goes as base64 with its type; the password as Jellyfin
/// names its fields; a wrong current password is a 403; a Quick Connect
/// code with the user it signs in.
#[tokio::test]
async fn picture_and_password_are_sent_as_jellyfin_reads_them() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/UserImage"))
        .and(query_param("userId", "u1"))
        .and(header("content-type", "image/png"))
        .and(body_string("Zm9v"))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/Users/Password"))
        .and(query_param("userId", "u1"))
        .and(body_json(
            serde_json::json!({"CurrentPw": "old", "NewPw": "new"}),
        ))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/Users/Password"))
        .respond_with(ResponseTemplate::new(403))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/QuickConnect/Authorize"))
        .and(query_param("code", "123456"))
        .and(query_param("userId", "u1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(true))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/Devices"))
        .and(query_param("userId", "u1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "Items": [{
                "Id": "d1", "Name": "Living room", "AppName": "Jellyfin Web",
                "LastUserId": "u1", "DateLastActivity": "2026-11-30T20:15:00.0000000Z"
            }],
            "TotalRecordCount": 1
        })))
        .mount(&server)
        .await;
    let client = client(&server);
    assert!(
        client
            .authorize_quick_connect("123456", "u1")
            .await
            .unwrap()
    );
    let devices = client.devices("u1").await.unwrap();
    assert_eq!(devices.len(), 1);
    assert_eq!(devices[0].app_name, "Jellyfin Web");
    assert!(devices[0].date_last_activity.is_some());
    client
        .set_user_picture("u1", b"foo", "image/png")
        .await
        .unwrap();
    client.change_password("u1", "old", "new").await.unwrap();
    assert!(matches!(
        client.change_password("u1", "wrong", "new").await,
        Err(Error::Http { status: 403 })
    ));
}
