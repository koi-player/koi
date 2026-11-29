//! Koi's update check against a mock GitHub (features/0019).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use api::releases::{self, Asset, Channel, Error, Version};
use serde_json::json;
use wiremock::matchers::{header_exists, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const REPO: &str = "owner/koi";
/// SHA-256 of `b"installer"`.
const INSTALLER_SHA256: &str = "9c0d294c05fc1d88d698034609bb81c0c69196327594e4c69d2915c80fd9850c";

/// The newest release is read with its installer and that file's checksum;
/// other files of the release are passed over.
#[tokio::test]
async fn the_latest_release_comes_with_its_installer() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/repos/owner/koi/releases"))
        .and(header_exists("user-agent"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([{
            "tag_name": "v0.2",
            "html_url": "https://github.com/owner/koi/releases/tag/v0.2",
            "published_at": "2026-11-30T12:00:00Z",
            "draft": false,
            "prerelease": false,
            "assets": [
                { "name": "notes.txt", "browser_download_url": "https://x/notes.txt", "size": 3, "digest": null },
                { "name": "Koi-Setup-0.2.0.exe", "browser_download_url": "https://x/Koi-Setup-0.2.0.exe",
                  "size": 9, "digest": "sha256:ABC123" }
            ]
        }])))
        .mount(&server)
        .await;

    let current = Version::parse("0.1.0").unwrap();
    let release = releases::update(&server.uri(), REPO, Channel::Stable, &current)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(release.version, Version::parse("0.2.0").unwrap());
    let installer = release.installer.unwrap();
    assert_eq!(installer.name, "Koi-Setup-0.2.0.exe");
    assert_eq!(installer.size, 9);
    assert_eq!(installer.sha256.as_deref(), Some("abc123"));
}

/// The Beta channel takes the newest of the releases and betas; Stable never
/// sees a beta. A beta that GitHub doesn't mark as a pre-release, and a
/// draft, are passed over.
#[tokio::test]
async fn the_beta_channel_takes_the_newest_release_or_beta() {
    let server = MockServer::start().await;
    let release = |tag: &str, published: &str, prerelease: bool, draft: bool| {
        json!({
            "tag_name": tag, "html_url": format!("https://x/{tag}"), "published_at": published,
            "draft": draft, "prerelease": prerelease, "assets": []
        })
    };
    Mock::given(method("GET"))
        .and(path("/repos/owner/koi/releases"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            release("v0.0.1", "2026-11-28T10:00:00Z", false, false),
            release("v0.0.2-aaaaaaa", "2026-11-29T23:00:00Z", true, false),
            release("v0.0.2-bbbbbbb", "2026-11-30T23:00:00Z", false, false),
            release("v0.0.3-ccccccc", "2026-12-01T23:00:00Z", true, true),
        ])))
        .mount(&server)
        .await;

    let current = Version::parse("0.0.1").unwrap();
    let beta = releases::update(&server.uri(), REPO, Channel::Beta, &current)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(beta.version, Version::parse("0.0.2-aaaaaaa").unwrap());
    let stable = releases::update(&server.uri(), REPO, Channel::Stable, &current)
        .await
        .unwrap();
    assert_eq!(stable, None);
}

/// A download is only handed over when it is the file the release names.
#[tokio::test]
async fn a_download_must_match_its_checksum() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/Koi-Setup-0.2.0.exe"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"installer".to_vec()))
        .mount(&server)
        .await;
    let asset = |sha256: &str| Asset {
        name: "Koi-Setup-0.2.0.exe".to_owned(),
        url: format!("{}/Koi-Setup-0.2.0.exe", server.uri()),
        size: 9,
        sha256: Some(sha256.to_owned()),
    };

    let seen = std::sync::atomic::AtomicU64::new(0);
    let bytes = releases::download(&asset(INSTALLER_SHA256), |n| {
        seen.store(n, std::sync::atomic::Ordering::Relaxed);
    })
    .await
    .unwrap();
    assert_eq!(bytes, b"installer");
    assert_eq!(seen.load(std::sync::atomic::Ordering::Relaxed), 9);

    let wrong = releases::download(&asset(&"0".repeat(64)), |_| {}).await;
    assert!(matches!(wrong, Err(Error::Damaged(_))));
}
