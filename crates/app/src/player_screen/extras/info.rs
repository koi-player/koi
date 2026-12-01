//! The playback info panel: what is playing and how well, frosted, at the
//! top right of the player, until its X is pressed (or its switch in the
//! Extras card is turned off). For reading while the film plays, so it is
//! a small dashboard: a few headed groups side by side, each a column of
//! names and their values, live about once a second.
//!
//! What is actually playing comes from mpv (`player::stats`), the truth for
//! a transcode too; the server's facts only fill in what mpv can't say
//! (Dolby Vision or HDR10+ rather than plain PQ). The words for the numbers
//! are in `super::super::stats`.

use std::sync::Arc;
use std::time::Duration;

use eframe::egui::text::LayoutJob;
use eframe::egui::{self, Align2, Color32, Rect, Sense, Vec2, pos2};

use super::super::stats as words;
use super::super::{Shown, parts};
use crate::player::Stats;
use crate::ui::components::{IconButton, Tooltip};
use crate::ui::label;
use crate::ui::motion::{self, Preset};
use crate::ui::tokens::{Size, color, space, text};
use crate::widgets::icon::lucide;

/// The panel's widest, and the narrowest a column of it may be: below
/// three of those side by side it takes two columns, then one.
const WIDTH: f32 = 720.0;
const MIN_COLUMN: f32 = 190.0;
/// Between columns, between groups, and between rows.
const COLUMN_GAP: f32 = space::XL;
const GROUP_GAP: f32 = space::M;
const ROW_GAP: f32 = 2.0;
/// Between a column's longest name and its values.
const NAME_GAP: f32 = space::M;
/// The ink of a number that says something is going wrong right now
/// (frames being dropped, waiting for data): warm, to be noticed, but not
/// the alarm of a destructive red.
const RISING: Color32 = Color32::from_rgb(255, 190, 110);
/// What a value mpv hasn't given (yet) shows.
const UNKNOWN: &str = "\u{2013}";
/// How often the numbers move.
const REFRESH: Duration = Duration::from_secs(1);

/// One line: a name, its value, the value's ink, and what the name means
/// when that isn't plain.
struct Row {
    name: &'static str,
    value: String,
    ink: Color32,
    hint: Option<&'static str>,
}

impl Row {
    fn new(name: &'static str, value: Option<String>) -> Self {
        let (value, ink) = match value {
            Some(value) => (value, color::TEXT),
            None => (UNKNOWN.to_owned(), color::PANEL_SECONDARY),
        };
        Self {
            name,
            value,
            ink,
            hint: None,
        }
    }

    fn hint(mut self, hint: &'static str) -> Self {
        self.hint = Some(hint);
        self
    }

    fn rising(mut self, rising: bool) -> Self {
        if rising {
            self.ink = RISING;
        }
        self
    }
}

struct Group {
    title: &'static str,
    rows: Vec<Row>,
}

/// A row laid out: its value wrapped to its column.
struct Laid<'a> {
    row: &'a Row,
    galley: Arc<egui::Galley>,
}

/// A column laid out: its groups, with the room its names take.
struct Column<'a> {
    groups: Vec<(&'static str, Vec<Laid<'a>>)>,
    name_w: f32,
}

fn open_id() -> egui::Id {
    super::info_open_id()
}

pub(in crate::player_screen) fn info_hud(ui: &mut egui::Ui, rect: Rect, shown: &Shown<'_>) {
    let ctx = ui.ctx().clone();
    let open = ctx.data(|d| d.get_temp::<bool>(open_id())).unwrap_or(false);
    let presence = motion::presence(&ctx, open_id().with("seen"), open, Preset::Pop);
    if !presence.visible {
        return;
    }
    if open {
        // The numbers are read only while this is asked for, and drawn
        // again when they have moved.
        crate::player::want_stats();
        ctx.request_repaint_after(REFRESH);
    }
    let stats = crate::player::stats().unwrap_or_default();
    let groups = groups(shown, &stats);

    let pad = crate::ui::tokens::popover::PAD;
    let width = WIDTH.min(rect.width() - 2.0 * super::super::cinema::MARGIN);
    let inner = width - 2.0 * pad;
    let count = columns_for(inner);
    #[allow(clippy::cast_precision_loss, reason = "one to three columns")]
    let column_w = (inner - (count - 1) as f32 * COLUMN_GAP) / count as f32;
    let columns: Vec<Column<'_>> = arrange(&groups, count)
        .into_iter()
        .map(|picked| lay_out(ui, &picked, column_w))
        .collect();

    let heading_h = text::line_height(text::badge().size);
    let line_h = text::line_height(text::body().size);
    let body_h = columns
        .iter()
        .map(|c| column_height(c, heading_h, line_h))
        .fold(0.0, f32::max);
    let header_h = Size::Medium.height();
    // (And room under the last line: it must not touch the edge.)
    let height = 2.0 * pad + header_h + space::S + body_h + space::S;
    let top = rect.top() + super::super::cinema::MARGIN + Size::Large.height() + 16.0;
    let place = Rect::from_min_size(
        pos2(rect.right() - super::super::cinema::MARGIN - width, top),
        Vec2::new(width, height),
    );
    let opacity = presence.opacity * presence.progress.clamp(0.0, 1.0);
    parts::frosted(
        ui,
        ui.scope_id().with("player-info"),
        place,
        crate::ui::tokens::popover::RADIUS,
        opacity,
    );
    let _ = label::draw(
        ui.painter(),
        pos2(place.left() + pad, place.top() + pad + header_h * 0.5),
        Align2::LEFT_CENTER,
        "Playback info",
        text::subheading(),
        color::TEXT.gamma_multiply(opacity),
    );
    let close = Rect::from_min_size(
        pos2(place.right() - pad - header_h, place.top() + pad),
        Vec2::splat(header_h),
    );
    // In a ui of its own, to fade with the panel.
    let mut corner = ui.new_child(egui::UiBuilder::new().max_rect(close));
    corner.set_opacity(opacity);
    let button = corner.add(IconButton::new(lucide::X, "Close playback info").plain());
    if button.clicked() {
        ctx.data_mut(|d| d.insert_temp(open_id(), false));
    }

    let start = place.top() + pad + header_h + space::S;
    for (at, column) in columns.iter().enumerate() {
        #[allow(clippy::cast_precision_loss, reason = "one to three columns")]
        let left = place.left() + pad + at as f32 * (column_w + COLUMN_GAP);
        draw_column(ui, column, pos2(left, start), opacity);
    }
}

