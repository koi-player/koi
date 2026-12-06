//! The hero at the top of Home: the newest films, a slide each.
//!
//! A slide's backdrop fills the window's width, from the window's top (the
//! tab bar floats over it) to the hero's foot, under a scrim that darkens
//! the left and fades the foot into the page. Over it, bottom left: the
//! title logo (or the name), a line of facts, two lines of synopsis, and
//! Play and More info. Slides crossfade every [`tokens::SLIDE_SECONDS`];
//! not while the pointer is on the hero. The arrows at its sides (shown
//! while the pointer is on it), its dots, and the Left and Right keys
//! choose a slide.

use eframe::egui::{self, Color32, Mesh, Rect, Sense, UiBuilder, Vec2, pos2};

use super::{Action, art_key, logo_key};
use crate::images::ImageStore;
use crate::media::MediaCard;
use crate::ui::components::Button;
use crate::ui::motion::{self, Preset};
use crate::ui::tokens::{Size, color, home as tokens, space, text};
use crate::widgets::icon::lucide;

/// Which slide shows, how long it has shown (seconds — not counting while
/// paused), and when that was last counted (motion time).
#[derive(Clone, Copy, Debug, Default)]
struct State {
    current: usize,
    shown: f64,
    counted: f64,
}

/// The arrows' names.
pub(crate) const PREVIOUS: &str = "Previous";
pub(crate) const NEXT: &str = "Next";

/// Draws the hero, `height` tall from the top of `ui` (the window's top —
/// the bar floats over it), for `slides`. Returns what was asked for, and
/// the hero's whole picture (More info zooms out of it, and back into it).
pub(super) fn show(
    ui: &mut egui::Ui,
    slides: &[MediaCard],
    images: &ImageStore,
    height: f32,
) -> (Option<Action>, Rect) {
    let ctx = ui.ctx().clone();
    let id = egui::Id::unique("home-hero");
    let now = motion::now(&ctx);
    let mut state = ui.data(|d| d.get_temp::<State>(id)).unwrap_or(State {
        current: 0,
        shown: 0.0,
        counted: now,
    });
    state.current = state.current.min(slides.len().saturating_sub(1));

    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    let zoomed = super::zoom::showing(&ctx);
    // Not while a detail card is open over the page.
    let hovered = ui.rect_contains_pointer(rect) && !zoomed;

    // The slide's clock runs unless the pointer is on the hero, a detail
    // card is open (it may close back into this very slide), or the window
    // isn't the one in use — then the app draws nothing for it at all, and
    // leaves the graphics card to whatever is.
    let focused = ctx.input(|i| i.focused);
    let running = !hovered && !zoomed && focused && slides.len() > 1;
    if running {
        state.shown += (now - state.counted).max(0.0);
    }
    state.counted = now;

    // Across the window, to the hero's foot.
    let window = ctx.content_rect();
    let full = Rect::from_min_max(
        pos2(window.left(), rect.top()),
        pos2(window.right(), rect.bottom()),
    );
    // A painter of its own, clipped to the window: one from the scroll area
    // can only clip tighter, and would cut the backdrop off under the bar.
    let painter = egui::Painter::new(ctx.clone(), ui.layer_id(), window);
    paint_slides(ui, &painter, id, full, slides, state.current, images);
    paint_scrim(&painter, full);
    paint_words_backing(&painter, full);

    let mut action = None;
    if let Some(slide) = slides.get(state.current) {
        action = words(ui, rect, slide, images);
    }

    // Choosing a slide: the arrows, the dots, the keys.
    let progress = (state.shown / tokens::SLIDE_SECONDS).clamp(0.0, 1.0);
    #[allow(clippy::cast_possible_truncation, reason = "a fraction, 0 to 1")]
    let mut chosen = dots(ui, id, rect, slides.len(), state.current, progress as f32);
    if hovered && slides.len() > 1 {
        let side = Size::Medium.height();
        let middle = rect.center().y;
        let keys = ui.input(|i| {
            (
                i.key_pressed(egui::Key::ArrowLeft),
                i.key_pressed(egui::Key::ArrowRight),
            )
        });
        let left = pos2(rect.left() + side, middle);
        let right = pos2(rect.right() - side, middle);
        if super::shelf::arrow(ui, left, lucide::CHEVRON_LEFT, PREVIOUS) || keys.0 {
            chosen = Some((state.current + slides.len() - 1) % slides.len());
        }
        if super::shelf::arrow(ui, right, lucide::CHEVRON_RIGHT, NEXT) || keys.1 {
            chosen = Some((state.current + 1) % slides.len());
        }
    }

    // On to the next by itself once its time is up.
    if let Some(slide) = chosen {
        state.current = slide;
        state.shown = 0.0;
    } else if state.shown >= tokens::SLIDE_SECONDS {
        state.current = (state.current + 1) % slides.len();
        state.shown = 0.0;
    }
    if running {
        // The current dot fills as the time runs, at the display's own rate
        // like every other motion, so it is as smooth as the glass. That
        // redraws the window for as long as the slide shows — so only while
        // the window is in use (`running`), never behind a game.
        ctx.request_repaint();
    }
    ui.data_mut(|d| d.insert_temp(id, state));
    (action, full)
}

