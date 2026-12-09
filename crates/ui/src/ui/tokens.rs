//! Design tokens: every colour, size, radius, spacing step and interaction
//! amount the UI uses. Components and screens take their numbers from here
//! — a literal colour or size anywhere else is a bug.
//!
//! Each group says where its numbers come from. "Apple" means read on an
//! Apple page; "ours" means Apple publishes
//! nothing and the value is this project's own, tuned by eye in the gallery.

use eframe::egui::{Color32, FontFamily, FontId};

/// Colours. Dark only for now — the app has no light appearance.
pub mod color {
    use super::Color32;

    /// Text colours: one colour at three strengths, the same on every
    /// surface — [`primary`], [`secondary`] (70 %) and
    /// [`tertiary`] (45 %; only what can be missed). Never a grey: text let
    /// through stays lighter (in light mode, darker) than whatever it sits
    /// on — the page, glass — so one colour reads on all of them (Apple's
    /// vibrant labels). White in dark mode, black in light mode.
    ///
    /// Words on a picture (the hero, the player's title and time, the
    /// symbols on Clear glass over a film) use [`on_picture`] instead: what
    /// they sit on is the picture, which is the same in both modes.
    #[must_use]
    pub fn primary() -> Color32 {
        match appearance() {
            Appearance::Dark => Color32::WHITE,
            Appearance::Light => Color32::BLACK,
        }
    }

    #[must_use]
    pub fn secondary() -> Color32 {
        match appearance() {
            Appearance::Dark => on_picture::SECONDARY,
            Appearance::Light => Color32::from_black_alpha(179),
        }
    }

    #[must_use]
    pub fn tertiary() -> Color32 {
        match appearance() {
            Appearance::Dark => on_picture::TERTIARY,
            Appearance::Light => Color32::from_black_alpha(115),
        }
    }

    /// Text and symbols on a picture: white at the same three strengths,
    /// in either mode.
    pub mod on_picture {
        use super::Color32;

        pub const PRIMARY: Color32 = Color32::WHITE;
        pub const SECONDARY: Color32 = Color32::from_rgba_premultiplied(179, 179, 179, 179);
        pub const TERTIARY: Color32 = Color32::from_rgba_premultiplied(115, 115, 115, 115);
        /// A track on a picture (the player's bar, its volume).
        pub const TRACK: Color32 = Color32::from_rgba_premultiplied(44, 44, 44, 44);
        /// A track or an empty picture on Clear glass over a picture.
        pub const ON_GLASS_TRACK: Color32 = Color32::from_rgba_premultiplied(56, 56, 56, 56);
        /// The volume past 100, a boost: caution's orange, as it can
        /// distort. Its stretch of track before it is reached: the same at
        /// a quarter.
        pub const BOOST: Color32 = super::CAUTION;
        pub const BOOST_TRACK: Color32 = Color32::from_rgba_premultiplied(64, 40, 3, 64);
        /// The mark at 100 on a track that goes past it.
        pub const FULL_MARK: Color32 = SECONDARY;
    }

    /// A knob (a toggle's, a slider's), and a mark on a coloured disc or
    /// box (a tick, the watched check): white in both modes, as Apple's
    /// are.
    pub const KNOB: Color32 = Color32::WHITE;

    /// Dark or light mode.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
    pub enum Appearance {
        #[default]
        Dark,
        Light,
    }

    /// The appearance in force where drawing is now (it differs from the
    /// app's inside [`drawn_as`]), and the app's own. Held here, as the text
    /// size is, because a colour is asked for where there is no context to
    /// hand.
    static LIGHT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    static APP_LIGHT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    fn set_in_force(appearance: Appearance) {
        LIGHT.store(
            appearance == Appearance::Light,
            std::sync::atomic::Ordering::Relaxed,
        );
    }

    /// Sets the app's appearance (dark by default; light or Windows' mode
    /// is a setting, `crates/app/src/appearance.rs`). The caller repaints.
    pub fn set_appearance(appearance: Appearance) {
        APP_LIGHT.store(
            appearance == Appearance::Light,
            std::sync::atomic::Ordering::Relaxed,
        );
        set_in_force(appearance);
    }

    #[must_use]
    pub fn appearance() -> Appearance {
        if LIGHT.load(std::sync::atomic::Ordering::Relaxed) {
            Appearance::Light
        } else {
            Appearance::Dark
        }
    }

    /// Runs `draw` as if the app were in `appearance`, then puts the app's
    /// own back (even if `draw` panics). Apple's `overrideUserInterfaceStyle`
    /// for one part of a screen: a control on Clear glass over a film, or a
    /// row of posters on the dark credits, keeps its white ink in light mode
    /// without every component taking an "on a picture" option. A popup a
    /// wrapped control opens is Regular glass and follows the app: menus,
    /// popovers and tooltips draw inside [`as_the_app`]. The switch is one
    /// for the whole process, so only the UI thread may draw with it (tests
    /// that draw in parallel leave the appearance at its default).
    pub fn drawn_as<R>(appearance: Appearance, draw: impl FnOnce() -> R) -> R {
        struct Restore(Appearance);
        impl Drop for Restore {
            fn drop(&mut self) {
                set_in_force(self.0);
            }
        }
        let _restore = Restore(self::appearance());
        set_in_force(appearance);
        draw()
    }

    /// Runs `draw` in the app's own appearance, whatever part of the screen
    /// it is called from: for a popup, which floats above everything and so
    /// follows the app even when the control that opened it sits on a
    /// picture and is drawn as dark mode.
    pub fn as_the_app<R>(draw: impl FnOnce() -> R) -> R {
        let app = if APP_LIGHT.load(std::sync::atomic::Ordering::Relaxed) {
            Appearance::Light
        } else {
            Appearance::Dark
        };
        drawn_as(app, draw)
    }

    fn dark() -> bool {
        appearance() == Appearance::Dark
    }

    /// A quiet wash in the text's colour: a hover, a pressed row, a resting
    /// fill. White at `alpha` (of 255) in dark mode; black at half that in
    /// light mode, because black on white shows about twice as strongly
    /// (Apple's light fills are about half its dark ones).
    #[must_use]
    pub fn wash(alpha: u8) -> Color32 {
        if dark() {
            Color32::from_white_alpha(alpha)
        } else {
            Color32::from_black_alpha(alpha.div_ceil(2))
        }
    }

    /// The text's colour at exactly `alpha`: white in dark mode, black in
    /// light. For the lines and tracks below, set per mode by eye.
    fn ink(alpha: u8) -> Color32 {
        if dark() {
            Color32::from_white_alpha(alpha)
        } else {
            Color32::from_black_alpha(alpha)
        }
    }

    /// The window behind everything. Light mode's is Apple's grouped
    /// background (#F2F2F7), so a group of rows reads on it in white. The
    /// window is cleared to it (`App::clear_color`).
    #[must_use]
    pub fn page() -> Color32 {
        if dark() {
            Color32::from_rgb(12, 12, 12)
        } else {
            Color32::from_rgb(242, 242, 247)
        }
    }

    /// A group of rows on the page (Settings): a faint lift in dark mode,
    /// white in light mode, as Apple's grouped lists are.
    #[must_use]
    pub fn group() -> Color32 {
        if dark() {
            Color32::from_white_alpha(10)
        } else {
            Color32::WHITE
        }
    }

    /// A solid prominent control: near-white in dark mode, near-black in
    /// light, and the words on it.
    #[must_use]
    pub fn prominent() -> Color32 {
        if dark() {
            Color32::from_rgb(244, 244, 246)
        } else {
            Color32::from_rgb(28, 28, 30)
        }
    }

    #[must_use]
    pub fn on_prominent() -> Color32 {
        if dark() {
            Color32::from_rgb(18, 18, 20)
        } else {
            Color32::WHITE
        }
    }

    /// The flat stand-in for glass: its fill, as a wash of this much, and
    /// its rim. Light mode's is white.
    #[must_use]
    pub fn flat_fill(alpha: f32) -> Color32 {
        if dark() {
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "kept between 0 and 255"
            )]
            let byte = (22.0 + alpha).round().clamp(0.0, 255.0) as u8;
            Color32::from_white_alpha(byte)
        } else {
            Color32::WHITE.gamma_multiply(((200.0 + alpha) / 255.0).min(1.0))
        }
    }

    #[must_use]
    pub fn flat_rim() -> Color32 {
        ink(if dark() { 56 } else { 28 })
    }

    /// A quiet hairline between things.
    #[must_use]
    pub fn separator() -> Color32 {
        ink(if dark() { 28 } else { 36 })
    }

    /// A control's track when it is not glass (slider rail, toggle off), an
    /// empty picture's place.
    #[must_use]
    pub fn track() -> Color32 {
        ink(if dark() { 44 } else { 30 })
    }

    /// A track on Regular glass.
    #[must_use]
    pub fn on_glass_track() -> Color32 {
        ink(if dark() { 56 } else { 36 })
    }

    /// Accent, "on" and destructive. Ours, in the neighbourhood of Apple's
    /// dark-mode system blue, green and red (not re-verified).
    pub const ACCENT: Color32 = Color32::from_rgb(10, 132, 255);
    pub const POSITIVE: Color32 = Color32::from_rgb(48, 209, 88);
    pub const DESTRUCTIVE: Color32 = Color32::from_rgb(255, 69, 58);
    /// Not finished yet: a tag such as "Alpha" (Apple's orange), with dark
    /// words on it, which read on orange where white does not.
    pub const CAUTION: Color32 = Color32::from_rgb(255, 159, 10);
    pub const ON_CAUTION: Color32 = Color32::from_rgb(28, 20, 0);
    /// The keyboard-focus ring.
    pub const FOCUS_RING: Color32 = Color32::from_rgb(120, 180, 255);
    /// An icon tile (a settings row's, the settings' sidebar's): one colour
    /// for every tile, so the page reads as one set rather than a box of
    /// crayons, and so one setting can change it later. The symbol on it
    /// is white in both modes, as on System Settings' tiles.
    pub const TILE: Color32 = ACCENT;
    pub const ON_TILE: Color32 = Color32::WHITE;
}

/// Spacing steps, in points. Ours: a 4-point scale.
pub mod space {
    pub const XS: f32 = 4.0;
    pub const S: f32 = 8.0;
    pub const M: f32 = 12.0;
    pub const L: f32 = 16.0;
    pub const XL: f32 = 24.0;
    pub const XXL: f32 = 32.0;
}

/// Corner radii, in points. Controls are capsules (Apple's default bordered
/// shape in the 26 design); these are for the things that are not.
pub mod radius {
    /// A poster card (the grid's existing radius).
    pub const CARD: f32 = 16.0;
    /// A panel, sheet or the gallery's specimen frames.
    pub const PANEL: f32 = 20.0;
    /// A text field — a rounded rectangle rather than a capsule, so a long
    /// field does not read as a button.
    pub const FIELD: f32 = 12.0;
    /// Small chips and badges.
    pub const CHIP: f32 = 7.0;
}

