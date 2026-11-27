//! Koi's own releases on GitHub (features/0019): which is the newest, and
//! downloading its Windows installer.
//!
//! Nothing here is Jellyfin: it sits in this crate because this is where the
//! app's HTTP lives. It has its own [`Error`], so the Jellyfin errors the app
//! matches on stay as they are.

use std::time::Duration;

use serde::Deserialize;

/// GitHub's API, as the app reaches it. Tests point the calls elsewhere.
pub const GITHUB_API: &str = "https://api.github.com";
/// How an installer asset is named: `Koi-Setup-<version>.exe`.
const INSTALLER_PREFIX: &str = "Koi-Setup-";
const INSTALLER_SUFFIX: &str = ".exe";
/// Who is asking — GitHub turns away requests without a user agent. Generic
/// on purpose: it says what the request is, not who sends it.
const USER_AGENT: &str = concat!("Koi-updater/", env!("CARGO_PKG_VERSION"));
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const CHECK_TIMEOUT: Duration = Duration::from_secs(20);
/// An installer is a few tens of megabytes; on a slow line that takes a while.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_mins(15);

/// What can go wrong checking for or downloading an update.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// GitHub could not be reached, or the transfer broke off.
    #[error("could not reach GitHub")]
    Network(#[source] reqwest::Error),
    /// GitHub answered with an unexpected status.
    #[error("GitHub answered HTTP {0}")]
    Http(u16),
    /// The answer was not the release description expected.
    #[error("could not read GitHub's answer")]
    Decode(#[source] reqwest::Error),
    /// The download is not the file the release describes.
    #[error("the download is damaged ({0})")]
    Damaged(&'static str),
}

/// A version number, `major.minor.patch`. `0.1` reads as `0.1.0`, and a
/// leading `v` is allowed (tags are often `v0.1.0`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl Version {
    /// Reads `text` as a version, or `None`. A pre-release (`0.2.0-beta`)
    /// is not a version to update to, and reads as `None`.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let text = text.strip_prefix(['v', 'V']).unwrap_or(text);
        let mut parts = text.split('.');
        let mut next = |required: bool| match parts.next() {
            Some(part) => part.parse::<u32>().ok(),
            None if required => None,
            None => Some(0),
        };
        let version = Self {
            major: next(true)?,
            minor: next(true)?,
            patch: next(false)?,
        };
        parts.next().is_none().then_some(version)
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// The newest release, as far as updating is concerned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    /// The release's page, for the notes.
    pub page: String,
    /// Its Windows installer, if it has one.
    pub installer: Option<Asset>,
}

/// One downloadable file of a release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
    /// The file's SHA-256 in hex, when GitHub gives it.
    pub sha256: Option<String>,
}

#[derive(Deserialize)]
struct ReleaseDto {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<AssetDto>,
}

#[derive(Deserialize)]
struct AssetDto {
    name: String,
    browser_download_url: String,
    size: u64,
    /// `sha256:<hex>`.
    digest: Option<String>,
}

fn client(timeout: Duration) -> Result<reqwest::Client, Error> {
    crate::client::install_crypto_provider();
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(timeout)
        .build()
        .map_err(Error::Network)
}

/// The newest published release of `repo` (`owner/name`) on the GitHub API
/// at `api`. `None` when there is none to see: no release yet, or a private
/// repository (GitHub answers both with 404).
///
/// # Errors
/// When GitHub can't be reached, answers otherwise, or the answer doesn't
/// read as a release.
pub async fn latest(api: &str, repo: &str) -> Result<Option<Release>, Error> {
    let url = format!("{}/repos/{repo}/releases/latest", api.trim_end_matches('/'));
    let response = client(CHECK_TIMEOUT)?
        .get(url)
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .send()
        .await
        .map_err(Error::Network)?;
    let status = response.status();
    if status == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !status.is_success() {
        return Err(Error::Http(status.as_u16()));
    }
    let release: ReleaseDto = response.json().await.map_err(Error::Decode)?;
    if release.draft || release.prerelease {
        return Ok(None);
    }
    let Some(version) = Version::parse(&release.tag_name) else {
        return Ok(None);
    };
    let installer = release
        .assets
        .into_iter()
        .find(|asset| {
            asset.name.starts_with(INSTALLER_PREFIX) && asset.name.ends_with(INSTALLER_SUFFIX)
        })
        .map(|asset| Asset {
            name: asset.name,
            url: asset.browser_download_url,
            size: asset.size,
            sha256: asset
                .digest
                .and_then(|digest| digest.strip_prefix("sha256:").map(str::to_ascii_lowercase)),
        });
    Ok(Some(Release {
        version,
        page: release.html_url,
        installer,
    }))
}

/// Downloads `asset`, telling `progress` how many bytes have arrived so far,
/// and checks it is the file the release describes — its size, and its
/// SHA-256 when known.
///
/// # Errors
/// When the transfer fails, or what arrived is not that file.
pub async fn download(asset: &Asset, progress: impl Fn(u64)) -> Result<Vec<u8>, Error> {
    let mut response = client(DOWNLOAD_TIMEOUT)?
        .get(&asset.url)
        .send()
        .await
        .map_err(Error::Network)?;
    if !response.status().is_success() {
        return Err(Error::Http(response.status().as_u16()));
    }
    let mut bytes = Vec::with_capacity(usize::try_from(asset.size).unwrap_or(0));
    while let Some(chunk) = response.chunk().await.map_err(Error::Network)? {
        bytes.extend_from_slice(&chunk);
        if bytes.len() as u64 > asset.size {
            return Err(Error::Damaged("larger than expected"));
        }
        progress(bytes.len() as u64);
    }
    if bytes.len() as u64 != asset.size {
        return Err(Error::Damaged("smaller than expected"));
    }
    if let Some(expected) = &asset.sha256
        && sha256_hex(&bytes) != *expected
    {
        return Err(Error::Damaged("checksum mismatch"));
    }
    Ok(bytes)
}

fn sha256_hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let digest = ring::digest::digest(&ring::digest::SHA256, bytes);
    digest
        .as_ref()
        .iter()
        .fold(String::with_capacity(64), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_read_as_tags_are_written() {
        let v = |major, minor, patch| Version {
            major,
            minor,
            patch,
        };
        assert_eq!(Version::parse("0.1"), Some(v(0, 1, 0)));
        assert_eq!(Version::parse("v0.1.2"), Some(v(0, 1, 2)));
        assert_eq!(Version::parse(" 1.10.0 "), Some(v(1, 10, 0)));
        assert_eq!(Version::parse("0.2.0-beta"), None);
        assert_eq!(Version::parse("1"), None);
        assert_eq!(Version::parse("1.2.3.4"), None);
        assert!(v(0, 10, 0) > v(0, 9, 9));
        assert_eq!(v(0, 1, 0).to_string(), "0.1.0");
    }

    #[test]
    fn the_checksum_is_sha256_in_lowercase_hex() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
