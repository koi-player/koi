//! Fonts: the app's own (the UI typeface and the Lucide icon font), and the
//! means to try another typeface in their place.
//!
//! The UI typeface is registered under the family names in
//! [`tokens::family`](crate::ui::tokens::family), *alongside* egui's
//! defaults: screens that have not moved onto the foundation yet keep their
//! current look. The face is Inter — the owner's choice after comparing the
//! candidates (features/0008 Appendix C). A [`Typeface`] can still be loaded
//! from files at run time and switched in with [`use_as_ui`]: the gallery's
//! typography page keeps the comparison available.

use std::path::Path;

use eframe::egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
use eframe::egui::{self, FontData, FontFamily};

use super::tokens::family;

/// The family the Lucide icon font is registered under — never a text
/// fallback, so ordinary strings cannot pick up icon glyphs by accident.
/// `widgets::icon` builds its `FontId`s from the same name.
const ICONS: &str = "icons";

/// The weights a typeface can supply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Weight {
    Regular,
    Medium,
    Semibold,
    Bold,
}

impl Weight {
    pub(crate) const ALL: [Self; 4] = [Self::Regular, Self::Medium, Self::Semibold, Self::Bold];

    fn index(self) -> usize {
        match self {
            Self::Regular => 0,
            Self::Medium => 1,
            Self::Semibold => 2,
            Self::Bold => 3,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Regular => "regular",
            Self::Medium => "medium",
            Self::Semibold => "semibold",
            Self::Bold => "bold",
        }
    }

    /// The weight a file name's suffix stands for (`Geist-SemiBold.ttf`).
    fn from_suffix(suffix: &str) -> Option<Self> {
        match suffix.to_ascii_lowercase().as_str() {
            "regular" => Some(Self::Regular),
            "medium" => Some(Self::Medium),
            "semibold" => Some(Self::Semibold),
            "bold" => Some(Self::Bold),
            _ => None,
        }
    }
}

/// A typeface: a name and the font file of each weight it has.
#[derive(Clone)]
pub(crate) struct Typeface {
    pub(crate) name: String,
    weights: [Option<Vec<u8>>; 4],
}

impl std::fmt::Debug for Typeface {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Typeface")
            .field("name", &self.name)
            .field("weights", &self.weights.each_ref().map(Option::is_some))
            .finish()
    }
}

impl Typeface {
    fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            weights: [None, None, None, None],
        }
    }

    /// Whether the typeface has its own file for `weight`.
    #[must_use]
    pub(crate) fn has(&self, weight: Weight) -> bool {
        self.weights[weight.index()].is_some()
    }

    /// The weight actually used when `weight` is asked for: itself if the
    /// typeface has it, otherwise the nearest one it does have.
    fn nearest(&self, weight: Weight) -> Option<Weight> {
        let wanted = weight.index();
        Weight::ALL
            .into_iter()
            .filter(|candidate| self.has(*candidate))
            .min_by_key(|candidate| candidate.index().abs_diff(wanted))
    }

    /// The egui family this typeface's `weight` is registered under by
    /// [`register`] — for drawing text in a typeface that is not the UI font.
    #[must_use]
    pub(crate) fn family(&self, weight: Weight) -> FontFamily {
        FontFamily::Name(format!("face/{}/{}", self.name, weight.label()).into())
    }

    /// The families each of this typeface's files should be registered
    /// under, as `(file's weight, families)`. `ui` adds the token families,
    /// which makes this the UI font.
    fn bindings(&self, ui: bool) -> Vec<(Weight, Vec<FontFamily>)> {
        let mut bindings: Vec<(Weight, Vec<FontFamily>)> = Vec::new();
        let mut bind = |file: Weight, family: FontFamily| match bindings
            .iter_mut()
            .find(|(weight, _)| *weight == file)
        {
            Some((_, families)) => families.push(family),
            None => bindings.push((file, vec![family])),
        };
        for weight in Weight::ALL {
            if let Some(file) = self.nearest(weight) {
                bind(file, self.family(weight));
            }
        }
        if ui {
            for (weight, token) in [
                (Weight::Regular, family::REGULAR),
                (Weight::Medium, family::MEDIUM),
                (Weight::Semibold, family::SEMIBOLD),
                (Weight::Bold, family::BOLD),
            ] {
                if let Some(file) = self.nearest(weight) {
                    bind(file, FontFamily::Name(token.into()));
                }
            }
        }
        bindings
    }

    fn insert(&self, ctx: &egui::Context, ui: bool) {
        for (file, families) in self.bindings(ui) {
            let Some(bytes) = &self.weights[file.index()] else {
                continue;
            };
            ctx.add_font(FontInsert {
                name: format!("{}-{}", self.name, file.label()),
                data: FontData::from_owned(bytes.clone()),
                families: families
                    .into_iter()
                    .map(|family| InsertFontFamily {
                        family,
                        priority: FontPriority::Highest,
                    })
                    .collect(),
            });
        }
    }
}