/// A control's size. Heights are ours: Apple publishes no macOS control
/// heights; its only stated numbers are a 28-point default and 20-point
/// minimum pointer target on macOS, and 44 on touch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Size {
    Small,
    #[default]
    Medium,
    Large,
}

impl Size {
    /// The control's height: an icon-only control's always, and one with
    /// words at the default text size.
    #[must_use]
    pub fn height(self) -> f32 {
        match self {
            Self::Small => 28.0,
            Self::Medium => 36.0,
            Self::Large => 44.0,
        }
    }

    /// The height of a control with words on it (a button, a select, a
    /// field), grown with the text size so its words keep their room.
    #[must_use]
    pub fn worded_height(self) -> f32 {
        text::grow(self.height(), self.text())
    }

    /// Padding left and right of a label.
    #[must_use]
    pub fn pad_x(self) -> f32 {
        match self {
            Self::Small => 12.0,
            Self::Medium => 16.0,
            Self::Large => 20.0,
        }
    }

    /// Label text size: Callout, Body or Large on the scale.
    #[must_use]
    pub fn text(self) -> f32 {
        match self {
            Self::Small => text::size::CALLOUT,
            Self::Medium => text::size::BODY,
            Self::Large => text::size::LARGE,
        }
    }

    /// The size of an icon beside the control's words (a button's icon, a
    /// select's chevrons), grown with the text size.
    #[must_use]
    pub fn worded_icon(self) -> f32 {
        text::symbol(self.icon())
    }

    /// Icon glyph size: an icon-only control's always.
    #[must_use]
    pub fn icon(self) -> f32 {
        match self {
            Self::Small => 14.0,
            Self::Medium => 16.0,
            Self::Large => 18.0,
        }
    }
}

/// Font families registered by [`crate::ui::fonts`].
pub mod family {
    pub const REGULAR: &str = "ui";
    pub const MEDIUM: &str = "ui-medium";
    pub const SEMIBOLD: &str = "ui-semibold";
    pub const BOLD: &str = "ui-bold";
    /// The labels on controls — buttons, segmented controls. A family of
    /// its own, so their typeface and weight can be chosen apart from the
    /// rest of the text (the UI typeface's regular unless told otherwise).
    pub const CONTROL: &str = "ui-control";
}

/// Text styles: eleven roles on one scale. Every
/// piece of text is one of these roles; a size that is not on the scale is
/// a bug (a test in `crates/app` looks for them). The weights follow Apple's
/// habit of building hierarchy from weight rather than a second typeface.
/// The face is Inter, in four weights.
pub mod text {
    use super::{FontFamily, FontId, family};
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// The scale: the only sizes text is set at, in points. Each role below
    /// takes one; a component that sizes its words (a poster's title, the
    /// tab bar's) names one of these too.
    ///
    /// Body stays 14.5, not Apple's 13: Inter at 13 reads smaller than SF
    /// at 13, and Koi is read from across a room.
    pub mod size {
        pub const DISPLAY: f32 = 44.0;
        pub const TITLE: f32 = 28.0;
        pub const HEADING: f32 = 19.0;
        /// A large control's words.
        pub const LARGE: f32 = 16.0;
        pub const BODY: f32 = 14.5;
        pub const CALLOUT: f32 = 13.0;
        pub const CAPTION: f32 = 12.0;
        pub const MICRO: f32 = 11.0;

        /// Every step, smallest first.
        pub const ALL: [f32; 8] = [
            MICRO, CAPTION, CALLOUT, BODY, LARGE, HEADING, TITLE, DISPLAY,
        ];
    }

    /// The text size setting: how much larger (or smaller) than the scale
    /// all text is drawn, as a factor. Held here rather than in egui's
    /// memory because a role is asked for where there is no context to
    /// hand; it is one number, set from Settings and read every frame.
    static SCALE: AtomicU32 = AtomicU32::new(1.0_f32.to_bits());

    /// The text size steps, after Apple's Dynamic Type: its body text runs
    /// 15, 17 (the default), 19, 21 and 23 points on iOS, and these are
    /// those steps as factors of the default.
    pub const STEPS: [(f32, &str); 5] = [
        (0.88, "Smaller"),
        (1.0, "Default"),
        (1.12, "Larger"),
        (1.24, "Even larger"),
        (1.35, "Largest"),
    ];

    /// Sets the text size factor (one of [`STEPS`]; anything else is kept
    /// between the smallest and the largest). The caller repaints.
    pub fn set_scale(scale: f32) {
        let (least, most) = (STEPS[0].0, STEPS[STEPS.len() - 1].0);
        SCALE.store(scale.clamp(least, most).to_bits(), Ordering::Relaxed);
    }

    /// The text size factor in use.
    #[must_use]
    pub fn scale() -> f32 {
        f32::from_bits(SCALE.load(Ordering::Relaxed))
    }

    fn font(size: f32, family: &str) -> FontId {
        // A text style is asked for by every label on every frame, and a
        // family's name is a shared string: made once here and handed out,
        // not allocated again each time.
        static NAMES: OnceLock<[(&str, FontFamily); 5]> = OnceLock::new();
        let size = scaled(size);
        let names = NAMES.get_or_init(|| {
            [
                family::REGULAR,
                family::MEDIUM,
                family::SEMIBOLD,
                family::BOLD,
                family::CONTROL,
            ]
            .map(|name| (name, FontFamily::Name(name.into())))
        });
        let family = names.iter().find(|(name, _)| *name == family).map_or_else(
            || FontFamily::Name(family.into()),
            |(_, shared)| shared.clone(),
        );
        FontId::new(size, family)
    }

    /// The height of a line of text set at `size` — the line box. One rule
    /// for all text: 1.3 times the size, rounded to a whole point, so every
    /// line box is a whole number of points tall and a line never changes
    /// height with what is typed into it. (Apple's own text styles sit
    /// between about 1.2 and 1.35 times the size.)
    #[must_use]
    pub fn line_height(size: f32) -> f32 {
        (size * 1.3).round()
    }

    /// A step of the scale as it is drawn at the text size in use: rounded
    /// to half a point, so a few sizes are rasterised, not one for every
    /// factor.
    fn scaled(size: f32) -> f32 {
        (size * scale() * 2.0).round() / 2.0
    }

    /// An icon's size when it sits beside words (a tab, a menu row, a
    /// button's icon), grown with the text size as SF Symbols grow with
    /// the text they sit beside. An icon alone (an icon button, a symbol
    /// over video) keeps its size.
    #[must_use]
    pub fn symbol(size: f32) -> f32 {
        scaled(size)
    }

    /// A height that holds a line of `size` text (a row, a control), grown
    /// with the text size: `height` at the default, taller by as much as
    /// the line grew. Its padding stays as it is, as Dynamic Type's rows
    /// do. Chrome (the tab bar, the toolbar) keeps its height, as Apple's
    /// bars do.
    #[must_use]
    pub fn grow(height: f32, size: f32) -> f32 {
        height + (line_height(scaled(size)) - line_height(size)).max(0.0)
    }

    /// Display: Home's featured title without a logo; the Quick Connect
    /// code.
    #[must_use]
    pub fn display() -> FontId {
        font(size::DISPLAY, family::BOLD)
    }

    /// Title: a page's title; the detail card's and the player's title.
    #[must_use]
    pub fn title() -> FontId {
        font(size::TITLE, family::BOLD)
    }

    /// Heading: a section or shelf; a dialog's title.
    #[must_use]
    pub fn heading() -> FontId {
        font(size::HEADING, family::SEMIBOLD)
    }

    /// Headline: an emphasised row or card name, a tagline.
    #[must_use]
    pub fn headline() -> FontId {
        font(size::BODY, family::SEMIBOLD)
    }

    /// Label: a row's label beside its control.
    #[must_use]
    pub fn label() -> FontId {
        font(size::BODY, family::MEDIUM)
    }

    /// Body: running text, list rows, menu items.
    #[must_use]
    pub fn body() -> FontId {
        font(size::BODY, family::REGULAR)
    }

    /// Control: the words on a button, a segmented control or a select, at
    /// the control's size (`Size::text`: Callout, Body or Large).
    #[must_use]
    pub fn control(size: f32) -> FontId {
        font(size, family::CONTROL)
    }

    /// Text the user types, at the field's size.
    #[must_use]
    pub fn input(size: f32) -> FontId {
        font(size, family::REGULAR)
    }

    /// Callout: the sidebar's and tab bar's words; smaller running text.
    #[must_use]
    pub fn callout() -> FontId {
        font(size::CALLOUT, family::REGULAR)
    }

    /// Callout in Medium: a poster's or an episode's title.
    #[must_use]
    pub fn callout_medium() -> FontId {
        font(size::CALLOUT, family::MEDIUM)
    }

    /// Caption: second lines, metadata, tooltips, notes.
    #[must_use]
    pub fn caption() -> FontId {
        font(size::CAPTION, family::REGULAR)
    }

    /// Section: the label over a group of rows, in secondary text colour,
    /// sentence case.
    #[must_use]
    pub fn section() -> FontId {
        font(size::CAPTION, family::SEMIBOLD)
    }

    /// Micro: a badge; the word under a segmented control's icon.
    #[must_use]
    pub fn micro() -> FontId {
        font(size::MICRO, family::SEMIBOLD)
    }

    /// A font of one of the UI's families at a step of the scale — for the
    /// few places that pick a weight a role does not have (the gallery).
    /// `at` must be one of [`size::ALL`].
    #[must_use]
    pub fn at(at: f32, family: &str) -> FontId {
        debug_assert!(size::ALL.contains(&at), "{at} is not on the scale");
        font(at, family)
    }
}

/// A drop-down list — what a menu and a select open. Ours: Apple publishes
/// no menu metrics for the 26 design.
pub mod menu {
    /// A row's height at the default text size, and the room between the
    /// rows and the panel's edge.
    pub const ROW: f32 = 30.0;
    pub const INSET: f32 = 6.0;

    /// How frosted a floating panel's glass (a list, a popover, a tooltip)
    /// is at the clear end of the glass setting; the setting frosts it on
    /// from there (`material::floored`). It lies over words — often
    /// another control's — and its own rows must win: at the clear end the
    /// words behind read as sharply as its own and the two collide. Apple's
    /// menus are thick regular glass for the same reason. Compared over a
    /// page of selects: at 0.25 the words behind still read, at 0.5 they
    /// are smudges that still compete with the rows, at 0.75 only their
    /// light is left.
    pub const MIN_FROST: f32 = 0.75;

