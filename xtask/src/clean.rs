//! `clean`: keeps the build folders from growing without end (docs/14 §14.8).
//!
//! Cargo never deletes a build it no longer needs. In the shared build
//! folder every worktree, branch and feature set leaves its own copy of our
//! crates (`build/<crate>/<hash>/`, `incremental/<crate>-<hash>/`), a few
//! hundred MB each, so it reached ~100 GB in five days. This keeps the newest
//! few of each and removes the `target/` of worktrees nobody has built in a
//! week. Whatever it removes, the next build that needs it compiles again.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Builds kept per crate: more than the worktrees busy at once, so an active
/// session rarely loses its own.
const KEEP: usize = 8;
/// A worktree whose `target/` has not changed for this long loses it.
const IDLE: Duration = Duration::from_hours(7 * 24);

/// Removes old builds; the number of folders removed.
pub(crate) fn run() -> Result<usize, String> {
    let main = main_checkout()?;
    let mut removed = 0;
    let worktrees = main.join(".claude").join("worktrees");
    for entry in fs::read_dir(&worktrees).into_iter().flatten().flatten() {
        let target = entry.path().join("target");
        if !target.is_dir() {
            continue;
        }
        if newest(&target, 3).elapsed().unwrap_or_default() > IDLE {
            removed += usize::from(remove(&target));
        } else {
            removed += prune_tree(&target, 3);
        }
    }
    removed += prune_tree(&main.join("target"), 3);
    Ok(removed)
}

/// The main checkout, also when run from a worktree: the folder above the
/// shared `.git`.
fn main_checkout() -> Result<PathBuf, String> {
    let common = super::output(
        "git",
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )
    .ok_or("git rev-parse failed: run this inside the Koi checkout")?;
    Path::new(common.trim())
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| format!("no folder above {}", common.trim()))
}

/// Prunes every `build/` and `incremental/` folder up to `depth` below `dir`.
fn prune_tree(dir: &Path, depth: usize) -> usize {
    let mut removed = 0;
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        match entry.file_name().to_str() {
            // build/<crate>/<hash>/: cargo's build-dir layout (1.91 on).
            Some("build") => {
                for unit in fs::read_dir(&path).into_iter().flatten().flatten() {
                    let hashes = dirs(&unit.path())
                        .into_iter()
                        .filter(|d| is_hash(d))
                        .collect();
                    removed += keep_newest(hashes);
                }
                // A worktree's own build-dir may itself be called `build/`.
                if depth > 1 {
                    removed += prune_tree(&path, depth - 1);
                }
            }
            // incremental/<crate>-<hash>/
            Some("incremental") => {
                let mut groups: Vec<(String, Vec<PathBuf>)> = Vec::new();
                for d in dirs(&path) {
                    let name = file_name(&d);
                    let krate = name.rsplit_once('-').map_or(name, |(k, _)| k).to_owned();
                    match groups.iter_mut().find(|(k, _)| *k == krate) {
                        Some((_, ds)) => ds.push(d),
                        None => groups.push((krate, vec![d])),
                    }
                }
                removed += groups
                    .into_iter()
                    .map(|(_, ds)| keep_newest(ds))
                    .sum::<usize>();
            }
            _ if depth > 1 => removed += prune_tree(&path, depth - 1),
            _ => {}
        }
    }
    removed
}

/// Removes all but the [`KEEP`] most recently changed of `builds`.
fn keep_newest(mut builds: Vec<PathBuf>) -> usize {
    if builds.len() <= KEEP {
        return 0;
    }
    builds.sort_by_key(|d| std::cmp::Reverse(newest(d, 1)));
    builds.drain(KEEP..).filter(|d| remove(d)).count()
}

/// The latest change to `dir` or anything up to `depth` below it.
fn newest(dir: &Path, depth: usize) -> SystemTime {
    let mut latest = modified(dir);
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        latest = latest.max(if depth > 1 && path.is_dir() {
            newest(&path, depth - 1)
        } else {
            modified(&path)
        });
    }
    latest
}

fn modified(path: &Path) -> SystemTime {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .unwrap_or(SystemTime::UNIX_EPOCH)
}

fn dirs(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect()
}

fn file_name(path: &Path) -> &str {
    path.file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
}

/// Cargo's 16-hex-digit unit hash, so only its build folders are touched.
fn is_hash(path: &Path) -> bool {
    let name = file_name(path);
    name.len() == 16 && name.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Deletes `dir`; a folder in use (a running build or Koi) is left for next time.
fn remove(dir: &Path) -> bool {
    match fs::remove_dir_all(dir) {
        Ok(()) => true,
        Err(error) => {
            eprintln!("  kept {} ({error})", dir.display());
            false
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_newest_builds_of_each_crate() {
        let root = std::env::temp_dir().join(format!("koi-clean-{}", std::process::id()));
        let unit = root.join("debug").join("build").join("koi");
        for i in 0..KEEP + 3 {
            fs::create_dir_all(unit.join(format!("{i:016x}"))).unwrap();
            std::thread::sleep(Duration::from_millis(20));
        }
        fs::create_dir_all(unit.join("not-a-hash")).unwrap();
        let inc = root.join("debug").join("incremental");
        for i in 0..KEEP + 2 {
            fs::create_dir_all(inc.join(format!("koi-{i}"))).unwrap();
            std::thread::sleep(Duration::from_millis(20));
        }
        fs::create_dir_all(inc.join("api-0")).unwrap();

        assert_eq!(prune_tree(&root, 3), 5);
        assert!(!unit.join(format!("{:016x}", 0)).exists(), "oldest removed");
        assert!(
            unit.join(format!("{:016x}", KEEP + 2)).exists(),
            "newest kept"
        );
        assert!(unit.join("not-a-hash").exists());
        assert!(!inc.join("koi-0").exists());
        assert!(
            inc.join("api-0").exists(),
            "another crate's only build kept"
        );
        fs::remove_dir_all(&root).unwrap();
    }
}
