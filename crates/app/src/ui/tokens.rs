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
/// (the owner's choice, 2026-11-23), in four weights.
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
    /// The highlighted row's corner. Its fill is the accent colour, as on
    /// macOS.
    pub(crate) const HIGHLIGHT_RADIUS: f32 = 9.0;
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

    /// The splash's two paces; `1.0` is the timings below as written (the
    /// owner set these two with the sliders, 2026-11-25). The
    /// drop in the middle — its turning and its changes of outline — and
    /// the droplets' round about it, which goes slower than the drop (the
    /// owner's call). These are what the two sliders on a held splash (F4
    /// in a dev build) start from and are for finding; and the range those
    /// sliders offer.
    pub(crate) const DROP_SPEED: f32 = 0.4;
    pub(crate) const DROPLETS_SPEED: f32 = 0.7;
    pub(crate) const SPEED_RANGE: (f32, f32) = (0.2, 3.0);
    /// The sliders: how wide they are, how far in from the window's
    /// bottom-left corner, and how far apart.
    pub(crate) const SPEED_SLIDER: f32 = 220.0;
    pub(crate) const SPEED_INSET: f32 = 28.0;
    pub(crate) const SPEED_GAP: f32 = 30.0;

    /// Every length of the splash's glass and its words below is for a
    /// window whose shorter side is this many points, and grows and
    /// shrinks with the window — within these limits — so that the drop
    /// is about a third of the window's height whatever its size. (At a
    /// fixed size it was lost on a large window: the owner's call.)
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
    /// The cards when there is no poster for them — the first start, or
    /// after signing out: greys, a few shades apart, so that the wall has
    /// edges for the glass to bend but no colour to compete with it (the
    /// owner's call).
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
    /// The same plain cards as the glass shows them: warmed, a little
    /// lighter — so that with no posters at all the glass still differs
    /// from the window round it.
    pub(crate) const POSTER_GLASS_TINT: [Color32; 8] = [
        Color32::from_rgb(150, 62, 100),
        Color32::from_rgb(44, 132, 142),
        Color32::from_rgb(158, 112, 46),
        Color32::from_rgb(86, 70, 172),
        Color32::from_rgb(50, 96, 168),
        Color32::from_rgb(164, 76, 54),
        Color32::from_rgb(58, 136, 92),
        Color32::from_rgb(126, 62, 156),
    ];
    /// How light the grey posters are drawn, out of 255: held back, so the
    /// name over them can be read and the glass is the brightest thing in
    /// the window.
    pub(crate) const POSTER_GREY_LIGHT: u8 = 150;
    /// The shade over the wall: how dark over the middle, and at the
    /// window's corners.
    pub(crate) const POSTER_SHADE: (f32, f32) = (0.08, 0.84);

    /// The drop: its radius when the splash begins, and with every step of
    /// loading in. It swells a little with each one.
    pub(crate) const DROP_SMALL: f32 = 80.0;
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
    /// burst was too busy (the owner's calls). The cookies, the pentagon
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

    /// Droplets leave the drop, all round it; go one place round it the
    /// other way from its turning, each to where its neighbour was; and go
    /// back in — again and again while the app loads. How many; their
    /// radius, the same for all (the owner's call); and how far out they
    /// go, in the drop's own radii.
    pub(crate) const DROPLETS: u8 = 5;
    pub(crate) const DROPLET: f32 = 20.0;
    pub(crate) const FLING: f32 = 1.8;
    /// One round of that, in seconds at a pace of `1.0`: when the first
    /// begins; how long a round is; how long into it they set off round the
    /// drop; and how long into it they have arrived and are called back.
    pub(crate) const ROUND_FROM: f32 = 0.45;
    pub(crate) const ROUND_EVERY: f32 = 1.9;
    pub(crate) const ROUND_HOP_AT: f32 = 0.3;
    pub(crate) const ROUND_BACK_AT: f32 = 1.2;

    /// The pointer is a droplet too, and joins whatever glass it comes
    /// near: its radius. A press makes the drop swell for a moment — by
    /// this part of its size, for this long in seconds.
    pub(crate) const POINTER_DROP: f32 = 20.0;
    pub(crate) const POKE_SWELL: f32 = 0.12;
    pub(crate) const POKE_FOR: f32 = 0.12;
    /// A droplet in flight is drawn out along its way, and is round again
    /// once it is there: how much for each unit of its speed, and the most.
    pub(crate) const STRETCH: f32 = 0.085;
    pub(crate) const STRETCH_MOST: f32 = 0.4;
    /// How much the drop swells and settles while it waits.
    pub(crate) const BREATHE: f32 = 0.02;
    /// The size it arrives at, as a part of its full size.
    pub(crate) const ARRIVE_SCALE: f32 = 0.5;
    /// The side of the square the drops are drawn in while the app loads:
    /// the furthest a droplet goes, its own size and its shadow.
    pub(crate) const STAGE: f32 = 520.0;

    /// The glass. How far apart two drops start reaching for each other;
    /// the width of the band along the edge that bends light, and how far
    /// the very edge bends it; how far the colours part there, as a part
    /// of the bend; the glint toward the light and the crescent away from
    /// it; how much darker the very edge is; and the shadow underneath.
    pub(crate) const REACH: f32 = 44.0;
    pub(crate) const BEVEL: f32 = 38.0;
    pub(crate) const BEND: f32 = 32.0;
    pub(crate) const DISPERSION: f32 = 0.08;
    pub(crate) const GLINT: f32 = 0.9;
    pub(crate) const CAUSTIC: f32 = 0.55;
    pub(crate) const RIM: f32 = 0.3;
    pub(crate) const SHADOW: f32 = 0.6;
    pub(crate) const SHADOW_BLUR: f32 = 20.0;

    /// Timing, in seconds. The earliest a finished step is shown, and the
    /// least time between two; how long the drop rests after the last
    /// before it opens; and how long it has to open before the glass
    /// starts to thin.
    pub(crate) const FIRST_STEP_AT: f32 = 0.6;
    pub(crate) const STEP_GAP: f32 = 0.42;
    pub(crate) const SETTLE: f32 = 0.1;
    /// The ending, before the drop opens: the drop is a plain circle, and
    /// the droplets, wherever they are on their way round, snap to the
    /// nearest place and go into it one after another, quickly. How long
    /// they have to snap (and to come out, if they were in); how long
    /// after one the next goes in; and how long the last has to land. And
    /// how much larger the drop is with all of them in, as a part of its
    /// size.
    pub(crate) const GATHER_SNAP: f32 = 0.22;
    pub(crate) const DRIP_GAP: f32 = 0.055;
    pub(crate) const DRIP_LAND: f32 = 0.16;
    pub(crate) const GATHER_SWELL: f32 = 0.08;
    pub(crate) const OPEN: f32 = 0.5;
    /// Opened, how far past the window's corners the drop reaches beyond
    /// its own bending edge — generously, because it is still finding its
    /// way back to a circle as it opens — and how much what is seen through
    /// it is magnified before the glass thins.
    pub(crate) const OVER: f32 = 120.0;
    pub(crate) const ZOOM: f32 = 0.05;

    /// How far under the window's middle the name sits; the line under the
    /// name that fills as steps finish — how far below, its size, how
    /// bright its empty part is; and how far under the line the step is
    /// named.
    pub(crate) const NAME_BELOW: f32 = 226.0;
    pub(crate) const LINE_BELOW: f32 = 28.0;
    pub(crate) const LINE_WIDTH: f32 = 132.0;
    pub(crate) const LINE_HEIGHT: f32 = 2.0;
    pub(crate) const LINE_TRACK: f32 = 0.2;
    pub(crate) const STEP_BELOW: f32 = 18.0;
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

/// A popover. Ours.
pub(crate) mod popover {
    /// Room between the panel's edge and its content.
    pub(crate) const PAD: f32 = 14.0;
    pub(crate) const RADIUS: f32 = 16.0;
}

/// A dialog (alert or sheet). Ours.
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

    /// The least frost a floating panel has — a list, a popover, a dialog —
    /// however clear the glass setting: `0.0` would be the setting's own
    /// clear, `1.0` fully frosted. A panel carries text over other text, and
    /// frost is what keeps it readable while still looking like glass.
    pub(crate) const PANEL_FROST: f32 = 0.5;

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
    /// (Hovering moves nothing — owner's feedback, 2026-11-23.)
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