    /// A row's height, grown with the text size.
    #[must_use]
    pub fn row() -> f32 {
        super::text::grow(ROW, super::text::size::BODY)
    }
    /// The height a separator takes, line and room around it.
    pub const SEPARATOR: f32 = 11.0;
    /// The least room between a row's words and its shortcut.
    pub const SHORTCUT_GAP: f32 = 28.0;
    /// Padding left and right of a row's text; the gap after a check mark.
    pub const PAD_X: f32 = 11.0;
    pub const MARK_GAP: f32 = 9.0;
    /// Between a list or popover and the control (or bar) it opened beside,
    /// and between a list and the edge of the window — the margin the bars
    /// keep ([`super::tab_bar::MARGIN`]), so a list never sits closer to
    /// the edge than the bar it came from.
    pub const GAP: f32 = 8.0;
    pub const MARGIN: f32 = 12.0;
    pub const RADIUS: f32 = 15.0;
    /// The tallest and widest a list gets: a longer one scrolls (a film
    /// with thirty subtitle tracks), a row too long is cut short.
    pub const MOST_TALL: f32 = 372.0;
    pub const MOST_WIDE: f32 = 420.0;
    /// The scroll bar of a list that scrolls: its width, its room from the
    /// edge, its fill.
    pub const BAR: f32 = 4.0;
    pub const BAR_INSET: f32 = 4.0;
    pub const BAR_FILL: f32 = 0.35;
    /// The highlighted row's corner, and how white it goes (of 1). A soft
    /// lift of the glass under the pointer, as a row of an iPadOS menu
    /// has — not a slab of the accent colour, which shouted over
    /// everything else on the panel and was the first thing seen when a
    /// list opened.
    pub const HIGHLIGHT_RADIUS: f32 = 9.0;
    pub const HIGHLIGHT: f32 = 0.16;
    /// The shadow under the list — deeper than a control's: Apple describes
    /// a menu as thicker glass that "casts deeper, richer shadows".
    pub const SHADOW: f32 = 0.55;
}

/// A row of a list or a settings form. Ours.
pub mod list {
    /// A row's height, and with a second line.
    pub const ROW: f32 = 44.0;
    pub const ROW_TALL: f32 = 58.0;
    pub const PAD_X: f32 = 12.0;
    pub const GAP: f32 = 10.0;
    pub const RADIUS: f32 = 10.0;
    pub const ICON: f32 = 18.0;
    pub const CHEVRON: f32 = 15.0;
    /// An icon on a tile ([`super::color::TILE`]): the tile's side, its
    /// corner, and the symbol on it.
    pub const TILE: f32 = 28.0;
    pub const TILE_RADIUS: f32 = 7.0;
    pub const TILE_ICON: f32 = 16.0;

    /// Where a row's words start when its icon is on a tile — for a line
    /// between rows, or words under a row, to line up with them.
    #[must_use]
    pub fn tiled_inset() -> f32 {
        PAD_X + super::text::symbol(TILE) + GAP
    }
    /// How white the row goes under the pointer and under a press (of
    /// 255), and how much of the accent colour shows it is the current one.
    pub const HOVER: f32 = 14.0;
    pub const PRESS: f32 = 12.0;
    pub const SELECTED: f32 = 0.3;
    /// A row pointed out (`list_row::flash`): how much accent, how long it
    /// holds and then fades (seconds), and how long it waits to be drawn
    /// before it is let go.
    pub const FLASH: f32 = 0.35;
    pub const FLASH_HOLD: f64 = 0.8;
    pub const FLASH_FADE: f64 = 0.5;
    pub const FLASH_WAIT: f64 = 1.0;
}

/// A sidebar. Ours.
pub mod sidebar {
    /// Room between the panel's edge and its rows, and between rows.
    pub const PAD: f32 = 10.0;
    pub const GAP: f32 = 2.0;
    /// A row, a heading, and the extra room above a heading that is not
    /// the first.
    pub const ROW: f32 = 34.0;
    pub const HEADER: f32 = 24.0;
    pub const GROUP_GAP: f32 = 12.0;
    /// Under its search field, before the first row.
    pub const SEARCH_GAP: f32 = 8.0;
    pub const ROW_RADIUS: f32 = 9.0;
    pub const PAD_X: f32 = 10.0;
    pub const ICON: f32 = 16.0;
    pub const ICON_GAP: f32 = 10.0;
    /// An icon on a tile: the tile's side and corner, the symbol on it.
    pub const TILE: f32 = 24.0;
    pub const TILE_RADIUS: f32 = 6.0;
    pub const TILE_ICON: f32 = 14.0;
    /// The person's row at the top (Settings' profile): its height and
    /// their picture's side.
    pub const PERSON_ROW: f32 = 54.0;
    pub const PERSON_PICTURE: f32 = 38.0;
    pub const TEXT: f32 = super::text::size::CALLOUT;
    /// How white a row is: the current one, under the pointer, and the
    /// extra under a press (of 255).
    pub const CURRENT: f32 = 34.0;
    pub const HOVER: f32 = 14.0;
    pub const PRESS: f32 = 12.0;
    pub const SHADOW: f32 = 0.3;
}

/// A tab bar that opens into a sidebar. Ours: Apple publishes the
/// behaviour, not the measurements.
pub mod tab_bar {
    /// The bar: its height, its distance from the window's edges (the
    /// sidebar keeps the same distance), and the room at its ends.
    pub const HEIGHT: f32 = 44.0;
    /// The size of every control on the bar's line — back and forward,
    /// search, the avatar: as tall as the bar, so the whole row is one
    /// height.
    pub const CONTROLS: super::Size = super::Size::Large;
    pub const MARGIN: f32 = 12.0;
    pub const PAD: f32 = 4.0;
    /// A tab: its height, the padding beside its content, its icon, the
    /// gap between icon and word, the word's size, and the gap between
    /// tabs.
    pub const TAB_HEIGHT: f32 = 36.0;
    pub const TAB_PAD_X: f32 = 12.0;
    pub const ICON: f32 = 16.0;
    pub const ICON_GAP: f32 = 7.0;
    pub const TEXT: f32 = super::text::size::CALLOUT;
    pub const GAP: f32 = 2.0;
    /// How wide it is as a sidebar.
    pub const SIDEBAR_WIDTH: f32 = 240.0;
    /// Every piece of glass on the bar's line casts this shadow: Apple's
    /// glass casts one under every piece (WWDC25 219), not only the bar.
    pub const SHADOW: f32 = 0.35;
    /// The most places on the bar; the rest are in the sidebar. Apple:
    /// "aim for a default list of five or fewer", and no overflow tab (HIG
    /// Tab bars).
    pub const MOST_TABS: usize = 5;
    /// The gap between the bar and the action's round glass beside it
    /// (`TabBar::action`): close enough to read as the bar's, apart enough
    /// to be its own piece. Chosen.
    pub const ACTION_GAP: f32 = 8.0;
    /// The button at the bar's end (`TabBar::more`): the gap either side
    /// of the thin line before it, the line's width and height, and the
    /// dot that says a tab had no room. Chosen.
    pub const MORE_GAP: f32 = 4.0;
    pub const MORE_LINE: f32 = 1.0;
    pub const MORE_LINE_HEIGHT: f32 = 20.0;
    pub const MORE_DOT: f32 = 3.5;
    /// How strong the bars' symbols and words are while the window is not
    /// in front. Apple dims them "to reinforce which window is active"
    /// (WWDC26 269) without saying how much; this is the secondary ink's
    /// step, chosen.
    pub const INACTIVE: f32 = 0.6;
}

/// The splash screen. Ours.
pub mod splash {
    use super::Color32;

    /// The two paces of the drop (now the glass loader's): its turning and
    /// changes of outline, and its droplets, which go slower (both set by
    /// eye).
    pub const DROP_SPEED: f32 = 0.4;
    pub const DROPLETS_SPEED: f32 = 0.7;

    /// The glass of the drop, opened over the window at the splash's end, is
    /// scaled for a window whose shorter side is this many points, within
    /// these limits.
    pub const REFERENCE: f32 = 620.0;
    pub const SCALE: (f32, f32) = (0.75, 2.4);

    /// The dark behind everything.
    pub const BACKGROUND: Color32 = Color32::from_rgb(6, 7, 12);

    /// Behind the glass, a wall of poster cards, as a streaming app's
    /// library is. How many rows of them fit the window's height; the gap
    /// between cards and their corner; how fast the rows drift, in points a
    /// second, alternate rows the other way; and how bright the line is
    /// that stands for a title.
    pub const POSTER_ROWS: f32 = 4.4;
    pub const POSTER_GAP: f32 = 14.0;
    pub const POSTER_RADIUS: f32 = 10.0;
    pub const POSTER_DRIFT: f32 = 16.0;
    pub const POSTER_TITLE: f32 = 0.16;
    /// A poster arriving pops into its card from this part of the card's
    /// size, on the bouncy spring.
    pub const POSTER_POP_FROM: f32 = 0.8;
    /// Posters are let onto the wall one at a time, at most this often, in
    /// seconds — so the wall is seen filling even when they all arrive at
    /// once: 24 take under two seconds. The splash doesn't open until
    /// the wall is full…
    pub const POP_EVERY: f64 = 0.07;
    /// …or until it has been up this long, in seconds, whatever has come.
    pub const FILL_MAX: f32 = 8.0;

    /// The loader under the splash's words: its drop's radius. (The splash
    /// is small and quiet.)
    pub const LOADER: f32 = 14.0;
    /// The logo at the top of the splash's column, above the badge: the box
    /// it is drawn in (its letters most of the height).
    pub const LOGO: eframe::egui::Vec2 = eframe::egui::Vec2::new(300.0, 100.0);
    /// At the end, how long the loader's droplets take to go into its drop
    /// before it grows over the window, in seconds.
    pub const GATHER: f32 = 0.3;

    /// The signed-in user's avatar in the splash's badge: how far inside
    /// the glass's edge it sits, so the rim still reads as glass; and how
    /// wide it is asked for from the server, in pixels (the badge at twice
    /// its size, for sharp displays).
    pub const AVATAR_INSET: f32 = 3.0;
    /// Once the avatar has arrived, the least time it is on screen before
    /// the splash may end, in seconds — so it never pops in and straight
    /// out again.
    pub const AVATAR_HOLD: f32 = 0.8;
    /// Switching accounts: how long the account being left
    /// shows in the badge before it turns over, and how long the turn
    /// takes — the old face shrinking to an edge, the new one opening out.
    pub const FLIP_AFTER: f32 = 0.6;
    pub const FLIP: f32 = 0.7;
    /// How much the badge lifts towards you halfway through the turn, and
    /// how far over it lands before settling back (both as a scale).
    pub const FLIP_LIFT: f32 = 0.18;
    pub const FLIP_LAND: f32 = 1.08;
    /// The turned-away side's light: a face edge-on is this bright.
    pub const FLIP_SHADE: f32 = 0.35;
    pub const AVATAR_PX: u32 = 112;
    /// The cards when there is no poster for them — the first start, or
    /// after signing out: greys, a few shades apart, so that the wall has
    /// edges for the glass to bend but no colour to compete with it. The
    /// glass shows them grey too: it stays neutral until the user's posters
    /// bring colour (a tint here made the loader look purple at the start).
    pub const POSTERS: [Color32; 8] = [
        Color32::from_gray(58),
        Color32::from_gray(92),
        Color32::from_gray(70),
        Color32::from_gray(112),
        Color32::from_gray(80),
        Color32::from_gray(50),
        Color32::from_gray(102),
        Color32::from_gray(66),
    ];
    /// How light the grey posters are drawn, out of 255: held back, so the
    /// name over them can be read and the glass is the brightest thing in
    /// the window.
    pub const POSTER_GREY_LIGHT: u8 = 150;
    /// The shade over the wall: how dark over the middle, and at the
    /// window's corners.
    pub const POSTER_SHADE: (f32, f32) = (0.08, 0.84);

