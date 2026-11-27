//! Design tokens: every colour, size, radius, spacing step and interaction
//! amount the UI uses. Components and screens take their numbers from here
//! (ADR-0009 rule 2) — a literal colour or size anywhere else is a bug.
//!
//! Each group says where its numbers come from. "Apple" means read on an
//! Apple page (features/0008 §3 and Appendix D); "ours" means Apple publishes
//! nothing and the value is this project's own, tuned by eye in the gallery.

use eframe::egui::{Color32, FontFamily, FontId};

/// Colours. Dark only for now — the app has no light appearance.
pub(crate) mod color {
    use super::Color32;

    /// Primary text and icons.
    pub(crate) const TEXT: Color32 = Color32::WHITE;
    /// Secondary text (subtitles, metadata).
    pub(crate) const TEXT_SECONDARY: Color32 = Color32::from_gray(178);
    /// Tertiary text (hints, captions, disabled labels).
    pub(crate) const TEXT_TERTIARY: Color32 = Color32::from_gray(120);
    /// Secondary text on glass over a picture: white let through, not a
    /// grey — it takes on the colour behind the glass instead of turning
    /// muddy on it (Apple's vibrant labels).
    pub(crate) const ON_GLASS_SECONDARY: Color32 =
        Color32::from_rgba_premultiplied(196, 196, 196, 196);
    /// A track or an empty picture on glass over a picture.
    pub(crate) const ON_GLASS_TRACK: Color32 = Color32::from_rgba_premultiplied(56, 56, 56, 56);
    /// Text on a prominent (solid white) control.
    pub(crate) const TEXT_ON_PROMINENT: Color32 = Color32::from_rgb(18, 18, 20);

    /// The window behind everything.
    pub(crate) const PAGE: Color32 = Color32::from_rgb(14, 14, 16);
    /// A solid prominent control.
    pub(crate) const PROMINENT: Color32 = Color32::from_rgb(244, 244, 246);
    /// The flat stand-in for glass: fill and rim.
    pub(crate) const FLAT_FILL: Color32 = Color32::from_rgba_premultiplied(22, 22, 22, 22);
    pub(crate) const FLAT_RIM: Color32 = Color32::from_rgba_premultiplied(56, 56, 56, 56);
    /// A quiet hairline between things.
    pub(crate) const SEPARATOR: Color32 = Color32::from_rgba_premultiplied(28, 28, 28, 28);
    /// A control's track when it is not glass (slider rail, toggle off).
    pub(crate) const TRACK: Color32 = Color32::from_rgba_premultiplied(44, 44, 44, 44);

    /// Accent, "on" and destructive. Ours, in the neighbourhood of Apple's
    /// dark-mode system blue, green and red (not re-verified).
    pub(crate) const ACCENT: Color32 = Color32::from_rgb(10, 132, 255);
    pub(crate) const POSITIVE: Color32 = Color32::from_rgb(48, 209, 88);
    pub(crate) const DESTRUCTIVE: Color32 = Color32::from_rgb(255, 69, 58);
    /// The keyboard-focus ring.
    pub(crate) const FOCUS_RING: Color32 = Color32::from_rgb(120, 180, 255);
}

/// Spacing steps, in points. Ours: a 4-point scale.
pub(crate) mod space {
    pub(crate) const XS: f32 = 4.0;
    pub(crate) const S: f32 = 8.0;
    pub(crate) const M: f32 = 12.0;
    pub(crate) const L: f32 = 16.0;
    pub(crate) const XL: f32 = 24.0;
    pub(crate) const XXL: f32 = 32.0;
    /// Margin around a page's content.
    #[allow(dead_code, reason = "for the first page built on the foundation")]
    pub(crate) const PAGE: f32 = 28.0;
}

/// Corner radii, in points. Controls are capsules (Apple's default bordered
/// shape in the 26 design); these are for the things that are not.
pub(crate) mod radius {
    /// A poster card (the grid's existing radius).
    pub(crate) const CARD: f32 = 16.0;
    /// A panel, sheet or the gallery's specimen frames.
    pub(crate) const PANEL: f32 = 20.0;
    /// A text field — a rounded rectangle rather than a capsule, so a long
    /// field does not read as a button.
    pub(crate) const FIELD: f32 = 12.0;
    /// Small chips and badges.
    pub(crate) const CHIP: f32 = 7.0;
}

/// A control's size. Heights are ours: Apple publishes no macOS control
/// heights; its only stated numbers are a 28-point default and 20-point
/// minimum pointer target on macOS, and 44 on touch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum Size {
    Small,
    #[default]
    Medium,
    Large,
}

impl Size {
    /// The control's height.
    #[must_use]
    pub(crate) fn height(self) -> f32 {
        match self {
            Self::Small => 28.0,
            Self::Medium => 36.0,
            Self::Large => 44.0,
        }
    }

    /// Padding left and right of a label.
    #[must_use]
    pub(crate) fn pad_x(self) -> f32 {
        match self {
            Self::Small => 12.0,
            Self::Medium => 16.0,
            Self::Large => 20.0,
        }
    }

    /// Label text size.
    #[must_use]
    pub(crate) fn text(self) -> f32 {
        match self {
            Self::Small => 13.0,
            Self::Medium => 14.5,
            Self::Large => 16.0,
        }
    }

    /// Icon glyph size.
    #[must_use]
    pub(crate) fn icon(self) -> f32 {
        match self {
            Self::Small => 14.0,
            Self::Medium => 16.0,
            Self::Large => 18.0,
        }
    }
}

/// Font families registered by [`crate::ui::fonts`].
pub(crate) mod family {
    pub(crate) const REGULAR: &str = "ui";
    pub(crate) const MEDIUM: &str = "ui-medium";
    pub(crate) const SEMIBOLD: &str = "ui-semibold";
    pub(crate) const BOLD: &str = "ui-bold";
    /// The labels on controls — buttons, segmented controls. A family of
    /// its own, so their typeface and weight can be chosen apart from the
    /// rest of the text (the UI typeface's regular unless told otherwise).
    pub(crate) const CONTROL: &str = "ui-control";
}

/// Text styles. Sizes are ours; the weights follow Apple's habit of building
/// hierarchy from weight rather than a second typeface. The face is Inter
/// (features/0008 Appendix C), in four weights.
pub(crate) mod text {
    use super::{FontFamily, FontId, family};
    use std::sync::OnceLock;