/// The slides' backdrops over `full`: the one showing fades in over the
/// one before, which stays whole underneath until it has.
fn paint_slides(
    ui: &egui::Ui,
    painter: &egui::Painter,
    id: egui::Id,
    full: Rect,
    slides: &[MediaCard],
    current: usize,
    images: &ImageStore,
) {
    let ctx = ui.ctx();
    let mut on_top = None;
    for (index, slide) in slides.iter().enumerate() {
        let shown = motion::animate(
            ctx,
            id.with(("slide", index)),
            if index == current { 1.0 } else { 0.0 },
            Preset::Fade,
        );
        if index == current {
            on_top = Some((slide, shown));
        } else if shown > 0.01 {
            backdrop(ui, painter, full, slide, 1.0, images);
        }
    }
    if let Some((slide, shown)) = on_top {
        backdrop(ui, painter, full, slide, shown, images);
    }
}

/// One slide's backdrop, `alpha` seen: the picture, or its blurred
/// likeness while it loads.
fn backdrop(
    ui: &egui::Ui,
    painter: &egui::Painter,
    full: Rect,
    slide: &MediaCard,
    alpha: f32,
    images: &ImageStore,
) {
    let Some(art) = &slide.wide else {
        return;
    };
    let tint = Color32::WHITE.gamma_multiply(alpha);
    let picture = images.texture(&art_key(&slide.item_id, art, tokens::BACKDROP_PX));
    // The picture fades in over its likeness when it arrives, rather than
    // replacing it in one frame; one already here is seen at once.
    let arrived = motion::animate(
        ui.ctx(),
        egui::Id::unique(("hero-backdrop", &slide.item_id)),
        if picture.is_some() { 1.0 } else { 0.0 },
        Preset::Fade,
    );
    if arrived < 1.0
        && let Some(blur) = art
            .blur
            .as_deref()
            .and_then(|hash| images.placeholder(ui.ctx(), hash))
    {
        // A likeness is stretched, not cropped.
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        painter.add(fading(full, uv, tint, blur.id()));
    }
    if let Some(picture) = picture {
        let uv = cover(full, picture.aspect_ratio());
        let tint = Color32::WHITE.gamma_multiply(alpha * arrived);
        painter.add(fading(full, uv, tint, picture.id()));
    }
}

/// The part of a picture `aspect` wide (to its height) that covers `rect`,
/// centred: its texture coordinates.
fn cover(rect: Rect, aspect: f32) -> Rect {
    let wanted = rect.width() / rect.height().max(1.0);
    if aspect > wanted {
        let part = wanted / aspect;
        let left = (1.0 - part) * 0.5;
        Rect::from_min_max(pos2(left, 0.0), pos2(left + part, 1.0))
    } else {
        let part = aspect / wanted.max(1e-4);
        let top = (1.0 - part) * 0.5;
        Rect::from_min_max(pos2(0.0, top), pos2(1.0, top + part))
    }
}

