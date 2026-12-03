//! Koi's logo, drawn by the app itself (features/0018): **KOI**, the K a
//! letter whose open arms are a projector, the O a lens of the app's
//! clearest glass with a play on it, the I the screen the beam lands on —
//! the beam's edges curving into the I so the two read as one shape.
//!
//! The lens is the splash's drop glass (`widgets::glass::drops`), which has
//! no tint, no frost and no outline and is seen by how it bends the light
//! behind it; a faint ring of light and a deeper shadow make it read on the
//! dark. Everything is painted into a rectangle at any size; nothing here
//! is a stored picture. The shipped pictures — the app icon at 16–1024 px,
//! `koi.ico`, the wordmark — are made from this by
//! `cargo test -p koi export_logo -- --ignored` (into `assets/brand/`).
//!
//! Chosen on 2026-11-27, from candidates rendered the same way.

use std::f32::consts::TAU;

use eframe::egui::{self, Color32, Mesh, Pos2, Rect, Shape, Stroke, Vec2, vec2};

use crate::ui::components::glass_loader;
use crate::widgets::glass::drops::{self, Bead};

/// The night the beam shines through, and the icon's tile (the app shows
/// the exported icon, so these are the export's).
#[cfg(test)]
const NIGHT: Color32 = Color32::from_rgb(11, 13, 19);
/// The beam's colours, from its top edge to its bottom, and the light where
/// it starts.
const BEAM: [Color32; 3] = [
    Color32::from_rgb(255, 138, 61),
    Color32::from_rgb(227, 64, 126),
    Color32::from_rgb(90, 69, 224),
];
const LAMP: Color32 = Color32::from_rgb(255, 236, 214);
/// The icon tile's corner, as a part of its side.
#[cfg(test)]
const TILE_CORNER: f32 = 0.22;

/// The letters' height, as a part of the wordmark's box; the O across and
/// the room between letters, as parts of the letters' height.
const LETTERS: f32 = 0.62;
const LENS: f32 = 1.0;
const GAP: f32 = 0.12;
/// How far before the I the beam's edges start to curve into it, as a part
/// of the letters' height.
const JOIN: f32 = 0.12;
/// Where in the K the beam starts, as a part of its width: inside its open
/// arms.
const LAMP_IN_K: f32 = 0.42;
/// The lens: how much it magnifies, the ring of light along its edge, its
/// optics turned up (a wider band that bends light, more parting of
/// colours, a brighter glint and crescent), and its shadow, each against
/// the drop glass's own.
const ZOOM: f32 = 1.06;
const RIM: f32 = 0.35;
const OPTICS: f32 = 1.6;
const SHADOW: f32 = 1.8;
/// The play on the lens, as a part of the lens across.
const PLAY: f32 = 0.17;
/// How bright the outline of a part not yet built is, of 255.
const BUILD_GHOST: u8 = 40;
/// How far a play triangle's true middle sits left of where it looks
/// centred, as a part of its radius. Its box's middle is a quarter of the
/// radius right of its true middle, which looks too far right in a round
/// button; its true middle looks too far left. This puts the box's middle a
/// little right of the button's — where play buttons are usually set.
const PLAY_OPTICAL: f32 = 0.17;

/// Paints the KOI wordmark centred in `rect`: its letters most of `rect`'s
/// height, or less if that would be wider than `rect`. It fades with `ui`'s
/// opacity, its glass too.
pub(crate) fn koi(ui: &mut egui::Ui, rect: Rect) {
    koi_inked(ui, rect, Color32::WHITE);
}

/// The wordmark on the page rather than on a dark wall: its letters follow
/// the mode, since white ones vanish on the light page.
pub(crate) fn koi_on_page(ui: &mut egui::Ui, rect: Rect) {
    koi_inked(ui, rect, crate::ui::tokens::color::primary());
}

fn koi_inked(ui: &mut egui::Ui, rect: Rect, ink: Color32) {
    let parts = parts(ui, rect);
    let apex = Pos2::new(
        parts.k.left() + parts.k.width() * LAMP_IN_K,
        parts.k.center().y,
    );
    beam(ui, apex, parts.screen, parts.k.height() * JOIN);
    let painter = ui.painter();
    // Overridden: the galleys are laid out in white, which `galley` keeps.
    painter.galley_with_override_text_color(
        parts.k.min - parts.k_ink.to_vec2(),
        parts.letter_k,
        ink,
    );
    painter.galley_with_override_text_color(
        parts.screen.min - parts.i_ink.to_vec2(),
        parts.letter_i,
        ink,
    );
    lens(ui, parts.lens.center(), parts.lens.width(), true);
}

/// Where the wordmark drawn in `rect` has its O, the lens.
pub(crate) fn lens_in(ui: &egui::Ui, rect: Rect) -> Rect {
    parts(ui, rect).lens
}