    fn font(size: f32, family: &str) -> FontId {
        // A text style is asked for by every label on every frame, and a
        // family's name is a shared string: made once here and handed out,
        // not allocated again each time.
        static NAMES: OnceLock<[(&str, FontFamily); 5]> = OnceLock::new();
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
    pub(crate) fn line_height(size: f32) -> f32 {
        (size * 1.3).round()
    }

    /// A row label next to a control: medium weight, the size of body text.
    #[must_use]
    pub(crate) fn label() -> FontId {
        font(14.5, family::MEDIUM)
    }

    /// A page title.
    #[must_use]
    pub(crate) fn title() -> FontId {
        font(28.0, family::BOLD)
    }

    /// A featured item's name on Home, when it has no logo.
    pub(crate) fn display() -> FontId {
        font(super::home::TITLE, family::BOLD)
    }

    /// A section heading.
    #[must_use]
    pub(crate) fn heading() -> FontId {
        font(19.0, family::SEMIBOLD)
    }

    /// A sub-heading or an emphasised row label.
    #[must_use]
    pub(crate) fn subheading() -> FontId {
        font(14.5, family::SEMIBOLD)
    }

    /// Running text.
    #[must_use]
    pub(crate) fn body() -> FontId {
        font(14.5, family::REGULAR)
    }

    /// Small supporting text.
    #[must_use]
    pub(crate) fn caption() -> FontId {
        font(12.0, family::REGULAR)
    }

    /// A poster card's title, and the line under it.
    pub(crate) fn poster_title() -> FontId {
        font(super::poster::TITLE, family::MEDIUM)
    }

    pub(crate) fn poster_subtitle() -> FontId {
        font(super::poster::SUBTITLE, family::REGULAR)
    }

    /// A control's label at `size` points.
    #[must_use]
    pub(crate) fn control(size: f32) -> FontId {
        font(size, family::CONTROL)
    }

    /// A badge's few characters.
    #[must_use]
    pub(crate) fn badge() -> FontId {
        font(11.5, family::SEMIBOLD)
    }

    /// Text the user types.
    #[must_use]
    pub(crate) fn input(size: f32) -> FontId {
        font(size, family::REGULAR)
    }
}

/// A drop-down list — what a menu and a select open. Ours: Apple publishes
/// no menu metrics for the 26 design.
pub(crate) mod menu {
    /// A row's height, and the room between the rows and the panel's edge.
    pub(crate) const ROW: f32 = 30.0;
    pub(crate) const INSET: f32 = 6.0;
    /// The height a separator takes, line and room around it.
    pub(crate) const SEPARATOR: f32 = 11.0;
    /// The least room between a row's words and its shortcut.
    pub(crate) const SHORTCUT_GAP: f32 = 28.0;
    /// Padding left and right of a row's text; the gap after a check mark.
    pub(crate) const PAD_X: f32 = 11.0;
    pub(crate) const MARK_GAP: f32 = 9.0;
    /// Between the list and the control it dropped from, and between the
    /// list and the edge of the window.
    pub(crate) const GAP: f32 = 6.0;
    pub(crate) const MARGIN: f32 = 8.0;
    pub(crate) const RADIUS: f32 = 15.0;
    /// The tallest and widest a list gets: a longer one scrolls (a film
    /// with thirty subtitle tracks), a row too long is cut short.
    pub(crate) const MOST_TALL: f32 = 372.0;
    pub(crate) const MOST_WIDE: f32 = 420.0;
    /// The scroll bar of a list that scrolls: its width, its room from the
    /// edge, its fill.
    pub(crate) const BAR: f32 = 4.0;
    pub(crate) const BAR_INSET: f32 = 4.0;
    pub(crate) const BAR_FILL: f32 = 0.35;
    /// The highlighted row's corner, and how white it goes (of 1). A soft
    /// lift of the glass under the pointer, as a row of an iPadOS menu
    /// has — not a slab of the accent colour, which shouted over
    /// everything else on the panel and was the first thing seen when a
    /// list opened.
    pub(crate) const HIGHLIGHT_RADIUS: f32 = 9.0;
    pub(crate) const HIGHLIGHT: f32 = 0.16;
    /// The shadow under the list — deeper than a control's: Apple describes
    /// a menu as thicker glass that "casts deeper, richer shadows".
    pub(crate) const SHADOW: f32 = 0.55;
    /// How much a floating panel darkens what is behind it while the glass
    /// setting is at clear, so its text stays readable; none of it is left
    /// by the time the setting reaches frosted. Kept light: the panel's own
    /// frost ([`super::liquid::PANEL_FROST`]) does most of the work, and a
    /// heavy darkening made panels look like flat dark boxes, not glass.
    pub(crate) const CLEAR_DIM: f32 = 0.22;
}

/// A row of a list or a settings form. Ours.
pub(crate) mod list {
    /// A row's height, and with a second line.
    pub(crate) const ROW: f32 = 44.0;
    pub(crate) const ROW_TALL: f32 = 58.0;
    pub(crate) const PAD_X: f32 = 12.0;
    pub(crate) const GAP: f32 = 10.0;
    pub(crate) const RADIUS: f32 = 10.0;
    pub(crate) const ICON: f32 = 18.0;
    pub(crate) const CHEVRON: f32 = 15.0;
    /// How white the row goes under the pointer and under a press (of
    /// 255), and how much of the accent colour shows it is the current one.
    pub(crate) const HOVER: f32 = 14.0;
    pub(crate) const PRESS: f32 = 12.0;
    pub(crate) const SELECTED: f32 = 0.3;
}

/// A sidebar. Ours.
pub(crate) mod sidebar {
    /// Room between the panel's edge and its rows, and between rows.
    pub(crate) const PAD: f32 = 10.0;
    pub(crate) const GAP: f32 = 2.0;
    /// A row, a heading, and the extra room above a heading that is not
    /// the first.
    pub(crate) const ROW: f32 = 34.0;
    pub(crate) const HEADER: f32 = 24.0;
    pub(crate) const GROUP_GAP: f32 = 12.0;
    pub(crate) const ROW_RADIUS: f32 = 9.0;
    pub(crate) const PAD_X: f32 = 10.0;
    pub(crate) const ICON: f32 = 16.0;
    pub(crate) const ICON_GAP: f32 = 10.0;
    pub(crate) const TEXT: f32 = 13.5;
    /// How white a row is: the current one, under the pointer, and the
    /// extra under a press (of 255).
    pub(crate) const CURRENT: f32 = 34.0;
    pub(crate) const HOVER: f32 = 14.0;
    pub(crate) const PRESS: f32 = 12.0;
    pub(crate) const SHADOW: f32 = 0.3;
}

/// A tab bar that opens into a sidebar. Ours: Apple publishes the
/// behaviour, not the measurements.
pub(crate) mod tab_bar {
    /// The bar: its height, its distance from the window's edges (the
    /// sidebar keeps the same distance), and the room at its ends.
    pub(crate) const HEIGHT: f32 = 44.0;
    /// The size of every control on the bar's line — back and forward,
    /// search, the avatar: as tall as the bar, so the whole row is one
    /// height.
    pub(crate) const CONTROLS: super::Size = super::Size::Large;
    pub(crate) const MARGIN: f32 = 12.0;
    pub(crate) const PAD: f32 = 4.0;
    /// A tab: its height, the padding beside its content, its icon, the
    /// gap between icon and word, the word's size, and the gap between
    /// tabs.
    pub(crate) const TAB_HEIGHT: f32 = 36.0;
    pub(crate) const TAB_PAD_X: f32 = 12.0;
    pub(crate) const ICON: f32 = 16.0;
    pub(crate) const ICON_GAP: f32 = 7.0;
    pub(crate) const TEXT: f32 = 13.5;
    pub(crate) const GAP: f32 = 2.0;
    /// How wide it is as a sidebar.
    pub(crate) const SIDEBAR_WIDTH: f32 = 240.0;
    pub(crate) const SHADOW: f32 = 0.35;
}

/// The splash screen. Ours.
pub(crate) mod splash {
    use super::Color32;