    /// The radius every glass length below is written for: the glass
    /// loader scales them by its own radius against this.
    pub const DROP: f32 = 98.0;

    /// One of the outlines the drop keeps changing between: its size and
    /// its corner as parts of its radius — the same both ways, so every
    /// outline is the same from every side — and how many waves run round
    /// its edge and how deep they are, also as a part of its radius.
    pub struct Shape {
        pub size: f32,
        pub corner: f32,
        pub waves: f32,
        pub depth: f32,
    }
    /// A circle: also what the drop is when it arrives and when it opens.
    pub const ROUND: Shape = Shape {
        size: 1.0,
        corner: 1.0,
        waves: 0.0,
        depth: 0.0,
    };
    /// A circle, a nine-sided cookie, a pentagon, a rounded square, a sun,
    /// a four-sided cookie, a six-sided one, a rounded triangle. No long
    /// shapes, and nothing with more waves than nine: the twelve-waved
    /// burst was too busy. The cookies, the pentagon
    /// and the sun are from Google's Material 3 loading indicator; the
    /// depths are ours, by eye.
    pub const SHAPES: [Shape; 8] = [
        ROUND,
        Shape {
            waves: 9.0,
            depth: 0.075,
            ..ROUND
        },
        Shape {
            waves: 5.0,
            depth: 0.07,
            ..ROUND
        },
        Shape {
            size: 0.9,
            corner: 0.34,
            ..ROUND
        },
        Shape {
            waves: 8.0,
            depth: 0.13,
            ..ROUND
        },
        Shape {
            waves: 4.0,
            depth: 0.17,
            ..ROUND
        },
        Shape {
            waves: 6.0,
            depth: 0.1,
            ..ROUND
        },
        Shape {
            waves: 3.0,
            depth: 0.15,
            ..ROUND
        },
    ];
    /// How long the drop keeps one outline, in seconds (Google's keeps one
    /// for about 0.65), and how fast it turns — steadily, never in jumps —
    /// in radians a second.
    pub const SHAPE_STEP: f32 = 0.66;
    pub const TURN_SPEED: f32 = 1.8;

    /// The glass. How far apart two drops start reaching for each other;
    /// the width of the band along the edge that bends light, and how far
    /// the very edge bends it; how far the colours part there, as a part
    /// of the bend; the glint toward the light and the crescent away from
    /// it; how much darker the very edge is; and how far its shadow spreads
    /// (the loader sets its own shadow's darkness).
    pub const REACH: f32 = 44.0;
    pub const BEVEL: f32 = 38.0;
    pub const BEND: f32 = 32.0;
    pub const DISPERSION: f32 = 0.08;
    pub const GLINT: f32 = 0.9;
    pub const CAUSTIC: f32 = 0.55;
    pub const RIM: f32 = 0.3;
    pub const SHADOW_BLUR: f32 = 20.0;

    /// Timing, in seconds. The earliest a finished step is shown, and the
    /// least time between two; how long it rests after the last before it
    /// ends; and how long the drop has to grow over the window before the
    /// glass starts to thin.
    pub const FIRST_STEP_AT: f32 = 0.6;
    pub const STEP_GAP: f32 = 0.42;
    pub const SETTLE: f32 = 0.1;
    /// How long the drop takes to grow over the window, in seconds; then the
    /// glass fades. Set by eye: slow enough to watch the drop grow.
    pub const OPEN: f32 = 0.75;
    /// Then, the drop grown, how long the app takes to come through it as
    /// the glass thins away, in seconds — after the growing, not during it.
    pub const FADE: f32 = 0.6;
    /// Opened, how far past the window's corners the drop reaches beyond
    /// its own bending edge — generously, because it is still finding its
    /// way back to a circle as it opens — and how much what is seen through
    /// it is magnified before the glass thins.
    pub const OVER: f32 = 120.0;
    pub const ZOOM: f32 = 0.05;
}

/// The setup screen. Ours.
pub mod setup {
    /// How wide the column of words, fields and buttons is, and how tall —
    /// the same on every step, its content from the top, so the badge, the
    /// title and the step dots don't move between steps. Tall enough for
    /// the tallest step (signing in, Quick Connect: 454 measured).
    pub const COLUMN: f32 = 340.0;
    pub const COLUMN_HEIGHT: f32 = 460.0;
    /// How long something has to be under way before the screen says so,
    /// in seconds — so a quick answer doesn't flash a status.
    pub const STATUS_DELAY: f64 = 0.25;
    /// How many lines of text the status slot holds — an error or what is
    /// being waited for. The slot is always this tall, so nothing moves
    /// when it fills; a longer error ends in
    /// "…".
    pub const STATUS_ROWS: usize = 2;
    /// How far a step's content rises as it comes in, in points.
    pub const ENTER_RISE: f32 = 14.0;
    /// How dark the window goes behind the column, so the words and the
    /// glass fields read over the wall: in the middle, and fading out
    /// this far beyond the column on each side.
    pub const DIM: f32 = 0.85;
    pub const DIM_REACH: f32 = 340.0;
    /// The room between the Quick Connect code's halves (its type is
    /// Display).
    pub const CODE_GAP: f32 = 18.0;
    /// The round icon over each step's title: across, and its glyph.
    pub const BADGE: f32 = 56.0;
    pub const BADGE_ICON: f32 = 24.0;
}

/// The welcome tour: drawn over the signed-in window like
/// the setup screen's column ([`setup`]), on a darker page. Ours.
pub mod welcome {
    /// How dark the window goes behind the tour, all over (the setup's
    /// dim pool goes on top of it, round the column).
    pub const SCRIM: f32 = 0.6;
    /// How wide a setup card is: room for a row's name beside its
    /// choices, and for three option cards.
    pub const WIDE: f32 = 560.0;
    /// A step's card: how wide, the gap to what it points at, how far it
    /// keeps from the window's edge, the room inside, its corner.
    pub const CALLOUT: f32 = 340.0;
    pub const CALLOUT_GAP: f32 = 16.0;
    pub const MARGIN: f32 = 24.0;
    pub const PAD: f32 = 18.0;
    pub const RADIUS: f32 = 22.0;
    /// The spotlight: room round what it lights, its corner at most, and
    /// the ring's width.
    pub const SPOT_PAD: f32 = 6.0;
    pub const SPOT_RADIUS: f32 = 18.0;
    pub const RING: f32 = 2.0;
    /// The setup's sample subtitle at normal size, and the size of the
    /// Discord status it shows.
    pub const SUBTITLE: f32 = 34.0;
    pub const DISCORD_W: f32 = 280.0;
    pub const DISCORD_H: f32 = 96.0;
    /// The logo at the top of the setup's card, building as it goes.
    pub const LOGO: f32 = 64.0;
    /// The setup's finale after Done: how long the card takes to fade,
    /// how long the logo stays in the middle before the end, how long the
    /// end (the O opening onto Home) takes, in seconds; the logo's height
    /// in the middle; how dark the film goes behind it.
    pub const FINALE_CARD_OUT: f64 = 0.4;
    pub const FINALE_HOLD: f64 = 2.6;
    pub const FINALE_OPEN: f64 = 1.0;
    pub const FINALE_LOGO: f32 = 150.0;
    pub const FINALE_DARK: f32 = 0.85;
    /// The rim of light along the end's widening opening: its width, and
    /// how bright it starts (of 1).
    pub const FINALE_RIM: f32 = 2.0;
    pub const FINALE_RIM_LIGHT: f32 = 0.5;
}

/// Step dots (`ui::components::StepDots`). Ours, in the proportions of
/// Apple's page control.
pub mod dots {
    /// A dot across; the current step's capsule, long; the gap between.
    pub const DOT: f32 = 6.0;
    pub const CURRENT: f32 = 18.0;
    pub const GAP: f32 = 7.0;
    /// How bright a step done is, and one to come (white, `0.0..=1.0`);
    /// the current one is full white.
    pub const DONE: f32 = 0.6;
    pub const TO_COME: f32 = 0.22;
    /// How far above the setup's form they sit.
    pub const ABOVE: f32 = 22.0;
}

/// The glass loader (`ui::components::GlassLoader`): the splash's drop at
/// any size. Every length is a part of the drop's radius. Ours.
pub mod loader {
    /// The radius when none is asked for, and the least it may be.
    pub const RADIUS: f32 = 14.0;
    pub const SMALLEST: f32 = 6.0;
    /// How many droplets bud off it; how far out the furthest goes, and how
    /// far one sits when it is back (part-way in, so it shows as a bud);
    /// and a droplet's radius at its largest.
    pub const DROPLETS: u8 = 3;
    pub const FLING: f32 = 1.7;
    pub const RESTING: f32 = 0.75;
    pub const DROPLET: f32 = 0.3;
    /// How long one droplet takes to go out and back, in seconds of the
    /// droplets' pace (`splash::DROPLETS_SPEED`), and how fast they all
    /// drift round, in radians for each of those seconds.
    pub const BEAT: f32 = 1.6;
    pub const ORBIT: f32 = 0.9;
    /// Room for the shadow round the loader's square, and how dark the
    /// shadow is (lighter than the splash's big drop's).
    pub const SHADOW_ROOM: f32 = 0.5;
    pub const SHADOW: f32 = 0.25;
    /// The soft light behind it for the glass to bend: how bright under the
    /// drop (white, `0.0..=1.0`), and how far out it reaches, as a part of
    /// the loader's reach.
    pub const BACKLIGHT: f32 = 0.28;
    pub const BACKLIGHT_REACH: f32 = 0.95;
}

/// A toolbar. Ours.
pub mod toolbar {
    pub const HEIGHT: f32 = 44.0;
    /// Room at each end of the glass, and between its controls.
    pub const PAD: f32 = 4.0;
    pub const GAP: f32 = 2.0;
    /// A nudge on a control (an update on offer, at the avatar): a dot
    /// this wide in radius, set this far in from the control's corner, in
    /// a ring of the page's colour (`color::page()`) so it stands off any
    /// picture.
    pub const NUDGE: f32 = 4.0;
}

