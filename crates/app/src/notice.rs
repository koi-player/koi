//! The notice at the top of the window (owner, 2026-11-28): a drop of
//! glass falls from the window's top edge, then widens into a capsule with
//! its words. Another notice reshapes the capsule; with none, it narrows
//! back to a drop and rises away. One at a time; the app says each frame
//! which (if any) it is — watch together's states and happenings, and
//! messages from the server.
//!
//! Drawn on its own layer over everything, like the splash.

use eframe::egui::{self, Id, LayerId, Order, Rect, Vec2};

use crate::ui::label;
use crate::ui::material::{CAPSULE, Glass, Liquid};
use crate::ui::motion::{self, Preset};
use crate::ui::state::Interaction;
use crate::ui::tokens::{color, text};
use crate::widgets::icon;

/// The drop's size, and how far below the window's top it hangs.
const DROP: f32 = 40.0;
const HANG: f32 = 14.0;
/// Room round the words inside the capsule.
const PAD: f32 = 18.0;
const ICON: f32 = 18.0;
/// The widest the capsule gets; longer words go over more lines (owner,
/// 2026-11-28: a long message ran off the screen).
const MAX_WIDTH: f32 = 560.0;
/// Room kept between the capsule and the window's sides.
const SIDE: f32 = 16.0;
/// The corner of a notice of more than one line (one line is a capsule).
const CORNER: f32 = DROP * 0.5;

/// How long a message stays up: long enough to read it — a second and a
/// half, and a quarter of a second a word — at least 5 s, at most 20 s
/// (owner, 2026-11-28).
pub(crate) fn reading_time(words: &str) -> std::time::Duration {
    let count = u64::try_from(words.split_whitespace().count()).unwrap_or(u64::MAX);
    std::time::Duration::from_millis(
        1_500_u64
            .saturating_add(count.saturating_mul(250))
            .clamp(5_000, 20_000),
    )
}

/// What is shown: an icon, and words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Notice {
    pub(crate) icon: char,
    pub(crate) words: String,
}