    /// The two paces of the drop (now the glass loader's): its turning and
    /// changes of outline, and its droplets, which go slower (both set by
    /// eye).
    pub(crate) const DROP_SPEED: f32 = 0.4;
    pub(crate) const DROPLETS_SPEED: f32 = 0.7;

    /// The glass of the drop, opened over the window at the splash's end, is
    /// scaled for a window whose shorter side is this many points, within
    /// these limits.
    pub(crate) const REFERENCE: f32 = 620.0;
    pub(crate) const SCALE: (f32, f32) = (0.75, 2.4);

    /// The dark behind everything.
    pub(crate) const BACKGROUND: Color32 = Color32::from_rgb(6, 7, 12);

    /// Behind the glass, a wall of poster cards, as a streaming app's
    /// library is. How many rows of them fit the window's height; the gap
    /// between cards and their corner; how fast the rows drift, in points a
    /// second, alternate rows the other way; and how bright the line is
    /// that stands for a title.
    pub(crate) const POSTER_ROWS: f32 = 4.4;
    pub(crate) const POSTER_GAP: f32 = 14.0;
    pub(crate) const POSTER_RADIUS: f32 = 10.0;
    pub(crate) const POSTER_DRIFT: f32 = 16.0;
    pub(crate) const POSTER_TITLE: f32 = 0.16;
    /// A poster arriving pops into its card from this part of the card's
    /// size, on the bouncy spring.
    pub(crate) const POSTER_POP_FROM: f32 = 0.8;
    /// Posters are let onto the wall one at a time, at most this often, in
    /// seconds — so the wall is seen filling even when they all arrive at
    /// once: 24 take under two seconds. The splash doesn't open until
    /// the wall is full…
    pub(crate) const POP_EVERY: f64 = 0.07;
    /// …or until it has been up this long, in seconds, whatever has come.
    pub(crate) const FILL_MAX: f32 = 8.0;

    /// The loader under the splash's words: its drop's radius. (The splash
    /// is small and quiet.)
    pub(crate) const LOADER: f32 = 14.0;
    /// The logo at the top of the splash's column, above the badge: the box
    /// it is drawn in (its letters most of the height).
    pub(crate) const LOGO: eframe::egui::Vec2 = eframe::egui::Vec2::new(300.0, 100.0);
    /// At the end, how long the loader's droplets take to go into its drop
    /// before it grows over the window, in seconds.
    pub(crate) const GATHER: f32 = 0.3;