/// A tooltip. Ours; the delay is in the range desktop systems use.
pub mod tooltip {
    /// How long the pointer rests on a control before its tooltip shows,
    /// in seconds.
    pub const DELAY: f64 = 0.35;
    /// How soon after one tooltip goes the next shows at once, without the
    /// wait, in seconds: moving along a row of controls reads each in turn.
    pub const WARM: f64 = 0.5;
    /// The room between the control and the tooltip above it.
    pub const GAP: f32 = 6.0;
    pub const PAD_X: f32 = 9.0;
    pub const PAD_Y: f32 = 5.0;
    pub const RADIUS: f32 = 9.0;
}

/// The home screen. Ours.
pub mod home {
    use eframe::egui::Vec2;

    /// The hero's height: this part of the window, kept between these.
    pub const HERO_PART: f32 = 0.75;
    pub const HERO_MIN: f32 = 420.0;
    pub const HERO_MAX: f32 = 1400.0;
    /// How long a slide shows before the next, in seconds.
    pub const SLIDE_SECONDS: f64 = 8.0;
    /// The hero's words: how wide at most, how far from the hero's foot,
    /// and the gaps between them.
    pub const TEXT_WIDTH: f32 = 520.0;
    pub const TEXT_BOTTOM: f32 = 56.0;
    pub const TEXT_GAP: f32 = 12.0;
    /// A slide's title logo fits in this box; a title without one is this
    /// big.
    pub const LOGO_WIDTH: f32 = 420.0;
    pub const LOGO_HEIGHT: f32 = 120.0;
    /// How much of that box a logo covers, whatever its shape.
    pub const LOGO_FILL: f32 = 0.4;
    pub const TITLE: f32 = super::text::size::DISPLAY;
    /// How dark the scrim over the backdrop gets, at the window's left edge.
    pub const SCRIM: f32 = 0.8;
    /// Where down the backdrop it starts fading out, as a part of its
    /// height; it is gone at the hero's foot.
    pub const FADE_FROM: f32 = 0.55;
    /// The slide dots: size, the current one's length, the gap, and how far
    /// from the hero's foot.
    pub const DOT: f32 = 6.0;
    pub const DOT_CURRENT: f32 = 32.0;
    pub const DOT_GAP: f32 = 6.0;
    pub const DOTS_BOTTOM: f32 = 22.0;
    /// The rows: a poster's width, a wide card's, the gap between cards,
    /// between rows, under a row's heading, and how far a row's arrow
    /// scrolls (a part of the row's width).
    pub const POSTER_WIDTH: f32 = 150.0;
    pub const WIDE_WIDTH: f32 = 300.0;
    pub const CARD_GAP: f32 = 16.0;
    pub const ROW_GAP: f32 = 32.0;
    pub const HEADING: f32 = 36.0;
    pub const PAGE: f32 = 0.8;
    /// On a Continue watching card under the pointer: the play mark's size,
    /// and how far the info button sits from the picture's corner.
    pub const PLAY_BADGE: f32 = 56.0;
    pub const BADGE_INSET: f32 = 8.0;
    /// Room under the last row.
    pub const BOTTOM: f32 = 48.0;
    /// The detail card a card zooms into: this part of the window wide and tall,
    /// kept between these; its middle this far down; its corners; how dark
    /// the page goes behind it; the padding inside it; and how far open it
    /// is before its words show.
    /// Its width, then its height: a part of the window, and the least and
    /// the most.
    pub const ZOOM_SIZE: ((f32, f32, f32), (f32, f32, f32)) =
        ((0.6, 400.0, 880.0), (0.8, 460.0, 900.0));
    /// The detail card's one spacing scale: between
    /// sections; under a section's heading; between the title and the line
    /// of facts, and between that and the buttons; between the facts in
    /// that line; between the things in a row (faces, scenes).
    pub const CARD_SECTION: f32 = 28.0;
    pub const CARD_HEADING: f32 = 12.0;
    pub const CARD_BLOCK: f32 = 14.0;
    pub const CARD_META: f32 = 14.0;
    pub const CARD_ITEM: f32 = 12.0;
    /// A face in the cast: its circle, and the room it and its two lines get.
    pub const FACE: f32 = 72.0;
    pub const FACE_ROOM: f32 = 96.0;
    /// Room under a row that scrolls sideways (cast, scenes), for its bar.
    pub const ROW_BAR_ROOM: f32 = 14.0;
    /// How visible an episode not aired yet is, of 1.
    pub const UPCOMING: f32 = 0.5;
    /// An episode's still, wide.
    pub const EPISODE_STILL: f32 = 176.0;
    /// How far an episode row's highlight (hover, playing) reaches past the
    /// row, and the room between rows: both highlights' reach and a clear
    /// gap, so a lit row never touches the next — or the heading above it.
    pub const EPISODE_LIT: Vec2 = Vec2::new(16.0, 8.0);
    pub const EPISODE_GAP: f32 = 2.0 * EPISODE_LIT.y + 12.0;
    /// In the player's episode list: the still, and the synopsis's lines.
    pub const EPISODE_STILL_COMPACT: f32 = 128.0;
    pub const EPISODE_LINES_COMPACT: usize = 2;
    /// A scene's still, wide.
    pub const SCENE: f32 = 200.0;
    /// A crew or detail line's label column.
    pub const DETAIL_LABEL: f32 = 96.0;
    /// The ratings' marks, this tall.
    pub const RATING_MARK: f32 = 18.0;
    /// Cinema: how far the card is scrolled before the page under its words
    /// is fully dark, as a part of its height; and how dark, of 1.
    pub const SCRIM_RISE: f32 = 0.35;
    pub const SCRIM_MOST: f32 = 0.94;
    /// Cinema: how much of what is under the fold shows at rest (the start
    /// of the synopsis, saying there is more), and the fade it goes into at
    /// the card's foot.
    pub const CARD_PEEK: f32 = 72.0;
    pub const CARD_FADE: f32 = 64.0;
    pub const ZOOM_CENTRE: f32 = 0.51;
    pub const ZOOM_RADIUS: f32 = 16.0;
    pub const ZOOM_DIM: f32 = 0.66;
    pub const ZOOM_PAD: f32 = 32.0;
    /// How far open the card is when its words start to show: they come
    /// in as it arrives, not before.
    pub const ZOOM_REVEAL_FROM: f32 = 0.55;
    /// A card grown out of the hero is see-through until it is this far
    /// open, so it melts out of (and back into) the hero's own picture.
    pub const ZOOM_HERO_FADE: f32 = 0.7;
    /// Where down the card its fade starts, and its colour.
    pub const ZOOM_FADE_FROM: f32 = 0.35;
    pub const ZOOM_FADE: (u8, u8, u8) = (24, 23, 22);
    /// The ratings before the facts: Rotten Tomatoes' score from which it
    /// is fresh; the gap after each rating; the room round a site's mark.
    pub const FRESH_FROM: f32 = 60.0;
    pub const RATING_GAP: f32 = 12.0;
    pub const MARK_PAD: f32 = 4.0;
    /// The pictures asked for, in pixels wide.
    pub const ZOOM_BACKDROP_PX: u32 = 1280;
    pub const POSTER_PX: u32 = 320;
    pub const WIDE_PX: u32 = 600;
    pub const BACKDROP_PX: u32 = 1920;
    pub const LOGO_PX: u32 = 800;
}

/// Pictures from the server, and what shows while they load.
pub mod art {
    /// How many `BlurHash` placeholders are decoded in one frame at most —
    /// each well under a millisecond; a screenful arriving at once is
    /// spread over a few frames.
    pub const BLURS_A_FRAME: usize = 12;
}

/// A filter chip. Ours.
pub mod chip {
    /// Between its icon, words and chevron.
    pub const GAP: f32 = 6.0;
    /// A plain chip's fill while off, of 255.
    pub const REST: u8 = 44;
}

/// A shortcut's key caps (`ui::components::KeyCombo`). Ours.
pub mod key_combo {
    /// A cap's height, and its least width (a single key is square).
    pub const CAP: f32 = 24.0;
    pub const PAD: f32 = 7.0;
    pub const GAP: f32 = 4.0;
    pub const RADIUS: f32 = 6.0;
    /// Its outline, and how far its lower edge shows below it.
    pub const EDGE: f32 = 1.0;
    pub const DEPTH: f32 = 1.5;
    /// Its face and its lower edge, of 255.
    pub const FILL: u8 = 22;
    pub const SHADE: u8 = 40;
    /// How far the hover wash reaches past the caps.
    pub const HOVER_PAD: f32 = 3.0;
}

/// A popover. Ours.
pub mod popover {
    /// Room between the panel's edge and its content.
    pub const PAD: f32 = 14.0;
    pub const RADIUS: f32 = 16.0;
    /// How far a popover keeps from the window's edges.
    pub const MARGIN: f32 = 16.0;
}

/// The popover of libraries from the top bar's end: its tiles' width, how
/// many to a row, and the gap between them. Ours.
pub mod libraries_popover {
    pub const TILE: f32 = 140.0;
    pub const COLUMNS: usize = 3;
    pub const GAP: f32 = 10.0;
}

/// The account menu: a menu of what concerns the user, its rows a
/// [`menu`]'s, with the saved accounts in a menu of their own beside it.
/// Ours.
pub mod account_menu {
    /// Its width and the accounts menu's, padding included.
    pub const WIDTH: f32 = 240.0;
    pub const SWITCH_WIDTH: f32 = 230.0;
    /// Its content's height before it has been measured once.
    pub const GUESS: f32 = 240.0;
    /// Who is signed in, at its top: the row's height and the picture's.
    pub const HEADER: f32 = 44.0;
    pub const HEADER_AVATAR: f32 = 30.0;
    /// An account's picture in a row of the accounts menu.
    pub const AVATAR: f32 = 20.0;
    /// Between the accounts menu and the menu it comes out of: close, as a
    /// macOS submenu is, but not on it — glass never lies on glass.
    pub const GAP: f32 = 4.0;
}

/// What's new: the card a new version opens with, a step per highlight.
/// Ours.
pub mod whats_new {
    /// The card's width at most, the room inside it and its corner.
    pub const WIDTH: f32 = 540.0;
    pub const PAD: f32 = 22.0;
    pub const RADIUS: f32 = 26.0;
    /// The example at the top of each step: its height and corner.
    pub const DEMO: f32 = 230.0;
    pub const DEMO_RADIUS: f32 = 16.0;
    /// The card's heading: an accent tile as a Settings row's, its corner
    /// and its glyph.
    pub const TILE: f32 = 28.0;
    pub const TILE_RADIUS: f32 = 7.0;
    pub const TILE_ICON: f32 = 16.0;
    /// A highlight's icon: the disc it sits on, and the glyph.
    pub const BADGE: f32 = 30.0;
    pub const BADGE_ICON: f32 = 17.0;
    /// How dark the app goes behind the card.
    pub const SCRIM: f32 = 0.45;
    /// The most highlights a version shows: more and none of them is read.
    pub const MOST: usize = 5;
}

