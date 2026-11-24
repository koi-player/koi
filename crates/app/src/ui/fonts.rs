//! Fonts: the app's own (the UI typeface and the Lucide icon font), and the
//! means to try another typeface in their place.
//!
//! The UI typeface is registered under the family names in
//! [`tokens::family`](crate::ui::tokens::family), *alongside* egui's
//! defaults: screens that have not moved onto the foundation yet keep their
//! current look. The face is Inter — the owner's choice after comparing the
//! candidates (features/0008 Appendix C).
//!
//! Three things can be chosen separately, which is what the gallery's
//! typography page does: the typeface behind all text ([`use_as_ui`]), the
//! typeface and weight of the labels on controls ([`use_for_controls`]),
//! and how glyphs are fitted to the pixel grid ([`set_rendering`]).
//!
//! This module keeps its own list of what is installed and hands egui a
//! complete set of font definitions whenever that changes. egui's
//! `Context::add_font` cannot be used to *change* a binding: it ignores a
//! font whose name it already knows (docs/13 L-0013).

use std::path::Path;
use std::sync::Arc;

use eframe::egui::{self, FontData, FontDefinitions, FontFamily, Id};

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

    #[must_use]
    pub(crate) fn index(self) -> usize {
        match self {
            Self::Regular => 0,
            Self::Medium => 1,
            Self::Semibold => 2,
            Self::Bold => 3,
        }
    }

    #[must_use]
    pub(crate) fn label(self) -> &'static str {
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
    weights: [Option<Arc<FontData>>; 4],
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

    /// The name egui knows the file of `weight` by.
    fn file_name(&self, weight: Weight) -> String {
        format!("{}-{}", self.name, weight.label())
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
}

/// Inter, as bundled with the app: four weights, all from the same release
/// (4.1), so they share their vertical metrics exactly.
#[must_use]
pub(crate) fn bundled() -> Typeface {
    let file = |bytes: &'static [u8]| Some(Arc::new(FontData::from_static(bytes)));
    Typeface {
        name: "Inter".to_owned(),
        weights: [
            file(include_bytes!("../../assets/fonts/Inter-Regular.ttf")),
            file(include_bytes!("../../assets/fonts/Inter-Medium.ttf")),
            file(include_bytes!("../../assets/fonts/Inter-SemiBold.ttf")),
            file(include_bytes!("../../assets/fonts/Inter-Bold.ttf")),
        ],
    }
}

/// The weight control labels are drawn in unless [`use_for_controls`] says
/// otherwise: regular — the owner's choice (2026-11-24), and what macOS
/// itself uses on buttons.
pub(crate) const CONTROL_WEIGHT: Weight = Weight::Regular;

/// Everything this module has installed. Kept in egui's memory; cheap to
/// copy (the font files are shared, not copied).
#[derive(Clone, Default)]
struct Installed {
    typefaces: Vec<Arc<Typeface>>,
    /// The name of the typeface behind the token families.
    ui: String,
    /// The typeface and weight of control labels, when that is not simply
    /// the UI typeface at [`CONTROL_WEIGHT`].
    controls: Option<(String, Weight)>,
    /// One-file fonts with a family of their own: icon sets.
    extras: Vec<(String, Arc<FontData>)>,
}

impl Installed {
    fn typeface(&self, name: &str) -> Option<&Arc<Typeface>> {
        self.typefaces.iter().find(|face| face.name == name)
    }

    /// The typeface and weight control labels are drawn in.
    fn controls(&self) -> (String, Weight) {
        self.controls
            .clone()
            .filter(|(name, _)| self.typeface(name).is_some())
            .unwrap_or_else(|| (self.ui.clone(), CONTROL_WEIGHT))
    }