/// Inter, as bundled with the app: four weights, all from the same release
/// (4.1), so they share their vertical metrics exactly.
#[must_use]
pub(crate) fn bundled() -> Typeface {
    let mut inter = Typeface::new("Inter");
    inter.weights[Weight::Regular.index()] =
        Some(include_bytes!("../../assets/fonts/Inter-Regular.ttf").to_vec());
    inter.weights[Weight::Medium.index()] =
        Some(include_bytes!("../../assets/fonts/Inter-Medium.ttf").to_vec());
    inter.weights[Weight::Semibold.index()] =
        Some(include_bytes!("../../assets/fonts/Inter-SemiBold.ttf").to_vec());
    inter.weights[Weight::Bold.index()] =
        Some(include_bytes!("../../assets/fonts/Inter-Bold.ttf").to_vec());
    inter
}

/// Registers the app's fonts: the icon font and the bundled UI typeface.
/// Call once, before the first frame.
pub(crate) fn install(ctx: &egui::Context) {
    ctx.add_font(FontInsert {
        name: "Lucide".to_owned(),
        data: FontData::from_static(include_bytes!("../../assets/fonts/lucide.ttf")),
        families: vec![InsertFontFamily {
            family: FontFamily::Name(ICONS.into()),
            priority: FontPriority::Highest,
        }],
    });
    use_as_ui(ctx, &bundled());
}

/// Makes `typeface` available under its own family names
/// ([`Typeface::family`]) without changing the UI font.
pub(crate) fn register(ctx: &egui::Context, typeface: &Typeface) {
    typeface.insert(ctx, false);
}

/// Makes `typeface` the UI font: everything drawn with the token families
/// uses it from the next frame on.
pub(crate) fn use_as_ui(ctx: &egui::Context, typeface: &Typeface) {
    typeface.insert(ctx, true);
}

/// How a font file's family name is written for people.
fn display_name(stem: &str) -> String {
    match stem {
        "IBMPlexSans" => "IBM Plex Sans".to_owned(),
        "InterDisplay" => "Inter Display".to_owned(),
        other => other.to_owned(),
    }
}

/// Loads every typeface found in `dir`: files named `Family-Weight.ttf`
/// (`Geist-Medium.ttf`), grouped by family. A weight missing from a typeface
/// already in `into` under the same name is filled in — the bundled Inter
/// gains its Medium this way. Unreadable or oddly named files are skipped.
///
/// Reads files: call it before the first frame or off the UI thread
/// (ADR-0006).
#[expect(
    clippy::disallowed_methods,
    reason = "reads font files; called while the app is being constructed, before the first frame"
)]
pub(crate) fn load_dir(dir: &Path, into: &mut Vec<Typeface>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<_> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    paths.sort();
    for path in paths {
        let is_font = path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("ttf") || ext.eq_ignore_ascii_case("otf"));
        let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        let Some((family, weight)) = stem.rsplit_once('-') else {
            continue;
        };
        let (true, Some(weight)) = (is_font, Weight::from_suffix(weight)) else {
            continue;
        };
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        add_file(into, &display_name(family), weight, bytes);
    }
}