/// A dialog (alert or sheet). Ours.
/// The quick switcher: the search panel that the search
/// button grows into. Ours.
pub mod switcher {
    /// How wide the field and the results are at most, and how far they
    /// keep from the window's sides.
    pub const WIDTH: f32 = 880.0;
    pub const SIDE: f32 = 32.0;
    /// Where the field's top is, as a part of the window's height.
    pub const TOP: f32 = 0.10;
    /// The results' corners, the padding round them, and the gap between
    /// the field and the results (two pieces of glass, never one on the
    /// other).
    pub const RADIUS: f32 = 26.0;
    pub const PAD: f32 = 16.0;
    pub const GAP: f32 = 10.0;
    /// The results are rows of cards (Libraries, Series, Films, Music):
    /// this many to a row at most, this far apart; each row's heading, and
    /// the gap between rows.
    pub const COLUMNS: usize = 7;
    /// The most libraries found by name, a row each, above the rest.
    pub const LIBRARIES: usize = 3;
    pub const POSTER_GAP: f32 = 14.0;
    pub const HEADING: f32 = 22.0;
    pub const ROW_GAP: f32 = 12.0;
    /// The gap above "See all results", under the results.
    pub const LINK_GAP: f32 = 8.0;
    /// How wide a result's poster is asked for, in pixels.
    pub const POSTER_PX: u32 = 200;
    /// How dark the page behind goes.
    pub const SCRIM: f32 = 0.35;
    /// How long typing must pause before the server is asked, in seconds
    /// (the field's debounce).
    pub const PAUSE: f64 = 0.3;
    /// The light that runs along the results' top edge while searching:
    /// how thick, and how far below the edge.
    pub const LIGHT: f32 = 2.0;
    pub const LIGHT_INSET: f32 = 1.0;
    /// The results never reach closer than this to the window's bottom;
    /// past that they scroll.
    pub const BOTTOM: f32 = 24.0;
    /// The glass flying between the button and the field stretches along
    /// its way as the slider's knob does: at most this much longer (and
    /// half as much thinner), reached at this speed (points per second).
    /// When it lands it swings the other way — the `wobble` preset.
    pub const STRETCH: f32 = 0.35;
    pub const STRETCH_SPEED: f32 = 2600.0;
}

/// The player's credits view: the picture shrunk to the top
/// left, what to watch next beside and under it. Ours, after Disney+'s.
pub mod credits {
    /// How wide the shrunk picture is, as a part of the window; the room
    /// round everything, and between the picture and what is beside it.
    pub const SHRINK: f32 = 0.42;
    pub const MARGIN: f32 = 32.0;
    pub const GAP: f32 = 20.0;
    /// The corner of the shrunk picture and of the next episode's still;
    /// how dark the art behind is drawn (of 255, white) so words read on
    /// it, and how dark it goes toward the foot (of 1); how wide and how
    /// many lines a story runs at most; how wide the next episode's still
    /// is at most.
    pub const RADIUS: f32 = 18.0;
    pub const BACKDROP_SHADE: u8 = 90;
    pub const FOOT_DARK: f32 = 0.75;
    pub const OVERVIEW_WIDTH: f32 = 560.0;
    pub const STORY_LINES: usize = 3;
    pub const STILL_WIDTH: f32 = 360.0;
    /// The row of more picks: the gap between; a poster is as tall as the
    /// room under the picture, between these widths (so the row
    /// fills the screen).
    pub const ROW_GAP: f32 = 14.0;
    pub const POSTER_LEAST: f32 = 110.0;
    pub const POSTER_MOST: f32 = 300.0;
    /// Room kept under a row for its scroll bar.
    pub const ROW_FOOT: f32 = 12.0;
    /// Room kept at the top right for the player's corner (Watch together,
    /// Cast).
    pub const CORNER_ROOM: f32 = 110.0;
    /// A series' end screen: how long the next episode counts down, in
    /// seconds; how dark the countdown fills its button (of 255); how wide
    /// a still in the row of more episodes may be (as tall as the room).
    pub const COUNTDOWN: f64 = 8.0;
    pub const COUNTDOWN_FILL: u8 = 40;
    pub const STILL_LEAST: f32 = 220.0;
    pub const STILL_MOST: f32 = 520.0;
    /// After the view is put away, how long its "What's next" button stays
    /// up without the controls, in seconds; the room it takes in the
    /// column over the picture.
    pub const REOPEN_SHOWN: f64 = 5.0;
    pub const REOPEN_ROOM: f32 = 200.0;
    /// How long the credits play before the view comes, in seconds (at
    /// most half of short credits): at once is abrupt.
    pub const OPEN_AFTER: f64 = 5.0;
}

/// The settings page. Ours.
pub mod settings {
    use super::Color32;
    use eframe::egui::Vec2;
    /// The column's width at most, and the gap under the title.
    pub const WIDTH: f32 = 640.0;
    pub const GAP: f32 = 24.0;
    /// How wide a slider in a row is.
    pub const SLIDER: f32 = 180.0;
    /// A server's card at the top of its page: the room round it, its
    /// tile's side, the gap between its lines.
    pub const CARD_PAD: f32 = 16.0;
    pub const CARD_TILE: f32 = 56.0;
    pub const CARD_LINE_GAP: f32 = 4.0;
    /// The License page's status card, and its key field's width.
    pub const LICENSE_PLACEHOLDER: f32 = 150.0;
    pub const LICENSE_FIELD: f32 = 210.0;
    /// Settings → Profile: the person's picture, and how dark it goes
    /// under its buttons while pointed at.
    pub const PROFILE_PICTURE: f32 = 88.0;
    pub const PROFILE_SCRIM: f32 = 0.5;
    /// The upload symbol over the picture while it is pointed at.
    pub const PROFILE_UPLOAD: f32 = 26.0;
    /// The spinner over the picture while a new one is sent.
    pub const PROFILE_SPINNER: f32 = 26.0;
    /// The crop dialog (a picture chosen for the profile): how dark it
    /// goes outside the circle, how bright the circle's line is, and how
    /// much a step of the scroll wheel scales it (exponent per point).
    pub const CROP_DIM: f32 = 0.6;
    pub const CROP_LINE: f32 = 0.6;
    pub const CROP_SCROLL: f32 = 0.004;
    /// A Quick Connect code: Jellyfin's are six digits.
    pub const QUICK_CODE: usize = 6;
    /// Devices listed before "Show more": the recent ones, as Apple's
    /// device lists show a few before the rest.
    pub const DEVICES_SHOWN: usize = 5;
    /// How long a row of a list takes to grow open or close, in seconds:
    /// the rest of the devices, or one signed out.
    pub const LIST_REVEAL: f32 = 0.28;
    /// Room under the last section, so it scrolls clear of the window's
    /// bottom edge.
    pub const BOTTOM: f32 = 48.0;
    /// The sections' sidebar: its width, and the gap between it and the
    /// section beside it.
    pub const SIDEBAR: f32 = 220.0;
    pub const SIDEBAR_GAP: f32 = 24.0;
    /// Below this width of the page the sidebar and a section no longer
    /// fit side by side: Settings becomes a list of the sections that
    /// leads into each, as iPad Settings does in a narrow window.
    pub const NARROW: f32 = 760.0;
    /// The gap under the way back to that list.
    pub const BACK_GAP: f32 = 4.0;
    /// Settings → Ratings: a site's tile (its logo over its name), how
    /// tall the logo is drawn, and the gap between tiles.
    pub const RATING_TILE: Vec2 = Vec2::new(104.0, 66.0);
    pub const RATING_LOGO: f32 = 20.0;
    pub const RATING_GAP: f32 = 8.0;
    /// How far a section rises as it comes in.
    pub const ENTER_RISE: f32 = 12.0;
    /// A group of rows on glass: the gap between groups, the room inside,
    /// and the gap under a group's heading.
    pub const GROUP_GAP: f32 = 22.0;
    pub const GROUP_PAD: f32 = 6.0;
    pub const HEADING_GAP: f32 = 6.0;
    /// Option cards in a group: the room round them, and between them.
    pub const CARDS_PAD: f32 = 10.0;
    pub const CARDS_GAP: f32 = 8.0;
    /// The glass preview: its height, its corner, and the colours of the
    /// picture under the glass (koi orange, teal, violet, cream, on night).
    pub const PREVIEW: f32 = 150.0;
    pub const PREVIEW_RADIUS: f32 = 16.0;
    /// The subtitle example: its height, and its words' size at normal.
    /// (The poster-size example uses Home's own poster size.)
    pub const SUBTITLE_EXAMPLE: f32 = 90.0;
    pub const SUBTITLE_FONT: f32 = 16.0;
    /// How far its outline reaches, and its shadow falls.
    pub const SUBTITLE_OUTLINE: f32 = 1.5;
    pub const SUBTITLE_SHADOW: f32 = 2.0;
    /// The subtitle example's picture: night at the top, lightening to dusk
    /// behind the words, so a black outline or shadow still shows on it.
    pub const SUBTITLE_DUSK: Color32 = Color32::from_rgb(84, 96, 132);
    pub const PREVIEW_NIGHT: Color32 = Color32::from_rgb(18, 22, 38);
    pub const PREVIEW_INKS: [Color32; 4] = [
        Color32::from_rgb(232, 116, 59),
        Color32::from_rgb(29, 158, 117),
        Color32::from_rgb(127, 119, 221),
        Color32::from_rgb(242, 236, 222),
    ];
    /// The preview's capsules: how tall, the gap between rows.
    pub const PREVIEW_BAND: f32 = 18.0;
    pub const PREVIEW_BAND_GAP: f32 = 10.0;
    /// The words under the glass slider's stops.
    pub const STOP_GAP: f32 = 2.0;
    /// Lines of words inside a group (a release's notes): the gap
    /// between them.
    pub const LINE_GAP: f32 = 3.0;
    /// Storage's bar of the whole: its height, the least a kind's part is,
    /// the key's dots and the gap between its entries, and the kinds'
    /// colours in the order the page lists the kinds (the glass preview's
    /// own).
    pub const STORAGE_BAR: f32 = 10.0;
    pub const STORAGE_SLIVER: f32 = 4.0;
    pub const STORAGE_DOT: f32 = 4.0;
    pub const STORAGE_KEY_GAP: f32 = 16.0;
    /// The placeholder for the total while it is measured: as wide as
    /// "176 MB" in the title's size.
    pub const STORAGE_SKELETON: f32 = 96.0;
    pub const STORAGE_INKS: [Color32; 4] = PREVIEW_INKS;
    /// About: the logo's height, and the room round it.
    pub const LOGO: f32 = 84.0;
    pub const LOGO_ROOM: f32 = 28.0;
}