/// Draws the notice: `now` is the one to show, if any; it hangs below
/// `below` (the window's top, or the bar's foot when the bar is there, so
/// it never covers the bar). Call every frame, last, so it lies over
/// everything.
#[allow(
    clippy::too_many_lines,
    reason = "one animation, from falling to going, in order"
)]
pub(crate) fn show(ctx: &egui::Context, now: Option<&Notice>, below: f32) {
    let id = Id::unique("koi.notice");
    // The last notice shown: what narrows and rises away when there's none.
    let last: Option<Notice> = ctx.data(|d| d.get_temp(id.with("last")));
    if let Some(notice) = now
        && last.as_ref() != Some(notice)
    {
        ctx.data_mut(|d| d.insert_temp(id.with("last"), notice.clone()));
    }
    let Some(shown) = now.cloned().or(last) else {
        return;
    };

    let font = text::body();
    let screen = ctx.content_rect();
    // The words, broken over lines where they would be wider than the
    // capsule may be.
    let chrome = PAD + ICON + 10.0 + PAD;
    let wrap = (MAX_WIDTH.min(screen.width() - 2.0 * SIDE) - chrome).max(80.0);
    let galley = ctx.fonts_mut(|f| {
        f.layout(
            shown.words.clone(),
            font.clone(),
            egui::Color32::PLACEHOLDER,
            wrap,
        )
    });
    let full = (chrome + galley.size().x).max(DROP);
    let line = text::line_height(font.size);
    // One line sits in the drop's height; more make it taller.
    let room = (DROP - line) * 0.5;
    let full_height = (galley.size().y + 2.0 * room).max(DROP);
    let lines = galley.rows.len();

    // First the drop falls and lands — the one bounce. Then it widens,
    // smoothly, and the words fade in once there is room. Going, the words
    // fade first, it narrows, and the drop rises away.
    let width_now = motion::current(ctx, id.with("width")).map_or(DROP, |(value, _)| value);
    let here = now.is_some() || width_now > DROP + 1.0;
    let fallen = motion::animate_from(
        ctx,
        id.with("fall"),
        0.0,
        if here { 1.0 } else { 0.0 },
        Preset::Bouncy,
    );
    let landed = fallen > 0.95;
    // In: once the capsule is wide. Out: at once, but on the slow fade,
    // so the narrowing edge visibly cuts them off as they go.
    let height_now = motion::current(ctx, id.with("height")).map_or(DROP, |(value, _)| value);
    let words_in =
        now.is_some() && landed && width_now > full - 2.0 && height_now > full_height - 2.0;
    let words = motion::animate(
        ctx,
        id.with("words"),
        if words_in { 1.0 } else { 0.0 },
        if now.is_some() {
            Preset::Fade
        } else {
            Preset::Smooth
        },
    )
    .clamp(0.0, 1.0);
    let wide = now.is_some() && landed;
    let width = motion::animate(
        ctx,
        id.with("width"),
        if wide { full } else { DROP },
        Preset::Smooth,
    )
    .max(DROP * 0.6);
    let height = motion::animate(
        ctx,
        id.with("height"),
        if wide { full_height } else { DROP },
        Preset::Smooth,
    )
    .max(DROP * 0.6);
    if fallen <= 0.001 && !here {
        ctx.data_mut(|d| d.remove::<Notice>(id.with("last")));
        return;
    }

    let top = screen.top() - DROP + (below + HANG + DROP) * fallen;
    // A drop is a touch taller than wide while it falls, and round once it
    // has landed.
    let stretch = 1.0 + 0.15 * (1.0 - fallen.clamp(0.0, 1.0));
    let capsule = Rect::from_min_size(
        egui::pos2(screen.center().x - width * 0.5, top),
        Vec2::new(width, height * stretch),
    );

    let mut ui = egui::Ui::new(
        ctx.clone(),
        id.with("layer"),
        egui::UiBuilder::new()
            .layer_id(LayerId::new(Order::Foreground, id.with("layer")))
            .max_rect(screen),
    );
    let opacity = fallen.clamp(0.0, 1.0);
    // The bar's own glass (owner, 2026-11-28): frosted and darkened so its
    // words read over anything, with the bar's shadow.
    let _ = Liquid::new(Glass::Bar)
        .radius(if lines > 1 && height > DROP + 1.0 {
            CORNER
        } else {
            CAPSULE
        })
        .shadow(crate::ui::tokens::tab_bar::SHADOW)
        .opacity(opacity)
        .paint(&mut ui, id.with("glass"), capsule, &Interaction::rest());

    // The icon: in the middle of the drop, going to the start as it widens.
    let open = ((width - DROP) / (full - DROP).max(1.0)).clamp(0.0, 1.0);
    let icon_x = capsule.left() + DROP * 0.5 + (PAD + ICON * 0.5 - DROP * 0.5) * open;
    // Level with the first line; in the middle of the drop while it is one.
    let first_line = capsule.top() + room + line * 0.5;
    let icon_y = egui::lerp(capsule.center().y..=first_line, open);
    let painter = ui.painter();
    label::draw_centred_ink(
        painter,
        egui::pos2(icon_x, icon_y),
        &shown.icon.to_string(),
        icon::font(ICON),
        color::TEXT.gamma_multiply(opacity),
    );
    if words > 0.01 {
        // Inside the capsule only: as it narrows away, its right edge cuts
        // the words off while they fade (owner, 2026-11-28).
        let inside = Rect::from_min_max(
            capsule.min,
            egui::pos2(capsule.right() - PAD * 0.5, capsule.bottom()),
        );
        let painter = painter.with_clip_rect(inside.intersect(painter.clip_rect()));
        painter.galley(
            egui::pos2(capsule.left() + chrome - PAD, capsule.top() + room),
            galley,
            color::TEXT.gamma_multiply(words * opacity),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A notice falls in as a drop, then opens into a capsule with its
    /// words — the two moments, as pictures.
    #[test]
    fn a_notice_falls_as_a_drop_then_opens() {
        let mut harness = crate::ui_test::harness([700.0, 160.0], (), |ui, ()| {
            ui.painter()
                .rect_filled(ui.max_rect(), 0.0, egui::Color32::from_rgb(40, 60, 90));
            show(
                ui.ctx(),
                Some(&Notice {
                    icon: crate::widgets::icon::lucide::USER_PLUS,
                    words: "TestUser joined".to_owned(),
                }),
                0.0,
            );
        });
        crate::ui_test::settle(&mut harness, 0.15);
        crate::ui_test::snapshot(&mut harness, "notice_falling");
        crate::ui_test::settle(&mut harness, 1.2);
        crate::ui_test::snapshot(&mut harness, "notice_open");
    }

    /// Going, the capsule narrows and its edge cuts the words off as they
    /// fade — a moment of that, as a picture.
    /// A long message goes over lines inside the window, and stays up
    /// long enough to read: 5 s at the least, 20 s at the most.
    #[test]
    fn a_long_notice_wraps_and_stays_long_enough_to_read() {
        assert_eq!(reading_time("Hi").as_secs(), 5);
        assert_eq!(reading_time(&"word ".repeat(30)).as_millis(), 9_000);
        assert_eq!(reading_time(&"word ".repeat(500)).as_secs(), 20);
        let mut harness = crate::ui_test::harness([700.0, 200.0], (), |ui, ()| {
            ui.painter()
                .rect_filled(ui.max_rect(), 0.0, egui::Color32::from_rgb(40, 60, 90));
            show(
                ui.ctx(),
                Some(&Notice {
                    icon: crate::widgets::icon::lucide::MESSAGE_SQUARE,
                    words: "Maintenance tonight · The server restarts at 23:00 for an update; anything playing then stops for a few minutes, so plan around it."
                        .to_owned(),
                }),
                0.0,
            );
        });
        crate::ui_test::settle(&mut harness, 1.5);
        crate::ui_test::snapshot(&mut harness, "notice_long");
    }

    #[test]
    fn a_notice_going_cuts_its_words_off() {
        let mut harness = crate::ui_test::harness([700.0, 160.0], true, |ui, showing| {
            ui.painter()
                .rect_filled(ui.max_rect(), 0.0, egui::Color32::from_rgb(40, 60, 90));
            let notice = showing.then(|| Notice {
                icon: crate::widgets::icon::lucide::USER_PLUS,
                words: "TestUser joined the group".to_owned(),
            });
            show(ui.ctx(), notice.as_ref(), 0.0);
        });
        crate::ui_test::settle(&mut harness, 1.5);
        *harness.state_mut() = false;
        crate::ui_test::settle(&mut harness, 0.12);
        crate::ui_test::snapshot(&mut harness, "notice_going");
    }
}