    /// The complete font definitions for what is installed: egui's own
    /// fonts untouched, plus ours under their own family names.
    fn definitions(&self) -> FontDefinitions {
        let mut defs = FontDefinitions::default();
        let fallbacks = defs
            .families
            .get(&FontFamily::Proportional)
            .cloned()
            .unwrap_or_default();

        bind(
            &mut defs,
            "Lucide",
            &Arc::new(FontData::from_static(include_bytes!(
                "../../assets/fonts/lucide.ttf"
            ))),
            FontFamily::Name(ICONS.into()),
        );
        for (name, data) in &self.extras {
            bind(
                &mut defs,
                name,
                data,
                FontFamily::Name(name.as_str().into()),
            );
        }

        let mut text_families = Vec::new();
        for typeface in &self.typefaces {
            for (file, families) in typeface.bindings(typeface.name == self.ui) {
                let Some(data) = &typeface.weights[file.index()] else {
                    continue;
                };
                for family in families {
                    bind(&mut defs, &typeface.file_name(file), data, family.clone());
                    text_families.push(family);
                }
            }
        }
        let (name, weight) = self.controls();
        if let Some(typeface) = self.typeface(&name)
            && let Some(file) = typeface.nearest(weight)
            && let Some(data) = &typeface.weights[file.index()]
        {
            let control = FontFamily::Name(family::CONTROL.into());
            bind(&mut defs, &typeface.file_name(file), data, control.clone());
            text_families.push(control);
        }

        // A character the typeface does not have (an emoji, another script)
        // comes from egui's own fonts rather than showing as a box. The
        // line's height still comes from the typeface: egui takes a
        // family's metrics from its first font.
        for family in text_families {
            let fonts = defs.families.entry(family).or_default();
            for fallback in &fallbacks {
                if !fonts.contains(fallback) {
                    fonts.push(fallback.clone());
                }
            }
        }
        defs
    }
}

/// Registers the font `name` under `family`, as that family's first choice.
fn bind(defs: &mut FontDefinitions, name: &str, data: &Arc<FontData>, family: FontFamily) {
    defs.font_data
        .entry(name.to_owned())
        .or_insert_with(|| Arc::clone(data));
    let fonts = defs.families.entry(family).or_default();
    if !fonts.iter().any(|font| font == name) {
        fonts.insert(0, name.to_owned());
    }
}

fn installed_id() -> Id {
    Id::unique("jellyrs.ui.fonts")
}

fn installed(ctx: &egui::Context) -> Installed {
    ctx.data(|d| d.get_temp::<Installed>(installed_id()))
        .unwrap_or_default()
}

/// Changes what is installed and hands egui the new definitions.
fn update(ctx: &egui::Context, change: impl FnOnce(&mut Installed)) {
    let mut current = installed(ctx);
    change(&mut current);
    ctx.set_fonts(current.definitions());
    ctx.data_mut(|d| d.insert_temp(installed_id(), current));
}

/// Registers the app's fonts: the icon font and the bundled UI typeface.
/// Call once, before the first frame.
pub(crate) fn install(ctx: &egui::Context) {
    let inter = bundled();
    update(ctx, |installed| {
        inter.name.clone_into(&mut installed.ui);
        installed.typefaces = vec![Arc::new(inter)];
    });
}

/// The typeface control labels are drawn in where this PC has it: Windows'
/// own Segoe UI — the owner's choice for buttons (2026-11-24), with Inter
/// for everything else. It is read from the system's font folder; it is
/// Microsoft's and may not be shipped with the app.
pub(crate) const SYSTEM_CONTROL_FACE: &str = "Segoe UI";

/// Draws control labels in the system's own UI typeface, if it is found;
/// otherwise they stay in the UI typeface. Reads files: call it once,
/// after [`install`], before the first frame.
pub(crate) fn use_system_for_controls(ctx: &egui::Context) {
    let mut found = Vec::new();
    load_system(&mut found);
    if found.is_empty() {
        return;
    }
    register(ctx, &found);
    use_for_controls(ctx, SYSTEM_CONTROL_FACE, CONTROL_WEIGHT);
}

