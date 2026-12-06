//! Koi's own releases on GitHub: which is the newest, and
//! downloading its Windows installer.
//!
//! Nothing here is Jellyfin: it sits in this crate because this is where the
//! app's HTTP lives. It has its own [`Error`], so the Jellyfin errors the app
//! matches on stay as they are.

use std::time::Duration;

use serde::Deserialize;

/// GitHub's API, as the app reaches it. Tests point the calls elsewhere.
pub const GITHUB_API: &str = "https://api.github.com";
/// How an installer asset is named: `Koi-Setup-<version>-<arch>.exe`, the
/// architecture this build is for (`x64`, `arm64`). Releases from before
/// there were two have no `-<arch>`, and are x64.
const INSTALLER_PREFIX: &str = "Koi-Setup-";
const INSTALLER_SUFFIX: &str = ".exe";
#[cfg(target_arch = "aarch64")]
const ARCH: &str = "arm64";
#[cfg(not(target_arch = "aarch64"))]
const ARCH: &str = "x64";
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

/// Which releases a user is offered (Settings → Updates).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    /// Releases only: tags `vX.Y.Z`.
    #[default]
    Stable,
    /// Releases and the nightly betas built from `main` (pre-releases
    /// `vX.Y.Z-<commit>`), whichever is newer.
    Beta,
}

/// A version number, `major.minor.patch` (semantic versioning), maybe a
/// beta: `0.0.2-a1b2c3d`, the release it leads to and the commit it was built
/// from. `0.1` reads as `0.1.0`, and a leading `v` is allowed (tags are
/// `v0.1.0`).
///
/// A beta sorts after the release before it and before the release it leads
/// to: `0.0.1 < 0.0.2-a1b2c3d < 0.0.2`. Two betas of one version have no
/// order of their own — a commit hash isn't one — so which is newer comes
/// from when they were published ([`newer_release`]).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
    /// A beta's commit, `None` for a release.
    pub commit: Option<String>,
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (&self.commit, &other.commit) {
                (None, None) => std::cmp::Ordering::Equal,
                // The release is newer than its betas.
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (Some(_), None) => std::cmp::Ordering::Less,
                // Not newer or older: only told apart. Use
                // [`newer_release`] to pick between betas.
                (Some(a), Some(b)) => a.cmp(b),
            })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Version {
    /// Reads `text` as a version, or `None`. A pre-release other than a
    /// beta's commit hash (`0.2.0-rc.1`) reads as `None`.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let text = text.strip_prefix(['v', 'V']).unwrap_or(text);
        let (text, commit) = match text.split_once('-') {
            Some((release, commit)) => {
                let hash = commit.len() >= 7
                    && commit
                        .chars()
                        .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase());
                if !hash {
                    return None;
                }
                (release, Some(commit.to_owned()))
            }
            None => (text, None),
        };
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
            commit,
        };
        parts.next().is_none().then_some(version)
    }

    /// Whether this is a beta.
    pub fn is_beta(&self) -> bool {
        self.commit.is_some()
    }

    fn release_part(&self) -> (u32, u32, u32) {
        (self.major, self.minor, self.patch)
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        match &self.commit {
            Some(commit) => write!(f, "-{commit}"),
            None => Ok(()),
        }
    }
}

/// The newest release, as far as updating is concerned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    /// When it was published (RFC 3339, UTC: sorts as text).
    pub published: String,
    /// The release's page, for the notes.
    pub page: String,
    /// What it changes: the release's description, in GitHub's Markdown.
    pub notes: String,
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
    published_at: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<AssetDto>,
}

#[derive(Clone, Deserialize)]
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

/// The release of `repo` (`owner/name`) on the GitHub API at `api` that a
/// build at version `current` on `channel` should update to, if there is
/// one. `None` when there is none, or none to see (no release yet, or a
/// private repository: GitHub answers both with 404). Never an older
/// version: switching from Beta back to Stable waits for the next release.
///
/// # Errors
/// When GitHub can't be reached, answers otherwise, or the answer doesn't
/// read as releases.
pub async fn update(
    api: &str,
    repo: &str,
    channel: Channel,
    current: &Version,
) -> Result<Option<Release>, Error> {
    let api = api.trim_end_matches('/');
    let Some(dtos) =
        get::<Vec<ReleaseDto>>(&format!("{api}/repos/{repo}/releases?per_page=30")).await?
    else {
        return Ok(None);
    };
    let releases: Vec<Release> = dtos
        .into_iter()
        .filter_map(release)
        .filter(|release| channel == Channel::Beta || !release.version.is_beta())
        .collect();
    Ok(newer_release(releases, current))
}

/// Of `releases`, the newest, if it is newer than `current`. A release beats
/// the betas of its version; between versions the higher wins; between two
/// betas of one version, the one published later (a commit hash has no
/// order).
pub fn newer_release(releases: Vec<Release>, current: &Version) -> Option<Release> {
    let published_current = releases
        .iter()
        .find(|release| &release.version == current)
        .map(|release| release.published.clone());
    let newest = releases.into_iter().max_by(|a, b| {
        a.version
            .release_part()
            .cmp(&b.version.release_part())
            .then_with(|| (!a.version.is_beta()).cmp(&!b.version.is_beta()))
            .then_with(|| a.published.cmp(&b.published))
    })?;
    let newer = match newest.version.release_part().cmp(&current.release_part()) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => match (newest.version.is_beta(), current.is_beta()) {
            (false, true) => true,
            (true | false, false) => false,
            // Two betas: newer if published after this one — or if this one
            // isn't in the list (an older beta since removed, or a local
            // build).
            (true, true) => {
                newest.version != *current
                    && published_current.is_none_or(|published| newest.published > published)
            }
        },
    };
    newer.then_some(newest)
}

