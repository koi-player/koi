//! Integration tests for the home-screen browse endpoints, against a mock HTTP
//! server (`wiremock`). These exercise the crate's public API only and cover
//! the `{ "Items": [...] }` envelope every browse endpoint uses, plus image
//! fetching and an error path.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use api::{AuthContext, Client, Error, ImageType};
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn auth() -> AuthContext {
    AuthContext::new("JellyRS", "Test Device", "device-id", "0.1.0")
}

fn client(server: &MockServer) -> Client {
    Client::new(&server.uri(), auth()).unwrap()
}

#[tokio::test]
async fn user_views_parses_envelope_items() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/UserViews"))
        .respond_with(ResponseTemplate::new(200).set_body_string(
            r#"{"Items":[
                {"Id":"a","Name":"Movies","Type":"CollectionFolder","CollectionType":"movies"},
                {"Id":"b","Name":"Shows","Type":"CollectionFolder","CollectionType":"tvshows"}
            ],"TotalRecordCount":2,"StartIndex":0}"#,
        ))
        .mount(&server)
        .await;

    let views = client(&server).user_views("user-1").await.unwrap();

    assert_eq!(views.len(), 2);
    assert_eq!(views[0].name.as_deref(), Some("Movies"));
    assert_eq!(views[1].collection_type.as_deref(), Some("tvshows"));
}

#[tokio::test]
async fn resume_items_parse_progress_and_episode_fields() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/UserItems/Resume"))
        .respond_with(ResponseTemplate::new(200).set_body_string(
            r#"{"Items":[
                {"Id":"e1","Name":"Pilot","Type":"Episode","SeriesName":"A Show",
                 "IndexNumber":1,"ParentIndexNumber":2,"RunTimeTicks":18000000000,
                 "ImageTags":{"Primary":"tag123"},
                 "UserData":{"PlayedPercentage":42.5,"PlaybackPositionTicks":1000,"Played":false}}
            ],"TotalRecordCount":1}"#,
        ))
        .mount(&server)
        .await;

    let items = client(&server).resume_items("u", 12).await.unwrap();

    assert_eq!(items.len(), 1);
    let item = &items[0];
    assert_eq!(item.series_name.as_deref(), Some("A Show"));
    assert_eq!(item.parent_index_number, Some(2));
    assert_eq!(
        item.image_tags.as_ref().and_then(|t| t.primary.as_deref()),
        Some("tag123")
    );
    let data = item.user_data.as_ref().unwrap();
    assert!((data.played_percentage.unwrap() - 42.5).abs() < 1e-6);
    assert!(!data.played);
}

#[tokio::test]
async fn next_up_parses_envelope() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/Shows/NextUp"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(
                r#"{"Items":[{"Id":"n1","Name":"Next Episode","Type":"Episode"}]}"#,
            ),
        )
        .mount(&server)
        .await;

    let items = client(&server).next_up("u", 12).await.unwrap();

    assert_eq!(items.len(), 1);
    assert_eq!(items[0].id.as_deref(), Some("n1"));
}

#[tokio::test]
async fn latest_items_parses_envelope_and_requests_movies_recursively() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/Items"))
        .and(query_param("includeItemTypes", "Movie"))
        .and(query_param("recursive", "true"))
        .respond_with(ResponseTemplate::new(200).set_body_string(
            r#"{"Items":[{"Id":"m1","Name":"A Movie","Type":"Movie","ProductionYear":2021,
                "ImageTags":{"Primary":"p1"},"BackdropImageTags":["b1","b2"]}],
                "TotalRecordCount":1,"StartIndex":0}"#,
        ))
        .mount(&server)
        .await;

    let items = client(&server).latest_items("u", 16).await.unwrap();

    assert_eq!(items.len(), 1);
    assert_eq!(items[0].production_year, Some(2021));
    assert_eq!(items[0].backdrop_image_tags, ["b1", "b2"]);
}

#[tokio::test]
async fn image_bytes_returns_body_and_sends_size_and_tag() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/Items/item-9/Images/Primary"))
        .and(query_param("maxWidth", "320"))
        .and(query_param("tag", "abc"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![1_u8, 2, 3, 4]))
        .mount(&server)
        .await;

    let bytes = client(&server)
        .image_bytes("item-9", ImageType::Primary, Some("abc"), 320)
        .await
        .unwrap();

    assert_eq!(bytes, vec![1, 2, 3, 4]);
}

#[tokio::test]
async fn missing_image_maps_to_http_error() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/Items/x/Images/Backdrop"))
        .respond_with(ResponseTemplate::new(404))
        .mount(&server)
        .await;

    let err = client(&server)
        .image_bytes("x", ImageType::Backdrop, None, 640)
        .await
        .unwrap_err();

    assert!(matches!(err, Error::Http { status: 404 }), "got: {err:?}");
}

#[tokio::test]
async fn user_image_bytes_hits_the_user_endpoint() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/Users/u-1/Images/Primary"))
        .and(query_param("maxWidth", "96"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![9_u8, 8, 7]))
        .mount(&server)
        .await;

    let bytes = client(&server)
        .user_image_bytes("u-1", None, 96)
        .await
        .unwrap();

    assert_eq!(bytes, vec![9, 8, 7]);
}