/// One laid-out column, its top left at `at`, faded to `opacity`.
fn draw_column(ui: &egui::Ui, column: &Column<'_>, at: egui::Pos2, opacity: f32) {
    let painter = ui.painter();
    let heading_h = text::line_height(text::badge().size);
    let line_h = text::line_height(text::body().size);
    let mut y = at.y;
    for (n, (title, rows)) in column.groups.iter().enumerate() {
        if n > 0 {
            y += GROUP_GAP;
        }
        let _ = label::draw(
            painter,
            pos2(at.x, y),
            Align2::LEFT_TOP,
            &title.to_uppercase(),
            text::badge(),
            color::PANEL_SECONDARY.gamma_multiply(opacity),
        );
        y += heading_h + space::XS;
        for laid in rows {
            let used = laid.galley.size().y.max(line_h);
            let name = label::draw(
                painter,
                pos2(at.x, y),
                Align2::LEFT_TOP,
                laid.row.name,
                text::body(),
                color::PANEL_SECONDARY.gamma_multiply(opacity),
            );
            // Laid out without a colour and coloured here, so the words
            // fade with the glass rather than after it.
            painter.galley(
                pos2(at.x + column.name_w, y),
                laid.galley.clone(),
                laid.row.ink.gamma_multiply(opacity),
            );
            if let Some(hint) = laid.row.hint
                && opacity > 0.9
            {
                let over = ui.interact(
                    name,
                    // (A name can come twice: "Bit rate" for video and for
                    // audio.)
                    ui.scope_id()
                        .with(("player-info-hint", *title, laid.row.name)),
                    Sense::hover(),
                );
                Tooltip::new(hint).show(ui, &over);
            }
            y += used + ROW_GAP;
        }
        y -= ROW_GAP;
    }
}

/// How many columns fit `inner` points: one to three.
fn columns_for(inner: f32) -> usize {
    let fit = ((inner + COLUMN_GAP) / (MIN_COLUMN + COLUMN_GAP)).floor();
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to 1-3 first"
    )]
    let fit = fit.clamp(1.0, 3.0) as usize;
    fit
}

/// The groups shared out among `count` columns, in order, each to the
/// column with the fewest lines so far: the columns end at about the same
/// height.
fn arrange(groups: &[Group], count: usize) -> Vec<Vec<&Group>> {
    let mut columns: Vec<Vec<&Group>> = (0..count).map(|_| Vec::new()).collect();
    let mut lines = vec![0usize; count];
    for group in groups {
        let shortest = (0..count).min_by_key(|&c| lines[c]).unwrap_or(0);
        lines[shortest] += group.rows.len() + 2;
        columns[shortest].push(group);
    }
    columns.retain(|c| !c.is_empty());
    columns
}

/// A column's values laid out after its longest name, wrapped to what is
/// left of `width`: a long value takes another line rather than leaving
/// the panel.
fn lay_out<'a>(ui: &egui::Ui, groups: &[&'a Group], width: f32) -> Column<'a> {
    let longest = groups
        .iter()
        .flat_map(|g| &g.rows)
        .map(|row| label::measure(ui, row.name, text::body()).x)
        .fold(0.0, f32::max);
    let name_w = longest + NAME_GAP;
    let value_w = (width - name_w).max(40.0);
    let groups = groups
        .iter()
        .map(|group| {
            let rows = group
                .rows
                .iter()
                .map(|row| {
                    let galley = ui.fonts_mut(|fonts| {
                        fonts.layout_job(LayoutJob::simple(
                            row.value.clone(),
                            text::body(),
                            Color32::PLACEHOLDER,
                            value_w,
                        ))
                    });
                    Laid { row, galley }
                })
                .collect();
            (group.title, rows)
        })
        .collect();
    Column { groups, name_w }
}

