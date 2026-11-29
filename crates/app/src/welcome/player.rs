//! The player's preview for the tour's full-screen steps: the film's
//! backdrop over the whole screen (the splash's wall without one), the
//! film's name, a Skip intro button, and the controls' bar along the foot —
//! drawn from the same pieces as the player, but only a picture: nothing in
//! it can be pressed. Its parts say where they are for the spotlight.

use api::ImageType;
use eframe::egui::{self, Align2, Color32, Mesh, Rect, Vec2, pos2};

use super::{Showing, Spot, spot};
use crate::images::ImageKey;
use crate::ui::label;
use crate::ui::material::{CAPSULE, Glass, Liquid};
use crate::ui::state::Interaction;
use crate::ui::tokens::{Size, color, radius, space, text, welcome as tokens};
use crate::widgets::icon::{self, lucide};

/// How far along the preview's film is.
const PLAYED: f32 = 0.31;

/// Draws the preview over `screen`.
pub(super) fn preview(ui: &mut egui::Ui, screen: Rect, showing: &Showing<'_>) {
    backdrop(ui, screen, showing);
    let at_rest = Interaction::rest();
    let id = ui.scope_id().with("welcome-player");

    // The film's name, top left, as the player shows it.
    let title = showing.film.map_or("Your film", |film| film.title.as_str());
    label::draw(
        ui.painter(),
        screen.left_top() + Vec2::splat(tokens::PLAYER_MARGIN),
        Align2::LEFT_TOP,
        title,
        text::title(),
        color::TEXT,
    );

    // The bar along the foot: play, the time, the timeline, the time left,
    // and the tracks, together and full-screen buttons.
    let bar = Rect::from_min_max(
        pos2(
            screen.left() + tokens::PLAYER_MARGIN,
            screen.bottom() - tokens::PLAYER_MARGIN - tokens::PLAYER_BAR,
        ),
        screen.right_bottom() - Vec2::splat(tokens::PLAYER_MARGIN),
    );
    let _ = Liquid::new(Glass::Bar)
        .radius(radius::PANEL)
        .paint(ui, id.with("bar"), bar, &at_rest);
    let inner = bar.shrink2(Vec2::new(space::L, 0.0));
    let glyph_size = Size::Medium.icon();
    let glyph = |ui: &egui::Ui, at: egui::Pos2, which: char| {
        label::draw(
            ui.painter(),
            at,
            Align2::CENTER_CENTER,
            &which.to_string(),
            icon::font(glyph_size),
            color::TEXT,
        );
        Rect::from_center_size(at, Vec2::splat(Size::Medium.height()))
    };
    let y = inner.center().y;
    let step = Size::Medium.height();
    let _ = glyph(ui, pos2(inner.left() + step * 0.5, y), lucide::PAUSE);
    let time_left = inner.left() + step + space::S;
    label::draw(
        ui.painter(),
        pos2(time_left, y),
        Align2::LEFT_CENTER,
        "38:12",
        text::caption(),
        color::TEXT_SECONDARY,
    );
    let buttons = [lucide::CAPTIONS, lucide::USERS, lucide::MINIMIZE];
    #[allow(clippy::cast_precision_loss, reason = "three buttons")]
    let buttons_width = buttons.len() as f32 * step;
    let line_left = time_left + 48.0;
    let line_right = inner.right() - buttons_width - 64.0;
    let line = Rect::from_min_max(pos2(line_left, y - 2.0), pos2(line_right, y + 2.0));
    ui.painter()
        .rect_filled(line, 2.0, Color32::from_white_alpha(60));
    let played = Rect::from_min_max(
        line.min,
        pos2(line.left() + line.width() * PLAYED, line.bottom()),
    );
    ui.painter().rect_filled(played, 2.0, color::TEXT);
    ui.painter()
        .circle_filled(played.right_center(), 6.0, color::TEXT);
    label::draw(
        ui.painter(),
        pos2(line_right + space::S, y),
        Align2::LEFT_CENTER,
        "−1:24:40",
        text::caption(),
        color::TEXT_SECONDARY,
    );
    spot(
        ui.ctx(),
        Spot::PlayerBar,
        Rect::from_min_max(pos2(line_left, bar.top()), pos2(line_right, bar.bottom()))
            .shrink2(Vec2::new(0.0, space::S)),
    );
    let mut x = inner.right() - buttons_width + step * 0.5;
    for (at, which) in buttons.into_iter().enumerate() {
        let rect = glyph(ui, pos2(x, y), which);
        if at == 0 {
            spot(ui.ctx(), Spot::PlayerTracks, rect);
        }
        x += step;
    }

    skip_button(ui, id, bar);
}

/// Skip intro, over the bar at the right, as the player offers it.
fn skip_button(ui: &mut egui::Ui, id: egui::Id, bar: Rect) {
    let at_rest = Interaction::rest();
    let skip = Rect::from_min_size(
        pos2(
            bar.right() - 170.0,
            bar.top() - space::L - Size::Large.height(),
        ),
        Vec2::new(170.0, Size::Large.height()),
    );
    let body =
        Liquid::new(Glass::Standard)
            .radius(CAPSULE)
            .paint(ui, id.with("skip"), skip, &at_rest);
    label::draw(
        ui.painter(),
        body.rect.center(),
        Align2::CENTER_CENTER,
        "Skip intro",
        text::body(),
        color::TEXT,
    );
    spot(ui.ctx(), Spot::PlayerSkip, skip);
}

/// The film's backdrop, covering `screen`, darker toward the foot; the
/// splash's wall when there is none.
fn backdrop(ui: &egui::Ui, screen: Rect, showing: &Showing<'_>) {
    let picture = showing.film.and_then(|film| {
        showing
            .images
            .texture(&ImageKey::new(
                &film.item_id,
                ImageType::Backdrop,
                crate::detail::BACKDROP_W,
            ))
            .or_else(|| {
                showing.images.texture(&ImageKey::new(
                    &film.item_id,
                    ImageType::Primary,
                    crate::detail::BACKDROP_W,
                ))
            })
    });
    match picture {
        Some(picture) => crate::widgets::shapes::paint_continuous_texture_cover_tinted(
            ui.painter(),
            screen,
            0.0,
            picture.id(),
            picture.aspect_ratio(),
            Color32::WHITE,
        ),
        None => crate::splash::plain_wall(ui, ui.scope_id().with("wall"), screen, 0.0),
    }
    let mut mesh = Mesh::default();
    let foot = Rect::from_min_max(pos2(screen.left(), screen.center().y), screen.max);
    let dark = Color32::from_black_alpha(200);
    crate::detail::gradient(
        &mut mesh,
        foot,
        [Color32::TRANSPARENT, Color32::TRANSPARENT, dark, dark],
    );
    ui.painter().add(mesh);
}
