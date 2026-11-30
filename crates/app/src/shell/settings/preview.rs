//! The glass preview at the top of Appearance: a bright picture with the
//! app's three kinds of glass over it — a control, a panel with words on
//! it, and the bar — so the glass slider shows what it does as it moves.
//!
//! The picture is page content, drawn first; the glass goes over it after
//! (docs/15 §15.5, rule 8). It is not in a group: the samples are glass, and glass
//! never goes on glass.

use eframe::egui::{self, Align2, Rect, Sense, Vec2, pos2};

use crate::ui::label;
use crate::ui::material::{CAPSULE, Glass, Liquid};
use crate::ui::state::Interaction;
use crate::ui::tokens::{Size, color, radius, settings as tokens, space, text};

/// Draws the preview across `ui`'s width.
pub(super) fn show(ui: &mut egui::Ui) {
    ui.add_space(tokens::GROUP_GAP);
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), tokens::PREVIEW),
        Sense::hover(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Image, true, "A preview of the glass")
    });
    if !ui.is_rect_visible(rect) {
        return;
    }
    picture(ui, rect);
    samples(ui, rect);
}

/// Rows of coloured capsules on a night sky, and a large word: colour and
/// edges for the glass to bend and blur.
fn picture(ui: &egui::Ui, rect: Rect) {
    let painter = ui.painter();
    painter.rect_filled(rect, tokens::PREVIEW_RADIUS, tokens::PREVIEW_NIGHT);
    let inner = rect.shrink(space::L);
    let mut y = inner.top();
    let mut row = 0_usize;
    while y + tokens::PREVIEW_BAND <= inner.bottom() {
        // Each row starts a little further along, so the capsules zigzag.
        #[allow(clippy::cast_precision_loss, reason = "a few rows")]
        let mut x = inner.left() - (row % 3) as f32 * tokens::PREVIEW_BAND * 1.6;
        let mut piece = row;
        while x < inner.right() {
            #[allow(clippy::cast_precision_loss, reason = "a few pieces")]
            let long = tokens::PREVIEW_BAND * (2.0 + (piece % 4) as f32 * 1.5);
            let left = x.max(inner.left());
            let right = (x + long).min(inner.right());
            if right - left > tokens::PREVIEW_BAND {
                let ink = tokens::PREVIEW_INKS[piece % tokens::PREVIEW_INKS.len()];
                painter.rect_filled(
                    Rect::from_min_max(pos2(left, y), pos2(right, y + tokens::PREVIEW_BAND)),
                    tokens::PREVIEW_BAND * 0.5,
                    ink,
                );
            }
            x += long + tokens::PREVIEW_BAND_GAP;
            piece += 1;
        }
        y += tokens::PREVIEW_BAND + tokens::PREVIEW_BAND_GAP;
        row += 1;
    }
}

/// The three kinds of glass over the picture, each named.
fn samples(ui: &mut egui::Ui, rect: Rect) {
    let id = ui.scope_id().with("glass-preview");
    let inner = rect.shrink(space::L);
    let bar_height = Size::Medium.height();
    let control = Rect::from_min_size(
        pos2(inner.left() + space::S, inner.top() + space::S),
        Vec2::new(inner.width() * 0.22, bar_height),
    );
    let panel = Rect::from_min_size(
        pos2(control.right() + space::XL, inner.top() + space::XL),
        Vec2::new(inner.width() * 0.34, inner.height() - space::XL - space::S),
    );
    let bar = Rect::from_min_max(
        pos2(panel.right() + space::XL, inner.top() + space::S),
        pos2(
            inner.right() - space::S,
            inner.top() + space::S + bar_height,
        ),
    );
    let at_rest = Interaction::rest();
    let control_body = Liquid::new(Glass::Standard).radius(CAPSULE).paint(
        ui,
        id.with("control"),
        control,
        &at_rest,
    );
    let panel_body = Liquid::new(Glass::Panel).radius(radius::PANEL).paint(
        ui,
        id.with("panel"),
        panel,
        &at_rest,
    );
    let bar_body = Liquid::new(Glass::Bar)
        .radius(CAPSULE)
        .paint(ui, id.with("bar"), bar, &at_rest);

    let painter = ui.painter();
    for (body, words) in [(control_body, "Control"), (bar_body, "Bar")] {
        label::draw(
            painter,
            body.rect.center(),
            Align2::CENTER_CENTER,
            words,
            text::body(),
            color::TEXT,
        );
    }
    let top = panel_body.rect.left_top() + Vec2::splat(space::M);
    // Over the bright picture the words keep a dark edge, so they read at
    // every glass setting.
    let lines = [
        (top, "Panel", text::body()),
        (
            top + Vec2::new(0.0, text::line_height(text::body().size)),
            "With some text on it",
            text::caption(),
        ),
    ];
    for (at, words, font) in lines {
        for shadow in [
            Vec2::new(0.0, 1.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(-1.0, 0.0),
            Vec2::new(0.0, -1.0),
        ] {
            label::draw(
                painter,
                at + shadow,
                Align2::LEFT_TOP,
                words,
                font.clone(),
                egui::Color32::from_black_alpha(150),
            );
        }
        label::draw(painter, at, Align2::LEFT_TOP, words, font, color::TEXT);
    }
}

/// The poster size as it looks: three cards of a made-up row, at the size
/// chosen, on the page's own fill.
pub(super) fn poster_example(ui: &mut egui::Ui, size: crate::poster_size::PosterSize) {
    // The largest size's cards define the room, so the group doesn't change
    // height as the choice does.
    let widest = crate::poster_size::PosterSize::ExtraLarge.scale();
    let base = tokens::POSTER_EXAMPLE;
    let room = base * 1.5 * widest + 2.0 * space::S;
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), room), Sense::hover());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Image, true, "A preview of the poster size")
    });
    if !ui.is_rect_visible(rect) {
        return;
    }
    let width = base * size.scale();
    let painter = ui.painter();
    let mut x = rect.left() + space::S;
    for n in 0..8_usize {
        if x + width > rect.right() - space::S {
            break;
        }
        let card = Rect::from_min_size(
            pos2(x, rect.top() + space::S),
            Vec2::new(width, width * 1.5),
        );
        painter.rect_filled(
            card,
            crate::ui::tokens::poster::RADIUS * 0.6,
            tokens::PREVIEW_INKS[n % tokens::PREVIEW_INKS.len()].gamma_multiply(0.7),
        );
        x += width + space::M;
    }
}

/// How subtitles look at the size chosen: a line over a dark picture.
pub(super) fn subtitle_example(ui: &mut egui::Ui, scale: f32) {
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), tokens::SUBTITLE_EXAMPLE),
        Sense::hover(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Image, true, "A preview of the subtitles")
    });
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter();
    painter.rect_filled(rect, tokens::PREVIEW_RADIUS, tokens::PREVIEW_NIGHT);
    let font = egui::FontId::proportional(tokens::SUBTITLE_FONT * scale);
    let at = pos2(rect.center().x, rect.bottom() - space::L);
    // A soft outline, as subtitles have, then the words.
    for offset in [
        Vec2::new(1.0, 1.0),
        Vec2::new(-1.0, 1.0),
        Vec2::new(0.0, 2.0),
    ] {
        painter.text(
            at + offset,
            Align2::CENTER_BOTTOM,
            "Subtitles look like this",
            font.clone(),
            egui::Color32::from_black_alpha(200),
        );
    }
    painter.text(
        at,
        Align2::CENTER_BOTTOM,
        "Subtitles look like this",
        font,
        egui::Color32::WHITE,
    );
}