    /// The signed-in user's avatar in the splash's badge: how far inside
    /// the glass's edge it sits, so the rim still reads as glass; and how
    /// wide it is asked for from the server, in pixels (the badge at twice
    /// its size, for sharp displays).
    pub(crate) const AVATAR_INSET: f32 = 3.0;
    /// Once the avatar has arrived, the least time it is on screen before
    /// the splash may end, in seconds — so it never pops in and straight
    /// out again.
    pub(crate) const AVATAR_HOLD: f32 = 0.8;
    /// Switching accounts (features/0021): how long the account being left
    /// shows in the badge before it turns over, and how long the turn
    /// takes — the old face shrinking to an edge, the new one opening out.
    pub(crate) const FLIP_AFTER: f32 = 0.6;
    pub(crate) const FLIP: f32 = 0.7;
    /// How much the badge lifts towards you halfway through the turn, and
    /// how far over it lands before settling back (both as a scale).
    pub(crate) const FLIP_LIFT: f32 = 0.18;
    pub(crate) const FLIP_LAND: f32 = 1.08;
    /// The turned-away side's light: a face edge-on is this bright.
    pub(crate) const FLIP_SHADE: f32 = 0.35;
    pub(crate) const AVATAR_PX: u32 = 112;
    /// The cards when there is no poster for them — the first start, or
    /// after signing out: greys, a few shades apart, so that the wall has
    /// edges for the glass to bend but no colour to compete with it. The
    /// glass shows them grey too: it stays neutral until the user's posters
    /// bring colour (a tint here made the loader look purple at the start).
    pub(crate) const POSTERS: [Color32; 8] = [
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
    pub(crate) const POSTER_GREY_LIGHT: u8 = 150;
    /// The shade over the wall: how dark over the middle, and at the
    /// window's corners.
    pub(crate) const POSTER_SHADE: (f32, f32) = (0.08, 0.84);

    /// The radius every glass length below is written for: the glass
    /// loader scales them by its own radius against this.
    pub(crate) const DROP: f32 = 98.0;

    /// One of the outlines the drop keeps changing between: its size and
    /// its corner as parts of its radius — the same both ways, so every
    /// outline is the same from every side — and how many waves run round
    /// its edge and how deep they are, also as a part of its radius.
    pub(crate) struct Shape {
        pub(crate) size: f32,
        pub(crate) corner: f32,
        pub(crate) waves: f32,
        pub(crate) depth: f32,
    }
    /// A circle: also what the drop is when it arrives and when it opens.
    pub(crate) const ROUND: Shape = Shape {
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
    pub(crate) const SHAPES: [Shape; 8] = [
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
    pub(crate) const SHAPE_STEP: f32 = 0.66;
    pub(crate) const TURN_SPEED: f32 = 1.8;

    /// The glass. How far apart two drops start reaching for each other;
    /// the width of the band along the edge that bends light, and how far
    /// the very edge bends it; how far the colours part there, as a part
    /// of the bend; the glint toward the light and the crescent away from
    /// it; how much darker the very edge is; and how far its shadow spreads
    /// (the loader sets its own shadow's darkness).
    pub(crate) const REACH: f32 = 44.0;
    pub(crate) const BEVEL: f32 = 38.0;
    pub(crate) const BEND: f32 = 32.0;
    pub(crate) const DISPERSION: f32 = 0.08;
    pub(crate) const GLINT: f32 = 0.9;
    pub(crate) const CAUSTIC: f32 = 0.55;
    pub(crate) const RIM: f32 = 0.3;
    pub(crate) const SHADOW_BLUR: f32 = 20.0;

    /// Timing, in seconds. The earliest a finished step is shown, and the
    /// least time between two; how long it rests after the last before it
    /// ends; and how long the drop has to grow over the window before the
    /// glass starts to thin.
    pub(crate) const FIRST_STEP_AT: f32 = 0.6;
    pub(crate) const STEP_GAP: f32 = 0.42;
    pub(crate) const SETTLE: f32 = 0.1;
    /// How long the drop takes to grow over the window, in seconds; then the
    /// glass fades. Set by eye: slow enough to watch the drop grow.
    pub(crate) const OPEN: f32 = 0.75;
    /// Then, the drop grown, how long the app takes to come through it as
    /// the glass thins away, in seconds — after the growing, not during it.
    pub(crate) const FADE: f32 = 0.6;
    /// Opened, how far past the window's corners the drop reaches beyond
    /// its own bending edge — generously, because it is still finding its
    /// way back to a circle as it opens — and how much what is seen through
    /// it is magnified before the glass thins.
    pub(crate) const OVER: f32 = 120.0;
    pub(crate) const ZOOM: f32 = 0.05;
}

/// The setup screen (features/0011). Ours.
pub(crate) mod setup {
    /// How wide the column of words, fields and buttons is, and how tall —
    /// the same on every step, its content from the top, so the badge, the
    /// title and the step dots don't move between steps. Tall enough for
    /// the tallest step (signing in, Quick Connect: 454 measured).
    pub(crate) const COLUMN: f32 = 340.0;
    pub(crate) const COLUMN_HEIGHT: f32 = 460.0;
    /// How long something has to be under way before the screen says so,
    /// in seconds — so a quick answer doesn't flash a status.
    pub(crate) const STATUS_DELAY: f64 = 0.25;
    /// How many lines of text the status slot holds — an error or what is
    /// being waited for. The slot is always this tall, so nothing moves
    /// when it fills; a longer error ends in
    /// "…".
    pub(crate) const STATUS_ROWS: usize = 2;
    /// How far a step's content rises as it comes in, in points.
    pub(crate) const ENTER_RISE: f32 = 14.0;
    /// How dark the window goes behind the column, so the words and the
    /// glass fields read over the wall: in the middle, and fading out
    /// this far beyond the column on each side.
    pub(crate) const DIM: f32 = 0.85;
    pub(crate) const DIM_REACH: f32 = 340.0;
    /// The Quick Connect code: its size, and the room between its halves.
    pub(crate) const CODE_TEXT: f32 = 46.0;
    pub(crate) const CODE_GAP: f32 = 18.0;
    /// The round icon over each step's title: across, and its glyph.
    pub(crate) const BADGE: f32 = 56.0;
    pub(crate) const BADGE_ICON: f32 = 24.0;
}

/// Step dots (`ui::components::StepDots`). Ours, in the proportions of
/// Apple's page control.
pub(crate) mod dots {
    /// A dot across; the current step's capsule, long; the gap between.
    pub(crate) const DOT: f32 = 6.0;
    pub(crate) const CURRENT: f32 = 18.0;
    pub(crate) const GAP: f32 = 7.0;
    /// How bright a step done is, and one to come (white, `0.0..=1.0`);
    /// the current one is full white.
    pub(crate) const DONE: f32 = 0.6;
    pub(crate) const TO_COME: f32 = 0.22;
    /// How far above the setup's form they sit.
    pub(crate) const ABOVE: f32 = 22.0;
}

/// The glass loader (`ui::components::GlassLoader`): the splash's drop at
/// any size. Every length is a part of the drop's radius. Ours.
pub(crate) mod loader {
    /// The radius when none is asked for, and the least it may be.
    pub(crate) const RADIUS: f32 = 14.0;
    pub(crate) const SMALLEST: f32 = 6.0;
    /// How many droplets bud off it; how far out the furthest goes, and how
    /// far one sits when it is back (part-way in, so it shows as a bud);
    /// and a droplet's radius at its largest.
    pub(crate) const DROPLETS: u8 = 3;
    pub(crate) const FLING: f32 = 1.7;
    pub(crate) const RESTING: f32 = 0.75;
    pub(crate) const DROPLET: f32 = 0.3;
    /// How long one droplet takes to go out and back, in seconds of the
    /// droplets' pace (`splash::DROPLETS_SPEED`), and how fast they all
    /// drift round, in radians for each of those seconds.
    pub(crate) const BEAT: f32 = 1.6;
    pub(crate) const ORBIT: f32 = 0.9;
    /// Room for the shadow round the loader's square, and how dark the
    /// shadow is (lighter than the splash's big drop's).
    pub(crate) const SHADOW_ROOM: f32 = 0.5;
    pub(crate) const SHADOW: f32 = 0.25;
    /// The soft light behind it for the glass to bend: how bright under the
    /// drop (white, `0.0..=1.0`), and how far out it reaches, as a part of
    /// the loader's reach.
    pub(crate) const BACKLIGHT: f32 = 0.28;
    pub(crate) const BACKLIGHT_REACH: f32 = 0.95;
}

/// A toolbar. Ours.
pub(crate) mod toolbar {
    pub(crate) const HEIGHT: f32 = 44.0;
    /// Room at each end of the glass, and between its controls.
    pub(crate) const PAD: f32 = 4.0;
    pub(crate) const GAP: f32 = 2.0;
}

/// A tooltip. Ours; the delay is in the range desktop systems use.
pub(crate) mod tooltip {
    /// How long the pointer rests on a control before its tooltip shows,
    /// in seconds.
    pub(crate) const DELAY: f64 = 0.6;
    pub(crate) const PAD_X: f32 = 9.0;
    pub(crate) const PAD_Y: f32 = 5.0;
    pub(crate) const RADIUS: f32 = 9.0;
}

/// The home screen (features/0014). Ours.
pub(crate) mod home {
    use eframe::egui::Vec2;

    /// The hero's height: this part of the window, kept between these.
    pub(crate) const HERO_PART: f32 = 0.75;
    pub(crate) const HERO_MIN: f32 = 420.0;
    pub(crate) const HERO_MAX: f32 = 1400.0;
    /// How long a slide shows before the next, in seconds.
    pub(crate) const SLIDE_SECONDS: f64 = 8.0;
    /// The hero's words: how wide at most, how far from the hero's foot,
    /// and the gaps between them.
    pub(crate) const TEXT_WIDTH: f32 = 520.0;
    pub(crate) const TEXT_BOTTOM: f32 = 56.0;
    pub(crate) const TEXT_GAP: f32 = 12.0;
    /// A slide's title logo fits in this box; a title without one is this
    /// big.
    pub(crate) const LOGO_WIDTH: f32 = 420.0;
    pub(crate) const LOGO_HEIGHT: f32 = 120.0;
    pub(crate) const TITLE: f32 = 44.0;
    /// How dark the scrim over the backdrop gets, at the window's left edge.
    pub(crate) const SCRIM: f32 = 0.8;
    /// Where down the backdrop it starts fading out, as a part of its
    /// height; it is gone at the hero's foot.
    pub(crate) const FADE_FROM: f32 = 0.55;
    /// The slide dots: size, the current one's length, the gap, and how far
    /// from the hero's foot.
    pub(crate) const DOT: f32 = 6.0;
    pub(crate) const DOT_CURRENT: f32 = 32.0;
    pub(crate) const DOT_GAP: f32 = 6.0;
    pub(crate) const DOTS_BOTTOM: f32 = 22.0;
    /// The rows: a poster's width, a wide card's, the gap between cards,
    /// between rows, under a row's heading, and how far a row's arrow
    /// scrolls (a part of the row's width).
    pub(crate) const POSTER_WIDTH: f32 = 150.0;
    pub(crate) const WIDE_WIDTH: f32 = 300.0;
    pub(crate) const CARD_GAP: f32 = 16.0;
    pub(crate) const ROW_GAP: f32 = 32.0;
    pub(crate) const HEADING: f32 = 36.0;
    pub(crate) const PAGE: f32 = 0.8;
    /// On a Continue watching card under the pointer: the play mark's size,
    /// and how far the info button sits from the picture's corner.
    pub(crate) const PLAY_BADGE: f32 = 56.0;
    pub(crate) const BADGE_INSET: f32 = 8.0;
    /// Room under the last row.
    pub(crate) const BOTTOM: f32 = 48.0;
    /// The detail card a card zooms into — the same as the old card grid's
    /// (features/0006): this part of the window wide and tall,
    /// kept between these; its middle this far down; its corners; how dark
    /// the page goes behind it; the padding inside it; and how far open it
    /// is before its words show.
    /// Its width, then its height: a part of the window, and the least and
    /// the most.
    pub(crate) const ZOOM_SIZE: ((f32, f32, f32), (f32, f32, f32)) =
        ((0.6, 400.0, 880.0), (0.8, 460.0, 900.0));
    /// The detail card's one spacing scale (features/0014): between
    /// sections; under a section's heading; between the title and the line
    /// of facts, and between that and the buttons; between the facts in
    /// that line; between the things in a row (faces, scenes).
    pub(crate) const CARD_SECTION: f32 = 28.0;
    pub(crate) const CARD_HEADING: f32 = 12.0;
    pub(crate) const CARD_BLOCK: f32 = 14.0;
    pub(crate) const CARD_META: f32 = 14.0;
    pub(crate) const CARD_ITEM: f32 = 12.0;
    /// A face in the cast: its circle, and the room it and its two lines get.
    pub(crate) const FACE: f32 = 72.0;
    pub(crate) const FACE_ROOM: f32 = 96.0;
    /// Room under a row that scrolls sideways (cast, scenes), for its bar.
    pub(crate) const ROW_BAR_ROOM: f32 = 14.0;
    /// How visible an episode not aired yet is, of 1.
    pub(crate) const UPCOMING: f32 = 0.5;
    /// An episode's still, wide.
    pub(crate) const EPISODE_STILL: f32 = 176.0;
    /// How far an episode row's highlight (hover, playing) reaches past the
    /// row, and the room between rows: both highlights' reach and a clear
    /// gap, so a lit row never touches the next — or the heading above it.
    pub(crate) const EPISODE_LIT: Vec2 = Vec2::new(16.0, 8.0);
    pub(crate) const EPISODE_GAP: f32 = 2.0 * EPISODE_LIT.y + 12.0;
    /// In the player's episode list: the still, and the synopsis's lines.
    pub(crate) const EPISODE_STILL_COMPACT: f32 = 128.0;
    pub(crate) const EPISODE_LINES_COMPACT: usize = 2;
    /// A scene's still, wide.
    pub(crate) const SCENE: f32 = 200.0;
    /// A crew or detail line's label column.
    pub(crate) const DETAIL_LABEL: f32 = 96.0;
    /// The ratings' marks, this tall.
    pub(crate) const RATING_MARK: f32 = 18.0;
    /// Cinema: how far the card is scrolled before the page under its words
    /// is fully dark, as a part of its height; and how dark, of 1.
    pub(crate) const SCRIM_RISE: f32 = 0.35;
    pub(crate) const SCRIM_MOST: f32 = 0.94;
    /// Cinema: how much of what is under the fold shows at rest (the start
    /// of the synopsis, saying there is more), and the fade it goes into at
    /// the card's foot.
    pub(crate) const CARD_PEEK: f32 = 72.0;
    pub(crate) const CARD_FADE: f32 = 64.0;
    pub(crate) const ZOOM_CENTRE: f32 = 0.51;
    pub(crate) const ZOOM_RADIUS: f32 = 16.0;
    pub(crate) const ZOOM_DIM: f32 = 0.66;
    pub(crate) const ZOOM_PAD: f32 = 32.0;
    /// How far open the card is when its words start to show: they come
    /// in as it arrives, not before.
    pub(crate) const ZOOM_REVEAL_FROM: f32 = 0.55;
    /// A card grown out of the hero is see-through until it is this far
    /// open, so it melts out of (and back into) the hero's own picture.
    pub(crate) const ZOOM_HERO_FADE: f32 = 0.7;
    /// Where down the card its fade starts, and its colour.
    pub(crate) const ZOOM_FADE_FROM: f32 = 0.35;
    pub(crate) const ZOOM_FADE: (u8, u8, u8) = (24, 23, 22);
    /// The ratings before the facts: Rotten Tomatoes' score from which it
    /// is fresh; the gap after each rating; the room round a site's mark.
    pub(crate) const FRESH_FROM: f32 = 60.0;
    pub(crate) const RATING_GAP: f32 = 12.0;
    pub(crate) const MARK_PAD: f32 = 4.0;
    /// The pictures asked for, in pixels wide.
    pub(crate) const ZOOM_BACKDROP_PX: u32 = 1280;
    pub(crate) const POSTER_PX: u32 = 320;
    pub(crate) const WIDE_PX: u32 = 600;
    pub(crate) const BACKDROP_PX: u32 = 1920;
    pub(crate) const LOGO_PX: u32 = 800;
}

/// Pictures from the server, and what shows while they load.
pub(crate) mod art {
    /// How many `BlurHash` placeholders are decoded in one frame at most —
    /// each well under a millisecond; a screenful arriving at once is
    /// spread over a few frames.
    pub(crate) const BLURS_A_FRAME: usize = 12;
}

/// A filter chip. Ours.
pub(crate) mod chip {
    /// Between its icon, words and chevron.
    pub(crate) const GAP: f32 = 6.0;
    /// A plain chip's fill while off, of 255.
    pub(crate) const REST: u8 = 18;
}

/// A popover. Ours.
pub(crate) mod popover {
    /// Room between the panel's edge and its content.
    pub(crate) const PAD: f32 = 14.0;
    pub(crate) const RADIUS: f32 = 16.0;
}

/// A dialog (alert or sheet). Ours.
/// The quick switcher (features/0013): the search panel that the search
/// button grows into. Ours.
pub(crate) mod switcher {
    /// How wide the field and the results are at most, and how far they
    /// keep from the window's sides.
    pub(crate) const WIDTH: f32 = 880.0;
    pub(crate) const SIDE: f32 = 32.0;
    /// Where the field's top is, as a part of the window's height.
    pub(crate) const TOP: f32 = 0.10;
    /// The results' corners, the padding round them, and the gap between
    /// the field and the results (two pieces of glass, never one on the
    /// other).
    pub(crate) const RADIUS: f32 = 26.0;
    pub(crate) const PAD: f32 = 16.0;
    pub(crate) const GAP: f32 = 10.0;
    /// The results are rows of cards (Libraries, Series, Films, Music):
    /// this many to a row at most, this far apart; each row's heading, and
    /// the gap between rows.
    pub(crate) const COLUMNS: usize = 7;
    pub(crate) const POSTER_GAP: f32 = 14.0;
    pub(crate) const HEADING: f32 = 22.0;
    pub(crate) const ROW_GAP: f32 = 12.0;
    /// The gap above "See all results", under the results.
    pub(crate) const LINK_GAP: f32 = 8.0;
    /// How wide a result's poster is asked for, in pixels.
    pub(crate) const POSTER_PX: u32 = 200;
    /// How dark the page behind goes.
    pub(crate) const SCRIM: f32 = 0.35;
    /// How long typing must pause before the server is asked, in seconds
    /// (the field's debounce).
    pub(crate) const PAUSE: f64 = 0.3;
    /// The light that runs along the results' top edge while searching:
    /// how thick, and how far below the edge.
    pub(crate) const LIGHT: f32 = 2.0;
    pub(crate) const LIGHT_INSET: f32 = 1.0;
    /// The results never reach closer than this to the window's bottom;
    /// past that they scroll.
    pub(crate) const BOTTOM: f32 = 24.0;
    /// The glass flying between the button and the field stretches along
    /// its way as the slider's knob does: at most this much longer (and
    /// half as much thinner), reached at this speed (points per second).
    /// When it lands it swings the other way — the `wobble` preset.
    pub(crate) const STRETCH: f32 = 0.35;
    pub(crate) const STRETCH_SPEED: f32 = 2600.0;
}

/// The settings page. Ours.
pub(crate) mod settings {
    /// The column's width at most, and the gap under the title.
    pub(crate) const WIDTH: f32 = 640.0;
    pub(crate) const GAP: f32 = 24.0;
    /// How wide a slider in a row is.
    pub(crate) const SLIDER: f32 = 180.0;
}

/// The search page (features/0013): everything the server has, with
/// filters. Ours.
pub(crate) mod search_page {
    /// The field is as wide as the quick switcher's ([`super::switcher::WIDTH`]);
    /// the results' column is this wide at most, centred under it.
    pub(crate) const COLUMN: f32 = 1200.0;
    /// The gap under the field, under the filters, and between sections;
    /// a section's heading.
    pub(crate) const GAP: f32 = 16.0;
    pub(crate) const RESULTS_GAP: f32 = 28.0;
    pub(crate) const SECTION_GAP: f32 = 28.0;
    pub(crate) const HEADING: f32 = 34.0;
    /// The empty page: its icon's size, and the gap under it.
    pub(crate) const EMPTY_ICON: f32 = 40.0;
    pub(crate) const EMPTY_GAP: f32 = 12.0;
    /// How far down the page the empty state sits, as a part of what is
    /// left under the filters.
    pub(crate) const EMPTY_AT: f32 = 0.3;
    /// The results: a card's least width (the grid fits as many as it can),
    /// the gap between cards, and how many rows a list (episodes, songs)
    /// shows under "All" before its "Show all".
    pub(crate) const CARD_MIN: f32 = 140.0;
    pub(crate) const CARD_GAP: f32 = 18.0;
    pub(crate) const ROWS_UNDER_ALL: usize = 4;
    /// How many of each kind the server is asked for under "All", and how
    /// many of one kind under its own filter.
    pub(crate) const EACH: u32 = 12;
    pub(crate) const LIMIT: u32 = 60;
    /// The light along the field's bottom while it searches.
    pub(crate) const LIGHT: f32 = 2.0;
    /// The row of filters under the kinds: the gap between them, and
    /// under the kinds.
    pub(crate) const REFINE_GAP: f32 = 8.0;
    /// The genre popover: its width, the gap between its chips, and how
    /// tall it grows before it scrolls.
    pub(crate) const GENRES_WIDTH: f32 = 440.0;
    pub(crate) const GENRES_GAP: f32 = 6.0;
    pub(crate) const GENRES_MAX: f32 = 340.0;
    /// The oldest decade offered when the server gives no years.
    pub(crate) const OLDEST_DECADE: u32 = 1930;
}

/// A media row: a landscape picture (an episode's still) with a title and a
/// second line beside it.
pub(crate) mod media_row {
    /// The picture: its width, and its height to width (16:9).
    pub(crate) const THUMB: f32 = 112.0;
    pub(crate) const ASPECT: f32 = 9.0 / 16.0;
    pub(crate) const RADIUS: f32 = 7.0;
    /// Padding round the row, and the gap between picture and words.
    pub(crate) const PAD: f32 = 6.0;
    pub(crate) const GAP: f32 = 12.0;
    pub(crate) const ICON: f32 = 20.0;
    /// How much lighter it goes under the pointer and when pressed, of 255.
    pub(crate) const HOVER: f32 = 14.0;
    pub(crate) const PRESS: f32 = 10.0;
}

/// A poster card: a poster with its title, and a second line, under it.
pub(crate) mod poster {
    /// Height to width of the poster itself (2:3, as Jellyfin's are), and of
    /// a wide still (16:9).
    pub(crate) const ASPECT: f32 = 1.5;
    pub(crate) const WIDE_ASPECT: f32 = 9.0 / 16.0;
    pub(crate) const RADIUS: f32 = 10.0;
    /// The watched bar along a picture's foot: how thick, how far in from
    /// the edges, and its track's darkness (of 255).
    pub(crate) const PROGRESS: f32 = 4.0;
    pub(crate) const PROGRESS_INSET: f32 = 8.0;
    pub(crate) const PROGRESS_TRACK: f32 = 150.0;
    /// The gap between the poster and the title, and the title's and the
    /// second line's sizes.
    pub(crate) const GAP: f32 = 6.0;
    pub(crate) const TITLE: f32 = 13.0;
    pub(crate) const SUBTITLE: f32 = 11.5;
    /// The icon shown while there is no picture.
    pub(crate) const ICON: f32 = 28.0;
    /// How much lighter it goes under the pointer and when pressed, of 255.
    pub(crate) const HOVER: f32 = 22.0;
    pub(crate) const PRESS: f32 = 14.0;
    /// A title too long for the card scrolls while the pointer is on it:
    /// after this long (seconds), at this speed (points a second), with
    /// this gap before it comes round again.
    pub(crate) const SCROLL_DELAY: f64 = 0.5;
    pub(crate) const SCROLL_SPEED: f64 = 34.0;
    pub(crate) const SCROLL_GAP: f32 = 28.0;
}

pub(crate) mod dialog {
    pub(crate) const WIDTH: f32 = 400.0;
    pub(crate) const RADIUS: f32 = 26.0;
    /// Padding round the content, the gap between its parts and between
    /// its buttons, and the extra room above the buttons.
    pub(crate) const PAD: f32 = 24.0;
    pub(crate) const GAP: f32 = 10.0;
    pub(crate) const ABOVE_BUTTONS: f32 = 10.0;
    /// How dark the page behind goes.
    pub(crate) const SCRIM: f32 = 0.45;
    /// How big the panel is when it starts to arrive, as a part of its
    /// full size.
    pub(crate) const ARRIVE_SCALE: f32 = 0.94;
}

/// A segmented control whose options have an icon above their word. Ours,
/// in the proportions of Apple's taller segmented controls and tab bars.
pub(crate) mod segmented {
    pub(crate) const STACK_HEIGHT: f32 = 54.0;
    pub(crate) const STACK_MIN_WIDTH: f32 = 68.0;
    /// The icon, the word's size, and the gap between them.
    pub(crate) const STACK_ICON: f32 = 18.0;
    pub(crate) const STACK_TEXT: f32 = 11.5;
    pub(crate) const STACK_GAP: f32 = 3.0;
}

/// Checkboxes and radio buttons. Ours.
pub(crate) mod choice {
    /// The box (or ring), its corner, and the gap to its label.
    pub(crate) const BOX: f32 = 20.0;
    pub(crate) const BOX_RADIUS: f32 = 6.0;
    pub(crate) const GAP: f32 = 9.0;
    /// The tick's size, and the radio dot's diameter.
    pub(crate) const MARK: f32 = 14.0;
    pub(crate) const DOT: f32 = 8.0;
    /// How far the box shrinks on each side while pressed.
    pub(crate) const PRESS_SHRINK: f32 = 1.5;
}

/// Progress indicators. Ours; the bar matches the slider's track.
pub(crate) mod progress {
    pub(crate) const BAR_WIDTH: f32 = 220.0;
    pub(crate) const BAR_HEIGHT: f32 = 6.0;
    /// The spinner: across, its line, how much of the ring is drawn (in
    /// turns), and the seconds one turn takes.
    pub(crate) const SPINNER: f32 = 20.0;
    pub(crate) const SPINNER_STROKE: f32 = 2.5;
    pub(crate) const SPINNER_SWEEP: f32 = 0.28;
    pub(crate) const SPIN_SECONDS: f32 = 0.9;
    /// The sweeping bar (a wait of unknown length, in a line): its height,
    /// how much of the track the moving part covers, and the seconds one
    /// sweep takes.
    pub(crate) const SWEEP_HEIGHT: f32 = 3.0;
    pub(crate) const SWEEP_PART: f32 = 0.32;
    pub(crate) const SWEEP_SECONDS: f32 = 1.1;
}

/// Badges. Ours.
pub(crate) mod badge {
    use super::Color32;

    pub(crate) const HEIGHT: f32 = 20.0;
    pub(crate) const PAD_X: f32 = 7.0;
    /// A quiet badge's fill.
    pub(crate) const FILL: Color32 = Color32::from_rgba_premultiplied(40, 40, 40, 40);
    pub(crate) const DISABLED: f32 = 0.4;
}

/// How Liquid Glass answers the pointer. Apple documents the behaviours
/// (WWDC25 session 219: glass flexes and lights up at once; light starts at
/// the contact point, spreads through the element and onto nearby glass;
/// knobs lift into glass while held) and that glass answers a pointer more
/// quietly than a finger (HIG Motion) — but **publishes no numbers**. Every
/// amount below is ours. The starting points were third-party measurements
/// of the touch versions (features/0008 Appendix D), roughly halved for a
/// mouse.
pub(crate) mod liquid {
    /// How far outside a control the pointer starts to matter, in points.
    pub(crate) const REACH: f32 = 56.0;
    /// How far a held pill's pointer must move before the pill follows it:
    /// less than that is a press, and the pill stays where it is.
    pub(crate) const DRAG_START: f32 = 6.0;

    /// **The floors** (`ui::material`'s one rule): the least frost each
    /// kind of surface has, however clear the user's glass setting. The
    /// setting moves a surface from its floor to fully frosted.
    ///
    /// A control's floor is clear: it is seen by its edge and the light on
    /// it, and has nothing on it but its own label.
    pub(crate) const CONTROL_FROST: f32 = 0.0;

    /// The least frost a floating panel has — a list, a popover, a dialog —
    /// however clear the glass setting: `0.0` would be the setting's own
    /// clear, `1.0` fully frosted. A panel carries text over other text, and
    /// frost is what keeps it readable while still looking like glass. (It
    /// was `0.5` until 2026-11-27: at that, the page's own text could be
    /// read through a menu, between its rows. Apple's menus are its
    /// regular glass, which hides what is behind far more.)
    pub(crate) const PANEL_FROST: f32 = 0.8;

    /// The app's chrome — the tab bar, the search field and its results
    /// (features/0013): words that have to read over any page, bright
    /// artwork included. Frosted further than a panel, and darkened inside
    /// its rim (of 255 parts black), because a clear bar and field were
    /// hard to read.
    pub(crate) const BAR_FROST: f32 = 0.8;
    pub(crate) const BAR_DIM: f32 = 0.32;

    /// Clear glass has no colour of its own, so it needs these to be seen
    /// at all on a dark page: a faint even lift, and a hairline of light
    /// along its edge.
    pub(crate) const REST_LIFT: f32 = 0.035;
    pub(crate) const RIM_LINE: f32 = 0.14;
    /// Glass bends light in a band along its edge and is flat inside it.
    /// The band is never wider than this many points — so a small control
    /// has a clear, undistorted middle instead of being all edge — and
    /// light is never bent further than this fraction of the band, so
    /// nothing from the far side of a control shows up at its rim.
    pub(crate) const BEVEL_MAX: f32 = 9.0;
    pub(crate) const BEND_PER_BEVEL: f32 = 0.8;
    /// Where glass bends light its colours part (chromatic aberration):
    /// at the rim blue is read this much further in than green, as a part
    /// of the bend, and red this much less; the parting fades across the
    /// edge band. Real glass is about 0.007, which cannot be seen at a
    /// control's size — so this is a look, set by eye (docs/17 §17.10; the
    /// dev menu, F1, has a slider for it). It shows only where something
    /// with an edge is behind the rim. A held lens parts them more, as
    /// Apple's does.
    pub(crate) const DISPERSION: f32 = 0.5;
    /// How much the corners of glass are smoothed into its sides, as
    /// Apple's continuous corners are: the curve takes up this much more
    /// of each edge than a circle of the same radius would, and meets the
    /// edge gently instead of all at once (`widgets::shapes::corner`).
    /// `0.0` is a plain circular corner; `0.6` is Figma's measurement of
    /// Apple's. A capsule has no edge to spare and stays a circle.
    pub(crate) const CORNER_SMOOTHING: f32 = 0.6;
    pub(crate) const LENS_DISPERSION: f32 = 0.8;

    /// Even lift over the surface: hovering, pressing, focused.
    pub(crate) const HOVER_FLOOD: f32 = 0.035;
    pub(crate) const PRESS_FLOOD: f32 = 0.07;
    pub(crate) const FOCUS_FLOOD: f32 = 0.04;
    /// Hovering lights the border nearest the pointer — the light follows
    /// the edge; nothing is laid over the face of the control.
    pub(crate) const RIM_GLOW: f32 = 0.22;
    /// Pressing pools light at the pointer.
    pub(crate) const PRESS_GLOW: f32 = 0.15;
    /// The pool's radius as a multiple of the control's shorter side — at
    /// rest, and how much it grows while the control is held.
    pub(crate) const GLOW_RADIUS: f32 = 1.5;
    pub(crate) const GLOW_RADIUS_HELD: f32 = 2.5;

    /// Lensing and rim boosts (the hover pair are the material's existing
    /// values from features/0003).
    pub(crate) const HOVER_REFRACTION: f32 = 0.22;
    pub(crate) const HOVER_SPECULAR: f32 = 0.4;
    pub(crate) const HOLD_REFRACTION: f32 = 0.3;
    pub(crate) const PRESS_SPECULAR: f32 = 0.5;
    /// How far the rim light swings toward the pointer.
    pub(crate) const LIGHT_SWING: f32 = 0.3;

    /// Pressing grows the control by this many points on its longer side
    /// (Apple: a pressed glass control scales and bounces).
    pub(crate) const PRESS_GROW: f32 = 3.0;
    /// The furthest a pressed control leans after a pointer dragged off it.
    /// (Hovering moves nothing, so a control never slides away from the
    /// pointer about to click it.)
    pub(crate) const LEAN_PRESS: f32 = 4.0;
    /// The most a pressed control stretches toward a pointer dragged off it.
    pub(crate) const STRETCH: f32 = 0.06;

    /// How far light from a pressed control reaches onto neighbouring glass,
    /// in points between their edges, and how strong it arrives.
    pub(crate) const SPILL_REACH: f32 = 72.0;
    pub(crate) const SPILL: f32 = 0.6;

    /// A held knob is solid at rest and lifts into a clear glass lens while
    /// it is held, growing by this factor: a toggle's knob, a slider's thumb,
    /// a segmented control's pill. The slider and pill figures are measured
    /// from Apple's adoption-guide videos (thumb about 1.4x, pill about 1.25x).
    pub(crate) const KNOB_GROW: f32 = 1.45;
    pub(crate) const SLIDER_GROW: f32 = 1.4;
    pub(crate) const PILL_GROW: f32 = 1.22;
    /// A lens, as against a pane of glass: it bends light only this far in
    /// from its edge (a fraction of its corner radius), so its middle stays
    /// sharp; it magnifies what is under it by this much; it has a bright
    /// edge and a soft shadow. All matched by eye to Apple's videos.
    pub(crate) const LENS_BEVEL: f32 = 0.5;
    /// A lens bends light less far than a pane does (as a fraction of its
    /// edge band): these lenses are small, and a strong bend drags pieces
    /// of the label under them up to the rim.
    pub(crate) const LENS_BEND: f32 = 0.4;
    pub(crate) const LENS_MAGNIFY: f32 = 1.08;
    pub(crate) const LENS_RIM: f32 = 0.6;
    pub(crate) const LENS_SHADOW: f32 = 0.38;
    /// How far a glass shadow spreads, in points.
    pub(crate) const SHADOW_BLUR: f32 = 9.0;
    /// The most a dragged knob stretches along its travel (it thins by half
    /// as much across), and the speed (points per second) at which it gets
    /// there. When the drag stops the stretch swings the other way first —
    /// see the `wobble` preset.
    pub(crate) const KNOB_STRETCH: f32 = 0.22;
    pub(crate) const KNOB_STRETCH_SPEED: f32 = 900.0;

    /// A disabled control's opacity.
    pub(crate) const DISABLED: f32 = 0.4;
    /// Width of the keyboard-focus ring, drawn on the control's own border.
    pub(crate) const FOCUS_RING_WIDTH: f32 = 2.0;
}

/// A page's scroll bar (`layout::scroll_bar`): hidden until the pointer is
/// over what scrolls. Its width under the pointer
/// (thinner at rest), and how strong its handle is at rest, while
/// scrolling, and under the pointer, of 1.
pub(crate) mod scroll {
    pub(crate) const BAR: f32 = 8.0;
    pub(crate) const DORMANT: f32 = 0.0;
    pub(crate) const ACTIVE: f32 = 0.55;
    pub(crate) const HELD: f32 = 0.9;
    /// How long a bar takes to fade in or out, seconds.
    pub(crate) const FADE: f32 = 0.25;
}
