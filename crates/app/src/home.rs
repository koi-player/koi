//! The Home screen — a hero plus horizontal rows of media cards, fed by live
//! Jellyfin data (docs/15 §15.7, features/0002, #15).
//!
//! Rendering is pure read: art comes from the shared [`ImageStore`] (prefetched
//! by the app when the row data arrives), so a card shows a placeholder until its
//! texture is ready. Motion (hover-lift, jelly spring) follows [`crate::motion`].

use eframe::egui::epaint::{Mesh, Vertex, WHITE_UV};
use eframe::egui::load::SizedTexture;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontFamily, FontId, Rect, RichText, Sense, Stroke,
    StrokeKind, pos2, vec2,
};

use api::ImageType;

use crate::images::{ImageKey, ImageStore};
use crate::media::{Hero, HomeData, MediaCard, Shape};
use crate::motion;
use crate::theme;
use crate::widgets::icon::{self, lucide};

const HERO_H: f32 = 300.0;
const POSTER_W: f32 = 152.0;
const POSTER_H: f32 = 228.0; // 2:3
const WIDE_W: f32 = 256.0;
const WIDE_H: f32 = 148.0; // ~16:9
const LABEL_H: f32 = 40.0;
const TOP_PAD: f32 = 10.0; // headroom so the hover-lift isn't clipped
const CARD_GAP: f32 = 16.0;

/// Server-side art widths, by card kind. These are part of the cache key, so the
/// app's prefetch ([`crate::app`]) **must** request the same widths.
pub(crate) const POSTER_REQ_W: u32 = 320;
pub(crate) const WIDE_REQ_W: u32 = 540;
pub(crate) const HERO_REQ_W: u32 = 1440;

/// Render the Home page into `ui`.
pub(crate) fn render(
    ui: &mut egui::Ui,
    user_name: &str,
    home: &HomeData,
    loading: bool,
    images: &ImageStore,
) {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            greeting(ui, user_name);
            ui.add_space(theme::SPACE_6);

            if home.is_empty() {
                empty_state(ui, loading);
                return;
            }
            if let Some(featured) = &home.hero {
                hero(ui, featured, images);
                ui.add_space(theme::SPACE_7);
            }
            row(ui, "Continue Watching", &home.resume, images);
            row(ui, "Next Up", &home.next_up, images);
            row(ui, "Recently Added", &home.latest, images);
            row(ui, "Your Libraries", &home.libraries, images);
        });
}

fn greeting(ui: &mut egui::Ui, user_name: &str) {
    let title = if user_name.is_empty() {
        "Welcome back".to_owned()
    } else {
        format!("Welcome back, {user_name}")
    };
    ui.label(
        RichText::new(title)
            .font(FontId::new(30.0, FontFamily::Name("display".into())))
            .color(theme::TEXT_STRONG),
    );
    ui.label(
        RichText::new("Pick up where you left off.")
            .size(15.0)
            .color(theme::TEXT_MUTED),
    );
}

fn empty_state(ui: &mut egui::Ui, loading: bool) {
    ui.add_space(56.0);
    ui.vertical_centered(|ui| {
        if loading {
            ui.spinner();
            ui.add_space(10.0);
            ui.label(RichText::new("Loading your library…").color(theme::TEXT_MUTED));
        } else {
            ui.label(icon::text(lucide::CLAPPERBOARD, 42.0, theme::INK_500));
            ui.add_space(10.0);
            ui.label(RichText::new("Nothing to show here yet.").color(theme::TEXT_MUTED));
        }
    });
}

/// A titled, horizontally-scrolling row of cards. Hidden entirely when empty.
fn row(ui: &mut egui::Ui, title: &str, cards: &[MediaCard], images: &ImageStore) {
    if cards.is_empty() {
        return;
    }
    ui.label(
        RichText::new(title)
            .font(FontId::new(19.0, FontFamily::Name("display".into())))
            .color(theme::TEXT_STRONG),
    );
    ui.add_space(theme::SPACE_3);
    egui::ScrollArea::horizontal()
        .id_salt(title)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = CARD_GAP;
                for media in cards {
                    card(ui, media, images);
                }
            });
        });
    ui.add_space(theme::SPACE_6);
}