/// The wordmark being built, `progress` of the way (`0.0..=1.0`): the
/// setup's progress (features/0023). A faint outline of the whole mark
/// first; then the K, the lens and the I come up in turn; last the lamp in
/// the K lights and the beam reaches across to the I — the screen turning
/// on.
///
/// Without `with_lens` the O is left out: the setup's finale draws it
/// itself, growing into the drop that opens onto Home.
pub(crate) fn koi_building(ui: &mut egui::Ui, rect: Rect, progress: f32, with_lens: bool) {
    let parts = parts(ui, rect);
    let part = |from: f32| ((progress - from) / 0.25).clamp(0.0, 1.0);
    let (k, o, i, light) = (part(0.0), part(0.25), part(0.5), part(0.75));
    let ghost = Color32::from_white_alpha(BUILD_GHOST);
    let apex = Pos2::new(
        parts.k.left() + parts.k.width() * LAMP_IN_K,
        parts.k.center().y,
    );
    if light > 0.0 {
        // The beam, reaching from the lamp toward the screen.
        let reach = apex.x + (parts.screen.center().x - apex.x + parts.screen.width()) * light;
        let mut lit = ui.new_child(egui::UiBuilder::new());
        lit.set_clip_rect(Rect::from_min_max(
            Pos2::new(rect.left(), rect.top()),
            Pos2::new(reach, rect.bottom()),
        ));
        beam(&lit, apex, parts.screen, parts.k.height() * JOIN);
    }
    let painter = ui.painter();
    let ink = |shown: f32| ghost.lerp_to_gamma(Color32::WHITE, shown);
    painter.galley_with_override_text_color(
        parts.k.min - parts.k_ink.to_vec2(),
        parts.letter_k.clone(),
        ink(k),
    );
    painter.galley_with_override_text_color(
        parts.screen.min - parts.i_ink.to_vec2(),
        parts.letter_i.clone(),
        ink(i),
    );
    // The lens: its outline until it comes, then its glass, growing in.
    let d = parts.lens.width();
    if !with_lens {
        return;
    }
    if o < 1.0 {
        painter.circle_stroke(parts.lens.center(), d * 0.5, Stroke::new(d * 0.02, ghost));
    }
    if o > 0.0 {
        // Multiplied, not set: set, the lens stayed whole while the rest of
        // a fading logo went (the setup's finale).
        let mut glass = ui.new_child(egui::UiBuilder::new());
        glass.multiply_opacity(o);
        lens(&glass, parts.lens.center(), d * (0.6 + 0.4 * o), true);
    }
}

/// Where the wordmark's letters go in `rect`, and the letters laid out.
struct Parts {
    /// The K's ink, the O's lens and the I's (the screen's) ink.
    k: Rect,
    lens: Rect,
    screen: Rect,
    letter_k: std::sync::Arc<egui::Galley>,
    letter_i: std::sync::Arc<egui::Galley>,
    /// Where each letter's ink starts in its galley.
    k_ink: Pos2,
    i_ink: Pos2,
}

fn parts(ui: &egui::Ui, rect: Rect) -> Parts {
    let family = crate::ui::fonts::LOGO_FAMILY;
    let (_, k100) = ink(ui, 'K', family, 100.0);
    let (_, i100) = ink(ui, 'I', family, 100.0);
    let per_h = |w: f32| w / k100.height().max(1.0);
    let wide = per_h(k100.width()) + 2.0 * GAP + LENS + per_h(i100.width());
    let h = (rect.height() * LETTERS).min(rect.width() * 0.96 / wide);
    let size = 100.0 * h / k100.height().max(1.0);
    let (letter_k, k_ink) = ink(ui, 'K', family, size);
    let (letter_i, i_ink) = ink(ui, 'I', family, size);
    let across = h * LENS;
    let gap = h * GAP;
    let total = k_ink.width() + gap + across + gap + i_ink.width();
    let mid = rect.center().y;
    let left = rect.center().x - total * 0.5;
    let k = Rect::from_min_size(Pos2::new(left, mid - h * 0.5), vec2(k_ink.width(), h));
    let lens = Rect::from_center_size(
        Pos2::new(k.right() + gap + across * 0.5, mid),
        Vec2::splat(across),
    );
    let screen = Rect::from_min_size(
        Pos2::new(lens.right() + gap, mid - h * 0.5),
        vec2(i_ink.width(), h),
    );
    Parts {
        k,
        lens,
        screen,
        letter_k,
        letter_i,
        k_ink: k_ink.min,
        i_ink: i_ink.min,
    }
}

/// The wordmark as a square app icon: on the night's tile, as wide as fits.
/// (The app itself shows the icon exported from this.)
#[cfg(test)]
fn koi_square(ui: &mut egui::Ui, rect: Rect) {
    let s = rect.width();
    ui.painter().rect_filled(rect, s * TILE_CORNER, NIGHT);
    koi(
        ui,
        Rect::from_center_size(rect.center(), vec2(s * 0.86, s * 0.7)),
    );
}