/// `rect` filled with `uv` of `texture` (or with plain colour, for the
/// default texture) in `colour` — whole down to [`tokens::FADE_FROM`] of
/// its height, then fading to nothing at its foot, so whatever is under the
/// page shows through there, whatever colour it is.
fn fading(rect: Rect, uv: Rect, colour: Color32, texture: egui::TextureId) -> Mesh {
    let mut mesh = Mesh::with_texture(texture);
    let middle = rect.top() + rect.height() * tokens::FADE_FROM;
    let uv_middle = uv.top() + uv.height() * tokens::FADE_FROM;
    let rows = [
        (rect.top(), uv.top(), colour),
        (middle, uv_middle, colour),
        (rect.bottom(), uv.bottom(), Color32::TRANSPARENT),
    ];
    for (y, v, tint) in rows {
        mesh.vertices.push(egui::epaint::Vertex {
            pos: pos2(rect.left(), y),
            uv: pos2(uv.left(), v),
            color: tint,
        });
        mesh.vertices.push(egui::epaint::Vertex {
            pos: pos2(rect.right(), y),
            uv: pos2(uv.right(), v),
            color: tint,
        });
    }
    for row in [0_u32, 2] {
        mesh.add_triangle(row, row + 1, row + 3);
        mesh.add_triangle(row, row + 3, row + 2);
    }
    mesh
}

/// Darkens the left two thirds, darkest at the window's edge, so the words
/// over it read — fading at the foot as the picture does.
fn paint_scrim(painter: &egui::Painter, full: Rect) {
    let dark = Color32::from_black_alpha(crate::ui::material::to_u8(255.0 * tokens::SCRIM));
    let clear = Color32::TRANSPARENT;
    let right = full.left() + full.width() * 0.66;
    let middle = full.top() + full.height() * tokens::FADE_FROM;
    let mut mesh = Mesh::default();
    // Rows top, middle, foot; each the dark edge, then clear across.
    for (y, edge) in [(full.top(), dark), (middle, dark), (full.bottom(), clear)] {
        mesh.colored_vertex(pos2(full.left(), y), edge);
        mesh.colored_vertex(pos2(right, y), clear);
    }
    for row in [0_u32, 2] {
        mesh.add_triangle(row, row + 1, row + 3);
        mesh.add_triangle(row, row + 3, row + 2);
    }
    painter.add(mesh);
}

/// Light mode only: the picture fades into a pale page at its foot, which is
/// where the white words sit. A soft dark patch behind the words, feathered
/// on its three free sides, keeps them readable; dark mode fades into black
/// and needs nothing.
fn paint_words_backing(painter: &egui::Painter, full: Rect) {
    const FEATHER: f32 = 200.0;
    const HEIGHT: f32 = 250.0;
    const PEAK: f32 = 0.5;
    if color::appearance() != color::Appearance::Light {
        return;
    }
    let dark = Color32::from_black_alpha(crate::ui::material::to_u8(255.0 * PEAK));
    let clear = Color32::TRANSPARENT;
    let wide = full.left() + tokens::TEXT_WIDTH;
    let foot = full.bottom() - tokens::TEXT_BOTTOM + space::M;
    let top = foot - HEIGHT;
    let xs = [full.left(), wide, wide + FEATHER];
    let ys = [
        top - FEATHER,
        top,
        foot,
        (foot + FEATHER).min(full.bottom()),
    ];
    let mut mesh = Mesh::default();
    for (row, y) in ys.into_iter().enumerate() {
        for (column, x) in xs.into_iter().enumerate() {
            let solid = column < 2 && (1..=2).contains(&row);
            mesh.colored_vertex(pos2(x, y), if solid { dark } else { clear });
        }
    }
    for row in 0..3_u32 {
        for column in 0..2_u32 {
            let a = row * 3 + column;
            mesh.add_triangle(a, a + 1, a + 4);
            mesh.add_triangle(a, a + 4, a + 3);
        }
    }
    painter.add(mesh);
}