/// A JSON file at `url`, as `get` reads it, for other small published
/// files (Koi Enhanced's compatibility list).
pub(crate) async fn get_json<T: serde::de::DeserializeOwned>(
    url: &str,
) -> Result<Option<T>, Error> {
    get(url).await
}

/// GETs `url` from GitHub's API: `None` on 404.
async fn get<T: serde::de::DeserializeOwned>(url: &str) -> Result<Option<T>, Error> {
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
        // GitHub says why (a rate limit, most often): kept in the log.
        let path = response.url().path().to_owned();
        let reason = crate::client::reason_of(&response.text().await.unwrap_or_default());
        tracing::warn!(status = status.as_u16(), %path, %reason, "github: request failed");
        return Err(Error::Http(status.as_u16()));
    }
    response.json().await.map(Some).map_err(Error::Decode)
}

/// A release as the updater sees it: published, with a version it reads
/// (a beta only if GitHub marks it a pre-release, a release only if not).
fn release(dto: ReleaseDto) -> Option<Release> {
    if dto.draft {
        return None;
    }
    let version = Version::parse(&dto.tag_name)?;
    if version.is_beta() != dto.prerelease {
        return None;
    }
    let installers = || {
        dto.assets.iter().filter(|asset| {
            asset.name.starts_with(INSTALLER_PREFIX) && asset.name.ends_with(INSTALLER_SUFFIX)
        })
    };
    let for_this = format!("-{ARCH}{INSTALLER_SUFFIX}");
    let installer = installers()
        .find(|asset| asset.name.ends_with(&for_this))
        .or_else(|| {
            // An older release, without architectures: x64 only.
            installers().find(|asset| ARCH == "x64" && !asset.name.contains("-arm64"))
        })
        .cloned()
        .map(|asset| Asset {
            name: asset.name,
            url: asset.browser_download_url,
            size: asset.size,
            sha256: asset
                .digest
                .and_then(|digest| digest.strip_prefix("sha256:").map(str::to_ascii_lowercase)),
        });
    Some(Release {
        version,
        published: dto.published_at.unwrap_or_default(),
        page: dto.html_url,
        notes: dto.body.unwrap_or_default(),
        installer,
    })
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
        let path = response.url().path().to_owned();
        tracing::warn!(status = response.status().as_u16(), %path, "github: download failed");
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
    fn versions_read_as_tags_are_written_and_betas_sort_between_releases() {
        let v = |text: &str| Version::parse(text).unwrap();
        assert_eq!(v("0.1"), v("0.1.0"));
        assert_eq!(v("v0.1.2").to_string(), "0.1.2");
        assert_eq!(v("v0.0.2-a1b2c3d").commit.as_deref(), Some("a1b2c3d"));
        assert_eq!(v("0.0.2-a1b2c3d").to_string(), "0.0.2-a1b2c3d");
        assert_eq!(Version::parse("0.2.0-rc.1"), None);
        assert_eq!(Version::parse("1"), None);
        assert_eq!(Version::parse("1.2.3.4"), None);
        assert!(v("0.10.0") > v("0.9.9"));
        assert!(v("0.0.1") < v("0.0.2-a1b2c3d"));
        assert!(v("0.0.2-a1b2c3d") < v("0.0.2"));
    }

    /// What a build is offered: never anything older; betas of one version
    /// by when they were published.
    #[test]
    fn an_update_is_only_ever_newer() {
        let release = |tag: &str, published: &str| Release {
            version: Version::parse(tag).unwrap(),
            published: published.to_owned(),
            page: String::new(),
            notes: String::new(),
            installer: None,
        };
        let list = || {
            vec![
                release("0.0.1", "2026-11-28T10:00:00Z"),
                release("0.0.2-aaaaaaa", "2026-11-29T23:00:00Z"),
                release("0.0.2-bbbbbbb", "2026-11-30T23:00:00Z"),
            ]
        };
        let offered = |current: &str| {
            newer_release(list(), &Version::parse(current).unwrap()).map(|r| r.version.to_string())
        };
        assert_eq!(offered("0.0.1").as_deref(), Some("0.0.2-bbbbbbb"));
        assert_eq!(offered("0.0.2-aaaaaaa").as_deref(), Some("0.0.2-bbbbbbb"));
        assert_eq!(offered("0.0.2-bbbbbbb"), None);
        // A beta no longer listed (removed) is older than what is.
        assert_eq!(offered("0.0.2-1234567").as_deref(), Some("0.0.2-bbbbbbb"));
        // A release beats its betas; nothing older is offered.
        let mut with_release = list();
        with_release.push(release("0.0.2", "2026-12-01T12:00:00Z"));
        assert_eq!(
            newer_release(with_release, &Version::parse("0.0.2-bbbbbbb").unwrap())
                .map(|r| r.version.to_string())
                .as_deref(),
            Some("0.0.2")
        );
        assert_eq!(
            newer_release(
                vec![release("0.0.1", "x")],
                &Version::parse("0.0.2-bbbbbbb").unwrap()
            ),
            None
        );
    }
}
