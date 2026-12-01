//! The pictures kept on disk between runs, so a poster seen once isn't
//! fetched again at every start, and the server isn't asked for the same
//! hundreds of pictures each time Home opens.
//!
//! Each picture is the bytes the server sent (`<name>.img`) beside a small
//! note (`<name>.meta`): the image tag it was asked for with, and the
//! `ETag` and `Last-Modified` the server answered with. A picture asked for
//! with the same tag is the same picture — Jellyfin changes the tag when
//! the image changes — so it is used without asking. Without a tag, the
//! server is asked whether it changed, with those two (a 304 costs a header).
//! Everything here blocks: the blocking pool only.

#![expect(
    clippy::disallowed_methods,
    reason = "the blocking pool only: each function starts with `must_not_block`"
)]

use std::path::Path;
use std::time::SystemTime;

use api::Validators;

/// How much the folder may hold; the oldest go first ([`prune`]).
pub(super) const MOST_BYTES: u64 = 512 * 1024 * 1024;

/// A picture as it was kept.
pub(super) struct Kept {
    pub(super) bytes: Vec<u8>,
    /// The tag it was fetched with.
    pub(super) tag: Option<String>,
    pub(super) validators: Validators,
}

/// A stable name for `key` (FNV-1a: `DefaultHasher` may change between
/// Rust versions, which would orphan the folder).
fn name(key: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in key.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// What was kept for `key`, if anything readable.
pub(super) fn read(dir: &Path, key: &str) -> Option<Kept> {
    crate::ui_thread::must_not_block("reading a kept picture");
    let name = name(key);
    let bytes = std::fs::read(dir.join(format!("{name}.img"))).ok()?;
    let meta = std::fs::read_to_string(dir.join(format!("{name}.meta"))).ok()?;
    let mut kept = Kept {
        bytes,
        tag: None,
        validators: Validators::default(),
    };
    for line in meta.lines() {
        let Some((field, value)) = line.split_once('=') else {
            continue;
        };
        let value = Some(value.to_owned()).filter(|v| !v.is_empty());
        match field {
            "tag" => kept.tag = value,
            "etag" => kept.validators.etag = value,
            "modified" => kept.validators.last_modified = value,
            _ => {}
        }
    }
    Some(kept)
}

/// Keeps `bytes` as `key`'s picture. A failure only costs the next fetch.
pub(super) fn write(dir: &Path, key: &str, bytes: &[u8], tag: Option<&str>, known: &Validators) {
    crate::ui_thread::must_not_block("keeping a picture");
    if let Err(error) = try_write(dir, key, bytes, tag, known) {
        tracing::debug!(%error, "couldn't keep a picture");
    }
}

fn try_write(
    dir: &Path,
    key: &str,
    bytes: &[u8],
    tag: Option<&str>,
    known: &Validators,
) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let name = name(key);
    let meta = format!(
        "tag={}\netag={}\nmodified={}\n",
        tag.unwrap_or_default(),
        known.etag.as_deref().unwrap_or_default(),
        known.last_modified.as_deref().unwrap_or_default(),
    );
    // The picture goes first, under another name until whole: a half-written
    // one must never be read as a picture.
    let part = dir.join(format!("{name}.part"));
    std::fs::write(&part, bytes)?;
    std::fs::rename(&part, dir.join(format!("{name}.img")))?;
    std::fs::write(dir.join(format!("{name}.meta")), meta)
}

/// Notes that `key`'s picture was just confirmed, so pruning treats it as
/// recent.
pub(super) fn touch(dir: &Path, key: &str) {
    crate::ui_thread::must_not_block("touching a kept picture");
    let path = dir.join(format!("{}.img", name(key)));
    if let Ok(file) = std::fs::File::options().write(true).open(path) {
        let _ = file.set_modified(SystemTime::now());
    }
}

/// Removes the oldest pictures until the folder holds at most `most` bytes.
pub(super) fn prune(dir: &Path, most: u64) {
    crate::ui_thread::must_not_block("pruning kept pictures");
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut pictures: Vec<(SystemTime, u64, std::path::PathBuf)> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.path().extension().is_some_and(|e| e == "img"))
        .filter_map(|entry| {
            let meta = entry.metadata().ok()?;
            Some((meta.modified().ok()?, meta.len(), entry.path()))
        })
        .collect();
    let mut total: u64 = pictures.iter().map(|(_, len, _)| len).sum();
    if total <= most {
        return;
    }
    pictures.sort_by_key(|(modified, _, _)| *modified);
    for (_, len, path) in pictures {
        if total <= most {
            break;
        }
        let _ = std::fs::remove_file(path.with_extension("meta"));
        if std::fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(len);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_picture_comes_back_with_what_the_server_said() {
        let dir = tempfile_dir("kept");
        let known = Validators {
            etag: Some("\"abc\"".to_owned()),
            last_modified: Some("Mon, 01 Jan 2024 00:00:00 GMT".to_owned()),
        };
        write(&dir, "item|Primary|320", b"pixels", Some("t1"), &known);
        let kept = read(&dir, "item|Primary|320").expect("kept");
        assert_eq!(kept.bytes, b"pixels");
        assert_eq!(kept.tag.as_deref(), Some("t1"));
        assert_eq!(kept.validators, known);
        assert!(read(&dir, "another").is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn pruning_removes_the_oldest_first() {
        let dir = tempfile_dir("prune");
        write(&dir, "old", &[0; 100], None, &Validators::default());
        let old = dir.join(format!("{}.img", name("old")));
        let file = std::fs::File::options()
            .write(true)
            .open(&old)
            .expect("open");
        file.set_modified(SystemTime::UNIX_EPOCH).expect("time");
        write(&dir, "new", &[0; 100], None, &Validators::default());
        prune(&dir, 150);
        assert!(read(&dir, "old").is_none());
        assert!(read(&dir, "new").is_some());
        let _ = std::fs::remove_dir_all(dir);
    }

    fn tempfile_dir(what: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("koi-image-disk-{what}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }
}