/// A projector's beam from `apex` onto `screen` (the I), its far end
/// running in under the screen to its middle, and its two far corners
/// curving in over `curve` (a length) so the beam's edges bend into the
/// I's rounded ends and the two read as one shape.
fn beam(ui: &egui::Ui, apex: Pos2, screen: Rect, curve: f32) {
    const ARC: u32 = 14;
    let (top, bottom) = (screen.top(), screen.bottom());
    let far_x = screen.center().x;
    // Where the beam's edges reach the screen's face, and the top and the
    // bottom of the screen's middle — the I's own ends.
    let face_top = Pos2::new(screen.left(), top);
    let face_bottom = Pos2::new(screen.left(), bottom);
    let end_top = Pos2::new(far_x, top);
    let end_bottom = Pos2::new(far_x, bottom);
    // The outline from the top edge round to the bottom one, apex apart.
    // Each corner is a curve that leaves the beam's edge `curve` before the
    // screen, bends through where the edge meets the screen's face, and
    // arrives at the end of the I's middle running level — along the top
    // of its rounded end, so the edge flows on into the letter.
    let corner = |face: Pos2, end: Pos2| -> Vec<Pos2> {
        let start = face + (apex - face).normalized() * curve;
        (0..=ARC)
            .map(|n| {
                #[allow(clippy::cast_precision_loss, reason = "a few steps")]
                let t = n as f32 / ARC as f32;
                let a = start.to_vec2() * (1.0 - t) * (1.0 - t);
                let b = face.to_vec2() * 2.0 * t * (1.0 - t);
                let c = end.to_vec2() * t * t;
                (a + b + c).to_pos2()
            })
            .collect()
    };
    let mut outline = corner(face_top, end_top);
    outline.extend(corner(face_bottom, end_bottom).into_iter().rev());

    // A fan from the apex, each point coloured by how far down the beam it
    // is and how far from the lamp.
    let lamp = LAMP.gamma_multiply(0.9);
    let colour = |p: Pos2| {
        let down = ((p.y - top) / (bottom - top).max(1.0)).clamp(0.0, 1.0);
        let out = ((p.x - apex.x) / (far_x - apex.x).max(1.0)).clamp(0.0, 1.0);
        lamp.lerp_to_gamma(along(down), out)
    };
    let mut mesh = Mesh::default();
    mesh.colored_vertex(apex, lamp);
    for (n, p) in outline.iter().enumerate() {
        mesh.colored_vertex(*p, colour(*p));
        if n > 0 {
            let n = u32::try_from(n).unwrap_or(0);
            mesh.add_triangle(0, n, n + 1);
        }
    }
    // A mesh's edges are not smoothed as egui's own shapes are: the outline
    // gets a fringe one pixel wide, fading out, segment by segment, or its
    // edges show every pixel step.
    let feather = 1.0 / ui.ctx().pixels_per_point();
    let mut round: Vec<Pos2> = vec![apex];
    round.extend(outline.iter().copied());
    round.push(apex);
    let inside = ((apex.to_vec2() + end_top.to_vec2() + end_bottom.to_vec2()) / 3.0).to_pos2();
    for pair in round.windows(2) {
        fringe(
            &mut mesh,
            [(pair[0], colour(pair[0])), (pair[1], colour(pair[1]))],
            inside,
            feather,
        );
    }
    ui.painter().add(Shape::mesh(mesh));
}

/// Adds to `mesh` a band `width` wide along the edge from one point (with
/// its colour) to another, on the side away from `inside`, fading from the
/// edge's colour to nothing: the smoothing egui gives its own shapes' edges.
fn fringe(mesh: &mut Mesh, [(a, ca), (b, cb)]: [(Pos2, Color32); 2], inside: Pos2, width: f32) {
    let along_edge = (b - a).normalized();
    let mut out = vec2(along_edge.y, -along_edge.x);
    if out.dot(a - inside) < 0.0 {
        out = -out;
    }
    let base = u32::try_from(mesh.vertices.len()).unwrap_or(0);
    mesh.colored_vertex(a, ca);
    mesh.colored_vertex(b, cb);
    mesh.colored_vertex(a + out * width, Color32::TRANSPARENT);
    mesh.colored_vertex(b + out * width, Color32::TRANSPARENT);
    mesh.add_triangle(base, base + 1, base + 2);
    mesh.add_triangle(base + 1, base + 2, base + 3);
}

/// The beam's colour `t` of the way down its far edge.
fn along(t: f32) -> Color32 {
    let (a, b, k) = if t < 0.5 {
        (BEAM[0], BEAM[1], t * 2.0)
    } else {
        (BEAM[1], BEAM[2], t * 2.0 - 1.0)
    };
    a.lerp_to_gamma(b, k)
}

/// The O: a lens `d` across round `o`, a play on it if `play`.
fn lens(ui: &egui::Ui, o: Pos2, d: f32, play: bool) {
    let r = d * 0.5;
    let mut look = glass_loader::look(d * 1.1 * 0.22);
    look.zoom = ZOOM;
    look.shadow *= SHADOW;
    look.bevel *= OPTICS;
    look.bend *= OPTICS;
    look.dispersion *= OPTICS;
    look.glint *= OPTICS;
    look.caustic *= OPTICS;
    look.opacity = ui.opacity();
    let around = Rect::from_center_size(o, Vec2::splat(d * 1.5));
    drops::drops(ui, around, &[Bead::round(o, r)], look);
    let painter = ui.painter();
    painter.circle_stroke(
        o,
        r - d * 0.006,
        Stroke::new(
            d * 0.012,
            Color32::from_white_alpha(crate::ui::material::to_u8(RIM * 255.0)),
        ),
    );
    if play {
        painter.add(play_shape(o, d * PLAY, Color32::WHITE));
    }
}

