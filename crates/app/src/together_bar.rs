//! The bar at the window's foot while the group's film plays on without
//! us (features/0010; owner, 2026-11-28: "a glass bar at the bottom showing
//! some details and live where they're at, and a rejoin button"): the
//! film's poster and title, where the group is in it — live — who is
//! watching, and Rejoin.
//!
//! It rises from the foot when the film is closed in a group and sinks
//! away on Rejoin, on leaving, or when the group plays something else.

use eframe::egui::{self, Align2, Id, Order, Rect, Vec2, pos2};

use crate::together_ui::Member;
use crate::ui::components::{Button, ButtonKind};
use crate::ui::label;
use crate::ui::material::{Glass, Liquid};
use crate::ui::motion::{self, Preset};
use crate::ui::state::Interaction;
use crate::ui::tokens::{Size, color, text};
use crate::widgets::icon::lucide;

const HEIGHT: f32 = 76.0;
const MAX_WIDTH: f32 = 640.0;
/// From the window's foot and sides.
const MARGIN: f32 = 16.0;
const PAD: f32 = 12.0;
const CORNER: f32 = 22.0;
const POSTER: Vec2 = Vec2::new(36.0, 52.0);
const TRACK: f32 = 3.0;
/// How far the pictures overlap, as in the group's menu.
const AVATAR: f32 = 36.0;
const OVERLAP: f32 = 6.0;
/// Rejoin's label.
pub(crate) const REJOIN: &str = "Rejoin";

/// What the bar shows.
#[derive(Debug, Clone)]
pub(crate) struct Away {
    pub(crate) title: String,
    pub(crate) group: String,
    /// Where the group is, in ms, now.
    pub(crate) position: i64,
    /// How long the film is, in ms, when known.
    pub(crate) length: Option<i64>,
    pub(crate) playing: bool,
    pub(crate) poster: Option<egui::TextureId>,
    pub(crate) members: Vec<Member>,
}

/// Draws the bar while `away` is there (and as it goes); whether Rejoin
/// was pressed.
pub(crate) fn show(ctx: &egui::Context, away: Option<&Away>) -> bool {
    let id = Id::unique("koi.together-bar");
    // The last one shown: what sinks away when there is none.
    if let Some(away) = away {
        ctx.data_mut(|d| d.insert_temp(id.with("last"), away.clone()));
    }
    let presence = motion::presence(ctx, id.with("presence"), away.is_some(), Preset::Smooth);
    if !presence.visible {
        return false;
    }
    let Some(shown) = away
        .cloned()
        .or_else(|| ctx.data(|d| d.get_temp::<Away>(id.with("last"))))
    else {
        return false;
    };
    if shown.playing {
        // Live: the time moves on.
        ctx.request_repaint_after(std::time::Duration::from_millis(500));
    }

    let screen = ctx.content_rect();
    let width = MAX_WIDTH.min(screen.width() - 2.0 * MARGIN).max(280.0);
    let resting_top = screen.bottom() - MARGIN - HEIGHT;
    let top = egui::lerp(screen.bottom() + 8.0..=resting_top, presence.progress);
    let place = Rect::from_min_size(
        pos2(screen.center().x - width * 0.5, top),
        Vec2::new(width, HEIGHT),
    );

    let mut rejoin = false;
    let _ = egui::Area::new(id.with("area"))
        .order(Order::Middle)
        .fixed_pos(place.min)
        .interactable(away.is_some())
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(place.size(), egui::Sense::hover());
            ui.set_opacity(presence.opacity);
            let _ = Liquid::new(Glass::Bar)
                .radius(CORNER)
                .shadow(crate::ui::tokens::tab_bar::SHADOW)
                .opacity(presence.opacity)
                .paint(ui, id.with("glass"), rect, &Interaction::rest());
            rejoin = content(ui, rect, &shown);
        });
    rejoin
}