/// One media card: rounded art (or a placeholder), a jelly hover-lift, a
/// play-progress bar, and a title/subtitle that stays put as the art lifts.
fn card(ui: &mut egui::Ui, media: &MediaCard, images: &ImageStore) {
    let (img_w, img_h, req_w) = match media.shape {
        Shape::Poster => (POSTER_W, POSTER_H, POSTER_REQ_W),
        Shape::Wide => (WIDE_W, WIDE_H, WIDE_REQ_W),
    };
    let (rect, response) =
        ui.allocate_exact_size(vec2(img_w, TOP_PAD + img_h + LABEL_H), Sense::hover());
    let img_rect = Rect::from_min_size(pos2(rect.left(), rect.top() + TOP_PAD), vec2(img_w, img_h));

    let hovered = response.hovered();
    let glow = motion::ease_out(ui.ctx().animate_bool_with_time(
        response.id,
        hovered,
        motion::DUR_FAST,
    ));
    // Jelly scale-up on hover; the art also nudges upward.
    let lift = motion::spring(ui.ctx(), response.id.with("hover"), f32::from(hovered));
    let draw = Rect::from_center_size(
        img_rect.center() - vec2(0.0, 4.0 * lift),
        img_rect.size() * (1.0 + 0.05 * lift),
    );

    let painter = ui.painter().clone();
    let radius = CornerRadius::same(theme::R_LG);

    if glow > 0.01 {
        let shadow = draw.translate(vec2(0.0, 8.0)).expand(2.0);
        painter.rect_filled(
            shadow,
            radius,
            Color32::from_black_alpha(110).gamma_multiply(glow),
        );
    }

    let key = ImageKey::new(&media.item_id, ImageType::Primary, req_w);
    if let Some(texture) = images.texture(&key) {
        egui::Image::new(SizedTexture::new(texture.id(), draw.size()))
            .corner_radius(radius)
            .paint_at(ui, draw);
    } else {
        painter.rect_filled(draw, radius, theme::SURFACE_1);
        painter.text(
            draw.center(),
            Align2::CENTER_CENTER,
            lucide::CLAPPERBOARD,
            icon::font(26.0),
            theme::INK_600,
        );
    }

    if glow > 0.01 {
        painter.rect_stroke(
            draw,
            radius,
            Stroke::new(1.5, theme::BRAND.gamma_multiply(glow)),
            StrokeKind::Inside,
        );
    }
    if media.progress > 0.0 {
        progress_bar(&painter, draw, media.progress);
    }

    // Labels stay anchored below the static art rect while the art lifts.
    let labels = Rect::from_min_max(
        pos2(rect.left(), img_rect.bottom() + 8.0),
        pos2(rect.right(), rect.bottom()),
    );
    let clipped = painter.with_clip_rect(labels);
    clipped.text(
        labels.left_top(),
        Align2::LEFT_TOP,
        media.title.as_str(),
        FontId::new(13.5, FontFamily::Name("sans-semibold".into())),
        theme::TEXT_DEFAULT,
    );
    if !media.subtitle.is_empty() {
        clipped.text(
            pos2(labels.left(), labels.top() + 19.0),
            Align2::LEFT_TOP,
            media.subtitle.as_str(),
            FontId::new(12.0, FontFamily::Proportional),
            theme::TEXT_MUTED,
        );
    }
}

fn progress_bar(painter: &egui::Painter, area: Rect, progress: f32) {
    let margin = 8.0;
    let height = 4.0;
    let bottom = area.bottom() - margin;
    let track = Rect::from_min_max(
        pos2(area.left() + margin, bottom - height),
        pos2(area.right() - margin, bottom),
    );
    painter.rect_filled(
        track,
        CornerRadius::same(2),
        theme::INK_1000.gamma_multiply(0.65),
    );
    let fill_w = (track.width() * progress.clamp(0.0, 1.0)).max(height);
    let fill = Rect::from_min_max(track.min, pos2(track.left() + fill_w, track.max.y));
    painter.rect_filled(fill, CornerRadius::same(2), theme::BRAND);
}

