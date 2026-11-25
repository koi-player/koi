//! POC: resolving a Jellyfin `RemoteTrailers` (`YouTube`) URL to a direct,
//! playable stream URL via the user's local `yt-dlp` install.
//!
//! features/0006 "Session 5": the owner's library has real trailers for
//! every sampled movie, but Jellyfin only ever stores them as
//! `RemoteTrailers` (plain `youtube.com/watch?v=...` links) — there are no
//! `LocalTrailers` at all. MPV can't play a `YouTube` page URL directly, so
//! something has to resolve it to an actual media URL first. Research ruled
//! out both "do nothing" (there'd be no trailers at all) and a from-scratch
//! Jellyfin server plugin (the one prior-art plugin doing this server-side,
//! `TMDb` Trailers, is currently broken against `YouTube`'s own anti-bot
//! changes) — `yt-dlp` itself is the best-maintained resolver available
//! (near-daily upstream updates to keep up with `YouTube`). This module shells
//! out to it locally as a proof of concept before deciding whether
//! resolution ever moves server-side.
//!
//! **Known POC-level limitations, not yet addressed:**
//! - Requires `yt-dlp` (and, as of late 2026, a JS runtime it shells out to
//!   in turn — confirmed working with `deno`) on the user's own `PATH`. No
//!   bundling, no "please install this" UI if it's missing — it just quietly
//!   yields `None` and the trailer preview never appears.
//! - No caching: every card open re-invokes `yt-dlp`, which takes real
//!   wall-clock time (a subprocess spawn + yt-dlp's own extraction work).
//! - The resolved URL's `User-Agent` must be threaded through to MPV
//!   (confirmed via `ffprobe` during the POC: the same googlevideo.com URL
//!   returns 403 without it) — see `player::load_with_user_agent`.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use serde::Deserialize;

/// A trailer resolved to an actual playable stream.
#[derive(Clone)]
pub(crate) struct ResolvedTrailer {
    pub(crate) url: String,
    /// Must be set as MPV's own `user-agent` before loading `url` — the
    /// resolved googlevideo.com URL 403s without a matching one.
    pub(crate) user_agent: String,
}

#[derive(Deserialize)]
struct YtDlpInfo {
    url: Option<String>,
    http_headers: Option<HttpHeaders>,
}

#[derive(Deserialize)]
struct HttpHeaders {
    #[serde(rename = "User-Agent")]
    user_agent: Option<String>,
}

/// Blocking (spawns and waits on the `yt-dlp` subprocess) — always run this
/// via `tokio::task::spawn_blocking`, never on the UI thread.
///
/// `None` on *any* failure (no `yt-dlp` on `PATH`, no JS runtime available,
/// a `YouTube` extraction error, malformed output) — callers treat that as
/// "no trailer preview for this item" rather than surfacing an error, since
/// this is inherently a best-effort enhancement over a library that mostly
/// doesn't have local trailers at all.
#[expect(
    clippy::disallowed_methods,
    reason = "runs on tokio's blocking pool (`spawn_blocking` in `library::select_card`); `must_not_block` below enforces it"
)]
pub(crate) fn resolve(youtube_url: &str) -> Option<ResolvedTrailer> {
    crate::ui_thread::must_not_block("running yt-dlp");
    // The URL comes from the server's metadata, not from us: only a plain
    // YouTube link is handed on, and after `--`, so nothing in it can be
    // read as one of yt-dlp's options (`--exec`, `--config-location`, …;
    // docs/16 §16.3).
    if !is_youtube(youtube_url) {
        tracing::warn!(youtube_url, "trailer: not a YouTube link; not resolving it");
        return None;
    }
    tracing::info!(youtube_url, "trailer: resolving via yt-dlp");
    let output = match std::process::Command::new("yt-dlp")
        .args(["-f", "best[ext=mp4]/best", "-j", "--", youtube_url])
        .output()
    {
        Ok(output) => output,
        Err(error) => {
            tracing::warn!(youtube_url, %error, "trailer: failed to spawn yt-dlp (not on PATH?)");
            return None;
        }
    };
    if !output.status.success() {
        tracing::warn!(
            youtube_url,
            stderr = %String::from_utf8_lossy(&output.stderr),
            "trailer: yt-dlp resolution failed"
        );
        return None;
    }
    let info: YtDlpInfo = match serde_json::from_slice(&output.stdout) {
        Ok(info) => info,
        Err(error) => {
            tracing::warn!(youtube_url, %error, "trailer: couldn't parse yt-dlp's output");
            return None;
        }
    };
    let Some(url) = info.url else {
        tracing::warn!(youtube_url, "trailer: yt-dlp reported no stream url");
        return None;
    };
    let user_agent = info
        .http_headers
        .and_then(|headers| headers.user_agent)
        .unwrap_or_default();
    tracing::info!(youtube_url, resolved_url = %url, "trailer: resolved");
    Some(ResolvedTrailer { url, user_agent })
}