/// The slide's words and buttons, from the hero's foot up. Returns Play or
/// More info pressed.
fn words(ui: &mut egui::Ui, rect: Rect, slide: &MediaCard, images: &ImageStore) -> Option<Action> {
    let column = Rect::from_min_max(
        pos2(rect.left(), rect.top()),
        pos2(
            (rect.left() + tokens::TEXT_WIDTH).min(rect.right()),
            rect.bottom() - tokens::TEXT_BOTTOM,
        ),
    );
    let mut ui = ui.new_child(
        UiBuilder::new()
            .id_salt("home-hero-words")
            .max_rect(column)
            .layout(egui::Layout::bottom_up(egui::Align::Min)),
    );
    ui.spacing_mut().item_spacing = Vec2::new(space::S, tokens::TEXT_GAP);

    let mut action = None;
    // The buttons sit on the picture: drawn as dark mode in either.
    color::drawn_as(color::Appearance::Dark, || {
        ui.horizontal(|ui| {
            let (id, title) = (slide.item_id.clone(), slide.title.clone());
            let play = if slide.progress > 0.0 {
                "Resume"
            } else {
                "Play"
            };
            if ui.add(Button::prominent(play).icon(lucide::PLAY)).clicked() {
                action = Some(Action::Play {
                    id: id.clone(),
                    title: title.clone(),
                });
            }
            if ui
                .add(
                    Button::glass("More info")
                        .icon(lucide::INFO)
                        .size(Size::Large),
                )
                .clicked()
            {
                action = Some(Action::Open { id, title });
            }
        })
    });
    if !slide.overview.is_empty() {
        paragraph(
            &mut ui,
            &slide.overview,
            text::body(),
            color::on_picture::PRIMARY,
            2,
        );
    }
    // The scores may run past the words' column, across the hero: they are
    // short, and many sites can be switched on.
    facts_line(
        &mut ui,
        slide,
        rect.right() - column.left() - tokens::TEXT_BOTTOM,
    );
    if crate::watched::is(ui.ctx(), &slide.item_id, slide.played) {
        watched_line(&mut ui);
    }
    title(&mut ui, slide, images);
    action
}

/// The shared watched check with its word, above the facts.
fn watched_line(ui: &mut egui::Ui) {
    use crate::ui::label;
    use crate::ui::watched_check;
    use eframe::egui::Align2;
    let side = crate::ui::tokens::poster::WATCHED;
    let (row, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), side), Sense::hover());
    watched_check::paint(
        ui.painter(),
        pos2(row.left() + side * 0.5, row.center().y),
        1.0,
    );
    label::draw(
        ui.painter(),
        pos2(row.left() + side + space::S, row.center().y),
        Align2::LEFT_CENTER,
        watched_check::WATCHED,
        text::caption(),
        color::on_picture::SECONDARY,
    );
}

/// "2021 · 2h 36m · PG-13 · Science Fiction, Adventure".
pub(super) fn facts(slide: &MediaCard) -> String {
    let mut parts = Vec::new();
    parts.extend(slide.year.map(|year| year.to_string()));
    if let Some(minutes) = slide.runtime_minutes.filter(|m| *m > 0) {
        parts.push(match (minutes / 60, minutes % 60) {
            (0, m) => format!("{m}m"),
            (h, 0) => format!("{h}h"),
            (h, m) => format!("{h}h {m}m"),
        });
    }
    if !slide.official_rating.is_empty() {
        parts.push(slide.official_rating.clone());
    }
    if !slide.genres.is_empty() {
        parts.push(
            slide
                .genres
                .iter()
                .take(2)
                .cloned()
                .collect::<Vec<_>>()
                .join(", "),
        );
    }
    parts.join(" · ")
}

/// The ratings chosen, each site's mark and its score, on one line up to
/// `room` wide, then the facts ([`facts`]) on the next. Nothing if there
/// is none of it.
pub(super) fn facts_line(ui: &mut egui::Ui, card: &MediaCard, room: f32) {
    rated_line(ui, card, &text::caption(), true, room);
}

