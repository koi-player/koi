//! The glass preview at the top of Appearance: a bright picture with the
//! app's three kinds of glass over it — a control, a panel with words on
//! it, and the bar — so the glass slider shows what it does as it moves.
//!
//! The picture is page content, drawn first; the glass goes over it after.
//! It is not in a group: the samples are glass, and glass never goes on glass.

use eframe::egui::{self, Align2, Rect, Sense, Vec2, pos2};

use crate::ui::label;
use crate::ui::material::{CAPSULE, Glass, Liquid};
use crate::ui::state::Interaction;
use crate::ui::tokens::{Size, color, radius, settings as tokens, space, text};

/// Draws the preview across `ui`'s width.
pub(super) fn show(ui: &mut egui::Ui) {
    ui.add_space(tokens::GROUP_GAP);
    let (rect, response) = ui.allocate_exact_size(
        // Taller by as much as the panel's two lines grew.
        Vec2::new(
            ui.available_width(),
            text::grow(
                text::grow(tokens::PREVIEW, text::size::BODY),
                text::size::CAPTION,
            ),
        ),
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
    let bar_height = Size::Medium.worded_height();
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
    // Clear glass, as over a film: a symbol on it, no words.
    let control_body =
        Liquid::new(Glass::Clear)
            .radius(CAPSULE)
            .paint(ui, id.with("control"), control, &at_rest);
    // Regular glass, as the app's panels and bars: words on it.
    let panel_body = Liquid::new(Glass::Regular)
        .radius(radius::PANEL)
        .rim(0.0)
        .shadow(0.6)
        .paint(ui, id.with("panel"), panel, &at_rest);
    let bar_body =
        Liquid::new(Glass::Regular)
            .radius(CAPSULE)
            .paint(ui, id.with("bar"), bar, &at_rest);

    let painter = ui.painter();
    label::draw(
        painter,
        control_body.rect.center(),
        Align2::CENTER_CENTER,
        &crate::widgets::icon::lucide::PLAY.to_string(),
        crate::widgets::icon::font(text::body().size + 4.0),
        color::on_picture::PRIMARY,
    );
    label::draw(
        painter,
        bar_body.rect.center(),
        Align2::CENTER_CENTER,
        "Bar",
        text::body(),
        color::primary(),
    );
    let top = panel_body.rect.left_top() + Vec2::splat(space::M);
    // Plain words, as on the app's own panels (a secondary line in their
    // lighter grey): the panel's darkening makes them read, and the dark
    // outline they had read as a 1px black border round the letters.
    let lines = [
        (top, "Panel", text::body(), color::primary()),
        (
            top + Vec2::new(0.0, text::line_height(text::body().size)),
            "With some text on it",
            text::caption(),
            color::secondary(),
        ),
    ];
    for (at, words, font, ink) in lines {
        label::draw(painter, at, Align2::LEFT_TOP, words, font, ink);
    }
}

/// The poster size as it is: a row of posters at the very size Home draws
/// them ([`home::POSTER_WIDTH`] at the chosen scale, the poster's own corner
/// and gap), using posters already loaded (made-up colours until there
/// are some). A change of size grows or shrinks them, and the row's height
/// with them.
///
/// [`home::POSTER_WIDTH`]: crate::ui::tokens::home::POSTER_WIDTH
pub(super) fn poster_example(
    ui: &mut egui::Ui,
    size: crate::poster_size::PosterSize,
    images: &crate::images::ImageStore,
) {
    use crate::ui::tokens::{home, poster};
    let target = home::POSTER_WIDTH * size.scale();
    let width = crate::ui::motion::animate(
        ui.ctx(),
        ui.scope_id().with("poster-example-width"),
        target,
        crate::ui::motion::Preset::Smooth,
    )
    .max(1.0);
    // The poster itself, without the card's title lines.
    let height = width * poster::ASPECT;
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), height + 2.0 * space::S),
        Sense::hover(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Image, true, "A preview of the poster size")
    });
    if !ui.is_rect_visible(rect) {
        return;
    }
    let gap = home::CARD_GAP;
    // Only whole posters, inside the group's room (the rows' own inset at
    // each end), the row centred in it: a poster cut off at the group's
    // edge spilled out of its box.
    let inner = rect.shrink2(Vec2::new(crate::ui::tokens::list::PAD_X, 0.0));
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "a few cards across"
    )]
    let (fit, used) = {
        let fit = ((inner.width() + gap) / (width + gap)).floor().max(1.0) as usize;
        (fit, fit as f32 * (width + gap) - gap)
    };
    let posters = images.loaded_posters(home::POSTER_PX, fit);
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let mut x = inner.center().x - used * 0.5;
    for n in 0..fit {
        let card = Rect::from_min_size(pos2(x, rect.top() + space::S), Vec2::new(width, height));
        if let Some(texture) = posters.get(n) {
            egui::Image::new((texture.id(), card.size()))
                .corner_radius(poster::RADIUS)
                .paint_at(ui, card);
        } else {
            painter.rect_filled(
                card,
                poster::RADIUS,
                tokens::PREVIEW_INKS[n % tokens::PREVIEW_INKS.len()].gamma_multiply(0.7),
            );
        }
        x += width + gap;
    }
}

