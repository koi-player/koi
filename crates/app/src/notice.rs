//! The notice at the top of the window (owner, 2026-11-28): a drop of
//! glass falls from the window's top edge, then widens into a capsule with
//! its words. Another notice reshapes the capsule; with none, it narrows
//! back to a drop and rises away. One at a time; the app says each frame
//! which (if any) it is — watch together's states and happenings, and
//! messages from the server.
//!
//! Drawn on its own layer over everything, like the splash.

use eframe::egui::{self, Align2, Id, LayerId, Order, Rect, Vec2};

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
pub(crate) fn show(ctx: &egui::Context, now: Option<Notice>, below: f32) {
    let id = Id::unique("koi.notice");
    // The last notice shown: what narrows and rises away when there's none.
    let last: Option<Notice> = ctx.data(|d| d.get_temp(id.with("last")));
    if let Some(notice) = &now
        && last.as_ref() != Some(notice)
    {
        ctx.data_mut(|d| d.insert_temp(id.with("last"), notice.clone()));
    }
    let Some(shown) = now.clone().or(last) else {
        return;
    };

    let font = text::body();
    let words_width = ctx.fonts_mut(|f| {
        f.layout_no_wrap(
            shown.words.clone(),
            font.clone(),
            egui::Color32::PLACEHOLDER,
        )
        .size()
        .x
    });
    let full = (PAD + ICON + 10.0 + words_width + PAD).max(DROP);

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
    let words_in = now.is_some() && landed && width_now > full - 2.0;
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
    if fallen <= 0.001 && !here {
        ctx.data_mut(|d| d.remove::<Notice>(id.with("last")));
        return;
    }

    let screen = ctx.content_rect();
    let top = screen.top() - DROP + (below + HANG + DROP) * fallen;
    // A drop is a touch taller than wide while it falls, and round once it
    // has landed.
    let stretch = 1.0 + 0.15 * (1.0 - fallen.clamp(0.0, 1.0));
    let capsule = Rect::from_min_size(
        egui::pos2(screen.center().x - width * 0.5, top),
        Vec2::new(width, DROP * stretch),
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
        .radius(CAPSULE)
        .shadow(crate::ui::tokens::tab_bar::SHADOW)
        .opacity(opacity)
        .paint(&mut ui, id.with("glass"), capsule, &Interaction::rest());

    // The icon: in the middle of the drop, going to the start as it widens.
    let open = ((width - DROP) / (full - DROP).max(1.0)).clamp(0.0, 1.0);
    let icon_x = capsule.left() + DROP * 0.5 + (PAD + ICON * 0.5 - DROP * 0.5) * open;
    let painter = ui.painter();
    label::draw_centred_ink(
        painter,
        egui::pos2(icon_x, capsule.center().y),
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
        let _ = label::draw(
            &painter,
            egui::pos2(capsule.left() + PAD + ICON + 10.0, capsule.center().y),
            Align2::LEFT_CENTER,
            &shown.words,
            font,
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
                Some(Notice {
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
    #[test]
    fn a_notice_going_cuts_its_words_off() {
        let mut harness = crate::ui_test::harness([700.0, 160.0], true, |ui, showing| {
            ui.painter()
                .rect_filled(ui.max_rect(), 0.0, egui::Color32::from_rgb(40, 60, 90));
            let notice = showing.then(|| Notice {
                icon: crate::widgets::icon::lucide::USER_PLUS,
                words: "TestUser joined the group".to_owned(),
            });
            show(ui.ctx(), notice, 0.0);
        });
        crate::ui_test::settle(&mut harness, 1.5);
        *harness.state_mut() = false;
        crate::ui_test::settle(&mut harness, 0.12);
        crate::ui_test::snapshot(&mut harness, "notice_going");
    }
}