/// [`facts_line`] in `font`: the ratings, and the facts with `with_facts`.
pub(super) fn rated_line(
    ui: &mut egui::Ui,
    card: &MediaCard,
    font: &egui::FontId,
    with_facts: bool,
    room: f32,
) {
    let facts = if with_facts {
        facts(card)
    } else {
        String::new()
    };
    let scores = crate::ratings::scores(ui.ctx(), card);
    if facts.is_empty() && scores.is_empty() {
        return;
    }
    let font = font.clone();
    let pad = tokens::MARK_PAD * font.size / text::caption().size;
    let height = text::line_height(font.size) + 2.0 * pad;
    let tall = height - pad;
    let ctx = ui.ctx().clone();
    let layout = |words: &str, ink: Color32| {
        ui.painter()
            .layout_no_wrap(words.to_owned(), font.clone(), ink)
    };
    // Each score (its badge, then its words), then the facts.
    let mut pieces: Vec<(Option<crate::ratings::Badge>, std::sync::Arc<egui::Galley>)> = scores
        .iter()
        .map(|score| {
            (
                Some(score.badge),
                layout(&score.words, color::on_picture::PRIMARY),
            )
        })
        .collect();
    if !facts.is_empty() {
        pieces.push((None, layout(&facts, color::on_picture::SECONDARY)));
    }
    let width_of =
        |(badge, galley): &(Option<crate::ratings::Badge>, std::sync::Arc<egui::Galley>)| {
            badge.map_or(0.0, |badge| {
                crate::ratings::badge_width(&ctx, badge, tall) + pad
            }) + galley.size().x
        };
    let room = room.max(ui.available_width());
    // The scores on one line, as many as fit there; the facts on the next.
    // A score that would start a line of its own is left out rather than
    // sit apart from the rest.
    let mut places = Vec::with_capacity(pieces.len());
    let mut x = 0.0_f32;
    let mut fitted = 0;
    for piece in &pieces[..scores.len()] {
        let wide = width_of(piece);
        if x > 0.0 && x + wide > room {
            break;
        }
        places.push((x, 0_u16));
        x += wide + tokens::RATING_GAP;
        fitted += 1;
    }
    let line = if facts.is_empty() {
        0
    } else {
        let line = u16::from(fitted > 0);
        places.push((0.0, line));
        line
    };
    pieces.drain(fitted..scores.len());
    let lines = f32::from(line + 1);
    let (area, _) = ui.allocate_exact_size(
        Vec2::new(room, height * lines + space::XS * (lines - 1.0)),
        Sense::hover(),
    );
    let painter = ui.painter().with_clip_rect(area);
    for (n, ((badge, galley), (x, line))) in pieces.into_iter().zip(places).enumerate() {
        let middle = area.top() + (height + space::XS) * f32::from(line) + height * 0.5;
        let mut x = area.left() + x;
        // The scores come first: each its own widget, a link to the title's
        // page on its site when the server knows it.
        if let Some(score) = scores.get(n).filter(|_| n < fitted) {
            let place = Rect::from_min_size(
                pos2(x, middle - height * 0.5),
                Vec2::new(width_of(&(badge, galley.clone())), height),
            );
            let sense = if score.url.is_some() {
                Sense::click()
            } else {
                Sense::hover()
            };
            let response = ui.interact(
                place,
                ui.scope_id().with(("rating", &card.item_id, n)),
                sense,
            );
            crate::ratings::linked(ui, score, &response, place);
        }
        if let Some(badge) = badge {
            x += crate::ratings::paint_badge(&ctx, &painter, badge, x, middle, tall) + pad;
        }
        // The words keep the ink they were laid out in.
        painter.galley(
            pos2(x, middle - galley.size().y * 0.5),
            galley,
            color::on_picture::PRIMARY,
        );
    }
}

