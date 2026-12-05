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

/// Files looked in: everything a person or an agent reads before changing
/// something, scripts and examples included.
const EXTENSIONS: &[&str] = &[
    "rs", "toml", "md", "yml", "yaml", "iss", "sh", "ps1", "json", "example",
];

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
        // A Markdown doc may number its own sections; anything else that
        // says `§` points into a doc somewhere else.
        let markdown = file.extension().is_some_and(|e| e == "md");
        for (index, line) in text.lines().enumerate() {
            if let Some(what) = stale_pointer(line, markdown) {
                problems.push(Problem {
                    path: shown.clone(),
                    line: index + 1,
                    message: format!("points at {what}; say the reason here instead"),
                });
            }
        }
        if markdown {
            check_links(root, file, &shown, &text, &mut problems);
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

/// What kind of stale pointer `line` holds, if any. `markdown`: the line is
/// from a Markdown doc, where `§` may be the doc's own section.
fn stale_pointer(line: &str, markdown: bool) -> Option<&'static str> {
    let kinds: [Kind; 8] = [
        ("features/", starts_with_digit, "a feature file"),
        ("ADR-", starts_with_digit, "a decision record"),
        ("docs/decisions", |_| true, "a decision record"),
        ("docs/", two_digits, "a numbered doc"),
        ("doc ", two_digits, "a numbered doc"),
        ("docs ", two_digits, "a numbered doc"),
        ("L-0", three_digits, "a lessons-log entry"),
        (
            "§",
            |s| starts_with_digit(s.trim_start()),
            "a doc's section",
        ),
    ];
    for (marker, then, what) in kinds {
        if markdown && marker == "§" {
            continue;
        }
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

/// Whether `line` opens or closes a fenced code block.
fn is_fence(line: &str) -> bool {
    let line = line.trim_start();
    line.starts_with("```") || line.starts_with("~~~")
}

/// `line` with its inline code spans blanked out, so a link shown as code
/// isn't taken for a link.
fn without_code(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_code = false;
    for c in line.chars() {
        if c == '`' {
            in_code = !in_code;
            out.push(' ');
        } else {
            out.push(if in_code { ' ' } else { c });
        }
    }
    out
}

/// The target of a link whose text after `](` is `after`: up to the `)`
/// that closes it, counting parentheses inside, or inside `<…>`.
fn link_target(after: &str) -> Option<&str> {
    if let Some(inner) = after.strip_prefix('<') {
        return inner.find('>').map(|end| &inner[..end]);
    }
    let mut depth = 0usize;
    for (at, c) in after.char_indices() {
        match c {
            '(' => depth += 1,
            ')' if depth == 0 => {
                return after[..at].split_whitespace().next();
            }
            ')' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// Checks every inline link in a Markdown file outside code.
fn check_links(root: &Path, file: &Path, shown: &Path, text: &str, problems: &mut Vec<Problem>) {
    let mut fenced = false;
    for (index, line) in text.lines().enumerate() {
        if is_fence(line) {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let line = without_code(line);
        let mut rest = line.as_str();
        while let Some(at) = rest.find("](") {
            let after = &rest[at + 2..];
            let Some(target) = link_target(after) else {
                break;
            };
            if let Some(message) = broken(root, file, target) {
                problems.push(Problem {
                    path: shown.to_path_buf(),
                    line: index + 1,
                    message,
                });
            }
            rest = after;
        }
    }
}

/// Why `target`, linked from `file`, leads nowhere, if it does.
fn broken(root: &Path, file: &Path, target: &str) -> Option<String> {
    if target.is_empty() || target.contains("://") || target.starts_with("mailto:") {
        return None;
    }
    let (path, anchor) = match target.split_once('#') {
        Some((path, anchor)) => (path, Some(anchor)),
        None => (target, None),
    };
    let linked = if path.is_empty() {
        file.to_path_buf()
    } else if let Some(from_root) = path.strip_prefix('/') {
        // GitHub reads a leading `/` as the repository's root.
        root.join(from_root)
    } else {
        file.parent().unwrap_or(root).join(path)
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
        if is_fence(line) {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        // An anchor set by hand: `<a id="name">`.
        let mut rest = line;
        while let Some(at) = rest.find("id=\"") {
            let after = &rest[at + 4..];
            if let Some(end) = after.find('"') {
                slugs.push(after[..end].to_string());
            }
            rest = after;
        }
        if !line.starts_with('#') {
            continue;
        }
        let title = line.trim_start_matches('#');
        if !title.starts_with(' ') {
            continue;
        }
        // A closing run of `#` is not part of the title.
        let title = title.trim().trim_end_matches('#');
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
    use super::{headings, link_target, slug, stale_pointer, without_code};

    #[test]
    fn it_finds_pointers_to_deleted_docs() {
        assert!(stale_pointer("see features/0021 for why", false).is_some());
        assert!(stale_pointer("(ADR-0006)", false).is_some());
        assert!(stale_pointer("docs/13 L-0046", false).is_some());
        assert!(stale_pointer("the lesson L-0010", false).is_some());
        assert!(stale_pointer("(doc 02, the crates)", false).is_some());
        assert!(stale_pointer("// see §14.7", false).is_some());
        assert!(stale_pointer("as in §3 above", true).is_none());
        assert!(stale_pointer("docs/design-system.md and features/ in general", false).is_none());
    }

    #[test]
    fn links_are_read_as_github_reads_them() {
        assert_eq!(link_target("a_(b).md) text"), Some("a_(b).md"));
        assert_eq!(link_target("<a b.md>)"), Some("a b.md"));
        assert!(!without_code("`[a](b)` and").contains("]("));
        let slugs = headings("## Setup ##\n~~~\n# Not one\n~~~\n<a id=\"here\"></a>");
        assert_eq!(slugs, ["setup", "here"]);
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