/// A plain play triangle that looks centred on `centre`, `radius` from its
/// true middle to its point.
fn play_shape(centre: Pos2, radius: f32, fill: Color32) -> Shape {
    let middle = centre - vec2(radius * PLAY_OPTICAL, 0.0);
    let points = (0..3)
        .map(|n| {
            #[allow(clippy::cast_precision_loss, reason = "three corners")]
            let a = n as f32 * TAU / 3.0;
            middle + vec2(a.cos(), a.sin()) * radius
        })
        .collect();
    Shape::convex_polygon(points, fill, Stroke::new(radius * 0.35, fill))
}

/// `ch` laid out in `family` at `size`, and where its ink is in the
/// galley.
fn ink(ui: &egui::Ui, ch: char, family: &str, size: f32) -> (std::sync::Arc<egui::Galley>, Rect) {
    let font = egui::FontId::new(size, egui::FontFamily::Name(family.into()));
    let galley = ui
        .painter()
        .layout_no_wrap(ch.to_string(), font, Color32::WHITE);
    let ink = galley
        .rows
        .first()
        .and_then(|row| {
            row.row.glyphs.first().map(|g| {
                Rect::from_min_size(row.pos + g.pos.to_vec2() + g.uv_rect.offset, g.uv_rect.size)
            })
        })
        .unwrap_or(Rect::NOTHING);
    (galley, ink)
}