/// Makes `typefaces` available under their own family names
/// ([`Typeface::family`]) without changing the UI font. A typeface whose
/// name is already installed replaces it.
pub(crate) fn register(ctx: &egui::Context, typefaces: &[Typeface]) {
    update(ctx, |installed| {
        for typeface in typefaces {
            let typeface = Arc::new(typeface.clone());
            match installed
                .typefaces
                .iter_mut()
                .find(|known| known.name == typeface.name)
            {
                Some(known) => *known = typeface,
                None => installed.typefaces.push(typeface),
            }
        }
    });
}

/// Makes a one-file font available under the family `family` — an icon set
/// to compare with the bundled one. It is never a fallback for text.
pub(crate) fn register_single(ctx: &egui::Context, family: &str, bytes: Vec<u8>) {
    let data = Arc::new(FontData::from_owned(bytes));
    update(ctx, |installed| {
        installed.extras.retain(|(name, _)| name != family);
        installed.extras.push((family.to_owned(), data));
    });
}

/// Makes the installed typeface called `name` the UI font: everything drawn
/// with the token families uses it from the next frame on. An unknown name
/// changes nothing.
pub(crate) fn use_as_ui(ctx: &egui::Context, name: &str) {
    if installed(ctx).typeface(name).is_none() {
        return;
    }
    update(ctx, |installed| name.clone_into(&mut installed.ui));
}

/// Draws the labels on controls — buttons, segmented controls — in the
/// installed typeface called `name` at `weight`, leaving all other text as
/// it is. An unknown name changes nothing.
pub(crate) fn use_for_controls(ctx: &egui::Context, name: &str, weight: Weight) {
    if installed(ctx).typeface(name).is_none() {
        return;
    }
    update(ctx, |installed| {
        installed.controls = Some((name.to_owned(), weight));
    });
}

/// The typeface behind all text, and the typeface and weight of control
/// labels, as they are now.
#[must_use]
pub(crate) fn in_use(ctx: &egui::Context) -> (String, (String, Weight)) {
    let installed = installed(ctx);
    let controls = installed.controls();
    (installed.ui, controls)
}

/// How glyphs are fitted to the pixel grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Rendering {
    /// Nudge the outlines so stems land on whole pixels: sharper, slightly
    /// less true to the design.
    pub(crate) hinting: bool,
    /// Draw each glyph at the nearest quarter of a pixel rather than the
    /// nearest whole one: more even spacing, softer and less even stems.
    pub(crate) subpixel: bool,
}

/// How glyphs are being fitted to the pixel grid (egui's defaults: both on).
#[must_use]
pub(crate) fn rendering(ctx: &egui::Context) -> Rendering {
    let options = ctx.global_style().visuals.text_options;
    Rendering {
        hinting: options.font_hinting,
        subpixel: options.subpixel_binning,
    }
}

