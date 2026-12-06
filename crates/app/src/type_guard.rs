//! The guard on the type rules: text is set by role, at a step
//! of the scale. A font made by hand slips past the scale and the text
//! size setting, so only the few places that need their own type may make
//! one.

use std::path::{Path, PathBuf};

use crate::ui::tokens::text;

/// The places that make a font themselves, and why each may:
/// - the tokens make every role's font;
/// - icons are a symbol font sized to their control, not text;
/// - the logo is its own typeface;
/// - the gallery's typography page shows typefaces and sizes side by side;
/// - the subtitle previews draw subtitles at the size the player will;
/// - the splash squeezes the initial into the glass as it lands;
/// - the performance overlay and the picture memory readout are a
///   developer's monospace readouts.
const MAY_MAKE_A_FONT: [&str; 9] = [
    "ui/src/ui/tokens.rs",
    "ui/src/widgets/icon.rs",
    "app/src/brand.rs",
    "app/src/dev_gallery/typography.rs",
    "app/src/first_setup.rs",
    "app/src/shell/settings/preview.rs",
    "app/src/splash.rs",
    "app/src/dev_perf/",
    "app/src/dev_memory.rs",
];

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("a source directory") {
        let path = entry.expect("a directory entry").path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn text_is_set_by_role() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the crates folder");
    let mut files = Vec::new();
    sources(&crates.join("app/src"), &mut files);
    sources(&crates.join("ui/src"), &mut files);
    assert!(files.len() > 100, "the sources were found");
    for path in files {
        let name = path
            .strip_prefix(crates)
            .expect("under crates")
            .to_string_lossy()
            .replace('\\', "/");
        if name == "app/src/type_guard.rs"
            || MAY_MAKE_A_FONT.iter().any(|may| name.starts_with(may))
        {
            continue;
        }
        let source = std::fs::read_to_string(&path).expect("a readable source file");
        for line in source.lines() {
            if line.trim_start().starts_with("//") {
                continue;
            }
            for made in [
                "FontId::new(",
                "FontId::proportional(",
                "FontId::monospace(",
            ] {
                assert!(
                    !line.contains(made),
                    "{name} makes a font with `{made}`: use a role from `tokens::text`"
                );
            }
            // `RichText::size(12.0)`: a size in points, past the scale.
            let sized = line
                .match_indices(".size(")
                .any(|(at, _)| line[at + 6..].starts_with(|c: char| c.is_ascii_digit()));
            assert!(
                !sized,
                "{name} sizes text in points: use a role from `tokens::text`"
            );
        }
    }
}

/// Every role is on the scale at the default text size (the text size
/// setting is not changed by any test, so the factor here is 1).
#[test]
fn every_role_is_on_the_scale() {
    let roles = [
        text::display(),
        text::title(),
        text::heading(),
        text::headline(),
        text::label(),
        text::body(),
        text::callout(),
        text::callout_medium(),
        text::caption(),
        text::section(),
        text::micro(),
    ];
    for font in roles {
        assert!(
            text::size::ALL.contains(&font.size),
            "{} is not on the scale",
            font.size
        );
    }
    for pair in text::size::ALL.windows(2) {
        assert!(pair[0] < pair[1], "the scale runs smallest first");
    }
}