/// How subtitles look at the size and in the look chosen: a line over a
/// dusky picture, drawn as the player draws it.
pub(super) fn subtitle_example(ui: &mut egui::Ui, scale: f32, look: crate::config::SubtitleLook) {
    use crate::config::SubtitleEdge;
    let ink = |c: crate::config::SubtitleColour| {
        let [r, g, b] = c.rgb();
        egui::Color32::from_rgb(r, g, b)
    };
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
    dusk(painter, rect);
    let size = tokens::SUBTITLE_FONT * scale;
    // As mpv's bold: the interface's bold face.
    let font = if look.bold {
        egui::FontId::new(
            size,
            egui::FontFamily::Name(crate::ui::tokens::family::BOLD.into()),
        )
    } else {
        egui::FontId::proportional(size)
    };
    let at = pos2(rect.center().x, rect.bottom() - space::L);
    let words = "Subtitles look like this";
    let edge = ink(look.edge_colour);
    // Words drawn again at each of `offsets` in the edge's colour, under
    // the words themselves.
    let under = |offsets: &[Vec2]| {
        for offset in offsets {
            painter.text(
                at + *offset,
                Align2::CENTER_BOTTOM,
                words,
                font.clone(),
                edge,
            );
        }
    };
    match look.edge {
        SubtitleEdge::None => {}
        SubtitleEdge::Outline => {
            let o = tokens::SUBTITLE_OUTLINE;
            under(&[
                Vec2::new(-o, 0.0),
                Vec2::new(o, 0.0),
                Vec2::new(0.0, -o),
                Vec2::new(0.0, o),
                Vec2::new(-o, -o),
                Vec2::new(o, -o),
                Vec2::new(-o, o),
                Vec2::new(o, o),
            ]);
        }
        SubtitleEdge::Shadow => under(&[Vec2::splat(tokens::SUBTITLE_SHADOW)]),
        SubtitleEdge::Box => {
            let galley = painter.layout_no_wrap(words.to_owned(), font.clone(), edge);
            let size = galley.size();
            let back = egui::Rect::from_center_size(
                pos2(at.x, at.y - size.y * 0.5),
                size + Vec2::new(space::S * 2.0, space::XS * 2.0),
            );
            // As see-through as the player's box (0x99 of 255).
            painter.rect_filled(back, space::XS, edge.gamma_multiply(0.6));
        }
    }
    painter.text(at, Align2::CENTER_BOTTOM, words, font, ink(look.colour));
}

/// The subtitle example's picture: night fading to dusk towards the bottom,
/// in `rect` with rounded corners. On night alone a black edge vanishes.
fn dusk(painter: &egui::Painter, rect: Rect) {
    const STRIPS: usize = 48;
    let radius = tokens::PREVIEW_RADIUS.min(rect.height() * 0.5);
    let mut mesh = egui::Mesh::default();
    for i in 0..=STRIPS {
        #[allow(clippy::cast_precision_loss, reason = "a few dozen strips")]
        let t = i as f32 / STRIPS as f32;
        let y = egui::lerp(rect.top()..=rect.bottom(), t);
        // How far in the edge is at this height, to round the corners.
        let from_edge = (y - rect.top()).min(rect.bottom() - y);
        let inset = if from_edge < radius {
            let d = radius - from_edge;
            radius - (radius * radius - d * d).max(0.0).sqrt()
        } else {
            0.0
        };
        // Slow at the top, so the night holds above the words.
        let colour = tokens::PREVIEW_NIGHT.lerp_to_gamma(tokens::SUBTITLE_DUSK, t * t);
        mesh.colored_vertex(pos2(rect.left() + inset, y), colour);
        mesh.colored_vertex(pos2(rect.right() - inset, y), colour);
        if i > 0 {
            #[allow(clippy::cast_possible_truncation, reason = "under a hundred vertices")]
            let at = (i * 2) as u32;
            mesh.add_triangle(at - 2, at - 1, at);
            mesh.add_triangle(at - 1, at + 1, at);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}