/// The search page: everything the server has, with
/// filters. Ours.
pub mod search_page {
    /// The field is as wide as the quick switcher's ([`super::switcher::WIDTH`]);
    /// the results' column is this wide at most, centred under it.
    pub const COLUMN: f32 = 1200.0;
    /// The gap under the field, under the filters, and between sections;
    /// a section's heading.
    pub const GAP: f32 = 16.0;
    pub const RESULTS_GAP: f32 = 28.0;
    pub const SECTION_GAP: f32 = 28.0;
    pub const HEADING: f32 = 34.0;
    /// The empty page: its icon's size, and the gap under it.
    pub const EMPTY_ICON: f32 = 40.0;
    pub const EMPTY_GAP: f32 = 12.0;
    /// How far down the page the empty state sits, as a part of what is
    /// left under the filters.
    pub const EMPTY_AT: f32 = 0.3;
    /// The results: a card's least width (the grid fits as many as it can),
    /// the gap between cards, and how many rows a list (episodes, songs)
    /// shows under "All" before its "Show all".
    pub const CARD_MIN: f32 = 140.0;
    pub const CARD_GAP: f32 = 18.0;
    pub const ROWS_UNDER_ALL: usize = 4;
    /// How many of each kind the server is asked for under "All", and how
    /// many of one kind under its own filter.
    pub const EACH: u32 = 12;
    pub const LIMIT: u32 = 60;
    /// The light along the field's bottom while it searches.
    pub const LIGHT: f32 = 2.0;
    /// The row of filters under the kinds: the gap between them, and
    /// under the kinds.
    pub const REFINE_GAP: f32 = 8.0;
    /// The genre popover: its width, the gap between its chips, and how
    /// tall it grows before it scrolls.
    pub const GENRES_WIDTH: f32 = 440.0;
    /// A library's filter panel: its width, its tallest, the gap under a
    /// section, and under a section's title.
    pub const PANEL_WIDTH: f32 = 560.0;
    pub const PANEL_MAX: f32 = 460.0;
    pub const PANEL_SECTION_GAP: f32 = 16.0;
    pub const PANEL_TITLE_GAP: f32 = 8.0;
    pub const GENRES_GAP: f32 = 6.0;
    pub const GENRES_MAX: f32 = 340.0;
    /// The oldest decade offered when the server gives no years.
    pub const OLDEST_DECADE: u32 = 1930;
}

/// A media row: a landscape picture (an episode's still) with a title and a
/// second line beside it.
pub mod media_row {
    /// The picture: its width, and its height to width (16:9).
    pub const THUMB: f32 = 112.0;
    pub const ASPECT: f32 = 9.0 / 16.0;
    pub const RADIUS: f32 = 7.0;
    /// Padding round the row, and the gap between picture and words.
    pub const PAD: f32 = 6.0;
    pub const GAP: f32 = 12.0;
    pub const ICON: f32 = 20.0;
    /// How much lighter it goes under the pointer and when pressed, of 255.
    pub const HOVER: f32 = 14.0;
    pub const PRESS: f32 = 10.0;
}

/// A poster card: a poster with its title, and a second line, under it.
/// A library's cover as Koi draws it (`PosterCard::collage`): its newest
/// posters side by side over a dark, blurred likeness of the first, with
/// the library's kind in the corner. Ours.
pub mod library_cover {
    /// The front poster's height, as a part of the cover's, and the
    /// posters' corners.
    pub const POSTER_HEIGHT: f32 = 0.8;
    pub const POSTER_RADIUS: f32 = 4.0;
    /// The fan: how far apart the posters sit, as a part of the front
    /// one's width; how much each place back turns (radians, about 6°),
    /// shrinks, dims and sinks (points).
    pub const SPREAD: f32 = 0.62;
    pub const TILT: f32 = 0.1;
    pub const DEPTH_SCALE: f32 = 0.13;
    pub const DEPTH_DIM: f32 = 0.16;
    pub const SINK: f32 = 3.0;
    /// The soft shadow under each poster: how far down, how far it
    /// spreads, in how many layers, and how dark in all (of 255).
    pub const SHADOW_DROP: f32 = 2.5;
    pub const SHADOW_SPREAD: f32 = 5.0;
    pub const SHADOW_LAYERS: usize = 4;
    pub const SHADOW: f32 = 150.0;
    /// How bright the backdrop is drawn (of 255): the blurred likeness of
    /// the front poster, or, while that is missing, the poster itself,
    /// darker so its detail doesn't compete.
    pub const BACKDROP: f32 = 190.0;
    pub const BACKDROP_SHARP: f32 = 90.0;
    /// How dark the backdrop gets at the bottom (of 255).
    pub const FLOOR: f32 = 170.0;
    /// The kind's icon: its size, and how far in from the bottom left.
    pub const ICON: f32 = 14.0;
    pub const ICON_INSET: f32 = 8.0;
}

pub mod poster {
    /// Height to width of the poster itself (2:3, as Jellyfin's are), and of
    /// a wide still (16:9).
    pub const ASPECT: f32 = 1.5;
    pub const WIDE_ASPECT: f32 = 9.0 / 16.0;
    pub const RADIUS: f32 = 10.0;
    /// The watched bar along a picture's foot: how thick, how far in from
    /// the edges, and its track's darkness (of 255).
    pub const PROGRESS: f32 = 4.0;
    pub const PROGRESS_INSET: f32 = 8.0;
    pub const PROGRESS_TRACK: f32 = 150.0;
    /// The watched check (`ui::watched_check`): its diameter, how
    /// far in from the picture's corner, its icon's size, and how dark its
    /// edge is (of 255).
    pub const WATCHED: f32 = 20.0;
    pub const WATCHED_INSET: f32 = 8.0;
    pub const WATCHED_ICON: f32 = 12.0;
    pub const WATCHED_RIM: f32 = 90.0;
    /// The gap between the poster and the title, and the title's and the
    /// second line's sizes.
    pub const GAP: f32 = 6.0;
    pub const TITLE: f32 = super::text::size::CALLOUT;
    pub const SUBTITLE: f32 = super::text::size::CAPTION;
    /// The icon shown while there is no picture.
    pub const ICON: f32 = 28.0;
    /// How much lighter it goes under the pointer and when pressed, of 255.
    pub const HOVER: f32 = 22.0;
    pub const PRESS: f32 = 14.0;
    /// A title too long for the card scrolls while the pointer is on it:
    /// after this long (seconds), at this speed (points a second), with
    /// this gap before it comes round again.
    pub const SCROLL_DELAY: f64 = 0.5;
    pub const SCROLL_SPEED: f64 = 34.0;
    pub const SCROLL_GAP: f32 = 28.0;
}

pub mod dialog {
    pub const WIDTH: f32 = 400.0;
    pub const RADIUS: f32 = 26.0;
    /// Padding round the content, the gap between its parts and between
    /// its buttons, and the extra room above the buttons.
    pub const PAD: f32 = 24.0;
    pub const GAP: f32 = 10.0;
    pub const ABOVE_BUTTONS: f32 = 10.0;
    /// The width inside the padding: the content's, and a sheet's fields'.
    pub const INNER: f32 = WIDTH - 2.0 * PAD;
    /// How dark the page behind goes.
    pub const SCRIM: f32 = 0.45;
    /// How frosted a dialog's glass is at the clear end of the glass
    /// setting, as a floating panel's (`menu::MIN_FROST`): it sits over the
    /// page's content, and the scrim dims those words but leaves them sharp.
    pub const MIN_FROST: f32 = super::menu::MIN_FROST;
    /// How big the panel is when it starts to arrive, as a part of its
    /// full size.
    pub const ARRIVE_SCALE: f32 = 0.94;
}

/// Swatches (`ui::components::Swatches`): each disc's side and the gap
/// between them; the chosen one's ring, and the gap inside it.
pub mod swatch {
    pub const SIDE: f32 = 24.0;
    pub const GAP: f32 = 8.0;
    pub const RING: f32 = 2.0;
    pub const RING_GAP: f32 = 2.0;
}

/// The stepper (`ui::components::Stepper`): the Mac's narrow capsule, an
/// up arrow over a down arrow. Its width, the gap to the value beside it,
/// the arrows' size, how far the divider stops short of the edges, and how
/// a half lights under the pointer and pressed (of 255).
pub mod stepper {
    pub const WIDTH: f32 = 22.0;
    pub const GAP: f32 = 8.0;
    pub const SYMBOL: f32 = 12.0;
    pub const DIVIDER_INSET: f32 = 5.0;
    pub const HOVER: f32 = 18.0;
    pub const PRESS: f32 = 34.0;
}

/// The code field (`ui::components::CodeField`): one box a digit. Each
/// box's size and the gap between them, its fill (of 255), the ring on the
/// box that is next, and how far the caret stops short of its edges.
pub mod code_field {
    use eframe::egui::Vec2;

    pub const BOX: Vec2 = Vec2::new(44.0, 54.0);
    pub const GAP: f32 = 8.0;
    pub const FILL: u8 = 22;
    pub const RING: f32 = 2.0;
    pub const CARET_INSET: f32 = 15.0;
}

/// A segmented control whose options have an icon above their word. Ours,
/// in the proportions of Apple's taller segmented controls and tab bars.
pub mod segmented {
    pub const STACK_HEIGHT: f32 = 54.0;
    pub const STACK_MIN_WIDTH: f32 = 68.0;
    /// The icon, the word's size, and the gap between them.
    pub const STACK_ICON: f32 = 18.0;
    pub const STACK_TEXT: f32 = super::text::size::MICRO;
    pub const STACK_GAP: f32 = 3.0;
    /// A badge on one option ("Alpha"): its height and the room either
    /// side of its word.
    pub const BADGE_HEIGHT: f32 = 14.0;
    pub const BADGE_PAD_X: f32 = 5.0;
    /// A plain control's track (on a panel or a bar), of 255: a faint
    /// fill, as Apple's own track is.
    pub const PLAIN_TRACK: u8 = 20;
}

/// Checkboxes and radio buttons. Ours.
pub mod choice {
    /// The box (or ring), its corner, and the gap to its label.
    pub const BOX: f32 = 20.0;
    pub const BOX_RADIUS: f32 = 6.0;
    pub const GAP: f32 = 9.0;
    /// The tick's size, and the radio dot's diameter.
    pub const MARK: f32 = 14.0;
    pub const DOT: f32 = 8.0;
    /// How far the box shrinks on each side while pressed.
    pub const PRESS_SHRINK: f32 = 1.5;
}

