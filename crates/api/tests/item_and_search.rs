//! Integration tests for one item (`GET /Items/{id}`) and search
//! (`GET /Items?searchTerm=`) against a mock server (features/0013).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use api::{AccessToken, AuthContext, Client, ItemFilter, Sort, SortBy};
use serde_json::json;
use wiremock::matchers::{method, path, query_param, query_param_is_missing};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn client(server: &MockServer) -> Client {
    let auth = AuthContext::new("Koi", "Test Device", "device-id", "0.1.0")
        .with_token(AccessToken::new("token".to_owned()));
    Client::new(&server.uri(), auth).unwrap()
}

#[tokio::test]
async fn an_item_comes_with_the_users_own_data() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/Items/dune"))
        .and(query_param("userId", "u1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "Id": "dune",
            "Name": "Dune",
            "Type": "Movie",
            "ProductionYear": 2021,
            "Overview": "A desert planet.",
            "BackdropImageTags": ["b1"],
            "UserData": { "PlayedPercentage": 40.0, "Played": false }
        })))
        .mount(&server)
        .await;

    let item = client(&server).item("u1", "dune").await.unwrap();
    assert_eq!(item.name.as_deref(), Some("Dune"));
    assert_eq!(item.overview.as_deref(), Some("A desert planet."));
    assert_eq!(item.backdrop_image_tags, ["b1"]);
    assert!(
        item.user_data
            .is_some_and(|data| data.played_percentage == Some(40.0))
    );
}

#[tokio::test]
async fn favourites_and_watched_are_set_and_cleared_for_the_user() {
    let server = MockServer::start().await;
    for (verb, route) in [
        ("POST", "/UserFavoriteItems/dune"),
        ("DELETE", "/UserFavoriteItems/dune"),
        ("POST", "/UserPlayedItems/dune"),
        ("DELETE", "/UserPlayedItems/dune"),
    ] {
        Mock::given(method(verb))
            .and(path(route))
            .and(query_param("userId", "u1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
            .expect(1)
            .mount(&server)
            .await;
    }
    let client = client(&server);
    client.set_favorite("u1", "dune", true).await.unwrap();
    client.set_favorite("u1", "dune", false).await.unwrap();
    client.set_played("u1", "dune", true).await.unwrap();
    client.set_played("u1", "dune", false).await.unwrap();
}

/// The filters go to the server as its own parameters; with no words, no
/// `searchTerm` at all.
#[tokio::test]
async fn search_sends_the_filters_as_the_servers_parameters() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/Items"))
        .and(query_param("years", "1990,1991"))
        .and(query_param("genres", "Drama|Science Fiction"))
        .and(query_param("isPlayed", "false"))
        .and(query_param("isFavorite", "true"))
        .and(query_param("sortBy", "PremiereDate,SortName"))
        .and(query_param("sortOrder", "Descending"))
        .and(query_param_is_missing("searchTerm"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "Items": [{ "Id": "gattaca", "Name": "Gattaca", "Type": "Movie" }]
        })))
        .mount(&server)
        .await;

    let filter = ItemFilter {
        years: vec![1990, 1991],
        genres: vec!["Drama".to_owned(), "Science Fiction".to_owned()],
        played: Some(false),
        favourite: true,
        sort: Some(Sort {
            by: SortBy::Released,
            descending: true,
        }),
        ..ItemFilter::default()
    };
    let found = client(&server)
        .search("u1", "", "Movie", 60, &filter)
        .await
        .unwrap();
    assert_eq!(found.len(), 1);
}
