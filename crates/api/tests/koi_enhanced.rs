//! `GET /KoiEnhanced/Info` against a mock server: the companion plugin's
//! answer, and its absence.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use api::koi_enhanced::FeatureState;
use api::{AccessToken, AuthContext, Client};
use serde_json::json;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn client(server: &MockServer) -> Client {
    let auth = AuthContext::new("Koi", "Test Device", "device-id", "0.1.0")
        .with_token(AccessToken::new("token".to_owned()));
    Client::new(&server.uri(), auth).unwrap()
}

#[tokio::test]
async fn the_plugin_lists_its_features_and_unknown_things_are_ignored() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/KoiEnhanced/Info"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "Version": "0.2.0.0",
            "Extra": 1,
            "Features": [
                { "Id": "watchlist", "State": "On", "More": true },
                { "Id": "ratings", "State": "NeedsSetup" },
                { "Id": "teleport", "State": "On" },
                { "Id": "trakt", "State": "Sideways" }
            ]
        })))
        .mount(&server)
        .await;

    let info = client(&server).koi_enhanced().await.unwrap().unwrap();
    assert_eq!(info.version, "0.2.0.0");
    assert_eq!(info.state("watchlist"), FeatureState::On);
    assert_eq!(info.state("ratings"), FeatureState::NeedsSetup);
    // Not listed, or in a state this client does not know: off.
    assert_eq!(info.state("requests"), FeatureState::Off);
    assert_eq!(info.state("trakt"), FeatureState::Off);
}

#[tokio::test]
async fn a_version_alone_is_a_plugin_with_no_features_and_a_404_is_no_plugin() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/KoiEnhanced/Info"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "Version": "0.1.0.0" })))
        .mount(&server)
        .await;
    let info = client(&server).koi_enhanced().await.unwrap().unwrap();
    assert_eq!(info.features.len(), 0);
    assert_eq!(info.state("watchlist"), FeatureState::Off);

    let bare = MockServer::start().await;
    assert!(client(&bare).koi_enhanced().await.unwrap().is_none());
}

#[tokio::test]
async fn ratings_are_asked_for_in_one_call_and_bad_scores_are_dropped() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/KoiEnhanced/Ratings"))
        .and(query_param("ids", "aa,bb"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "Items": [
                { "Id": "aa", "Ratings": [
                    { "Source": "imdb", "Score": 81, "Votes": 1200, "Url": "https://www.imdb.com/title/tt1/" },
                    { "Source": "popcorn", "Score": 93, "Votes": null, "Url": "javascript:alert(1)" },
                    { "Source": "trakt", "Score": 0 },
                    { "Source": "tmdb", "Score": 140 }
                ] }
            ]
        })))
        .mount(&server)
        .await;

    let ids = ["aa".to_owned(), "bb".to_owned()];
    let found = client(&server).koi_enhanced_ratings(&ids).await.unwrap();
    assert_eq!(found.len(), 1);
    let (id, ratings) = &found[0];
    assert_eq!(id, "aa");
    let seen: Vec<_> = ratings
        .iter()
        .map(|r| (r.source.as_str(), r.score, r.url.is_some()))
        .collect();
    assert_eq!(seen, [("imdb", 81, true), ("popcorn", 93, false)]);
}