/// `words` wrapped to the column, at most `rows` lines, the last ending in
/// "…" if it is cut short.
pub(super) fn paragraph(
    ui: &mut egui::Ui,
    words: &str,
    font: egui::FontId,
    ink: Color32,
    rows: usize,
) {
    let mut job = egui::text::LayoutJob::simple(words.to_owned(), font, ink, ui.available_width());
    job.wrap.max_rows = rows;
    job.wrap.overflow_character = Some('…');
    let galley = ui.painter().layout_job(job);
    let (place, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
    ui.painter().galley(place.min, galley, ink);
}

/// The title logo, fitted in its box — or, without one (yet), the name.
pub(super) fn title(ui: &mut egui::Ui, slide: &MediaCard, images: &ImageStore) {
    if slide.logo_tag.is_some()
        && let Some(logo) = images.texture(&logo_key(&slide.item_id))
    {
        let size = logo.size_vec2().max(Vec2::splat(1.0));
        // Every logo covers about the same area, whatever its shape or how
        // many pixels the server has of it: fitting each to the box alone
        // left a long, low logo or a small picture tiny beside the others.
        // Then kept in the box.
        let area = tokens::LOGO_WIDTH * tokens::LOGO_HEIGHT * tokens::LOGO_FILL;
        let scale = (area / (size.x * size.y))
            .sqrt()
            .min(tokens::LOGO_WIDTH.min(ui.available_width()) / size.x)
            .min(tokens::LOGO_HEIGHT / size.y);
        let (place, _) = ui.allocate_exact_size(size * scale, Sense::hover());
        ui.painter().image(
            logo.id(),
            place,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        return;
    }
    paragraph(
        ui,
        &slide.title,
        text::display(),
        color::on_picture::PRIMARY,
        2,
    );
}

/// The slide dots, centred at the hero's foot. The current one stretches
/// into a pill (each dot's length springs as the slide changes) that fills
/// from the left as the slide's time runs out — `progress`, 0 to 1. Returns
/// a dot pressed.
fn dots(
    ui: &mut egui::Ui,
    id: egui::Id,
    rect: Rect,
    count: usize,
    current: usize,
    progress: f32,
) -> Option<usize> {
    if count < 2 {
        return None;
    }
    let ctx = ui.ctx().clone();
    let lengths: Vec<f32> = (0..count)
        .map(|index| {
            motion::animate(
                &ctx,
                id.with(("dot", index)),
                if index == current {
                    tokens::DOT_CURRENT
                } else {
                    tokens::DOT
                },
                Preset::Snappy,
            )
        })
        .collect();
    #[allow(clippy::cast_precision_loss, reason = "a handful of slides")]
    let gaps = (count - 1) as f32 * tokens::DOT_GAP;
    let width = lengths.iter().sum::<f32>() + gaps;
    let mut x = rect.center().x - width * 0.5;
    let y = rect.bottom() - tokens::DOTS_BOTTOM;
    let mut chosen = None;
    let round = tokens::DOT * 0.5;
    for (index, long) in lengths.into_iter().enumerate() {
        let dot = Rect::from_min_size(pos2(x, y - round), Vec2::new(long, tokens::DOT));
        let response = ui.interact(
            dot.expand(tokens::DOT_GAP * 0.5),
            id.with(("dot-press", index)),
            Sense::click(),
        );
        // Named, as every control is: for a screen reader and the scenarios.
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::Role::Tab,
                true,
                index == current,
                format!("Slide {}", index + 1),
            )
        });
        let track =
            color::on_picture::PRIMARY.gamma_multiply(if response.hovered() { 0.6 } else { 0.35 });
        ui.painter().rect_filled(dot, round, track);
        if index == current {
            // The time gone, filled in; never thinner than a dot, so it
            // reads as a pill from the start.
            let mut done = dot;
            done.set_right(dot.left() + (dot.width() * progress).max(tokens::DOT));
            // Not snapped to whole pixels, as egui snaps a filled rect by
            // default: the fill grows a few points a second, and snapped
            // it moved in visible one-pixel ticks however often it was
            // drawn. Unsnapped, its edge is anti-aliased between pixels.
            ui.painter().add(
                egui::epaint::RectShape::filled(done, round, color::on_picture::PRIMARY)
                    .with_round_to_pixels(false),
            );
        }
        if response.clicked() {
            chosen = Some(index);
        }
        x += long + tokens::DOT_GAP;
    }
    chosen
}