/// Option cards (`ui::components::OptionCard`): a choice that needs an
/// icon and a line of its own. Ours.
pub mod option_card {
    /// How tall a card is — room for two lines under its name — its
    /// corner, and the room inside it.
    pub const HEIGHT: f32 = 92.0;
    pub const RADIUS: f32 = 14.0;
    pub const PAD: f32 = 12.0;
    /// The icon's size, and the gap under it.
    pub const ICON: f32 = 18.0;
    pub const ICON_GAP: f32 = 6.0;
    /// The fill at rest and under the pointer, of 255; how much of the
    /// accent colour fills the chosen one, and its ring's width.
    pub const REST: u8 = 14;
    pub const HOVER: f32 = 10.0;
    pub const CHOSEN_FILL: f32 = 0.16;
    pub const RING: f32 = 1.5;
}

/// Progress indicators. Ours; the bar matches the slider's track.
pub mod progress {
    pub const BAR_WIDTH: f32 = 220.0;
    pub const BAR_HEIGHT: f32 = 6.0;
    /// The spinner: across, its line, how much of the ring is drawn (in
    /// turns), and the seconds one turn takes.
    pub const SPINNER: f32 = 20.0;
    pub const SPINNER_STROKE: f32 = 2.5;
    pub const SPINNER_SWEEP: f32 = 0.28;
    pub const SPIN_SECONDS: f32 = 0.9;
    /// The sweeping bar (a wait of unknown length, in a line): its height,
    /// how much of the track the moving part covers, and the seconds one
    /// sweep takes.
    pub const SWEEP_HEIGHT: f32 = 3.0;
    pub const SWEEP_PART: f32 = 0.32;
    pub const SWEEP_SECONDS: f32 = 1.1;
}

/// Badges. Ours.
pub mod badge {
    pub const HEIGHT: f32 = 20.0;
    pub const PAD_X: f32 = 7.0;
    /// A quiet badge's fill, as a wash (`color::wash`) of this much.
    pub const FILL: u8 = 40;
    pub const DISABLED: f32 = 0.4;
}

/// How Liquid Glass answers the pointer. Apple documents the behaviours
/// (WWDC25 session 219: glass flexes and lights up at once; light starts at
/// the contact point, spreads through the element and onto nearby glass;
/// knobs lift into glass while held) and that glass answers a pointer more
/// quietly than a finger (HIG Motion) — but **publishes no numbers**. Every
/// amount below is ours. The starting points were third-party measurements
/// of the touch versions, roughly halved for a mouse.
pub mod liquid {
    /// How far outside a control the pointer starts to matter, in points.
    pub const REACH: f32 = 56.0;
    /// How far a held pill's pointer must move before the pill follows it:
    /// less than that is a press, and the pill stays where it is.
    pub const DRAG_START: f32 = 6.0;

    /// **The two glasses and the glass setting** (`ui::material`). The
    /// setting is Apple's Clear ↔ Tinted slider, matched to iPadOS 26 measured at each step:
    ///
    /// - Regular glass (bars, menus, panels, controls; carries words) is
    ///   frosted `REGULAR_FROST.0 + REGULAR_FROST.1 × setting`, and dimmed
    ///   until what shows through it under its words is no brighter than a
    ///   grey of `REGULAR_GREY.0 − REGULAR_GREY.1 × setting` (of 255):
    ///   iPadOS holds 125 at Clear and 80 at Tinted.
    /// - Clear glass (controls over video; symbols only) is frosted
    ///   `CLEAR_FROST × setting` and held at `CLEAR_GREY`.
    ///
    /// The dim follows the picture, point by point: little over a dark
    /// part, more over a bright one, never more than the `…_MOST_DIM`.
    pub const REGULAR_FROST: (f32, f32) = (0.2, 0.8);
    pub const REGULAR_GREY: (f32, f32) = (125.0, 45.0);
    pub const REGULAR_MOST_DIM: f32 = 0.75;
    pub const CLEAR_FROST: f32 = 0.5;
    pub const CLEAR_GREY: f32 = 125.0;
    /// Apple's own advice for clear glass over bright content is a 35 %
    /// dimming layer; this lets it go further over a blown-out picture.
    pub const CLEAR_MOST_DIM: f32 = 0.6;
    /// Light mode turns Regular glass's dim round: what shows through is
    /// lifted toward white until it is at least as light as a grey of
    /// `REGULAR_LIGHT_GREY.0 + REGULAR_LIGHT_GREY.1 × setting` (of 255),
    /// never more than `REGULAR_MOST_LIFT`. Dark words need a light ground
    /// as much as white words need a dark one; each point is lifted by
    /// what is behind that point. Clear glass stays dark in both modes: it
    /// carries white symbols over a picture.
    pub const REGULAR_LIGHT_GREY: (f32, f32) = (175.0, 39.0);
    pub const REGULAR_MOST_LIFT: f32 = 0.75;

    /// Clear glass has no colour of its own, so it needs these to be seen
    /// at all on a dark page: a faint even lift, and a hairline of light
    /// along its edge.
    pub const REST_LIFT: f32 = 0.035;
    pub const RIM_LINE: f32 = 0.14;
    /// Glass bends light in a band along its edge and is flat inside it.
    /// The band is never wider than this many points — so a small control
    /// has a clear, undistorted middle instead of being all edge — and
    /// light is never bent further than this fraction of the band, so
    /// nothing from the far side of a control shows up at its rim.
    pub const BEVEL_MAX: f32 = 9.0;
    pub const BEND_PER_BEVEL: f32 = 0.8;
    /// Where glass bends light its colours part (chromatic aberration):
    /// at the rim blue is read this much further in than green, as a part
    /// of the bend, and red this much less; the parting fades across the
    /// edge band. Real glass is about 0.007, which cannot be seen at a
    /// control's size — so this is a look, set by eye (the
    /// dev menu, F1, has a slider for it). It shows only where something
    /// with an edge is behind the rim. A held lens parts them more, as
    /// Apple's does.
    pub const DISPERSION: f32 = 0.5;
    /// How much the corners of glass are smoothed into its sides, as
    /// Apple's continuous corners are: the curve takes up this much more
    /// of each edge than a circle of the same radius would, and meets the
    /// edge gently instead of all at once (`widgets::shapes::corner`).
    /// `0.0` is a plain circular corner; `0.6` is Figma's measurement of
    /// Apple's. A capsule has no edge to spare and stays a circle.
    pub const CORNER_SMOOTHING: f32 = 0.6;
    pub const LENS_DISPERSION: f32 = 0.8;

    /// Even lift over the surface: hovering, pressing, focused.
    pub const HOVER_FLOOD: f32 = 0.035;
    pub const PRESS_FLOOD: f32 = 0.07;
    pub const FOCUS_FLOOD: f32 = 0.04;
    /// Hovering lights the border nearest the pointer — the light follows
    /// the edge; nothing is laid over the face of the control.
    pub const RIM_GLOW: f32 = 0.22;
    /// Pressing pools light at the pointer.
    pub const PRESS_GLOW: f32 = 0.15;
    /// The pool's radius as a multiple of the control's shorter side — at
    /// rest, and how much it grows while the control is held.
    pub const GLOW_RADIUS: f32 = 1.5;
    pub const GLOW_RADIUS_HELD: f32 = 2.5;

    /// Lensing and rim boosts.
    pub const HOVER_REFRACTION: f32 = 0.22;
    pub const HOVER_SPECULAR: f32 = 0.4;
    pub const HOLD_REFRACTION: f32 = 0.3;
    pub const PRESS_SPECULAR: f32 = 0.5;
    /// How far the rim light swings toward the pointer.
    pub const LIGHT_SWING: f32 = 0.3;

    /// Pressing grows the control by this many points on its longer side
    /// (Apple: a pressed glass control scales and bounces).
    pub const PRESS_GROW: f32 = 3.0;
    /// The furthest a pressed control leans after a pointer dragged off it.
    /// (Hovering moves nothing, so a control never slides away from the
    /// pointer about to click it.)
    pub const LEAN_PRESS: f32 = 4.0;
    /// The most a pressed control stretches toward a pointer dragged off it.
    pub const STRETCH: f32 = 0.06;

    /// How far light from a pressed control reaches onto neighbouring glass,
    /// in points between their edges, and how strong it arrives.
    pub const SPILL_REACH: f32 = 72.0;
    pub const SPILL: f32 = 0.6;

    /// A held knob is solid at rest and lifts into a clear glass lens while
    /// it is held, growing by this factor: a toggle's knob, a slider's thumb,
    /// a segmented control's pill. The slider and pill figures are measured
    /// from Apple's adoption-guide videos (thumb about 1.4x, pill about 1.25x).
    pub const KNOB_GROW: f32 = 1.45;
    pub const SLIDER_GROW: f32 = 1.4;
    pub const PILL_GROW: f32 = 1.22;
    /// A lens, as against a pane of glass: it bends light only this far in
    /// from its edge (a fraction of its corner radius), so its middle stays
    /// sharp; it magnifies what is under it by this much; it has a bright
    /// edge and a soft shadow. All matched by eye to Apple's videos.
    pub const LENS_BEVEL: f32 = 0.5;
    /// A lens bends light less far than a pane does (as a fraction of its
    /// edge band): these lenses are small, and a strong bend drags pieces
    /// of the label under them up to the rim.
    pub const LENS_BEND: f32 = 0.4;
    pub const LENS_MAGNIFY: f32 = 1.08;
    pub const LENS_RIM: f32 = 0.6;
    pub const LENS_SHADOW: f32 = 0.38;
    /// How far a glass shadow spreads, in points.
    pub const SHADOW_BLUR: f32 = 9.0;
    /// The most a dragged knob stretches along its travel (it thins by half
    /// as much across), and the speed (points per second) at which it gets
    /// there. When the drag stops the stretch swings the other way first —
    /// see the `wobble` preset.
    pub const KNOB_STRETCH: f32 = 0.22;
    pub const KNOB_STRETCH_SPEED: f32 = 900.0;

    /// A disabled control's opacity.
    pub const DISABLED: f32 = 0.4;
    /// Width of the keyboard-focus ring, drawn on the control's own border.
    pub const FOCUS_RING_WIDTH: f32 = 2.0;
}

/// A page's scroll bar (`layout::scroll_bar`): hidden until the pointer is
/// over what scrolls. Its width under the pointer
/// (thinner at rest), and how strong its handle is at rest, while
/// scrolling, and under the pointer, of 1.
pub mod scroll {
    pub const BAR: f32 = 8.0;
    pub const DORMANT: f32 = 0.0;
    pub const ACTIVE: f32 = 0.55;
    pub const HELD: f32 = 0.9;
    /// How long a bar takes to fade in or out, seconds.
    pub const FADE: f32 = 0.25;
}
