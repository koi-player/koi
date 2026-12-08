//! A library's page of items with Jellyfin web's filters, against a mock
//! server.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use api::{AccessToken, AuthContext, Client, ItemFeature, ItemFilter, SeriesStatus, VideoFilter};
use serde_json::json;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn a_page_of_a_library_carries_its_filters_and_its_total() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/Items"))
        .and(query_param("parentId", "films"))
        .and(query_param("startIndex", "60"))
        .and(query_param("officialRatings", "PG|R"))
        .and(query_param("tags", "cult"))
        .and(query_param("hasSubtitles", "true"))
        .and(query_param("is4K", "true"))
        .and(query_param("videoTypes", "BluRay"))
        .and(query_param("seriesStatus", "Ended"))
        .and(query_param("filters", "Likes"))
        // Name order when the filter has none.
        .and(query_param("sortBy", "SortName"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "Items": [{ "Id": "dune", "Name": "Dune" }],
            "TotalRecordCount": 412
        })))
        .mount(&server)
        .await;
    let auth = AuthContext::new("Koi", "Test Device", "device-id", "0.1.0")
        .with_token(AccessToken::new("token".to_owned()));
    let client = Client::new(&server.uri(), auth).unwrap();
    let filter = ItemFilter {
        official_ratings: vec!["PG".to_owned(), "R".to_owned()],
        tags: vec!["cult".to_owned()],
        features: vec![ItemFeature::Subtitles],
        video: vec![VideoFilter::FourK, VideoFilter::BluRay],
        series_status: Some(SeriesStatus::Ended),
        liked: true,
        ..ItemFilter::default()
    };

    let page = client
        .library_items("u1", "films", 60, 60, &filter)
        .await
        .unwrap();
    assert_eq!(page.total, 412);
    assert_eq!(page.items.len(), 1);
}

#[tokio::test]
async fn a_librarys_newest_with_posters_are_asked_for_newest_first() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/Items"))
        .and(query_param("parentId", "boxsets"))
        .and(query_param("sortBy", "DateCreated"))
        .and(query_param("sortOrder", "Descending"))
        .and(query_param("recursive", "false"))
        .and(query_param("imageTypes", "Primary"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "Items": [{ "Id": "dune-saga", "ImageTags": { "Primary": "t" } }],
            "TotalRecordCount": 1
        })))
        .mount(&server)
        .await;
    let auth = AuthContext::new("Koi", "Test Device", "device-id", "0.1.0")
        .with_token(AccessToken::new("token".to_owned()));
    let client = Client::new(&server.uri(), auth).unwrap();

    let items = client
        .newest_with_posters("u1", "boxsets", 5, false)
        .await
        .unwrap();
    assert_eq!(items[0].id.as_deref(), Some("dune-saga"));
}

/// An item's image list with one `Primary` image.
fn primary(path: &str, width: u32, height: u32) -> serde_json::Value {
    json!([{ "ImageType": "Primary", "Path": path, "Width": width, "Height": height }])
}

#[tokio::test]
async fn a_library_cover_is_its_own_unless_it_is_jellyfins_collage() {
    let server = MockServer::start().await;
    let drawn = primary("/config/metadata/library/dr/drawn/poster.png", 960, 540);
    let chosen = primary("/config/metadata/library/ch/chosen/poster.jpg", 1000, 1500);
    for (id, body) in [("drawn", drawn), ("chosen", chosen), ("none", json!([]))] {
        Mock::given(method("GET"))
            .and(path(format!("/Items/{id}/Images")))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .mount(&server)
            .await;
    }
    let auth = AuthContext::new("Koi", "Test Device", "device-id", "0.1.0")
        .with_token(AccessToken::new("token".to_owned()));
    let client = Client::new(&server.uri(), auth).unwrap();

    assert!(!client.library_has_own_cover("drawn").await.unwrap());
    assert!(client.library_has_own_cover("chosen").await.unwrap());
    assert!(!client.library_has_own_cover("none").await.unwrap());
}