/// The height of a laid-out column, from the same pieces it is drawn of.
fn column_height(column: &Column<'_>, heading_h: f32, line_h: f32) -> f32 {
    #[allow(clippy::cast_precision_loss, reason = "a handful of lines")]
    let gaps = |n: usize, gap: f32| n.saturating_sub(1) as f32 * gap;
    let groups: f32 = column
        .groups
        .iter()
        .map(|(_, rows)| {
            let lines: f32 = rows.iter().map(|l| l.galley.size().y.max(line_h)).sum();
            heading_h + space::XS + lines + gaps(rows.len(), ROW_GAP)
        })
        .sum();
    groups + gaps(column.groups.len(), GROUP_GAP)
}

/// What the panel says, group by group. The order is the order they are
/// shared out among the columns in.
fn groups(shown: &Shown<'_>, stats: &Stats) -> Vec<Group> {
    vec![
        Group {
            title: "Video",
            rows: video(shown, stats),
        },
        Group {
            title: "Audio",
            rows: audio(stats),
        },
        Group {
            title: "Performance",
            rows: performance(stats),
        },
        Group {
            title: "Playback",
            rows: playback(shown, stats),
        },
        Group {
            title: "Network",
            rows: network(shown, stats),
        },
    ]
}

fn video(shown: &Shown<'_>, s: &Stats) -> Vec<Row> {
    let range = shown.streams.and_then(|streams| streams.range);
    vec![
        Row::new(
            "Codec",
            s.video_codec
                .as_deref()
                .map(|c| words::with_profile(c, s.video_profile.as_deref())),
        ),
        Row::new(
            "Size",
            s.width.zip(s.height).map(|(w, h)| words::size(w, h)),
        ),
        Row::new(
            "Frame rate",
            s.file_fps.filter(|f| *f > 0.0).map(words::fps),
        ),
        Row::new("Drawn", s.drawn_fps.map(words::measured_fps))
            .hint("Frames a second being shown right now"),
        Row::new("Bit rate", s.video_bitrate.map(words::bitrate)),
        Row::new("Format", s.pixel_format.as_deref().map(words::picture))
            .hint("Bit depth and colour sampling"),
        Row::new(
            "Colour",
            words::colour(s.gamma.as_deref(), s.primaries.as_deref(), range),
        ),
    ]
}

fn audio(s: &Stats) -> Vec<Row> {
    vec![
        Row::new(
            "Codec",
            s.audio_codec
                .as_deref()
                .map(|c| words::with_profile(c, s.audio_profile.as_deref())),
        ),
        Row::new(
            "Channels",
            words::channels(s.channels.as_deref(), s.channel_count),
        ),
        Row::new("Sample rate", s.sample_rate.map(words::sample_rate)),
        Row::new("Bit rate", s.audio_bitrate.map(words::bitrate)),
    ]
}

fn performance(s: &Stats) -> Vec<Row> {
    let rising = |n: Option<f64>| s.dropping && n.is_some_and(|n| n > 0.0);
    vec![
        Row::new("Decoder drops", s.decoder_drops.map(words::count))
            .hint("Frames the decoder skipped to keep up")
            .rising(rising(s.decoder_drops)),
        Row::new("Display drops", s.output_drops.map(words::count))
            .hint("Frames ready too late to be shown")
            .rising(rising(s.output_drops)),
        Row::new("Late frames", s.delayed.map(words::count)).hint("Frames shown later than due"),
        Row::new("A/V sync", s.avsync.map(words::sync))
            .hint("How far the sound runs ahead of the picture"),
    ]
}

fn playback(shown: &Shown<'_>, s: &Stats) -> Vec<Row> {
    let how = match shown.quality.now {
        Some(target) => format!("Transcoded, {}", target.name()),
        None => "Direct play".to_owned(),
    };
    let decoder = crate::player::decoder().map(|name| {
        if name == "software" {
            "Software".to_owned()
        } else {
            name
        }
    });
    vec![
        Row::new("Mode", Some(how))
            .hint("Direct play is the file itself; a transcode is made by the server"),
        Row::new("Container", s.container.as_deref().map(words::container)),
        Row::new("Decoder", decoder)
            .hint("What decodes the picture: a hardware decoder by name, or software"),
    ]
}

fn network(shown: &Shown<'_>, s: &Stats) -> Vec<Row> {
    let buffer = if shown.now.waiting {
        Row::new("Buffer", Some("Waiting for data".to_owned())).rising(true)
    } else {
        Row::new("Buffer", Some(words::ahead(shown.now.buffered)))
    };
    let download = s.download.map(|bytes| {
        if bytes < 1.0 {
            "Idle".to_owned()
        } else {
            words::speed(bytes)
        }
    });
    vec![
        buffer.hint("How much is downloaded ahead of where you are"),
        Row::new("Download", download)
            .hint("How fast data is arriving; idle once enough is buffered"),
    ]
}