/// The logo where anyone can fetch it — for the server's device list
/// (features/0010) and Discord (features/0020). It is the `koi` art asset
/// of Koi's Discord application, served by Discord's CDN: the repository
/// is private, so there is no other public copy. Re-uploading the asset
/// gives it a new id; update it here.
pub(crate) const LOGO_URL: &str =
    "https://cdn.discordapp.com/app-assets/1575144366723309588/1575965433612206213.png";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_test;

    /// The logo's shipped pictures, made by the app at four times their
    /// resolution and scaled down — so nothing in them shows a pixel step —
    /// into `assets/brand/`: the app icon at 1024 px with see-through
    /// corners, 16–512 px scaled from it, `koi.ico` for Windows, and the
    /// wordmark at 2560 and 1280 px; and a sheet of them all in
    /// `target/brand/` to look at.
    #[test]
    #[ignore = "makes the logo's shipped pictures: cargo test -p koi export_logo -- --ignored"]
    fn export_logo() {
        use image::imageops::{self, FilterType};
        const SCALE: f32 = 4.0;
        let out = std::path::Path::new("assets/brand");
        std::fs::create_dir_all(out).expect("a folder for the pictures");

        // The icon: 256 points at four pixels a point.
        let side = 256.0;
        let mut harness = ui_test::harness_at([side, side], SCALE, (), move |ui, ()| {
            ui.painter().rect_filled(ui.max_rect(), 0.0, NIGHT);
            koi_square(ui, Rect::from_min_size(Pos2::ZERO, Vec2::splat(side)));
        });
        harness.run_steps(3);
        let mut icon = harness.render().expect("a rendered icon");
        see_through_corners(&mut icon, TILE_CORNER);
        icon.save(out.join("icon-1024.png"))
            .expect("the icon saved");
        let mut ico = Vec::new();
        for size in [512_u32, 256, 128, 64, 48, 32, 24, 16] {
            let small = imageops::resize(&icon, size, size, FilterType::Lanczos3);
            small
                .save(out.join(format!("icon-{size}.png")))
                .expect("an icon size saved");
            if size <= 256 {
                let mut png = Vec::new();
                small
                    .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
                    .expect("an icon size encoded");
                ico.push((size, png));
            }
        }
        std::fs::write(out.join("koi.ico"), ico_file(&ico)).expect("the .ico saved");

        // The wordmark, on the night.
        let (w, h) = (640.0, 260.0);
        let mut harness = ui_test::harness_at([w, h], SCALE, (), move |ui, ()| {
            ui.painter().rect_filled(ui.max_rect(), 0.0, NIGHT);
            koi(ui, Rect::from_min_size(Pos2::ZERO, vec2(w, h)).shrink(16.0));
        });
        harness.run_steps(3);
        let word = harness.render().expect("a rendered wordmark");
        word.save(out.join("wordmark-2560.png"))
            .expect("the wordmark saved");
        let word_small = imageops::resize(&word, 1280, 520, FilterType::Lanczos3);
        word_small
            .save(out.join("wordmark-1280.png"))
            .expect("the wordmark saved");

        // A sheet to look at: the wordmark, and every icon size as shipped.
        std::fs::create_dir_all("../../target/brand").expect("a folder for the sheet");
        let mut sheet = image::RgbaImage::from_pixel(1400, 1150, image::Rgba([40, 40, 44, 255]));
        imageops::overlay(&mut sheet, &word_small, 60, 30);
        let mut x = 40_i64;
        for size in [512_u32, 256, 128, 64, 48, 32, 24, 16] {
            let file = image::open(out.join(format!("icon-{size}.png")))
                .expect("an icon size read back")
                .to_rgba8();
            imageops::overlay(&mut sheet, &file, x, 1130 - i64::from(size));
            x += i64::from(size) + 24;
        }
        sheet
            .save("../../target/brand/logo-sheet.png")
            .expect("the sheet saved");
    }

    /// The brand sheet: the logo, its colours, its parts and the room it
    /// needs, the typefaces, the logo in use, and the app icon at the sizes
    /// it ships — drawn by the app, into `assets/brand/brand-sheet.png`.
    /// Run after `export_logo`: the icon sizes are its pictures.
    #[test]
    #[ignore = "makes the brand sheet: cargo test -p koi export_brand_sheet -- --ignored"]
    #[allow(
        clippy::too_many_lines,
        reason = "one page laid out top to bottom; read in order, it is the sheet"
    )]
    fn export_brand_sheet() {
        use egui::{Align2, FontFamily, FontId};
        const SCALE: f32 = 2.0;
        const W: f32 = 1600.0;
        const H: f32 = 2620.0;
        const M: f32 = 60.0;
        const CARD: Color32 = Color32::from_rgb(20, 23, 32);
        const TEXT: Color32 = Color32::from_rgb(236, 238, 244);
        const MUTED: Color32 = Color32::from_rgb(150, 156, 172);
        const ICONS: [u32; 7] = [256, 128, 64, 48, 32, 24, 16];
        const ICON_ROW: Pos2 = Pos2::new(110.0, 2510.0);
        let nunito =
            |size: f32| FontId::new(size, FontFamily::Name(crate::ui::fonts::LOGO_FAMILY.into()));
        let inter = |size: f32| FontId {
            size,
            ..crate::ui::tokens::text::body()
        };
        let inter_bold = |size: f32| FontId {
            size,
            ..crate::ui::tokens::text::headline()
        };
        let hex = |c: Color32| format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b());

        let mut harness = ui_test::harness_at([W, H], SCALE, (), move |ui, ()| {
            let card = |ui: &egui::Ui, rect: Rect, fill: Color32| {
                ui.painter().rect(
                    rect,
                    18.0,
                    fill,
                    Stroke::new(1.0, Color32::from_white_alpha(16)),
                    egui::StrokeKind::Inside,
                );
            };
            let say = |ui: &egui::Ui,
                       at: Pos2,
                       align: Align2,
                       words: &str,
                       font: FontId,
                       colour: Color32| {
                ui.painter().text(at, align, words, font, colour);
            };
            let section = |ui: &egui::Ui, y: f32, title: &str, note: &str| {
                say(
                    ui,
                    Pos2::new(M, y),
                    Align2::LEFT_BOTTOM,
                    title,
                    nunito(30.0),
                    TEXT,
                );
                say(
                    ui,
                    Pos2::new(W - M, y - 4.0),
                    Align2::RIGHT_BOTTOM,
                    note,
                    inter(14.0),
                    MUTED,
                );
            };
            ui.painter().rect_filled(ui.max_rect(), 0.0, NIGHT);

            // The logo.
            let hero = Rect::from_min_max(Pos2::new(M, 40.0), Pos2::new(W - M, 470.0));
            card(ui, hero, Color32::from_rgb(14, 16, 24));
            koi(
                ui,
                Rect::from_center_size(Pos2::new(W * 0.5, 230.0), vec2(900.0, 330.0)),
            );
            say(
                ui,
                Pos2::new(M + 32.0, 440.0),
                Align2::LEFT_BOTTOM,
                "Koi",
                nunito(26.0),
                TEXT,
            );
            say(
                ui,
                Pos2::new(M + 84.0, 437.0),
                Align2::LEFT_BOTTOM,
                "Brand sheet  ·  a native Jellyfin client",
                inter(15.0),
                MUTED,
            );
            say(
                ui,
                Pos2::new(W - M - 32.0, 437.0),
                Align2::RIGHT_BOTTOM,
                "Every picture here is drawn by the app (brand.rs)",
                inter(15.0),
                MUTED,
            );

            // Colour.
            section(
                ui,
                550.0,
                "Colour",
                "The beam runs amber to indigo, top to bottom; the letters are always white",
            );
            let swatches = [
                (NIGHT, "Night", "Tile, backgrounds"),
                (BEAM[0], "Amber", "Beam, top edge"),
                (BEAM[1], "Magenta", "Beam, middle"),
                (BEAM[2], "Indigo", "Beam, bottom edge"),
                (LAMP, "Lamp", "Where the beam starts"),
                (Color32::WHITE, "White", "Letters, the play"),
            ];
            let gap = 20.0;
            let sw = (W - 2.0 * M - 5.0 * gap) / 6.0;
            for (n, (colour, name, role)) in swatches.into_iter().enumerate() {
                #[allow(clippy::cast_precision_loss, reason = "six swatches")]
                let x = M + n as f32 * (sw + gap);
                let rect = Rect::from_min_size(Pos2::new(x, 575.0), vec2(sw, 250.0));
                card(ui, rect, CARD);
                let chip = Rect::from_min_size(rect.min, vec2(sw, 140.0));
                ui.painter().rect(
                    chip,
                    egui::CornerRadius {
                        nw: 18,
                        ne: 18,
                        sw: 0,
                        se: 0,
                    },
                    colour,
                    Stroke::new(1.0, Color32::from_white_alpha(16)),
                    egui::StrokeKind::Inside,
                );
                let left = x + 18.0;
                say(
                    ui,
                    Pos2::new(left, 158.0 + 575.0),
                    Align2::LEFT_TOP,
                    name,
                    inter_bold(17.0),
                    TEXT,
                );
                say(
                    ui,
                    Pos2::new(left, 184.0 + 575.0),
                    Align2::LEFT_TOP,
                    &hex(colour),
                    inter(15.0),
                    TEXT,
                );
                say(
                    ui,
                    Pos2::new(left, 206.0 + 575.0),
                    Align2::LEFT_TOP,
                    &format!("{}  {}  {}", colour.r(), colour.g(), colour.b()),
                    inter(13.0),
                    MUTED,
                );
                say(
                    ui,
                    Pos2::new(left, 226.0 + 575.0),
                    Align2::LEFT_TOP,
                    role,
                    inter(13.0),
                    MUTED,
                );
            }
            // The beam's gradient, as it runs down the I.
            let bar = Rect::from_min_size(Pos2::new(M, 845.0), vec2(W - 2.0 * M, 36.0));
            let mut mesh = Mesh::default();
            let steps = 64_u32;
            for n in 0..=steps {
                #[allow(clippy::cast_precision_loss, reason = "a few steps")]
                let t = n as f32 / steps as f32;
                let x = bar.left() + bar.width() * t;
                mesh.colored_vertex(Pos2::new(x, bar.top()), along(t));
                mesh.colored_vertex(Pos2::new(x, bar.bottom()), along(t));
                if n > 0 {
                    let i = 2 * n;
                    mesh.add_triangle(i - 2, i - 1, i);
                    mesh.add_triangle(i - 1, i, i + 1);
                }
            }
            ui.painter().add(Shape::mesh(mesh));
            say(
                ui,
                bar.left_bottom() + vec2(0.0, 8.0),
                Align2::LEFT_TOP,
                "Beam gradient: Amber → Magenta → Indigo, mixed in gamma space",
                inter(13.0),
                MUTED,
            );

            // Anatomy and clear space.
            section(
                ui,
                980.0,
                "Anatomy",
                "KOI: a projector, a lens and a screen",
            );
            let anatomy = Rect::from_min_max(Pos2::new(M, 1005.0), Pos2::new(1010.0, 1420.0));
            card(ui, anatomy, CARD);
            let mark = Rect::from_center_size(anatomy.center(), vec2(620.0, 240.0));
            koi(ui, mark);
            let parts = super::parts(ui, mark);
            let callout =
                |ui: &egui::Ui, from: Pos2, to: Pos2, title: &str, line: &str, align: Align2| {
                    // The line meets a label above the mark under its
                    // words, one below it over them.
                    let end = if to.y < from.y {
                        to + vec2(0.0, 48.0)
                    } else {
                        to - vec2(0.0, 6.0)
                    };
                    ui.painter()
                        .line_segment([from, end], Stroke::new(1.0, MUTED));
                    ui.painter().circle_filled(from, 3.5, TEXT);
                    let down = if align.y() == egui::Align::Max {
                        -1.0
                    } else {
                        1.0
                    };
                    let first = if down < 0.0 {
                        to - vec2(0.0, 22.0)
                    } else {
                        to + vec2(0.0, 6.0)
                    };
                    say(ui, first, align, title, inter_bold(15.0), TEXT);
                    say(ui, first + vec2(0.0, 20.0), align, line, inter(13.0), MUTED);
                };
            callout(
                ui,
                parts.k.center_top() + vec2(-parts.k.width() * 0.2, 6.0),
                Pos2::new(anatomy.left() + 40.0, anatomy.top() + 44.0),
                "K: the projector",
                "Nunito Bold; the lamp sits 42% into its arms",
                Align2::LEFT_TOP,
            );
            callout(
                ui,
                parts.lens.center_bottom() - vec2(0.0, 4.0),
                Pos2::new(parts.lens.center().x - 120.0, anatomy.bottom() - 70.0),
                "O: the lens",
                "Clear drop glass, a 35% rim, the play optically centred",
                Align2::LEFT_TOP,
            );
            callout(
                ui,
                parts.screen.center_top() + vec2(0.0, 4.0),
                Pos2::new(anatomy.right() - 40.0, anatomy.top() + 44.0),
                "I: the screen",
                "The beam's edges curve in over 12% of its height",
                Align2::RIGHT_TOP,
            );

            let room = Rect::from_min_max(Pos2::new(1030.0, 1005.0), Pos2::new(W - M, 1420.0));
            card(ui, room, CARD);
            let small = Rect::from_center_size(room.center() - vec2(0.0, 20.0), vec2(300.0, 120.0));
            koi(ui, small);
            let p = super::parts(ui, small);
            let ink = p.k.union(p.lens).union(p.screen);
            let clear = ink.expand(p.lens.width() * 0.5);
            let dashed = [
                clear.left_top(),
                clear.right_top(),
                clear.right_bottom(),
                clear.left_bottom(),
                clear.left_top(),
            ];
            ui.painter().extend(Shape::dashed_line(
                &dashed,
                Stroke::new(1.0, BEAM[0]),
                6.0,
                5.0,
            ));
            ui.painter().rect_stroke(
                ink,
                0.0,
                Stroke::new(1.0, Color32::from_white_alpha(40)),
                egui::StrokeKind::Outside,
            );
            say(
                ui,
                room.center_top() + vec2(0.0, 30.0),
                Align2::CENTER_TOP,
                "Clear space",
                inter_bold(15.0),
                TEXT,
            );
            say(
                ui,
                room.center_bottom() - vec2(0.0, 56.0),
                Align2::CENTER_TOP,
                "Keep half the O's width clear on every side.",
                inter(13.0),
                MUTED,
            );
            say(
                ui,
                room.center_bottom() - vec2(0.0, 36.0),
                Align2::CENTER_TOP,
                "Smallest: letters 16 px tall; below that, the icon.",
                inter(13.0),
                MUTED,
            );

            // Type.
            section(
                ui,
                1520.0,
                "Type",
                "Nunito is for the logo alone; the app speaks Inter",
            );
            let type_card = Rect::from_min_max(Pos2::new(M, 1545.0), Pos2::new(W - M, 1790.0));
            card(ui, type_card, CARD);
            let col = (type_card.width() - 64.0) / 3.0;
            let faces: [(&str, &str, FontId, &str); 3] = [
                ("Nunito Bold", "The wordmark", nunito(64.0), "KOI Aa"),
                (
                    "Inter",
                    "Titles, body, captions",
                    inter_bold(56.0),
                    "Aa 123",
                ),
                (
                    "Segoe UI",
                    "Control labels (the system's)",
                    inter(56.0),
                    "Aa 123",
                ),
            ];
            for (n, (name, use_, font, sample)) in faces.into_iter().enumerate() {
                #[allow(clippy::cast_precision_loss, reason = "three columns")]
                let x = type_card.left() + 32.0 + n as f32 * col;
                say(
                    ui,
                    Pos2::new(x, 1580.0),
                    Align2::LEFT_TOP,
                    sample,
                    font,
                    TEXT,
                );
                say(
                    ui,
                    Pos2::new(x, 1700.0),
                    Align2::LEFT_TOP,
                    name,
                    inter_bold(17.0),
                    TEXT,
                );
                say(
                    ui,
                    Pos2::new(x, 1726.0),
                    Align2::LEFT_TOP,
                    use_,
                    inter(13.0),
                    MUTED,
                );
            }
            say(
                ui,
                Pos2::new(type_card.left() + 32.0 + 2.0 * col, 1746.0),
                Align2::LEFT_TOP,
                "(sample set in Inter)",
                inter(12.0),
                MUTED,
            );

            // In use.
            section(
                ui,
                1890.0,
                "In use",
                "The lens is glass: it bends whatever is behind it",
            );
            let tile_w = (W - 2.0 * M - 3.0 * 20.0) / 4.0;
            let tile = |n: f32| {
                Rect::from_min_size(
                    Pos2::new(M + n * (tile_w + 20.0), 1915.0),
                    vec2(tile_w, 300.0),
                )
            };
            // On the night.
            let night = tile(0.0);
            card(ui, night, NIGHT);
            koi(ui, night.shrink2(vec2(30.0, 80.0)));
            // Over artwork: a wall of colourful posters, darkened.
            let art = tile(1.0);
            ui.painter()
                .with_clip_rect(art)
                .rect_filled(art, 18.0, Color32::BLACK);
            let posters = [
                (64, 120, 200),
                (214, 92, 60),
                (40, 160, 130),
                (230, 180, 60),
                (150, 70, 190),
                (30, 110, 170),
                (200, 60, 110),
                (90, 170, 80),
            ];
            for row in 0..3 {
                for (n, (r, g, b)) in posters.iter().enumerate() {
                    #[allow(clippy::cast_precision_loss, reason = "a few posters")]
                    let x = art.left() - 20.0 + n as f32 * 58.0 + row as f32 * 19.0;
                    #[allow(clippy::cast_precision_loss, reason = "three rows")]
                    let y = art.top() + 8.0 + row as f32 * 98.0;
                    let poster = Rect::from_min_size(Pos2::new(x, y), vec2(52.0, 90.0))
                        .intersect(art.shrink(1.0));
                    if poster.is_positive() {
                        ui.painter()
                            .rect_filled(poster, 6.0, Color32::from_rgb(*r, *g, *b));
                    }
                }
            }
            ui.painter()
                .rect_filled(art, 18.0, Color32::from_black_alpha(110));
            koi(ui, art.shrink2(vec2(30.0, 80.0)));
            // The splash: logo over the badge and the greeting.
            let splash = tile(2.0);
            card(ui, splash, Color32::from_rgb(24, 26, 32));
            for row in 0_u8..4 {
                for col in 0_u8..6 {
                    let at = splash.min
                        + vec2(f32::from(col) * 62.0 - 10.0, f32::from(row) * 90.0 - 20.0);
                    let wall =
                        Rect::from_min_size(at, vec2(54.0, 82.0)).intersect(splash.shrink(1.0));
                    if wall.is_positive() {
                        ui.painter().rect_filled(
                            wall,
                            6.0,
                            Color32::from_gray(34 + 6 * ((row + col) % 3)),
                        );
                    }
                }
            }
            let logo = Rect::from_center_size(splash.center() - vec2(0.0, 70.0), vec2(220.0, 74.0));
            koi(ui, logo);
            ui.painter().circle(
                splash.center() + vec2(0.0, 18.0),
                26.0,
                Color32::from_rgb(52, 56, 70),
                Stroke::new(1.0, Color32::from_white_alpha(50)),
            );
            say(
                ui,
                splash.center() + vec2(0.0, 64.0),
                Align2::CENTER_CENTER,
                "Welcome back",
                inter_bold(20.0),
                TEXT,
            );
            say(
                ui,
                splash.center() + vec2(0.0, 92.0),
                Align2::CENTER_CENTER,
                "Loading your library…",
                inter(13.0),
                MUTED,
            );
            // On light: the tile, never the bare letters.
            let light = tile(3.0);
            card(ui, light, Color32::from_rgb(242, 242, 246));
            koi_square(
                ui,
                Rect::from_center_size(light.center() - vec2(0.0, 16.0), Vec2::splat(170.0)),
            );
            say(
                ui,
                light.center_bottom() - vec2(0.0, 26.0),
                Align2::CENTER_CENTER,
                "On light: the tile, never bare letters",
                inter(13.0),
                Color32::from_rgb(70, 74, 86),
            );
            for (n, caption) in ["On the night", "Over artwork", "The splash", ""]
                .into_iter()
                .enumerate()
            {
                #[allow(clippy::cast_precision_loss, reason = "four tiles")]
                let rect = tile(n as f32);
                say(
                    ui,
                    rect.left_bottom() + vec2(4.0, 10.0),
                    Align2::LEFT_TOP,
                    caption,
                    inter(13.0),
                    MUTED,
                );
            }

            // The app icon, at the sizes it ships (put in after drawing).
            section(
                ui,
                2310.0,
                "App icon",
                "Shown at its real pixels; koi.ico holds 16 to 256, the window uses 256",
            );
            card(
                ui,
                Rect::from_min_max(Pos2::new(M, 2335.0), Pos2::new(W - M, H - 40.0)),
                CARD,
            );
            let mut x = ICON_ROW.x;
            for size in ICONS {
                #[allow(clippy::cast_precision_loss, reason = "an icon's side")]
                let points = size as f32 / SCALE;
                say(
                    ui,
                    Pos2::new(x + points * 0.5, ICON_ROW.y + 14.0),
                    Align2::CENTER_TOP,
                    &format!("{size} px"),
                    inter(13.0),
                    MUTED,
                );
                x += points + 44.0;
            }
        });
        harness.run_steps(3);
        let mut sheet = harness.render().expect("a rendered sheet");
        let out = std::path::Path::new("assets/brand");
        let mut x = ICON_ROW.x;
        for size in ICONS {
            let icon = image::open(out.join(format!("icon-{size}.png")))
                .expect("an icon size (run export_logo first)")
                .to_rgba8();
            #[allow(
                clippy::cast_possible_truncation,
                reason = "a pixel position on the sheet"
            )]
            let (px, py) = (
                (x * SCALE) as i64,
                (ICON_ROW.y * SCALE) as i64 - i64::from(size),
            );
            image::imageops::overlay(&mut sheet, &icon, px, py);
            #[allow(clippy::cast_precision_loss, reason = "an icon's side")]
            let points = size as f32 / SCALE;
            x += points + 44.0;
        }
        sheet
            .save(out.join("brand-sheet.png"))
            .expect("the sheet saved");
    }

    /// Makes `image` see-through outside its tile — a rounded square, its
    /// corners `corner` of its side — with a smooth edge.
    fn see_through_corners(image: &mut image::RgbaImage, corner: f32) {
        #[allow(clippy::cast_precision_loss, reason = "a picture's side")]
        let side = image.width() as f32;
        let r = side * corner;
        let half = side * 0.5;
        for (x, y, pixel) in image.enumerate_pixels_mut() {
            #[allow(clippy::cast_precision_loss, reason = "pixel coordinates")]
            let p = vec2(x as f32 + 0.5 - half, y as f32 + 0.5 - half);
            let q = vec2(p.x.abs(), p.y.abs()) - Vec2::splat(half - r);
            let outside = vec2(q.x.max(0.0), q.y.max(0.0)).length() + q.x.max(q.y).min(0.0) - r;
            let cover = (0.5 - outside).clamp(0.0, 1.0);
            pixel.0[3] = crate::ui::material::to_u8(f32::from(pixel.0[3]) * cover);
        }
    }

    /// A Windows `.ico` holding `images` — each a size and its PNG.
    fn ico_file(images: &[(u32, Vec<u8>)]) -> Vec<u8> {
        let mut file = Vec::new();
        let count = u16::try_from(images.len()).expect("a few sizes");
        file.extend_from_slice(&[0, 0, 1, 0]);
        file.extend_from_slice(&count.to_le_bytes());
        let mut offset = 6 + 16 * u32::from(count);
        for (size, png) in images {
            // 256 is written as 0.
            let edge = u8::try_from(*size).unwrap_or(0);
            file.extend_from_slice(&[edge, edge, 0, 0]);
            file.extend_from_slice(&1_u16.to_le_bytes());
            file.extend_from_slice(&32_u16.to_le_bytes());
            let length = u32::try_from(png.len()).expect("a small picture");
            file.extend_from_slice(&length.to_le_bytes());
            file.extend_from_slice(&offset.to_le_bytes());
            offset += length;
        }
        for (_, png) in images {
            file.extend_from_slice(png);
        }
        file
    }
}