/// The large featured item: backdrop art (or a fill), a legibility scrim, and a
/// title / subtitle / progress / action pill anchored bottom-left.
fn hero(ui: &mut egui::Ui, hero: &Hero, images: &ImageStore) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, HERO_H), Sense::hover());
    let painter = ui.painter().clone().with_clip_rect(rect);
    let radius = CornerRadius::same(theme::R_XL);

    let key = if hero.backdrop_tag.is_some() {
        ImageKey::new(&hero.item_id, ImageType::Backdrop, HERO_REQ_W)
    } else {
        ImageKey::new(&hero.item_id, ImageType::Primary, HERO_REQ_W)
    };
    if let Some(texture) = images.texture(&key) {
        egui::Image::new(SizedTexture::new(texture.id(), rect.size()))
            .corner_radius(radius)
            .paint_at(ui, rect);
    } else {
        painter.rect_filled(rect, radius, theme::INK_800);
    }

    // Legibility scrim: darkest bottom-left, fading up and to the right.
    gradient(
        &painter,
        rect,
        theme::SCRIM_SOFT,
        Color32::TRANSPARENT,
        theme::SCRIM,
        theme::SCRIM_SOFT,
    );

    let pad = 30.0;
    let left = rect.left() + pad;

    // Action pill — painted; real playback wiring lands with the player milestone.
    let label = if hero.resume { "Resume" } else { "Play" };
    let pill = Rect::from_min_size(pos2(left, rect.bottom() - pad - 46.0), vec2(150.0, 46.0));
    painter.rect_filled(pill, CornerRadius::same(theme::R_MD), theme::BRAND);
    painter.text(
        pos2(pill.left() + 24.0, pill.center().y),
        Align2::CENTER_CENTER,
        lucide::PLAY,
        icon::font(15.0),
        Color32::WHITE,
    );
    painter.text(
        pos2(pill.left() + 40.0, pill.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::new(15.0, FontFamily::Name("sans-semibold".into())),
        Color32::WHITE,
    );

    // Progress + subtitle + title, stacked bottom-up above the pill.
    let mut cursor = pill.top() - 14.0;
    if hero.resume && hero.progress > 0.0 {
        let track = Rect::from_min_size(pos2(left, cursor - 5.0), vec2(260.0, 5.0));
        painter.rect_filled(
            track,
            CornerRadius::same(3),
            theme::INK_1000.gamma_multiply(0.6),
        );
        let fill_w = (260.0 * hero.progress.clamp(0.0, 1.0)).max(5.0);
        painter.rect_filled(
            Rect::from_min_size(track.min, vec2(fill_w, 5.0)),
            CornerRadius::same(3),
            theme::BRAND,
        );
        cursor = track.top() - 14.0;
    }
    if !hero.subtitle.is_empty() {
        let drawn = painter.text(
            pos2(left, cursor),
            Align2::LEFT_BOTTOM,
            hero.subtitle.as_str(),
            FontId::new(15.0, FontFamily::Proportional),
            theme::TEXT_SECONDARY,
        );
        cursor = drawn.top() - 6.0;
    }
    painter.text(
        pos2(left, cursor),
        Align2::LEFT_BOTTOM,
        hero.title.as_str(),
        FontId::new(36.0, FontFamily::Name("display".into())),
        theme::TEXT_STRONG,
    );
}

/// Paint a four-corner gradient into `rect` (corners: top-left, top-right,
/// bottom-left, bottom-right). Used for the hero scrim.
fn gradient(
    painter: &egui::Painter,
    rect: Rect,
    top_left: Color32,
    top_right: Color32,
    bottom_left: Color32,
    bottom_right: Color32,
) {
    let mut mesh = Mesh::default();
    let vertex = |pos, color| Vertex {
        pos,
        uv: WHITE_UV,
        color,
    };
    mesh.vertices.push(vertex(rect.left_top(), top_left));
    mesh.vertices.push(vertex(rect.right_top(), top_right));
    mesh.vertices.push(vertex(rect.left_bottom(), bottom_left));
    mesh.vertices
        .push(vertex(rect.right_bottom(), bottom_right));
    mesh.indices.extend_from_slice(&[0, 1, 2, 2, 1, 3]);
    painter.add(mesh);
}