/// Changes how glyphs are fitted to the pixel grid, for all text.
pub(crate) fn set_rendering(ctx: &egui::Context, rendering: Rendering) {
    ctx.all_styles_mut(|style| {
        style.visuals.text_options.font_hinting = rendering.hinting;
        style.visuals.text_options.subpixel_binning = rendering.subpixel;
    });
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
/// already in `into` under the same name is filled in. Unreadable or oddly
/// named files are skipped.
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
        *slot = Some(Arc::new(FontData::from_owned(bytes)));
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
            add_weight(&mut typeface, *weight, 0);
        }
        typeface
    }

    fn add_weight(typeface: &mut Typeface, weight: Weight, byte: u8) {
        typeface.weights[weight.index()] = Some(Arc::new(FontData::from_owned(vec![byte])));
    }

    /// Draws one empty frame.
    fn frame(ctx: &egui::Context) {
        let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
        output.textures_delta.clear();
    }

    /// The fonts a family draws with, first choice first.
    fn fonts_of(defs: &FontDefinitions, family: &str) -> Vec<String> {
        defs.families
            .get(&FontFamily::Name(family.into()))
            .cloned()
            .unwrap_or_default()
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

    /// The switch on the typography page did nothing for a whole day:
    /// `Context::add_font` ignores a font whose name it already has, so a
    /// typeface that was already installed could never be bound to the UI
    /// families (docs/13 L-0013). Switching is checked on a context that
    /// has already drawn a frame, which is when that used to fail.
    #[test]
    fn switching_the_ui_font_works_after_the_first_frame() {
        let ctx = egui::Context::default();
        install(&ctx);
        // Real font files under another name: frames are drawn with them.
        let other = Typeface {
            name: "Other".to_owned(),
            ..bundled()
        };
        register(&ctx, &[other]);
        frame(&ctx);
        let first = |family: &str| fonts_of(&installed(&ctx).definitions(), family)[0].clone();
        assert_eq!(first(family::REGULAR), "Inter-regular");
        assert_eq!(first(family::CONTROL), "Inter-regular");

        use_as_ui(&ctx, "Other");
        assert_eq!(in_use(&ctx).0, "Other");
        assert_eq!(first(family::REGULAR), "Other-regular");
        assert_eq!(first(family::BOLD), "Other-bold");
        // Control labels follow the UI font until they are given their own.
        assert_eq!(first(family::CONTROL), "Other-regular");
        // And egui was handed exactly these definitions.
        frame(&ctx);
        let live = ctx.fonts(|fonts| fonts.definitions().clone());
        assert_eq!(fonts_of(&live, family::REGULAR)[0], "Other-regular");

        use_as_ui(&ctx, "No such typeface");
        assert_eq!(in_use(&ctx).0, "Other", "an unknown name changes nothing");
    }

    #[test]
    fn control_labels_can_have_a_typeface_and_weight_of_their_own() {
        let ctx = egui::Context::default();
        install(&ctx);
        register(&ctx, &[face("Other", &[Weight::Regular, Weight::Bold])]);
        use_for_controls(&ctx, "Other", Weight::Medium);
        let defs = installed(&ctx).definitions();
        // Other has no medium: its nearest weight, regular, is used.
        assert_eq!(fonts_of(&defs, family::CONTROL)[0], "Other-regular");
        // Everything else is still Inter.
        assert_eq!(fonts_of(&defs, family::REGULAR)[0], "Inter-regular");
        assert_eq!(fonts_of(&defs, family::SEMIBOLD)[0], "Inter-semibold");
        assert_eq!(in_use(&ctx).1, ("Other".to_owned(), Weight::Medium));
    }

    #[test]
    fn text_falls_back_to_eguis_fonts_and_icon_fonts_never_do() {
        let ctx = egui::Context::default();
        install(&ctx);
        register_single(&ctx, "icons-test", vec![0]);
        let defs = installed(&ctx).definitions();
        let text = fonts_of(&defs, family::REGULAR);
        assert_eq!(text[0], "Inter-regular");
        assert!(text.len() > 1, "then egui's own fonts: {text:?}");
        assert_eq!(fonts_of(&defs, ICONS), ["Lucide"]);
        assert_eq!(fonts_of(&defs, "icons-test"), ["icons-test"]);
        // egui's own families are left as they were.
        let untouched = FontDefinitions::default();
        assert_eq!(
            defs.families.get(&FontFamily::Proportional),
            untouched.families.get(&FontFamily::Proportional)
        );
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
        let bold = typefaces[0].weights[Weight::Bold.index()].as_deref();
        assert_eq!(
            bold,
            Some(&FontData::from_owned(vec![0])),
            "kept, not replaced"
        );
        assert_eq!(typefaces[1].name, "IBM Plex Sans");
        assert_eq!(Weight::from_suffix("SemiBold"), Some(Weight::Semibold));
        assert_eq!(Weight::from_suffix("Italic"), None);
    }
}