/// Try each of `urls` in order, returning the first one that actually
/// resolves. A given trailer upload is frequently geo-blocked for a
/// specific region — confirmed live against the real library: most of its
/// Hunger Games trailers fail with "The uploader has not made this video
/// available in your country", while others (e.g. "The Possession") resolve
/// fine — so falling through the whole list, not just trying the first URL,
/// is what actually gets a trailer to show up for a lot of titles.
pub(crate) fn resolve_any(urls: &[String]) -> Option<ResolvedTrailer> {
    tracing::info!(count = urls.len(), "trailer: trying trailer urls");
    let resolved = urls.iter().find_map(|url| resolve(url));
    if resolved.is_none() {
        tracing::warn!(
            count = urls.len(),
            "trailer: none of this item's trailers resolved"
        );
    }
    resolved
}

static CACHE: OnceLock<Mutex<HashMap<String, ResolvedTrailer>>> = OnceLock::new();
/// Item ids with a `resolve_any` currently running — see
/// `resolve_any_cached`'s doc comment for why this exists.
static IN_FLIGHT: OnceLock<Mutex<std::collections::HashSet<String>>> = OnceLock::new();

/// Like [`resolve_any`], but remembers a successful resolution per
/// `item_id` for the rest of the process — reopening the same card
/// (closing then clicking it again) previously re-ran the *entire*
/// multi-URL `yt-dlp` dance from scratch every time, which, falling through
/// several geo-blocked URLs first, can easily take 10+ seconds; this is
/// what actually made the preview feel broken during testing even when
/// resolution itself was working (owner, 2026-11-24: "its loading but its
/// not doing anything"). Caveat: a googlevideo.com URL is only valid for a
/// few hours (its own `expire=` parameter) — fine for one sitting, but this
/// cache has no eviction, so a very long-running process could eventually
/// serve a stale, expired URL. Not addressed in this POC.
pub(crate) fn resolve_any_cached(item_id: &str, urls: &[String]) -> Option<ResolvedTrailer> {
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(cached) = cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(item_id)
    {
        tracing::info!(item_id, "trailer: using cached resolution");
        return Some(cached.clone());
    }

    // Guards against a real, observed problem: reopening the same card
    // (or the owner and an automated test both opening it) before the
    // *first* resolution has finished spawns a second, fully independent
    // `resolve_any` — another multi-second `yt-dlp` run that, once it also
    // completes, calls `player::load_with_user_agent` with its own
    // (different-but-valid) resolved URL, racing and re-interrupting
    // whichever one the UI thread had already started loading. Confirmed
    // live this can make mpv/the whole app stop responding under enough
    // concurrent reopens. If another resolution for this exact item is
    // already running, skip this one entirely — the in-flight one will
    // populate the cache for everyone once it finishes.
    let in_flight = IN_FLIGHT.get_or_init(|| Mutex::new(std::collections::HashSet::new()));
    {
        let mut guard = in_flight
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if guard.contains(item_id) {
            tracing::info!(
                item_id,
                "trailer: resolution already in flight for this item, skipping duplicate"
            );
            return None;
        }
        guard.insert(item_id.to_owned());
    }
    let resolved = resolve_any(urls);
    in_flight
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .remove(item_id);

    let resolved = resolved?;
    cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(item_id.to_owned(), resolved.clone());
    Some(resolved)
}

/// Whether `url` is a plain `https` (or `http`) link to `YouTube` — the only
/// kind of trailer link handed to yt-dlp.
fn is_youtube(url: &str) -> bool {
    let Some(rest) = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
    else {
        return false;
    };
    let host = rest
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    // No user info or port games: just the host.
    if host.contains(['@', ':']) || url.chars().any(char::is_whitespace) {
        return false;
    }
    matches!(
        host.as_str(),
        "youtube.com"
            | "www.youtube.com"
            | "m.youtube.com"
            | "youtu.be"
            | "www.youtube-nocookie.com"
    )
}

#[cfg(test)]
mod tests {
    use super::is_youtube;

    #[test]
    fn only_plain_youtube_links_are_handed_on() {
        for good in [
            "https://www.youtube.com/watch?v=abc123",
            "http://youtube.com/watch?v=abc123",
            "https://youtu.be/abc123",
            "https://m.youtube.com/watch?v=abc123&t=10",
        ] {
            assert!(is_youtube(good), "{good}");
        }
        for bad in [
            "--exec=calc.exe",
            "--config-location=C:/evil.conf",
            "-o /tmp/x https://youtube.com/watch?v=a",
            "https://evil.example.com/watch?v=abc",
            "https://youtube.com.evil.example/watch",
            "https://user@youtube.com/watch?v=a",
            "https://youtube.com:8080/watch?v=a",
            "file:///C:/Windows/system.ini",
            "",
        ] {
            assert!(!is_youtube(bad), "{bad}");
        }
    }
}