/// The bar's insides; whether Rejoin was pressed.
fn content(ui: &mut egui::Ui, rect: Rect, shown: &Away) -> bool {
    let inner = rect.shrink(PAD);
    let painter = ui.painter().clone();

    // The poster, at the start.
    let poster = Rect::from_center_size(
        pos2(inner.left() + POSTER.x * 0.5, inner.center().y),
        POSTER,
    );
    match shown.poster {
        Some(texture) => {
            let _ = painter.add(
                egui::epaint::RectShape::filled(poster, 6.0, egui::Color32::WHITE)
                    .with_texture(texture, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))),
            );
        }
        None => {
            painter.rect_filled(poster, 6.0, color::TRACK);
        }
    }

    // Rejoin at the end, the pictures before it.
    let button_size = Vec2::new(116.0, Size::Medium.height());
    let button = Rect::from_min_size(
        pos2(
            inner.right() - button_size.x,
            inner.center().y - button_size.y * 0.5,
        ),
        button_size,
    );
    let pressed = ui
        .put(
            button,
            Button::new(REJOIN)
                .icon(lucide::PLAY)
                .kind(ButtonKind::Prominent)
                .size(Size::Medium),
        )
        .clicked();
    #[allow(clippy::cast_precision_loss, reason = "a handful of members")]
    let avatars_width = shown.members.len() as f32 * (AVATAR - OVERLAP) + OVERLAP;
    let avatars = Rect::from_min_size(
        pos2(
            button.left() - 14.0 - avatars_width,
            inner.center().y - AVATAR * 0.5,
        ),
        Vec2::new(avatars_width, AVATAR),
    );
    if !shown.members.is_empty() {
        let mut row = ui.new_child(egui::UiBuilder::new().max_rect(avatars));
        crate::together_ui::avatar_row(&mut row, &shown.members, false);
    }

    // The words, between: the title, then the group, how it is and where.
    let words = Rect::from_min_max(
        pos2(poster.right() + 12.0, inner.top()),
        pos2(avatars.left() - 12.0, inner.bottom()),
    );
    let clipped = painter.with_clip_rect(words.intersect(painter.clip_rect()));
    let _ = label::draw(
        &clipped,
        pos2(words.left(), inner.top() + 12.0),
        Align2::LEFT_CENTER,
        &shown.title,
        text::body(),
        color::TEXT,
    );
    #[allow(clippy::cast_precision_loss, reason = "a position in ms")]
    let at = crate::about::clock(shown.position as f64 / 1_000.0);
    #[allow(clippy::cast_precision_loss, reason = "a length in ms")]
    let place = match shown.length {
        Some(length) => format!("{at} / {}", crate::about::clock(length as f64 / 1_000.0)),
        None => at,
    };
    let state = if shown.playing { "Playing" } else { "Paused" };
    let _ = label::draw(
        &clipped,
        pos2(words.left(), inner.top() + 32.0),
        Align2::LEFT_CENTER,
        &format!("{} · {state} · {place}", shown.group),
        text::caption(),
        color::TEXT_SECONDARY,
    );
    // Where the group is in the film.
    if let Some(length) = shown.length.filter(|l| *l > 0) {
        #[allow(clippy::cast_precision_loss, reason = "a fraction of a film")]
        let done = (shown.position as f32 / length as f32).clamp(0.0, 1.0);
        let track = Rect::from_min_size(
            pos2(words.left(), inner.bottom() - TRACK - 2.0),
            Vec2::new(words.width().max(0.0), TRACK),
        );
        painter.rect_filled(track, TRACK * 0.5, color::TRACK);
        let mut filled = track;
        filled.set_width(track.width() * done);
        painter.rect_filled(filled, TRACK * 0.5, color::TEXT);
    }
    pressed
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bar, with the film's details and where the group is.
    #[test]
    fn the_bar_shows_where_the_group_is_and_offers_rejoin() {
        let away = Away {
            title: "The Grand Budapest Hotel".to_owned(),
            group: "Martijn's group".to_owned(),
            position: 3_723_000,
            length: Some(5_940_000),
            playing: true,
            poster: None,
            members: vec![
                Member {
                    name: "Martijn".to_owned(),
                    picture: None,
                    state: crate::together_ui::State::Playing,
                },
                Member {
                    name: "TestUser".to_owned(),
                    picture: None,
                    state: crate::together_ui::State::Paused,
                },
            ],
        };
        let mut harness = crate::ui_test::harness([760.0, 160.0], away, |ui, away| {
            ui.painter()
                .rect_filled(ui.max_rect(), 0.0, egui::Color32::from_rgb(40, 60, 90));
            let _ = show(ui.ctx(), Some(away));
        });
        crate::ui_test::settle(&mut harness, 1.0);
        crate::ui_test::snapshot(&mut harness, "together_bar");
    }
}