/// Puts one font file into the typeface called `name`, creating it if need
/// be. A weight the typeface already has is left alone.
fn add_file(typefaces: &mut Vec<Typeface>, name: &str, weight: Weight, bytes: Vec<u8>) {
    let index = typefaces
        .iter()
        .position(|typeface| typeface.name == name)
        .unwrap_or_else(|| {
            typefaces.push(Typeface::new(name));
            typefaces.len() - 1
        });
    let slot = &mut typefaces[index].weights[weight.index()];
    if slot.is_none() {
        *slot = Some(bytes);
    }
}

/// Loads Segoe UI from this PC's font folder, for comparison only: it is
/// Windows' own font, may be drawn with by any installed app, and may not be
/// shipped. Nothing is added if the files are not there.
#[expect(
    clippy::disallowed_methods,
    reason = "reads font files; called while the app is being constructed, before the first frame"
)]
pub(crate) fn load_system(into: &mut Vec<Typeface>) {
    let Some(windows) = std::env::var_os("WINDIR") else {
        return;
    };
    let fonts = Path::new(&windows).join("Fonts");
    for (file, weight) in [
        ("segoeui.ttf", Weight::Regular),
        ("seguisb.ttf", Weight::Semibold),
        ("segoeuib.ttf", Weight::Bold),
    ] {
        if let Ok(bytes) = std::fs::read(fonts.join(file)) {
            add_file(into, "Segoe UI", weight, bytes);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face(name: &str, weights: &[Weight]) -> Typeface {
        let mut typeface = Typeface::new(name);
        for weight in weights {
            typeface.weights[weight.index()] = Some(vec![0]);
        }
        typeface
    }

    #[test]
    fn a_missing_weight_falls_back_to_the_nearest_one() {
        // Bundled Inter has all four.
        let inter = bundled();
        assert!(Weight::ALL.into_iter().all(|weight| inter.has(weight)));
        // A typeface without a Medium draws Medium with Regular.
        let three = face("Three", &[Weight::Regular, Weight::Semibold, Weight::Bold]);
        assert_eq!(three.nearest(Weight::Medium), Some(Weight::Regular));
        assert_eq!(three.nearest(Weight::Bold), Some(Weight::Bold));
        // Only a bold file: everything is bold.
        let heavy = face("Heavy", &[Weight::Bold]);
        assert_eq!(heavy.nearest(Weight::Regular), Some(Weight::Bold));
        assert_eq!(face("None", &[]).nearest(Weight::Regular), None);
    }

    #[test]
    fn becoming_the_ui_font_binds_the_token_families() {
        let full = face("Full", &Weight::ALL);
        let names = |ui: bool| -> Vec<String> {
            full.bindings(ui)
                .into_iter()
                .flat_map(|(_, families)| families)
                .map(|family| family.to_string())
                .collect()
        };
        let own = names(false);
        assert_eq!(own.len(), 4, "{own:?}");
        assert!(own.iter().all(|name| name.contains("face/Full/")));
        let as_ui = names(true);
        for token in [
            family::REGULAR,
            family::MEDIUM,
            family::SEMIBOLD,
            family::BOLD,
        ] {
            assert!(
                as_ui.iter().any(|name| name == token),
                "{token} in {as_ui:?}"
            );
        }
    }

    #[test]
    fn files_group_into_typefaces_and_do_not_overwrite() {
        let mut typefaces = vec![face("Inter", &[Weight::Regular, Weight::Bold])];
        add_file(&mut typefaces, "Inter", Weight::Medium, vec![1]);
        add_file(&mut typefaces, "Inter", Weight::Bold, vec![2]);
        add_file(
            &mut typefaces,
            &display_name("IBMPlexSans"),
            Weight::Regular,
            vec![3],
        );
        assert_eq!(typefaces.len(), 2);
        assert!(typefaces[0].has(Weight::Medium));
        assert_ne!(typefaces[0].weights[Weight::Bold.index()], Some(vec![2]));
        assert_eq!(typefaces[1].name, "IBM Plex Sans");
        assert_eq!(Weight::from_suffix("SemiBold"), Some(Weight::Semibold));
        assert_eq!(Weight::from_suffix("Italic"), None);
    }
}
