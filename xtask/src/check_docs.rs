//! `check-docs`: keeps the docs and comments from pointing at things that
//! go stale.
//!
//! - A Markdown link to a file must reach a file that exists, and a link to
//!   a heading (`file.md#heading`) a heading that exists.
//! - Nothing in the repository points at a numbered doc, a feature file, a
//!   decision record or a lessons-log entry. Those were deleted because they
//!   went stale; a comment says its reason itself.

use std::fs;
use std::path::{Path, PathBuf};

/// Folders never looked in: build output, downloads, git, other worktrees.
const SKIP_DIRS: &[&str] = &["target", "vendor", ".git", "worktrees", "node_modules"];

/// Files looked in.
const EXTENSIONS: &[&str] = &["rs", "toml", "md", "yml", "yaml", "iss"];

/// This file names the pointers it looks for, so it is left out.
const ITSELF: &str = "check_docs.rs";

/// One problem, as `path:line: message`.
pub(crate) struct Problem {
    path: PathBuf,
    line: usize,
    message: String,
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}: {}", self.path.display(), self.line, self.message)
    }
}

/// Every problem under `root`.
pub(crate) fn check(root: &Path) -> Vec<Problem> {
    let mut files = Vec::new();
    collect(root, &mut files);
    files.sort();
    let mut problems = Vec::new();
    for file in &files {
        let Ok(text) = fs::read_to_string(file) else {
            continue;
        };
        let shown = file.strip_prefix(root).unwrap_or(file).to_path_buf();
        for (index, line) in text.lines().enumerate() {
            if let Some(what) = stale_pointer(line) {
                problems.push(Problem {
                    path: shown.clone(),
                    line: index + 1,
                    message: format!("points at {what}; say the reason here instead"),
                });
            }
        }
        if file.extension().is_some_and(|e| e == "md") {
            check_links(file, &shown, &text, &mut problems);
        }
    }
    problems
}

fn collect(dir: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if path.is_dir() {
            if !SKIP_DIRS.contains(&name.as_ref()) {
                collect(&path, files);
            }
        } else if name != ITSELF
            && path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| EXTENSIONS.contains(&e))
        {
            files.push(path);
        }
    }
}

/// A marker, what must follow it, and what it points at.
type Kind = (&'static str, fn(&str) -> bool, &'static str);

/// What kind of stale pointer `line` holds, if any.
fn stale_pointer(line: &str) -> Option<&'static str> {
    let kinds: [Kind; 5] = [
        ("features/", starts_with_digit, "a feature file"),
        ("ADR-", starts_with_digit, "a decision record"),
        ("docs/decisions", |_| true, "a decision record"),
        ("docs/", two_digits, "a numbered doc"),
        ("L-0", three_digits, "a lessons-log entry"),
    ];
    for (marker, then, what) in kinds {
        let mut rest = line;
        while let Some(at) = rest.find(marker) {
            let after = &rest[at + marker.len()..];
            if then(after) {
                return Some(what);
            }
            rest = after;
        }
    }
    None
}

fn starts_with_digit(s: &str) -> bool {
    s.chars().next().is_some_and(|c| c.is_ascii_digit())
}

fn two_digits(s: &str) -> bool {
    let mut chars = s.chars();
    chars.next().is_some_and(|c| c.is_ascii_digit())
        && chars.next().is_some_and(|c| c.is_ascii_digit())
}

fn three_digits(s: &str) -> bool {
    s.len() >= 3 && s.as_bytes()[..3].iter().all(u8::is_ascii_digit)
}

/// Checks every inline link in a Markdown file outside code blocks.
fn check_links(file: &Path, shown: &Path, text: &str, problems: &mut Vec<Problem>) {
    let dir = file.parent().unwrap_or(Path::new("."));
    let mut fenced = false;
    for (index, line) in text.lines().enumerate() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let mut rest = line;
        while let Some(at) = rest.find("](") {
            let after = &rest[at + 2..];
            let Some(end) = after.find(')') else {
                break;
            };
            let target = after[..end].split_whitespace().next().unwrap_or("");
            if let Some(message) = broken(dir, file, target) {
                problems.push(Problem {
                    path: shown.to_path_buf(),
                    line: index + 1,
                    message,
                });
            }
            rest = &after[end..];
        }
    }
}

/// Why `target`, linked from `file`, leads nowhere, if it does.
fn broken(dir: &Path, file: &Path, target: &str) -> Option<String> {
    if target.is_empty() || target.contains("://") || target.starts_with("mailto:") {
        return None;
    }
    let (path, anchor) = match target.split_once('#') {
        Some((path, anchor)) => (path, Some(anchor)),
        None => (target, None),
    };
    let linked = if path.is_empty() {
        file.to_path_buf()
    } else {
        dir.join(path)
    };
    if !linked.exists() {
        return Some(format!("link to {target}: no such file"));
    }
    let anchor = anchor.filter(|a| !a.is_empty())?;
    if linked.extension().is_none_or(|e| e != "md") {
        return None;
    }
    let text = fs::read_to_string(&linked).ok()?;
    if headings(&text).iter().any(|slug| slug == anchor) {
        None
    } else {
        Some(format!("link to {target}: no such heading"))
    }
}

/// The anchors GitHub gives a Markdown file's headings.
fn headings(text: &str) -> Vec<String> {
    let mut slugs: Vec<String> = Vec::new();
    let mut fenced = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced || !line.starts_with('#') {
            continue;
        }
        let title = line.trim_start_matches('#');
        if !title.starts_with(' ') {
            continue;
        }
        let slug = slug(title.trim());
        let seen = slugs.iter().filter(|s| **s == slug).count();
        slugs.push(slug.clone());
        if seen > 0 {
            slugs.push(format!("{slug}-{seen}"));
        }
    }
    slugs
}

/// GitHub's heading anchor: lower case, punctuation dropped, spaces as `-`.
fn slug(title: &str) -> String {
    title
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{slug, stale_pointer};

    #[test]
    fn it_finds_pointers_to_deleted_docs() {
        assert!(stale_pointer("see features/0021 for why").is_some());
        assert!(stale_pointer("(ADR-0006)").is_some());
        assert!(stale_pointer("docs/13 L-0046").is_some());
        assert!(stale_pointer("the lesson L-0010").is_some());
        assert!(stale_pointer("docs/design-system.md and features/ in general").is_none());
    }

    #[test]
    fn heading_anchors_match_githubs() {
        assert_eq!(slug("5. Plans, notes and docs"), "5-plans-notes-and-docs");
        assert_eq!(
            slug("`.cargo/config.toml` (gitignored, per machine)"),
            "cargoconfigtoml-gitignored-per-machine"
        );
    }
}
