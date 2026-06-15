//! Server-URL hygiene: turning user input into ordered base URLs to probe, and
//! building endpoint URLs that preserve any reverse-proxy base path
//! (`docs/04 §4.2`). Pure logic — no I/O — so it is unit-tested directly.

use url::Url;

use crate::error::{Error, Result};

/// Parse user input into the ordered list of base URLs to probe.
///
/// - With an explicit `http`/`https` scheme: that single candidate, as-is.
/// - Without a scheme: `https` first, then `http` (self-hosters often run plain
///   http on `:8096`).
///
/// Any base path (e.g. `/jellyfin` behind a reverse proxy) and port are
/// preserved.
pub(crate) fn candidate_base_urls(input: &str) -> Result<Vec<Url>> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(Error::InvalidUrl("the server address is empty".to_owned()));
    }

    let has_scheme = trimmed.starts_with("http://") || trimmed.starts_with("https://");
    let raw_candidates = if has_scheme {
        vec![trimmed.to_owned()]
    } else {
        vec![format!("https://{trimmed}"), format!("http://{trimmed}")]
    };

    let mut urls = Vec::with_capacity(raw_candidates.len());
    for raw in raw_candidates {
        let url = Url::parse(&raw).map_err(|e| Error::InvalidUrl(format!("{raw}: {e}")))?;
        if !matches!(url.scheme(), "http" | "https") {
            return Err(Error::InvalidUrl(format!(
                "unsupported URL scheme `{}`",
                url.scheme()
            )));
        }
        if url.host_str().is_none() {
            return Err(Error::InvalidUrl(format!("`{trimmed}` has no host")));
        }
        urls.push(url);
    }
    Ok(urls)
}

/// Build an endpoint URL from a validated base, preserving the base path and
/// trimming any trailing slash before appending `path` (which must start `/`).
pub(crate) fn endpoint_url(base: &Url, path: &str) -> Url {
    debug_assert!(path.starts_with('/'), "endpoint path must start with `/`");
    let base_path = base.path().trim_end_matches('/');
    let mut url = base.clone();
    url.set_path(&format!("{base_path}{path}"));
    url
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bare_host_tries_https_then_http() {
        let urls = candidate_base_urls("my.server:8096").unwrap();
        let serialized: Vec<&str> = urls.iter().map(Url::as_str).collect();
        assert_eq!(
            serialized,
            ["https://my.server:8096/", "http://my.server:8096/"]
        );
    }

    #[test]
    fn explicit_scheme_is_respected_as_single_candidate() {
        let urls = candidate_base_urls("http://host/jellyfin").unwrap();
        assert_eq!(urls.len(), 1);
        assert_eq!(urls[0].as_str(), "http://host/jellyfin");
    }

    #[test]
    fn whitespace_and_empty_input_are_rejected() {
        assert!(matches!(
            candidate_base_urls("   "),
            Err(Error::InvalidUrl(_))
        ));
    }

    #[test]
    fn endpoint_preserves_base_path_and_trims_trailing_slash() {
        let base = Url::parse("https://host/jellyfin/").unwrap();
        assert_eq!(
            endpoint_url(&base, "/System/Info/Public").as_str(),
            "https://host/jellyfin/System/Info/Public"
        );
    }

    #[test]
    fn endpoint_on_root_base_has_no_double_slash() {
        let base = Url::parse("https://host:8096").unwrap();
        assert_eq!(
            endpoint_url(&base, "/System/Info/Public").as_str(),
            "https://host:8096/System/Info/Public"
        );
    }
}
