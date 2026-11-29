//! The tour's spotlight: the window darkened all over but for a rounded
//! hole round the part a step is about, an accent ring round the hole, and
//! the step's card beside it. The hole and the card glide from one step's
//! place to the next.

use eframe::egui::{
    self, Align, Align2, Color32, Id, Layout, Mesh, Pos2, Rect, Sense, Stroke, StrokeKind,
    UiBuilder, Vec2, pos2,
};

use super::{BACK, DONE, DOTS, NEXT, SKIP};
use crate::ui::components::{Button, ButtonKind, StepDots, step_dots};
use crate::ui::label;
use crate::ui::motion::{self, Preset};
use crate::ui::popup;
use crate::ui::tokens::{Size, color, space, text, welcome as tokens};
use crate::widgets::icon;

/// What the card's buttons asked on this frame.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Asked {
    pub(super) next: bool,
    pub(super) back: bool,
    pub(super) skip: bool,
}

/// A step's card: its words, and where it is in the tour.
pub(super) struct Card<'a> {
    pub(super) index: usize,
    pub(super) count: usize,
    /// Which part of the tour it is in, of how many: what the dots count.
    pub(super) part: usize,
    pub(super) parts: usize,
    pub(super) glyph: char,
    pub(super) title: &'a str,
    pub(super) words: &'a str,
    /// Wide, for a setup with rows in it.
    pub(super) wide: bool,
    /// Counts the steps entered: each step's words fade in afresh.
    pub(super) entered: u32,
}

/// Darkens `screen` but for a rounded hole round `target` (all of it with
/// none), `alpha` of 255 dark, with an accent ring round the hole.
pub(super) fn dim(ui: &egui::Ui, id: Id, screen: Rect, target: Option<Rect>, alpha: u8) {
    let ctx = ui.ctx();
    let wanted = target.map_or_else(
        || Rect::from_center_size(screen.center(), Vec2::ZERO),
        |rect| rect.expand(tokens::SPOT_PAD),
    );
    let glide =
        |name: &str, to: f32| motion::animate(ctx, id.with(("spot", name)), to, Preset::Smooth);
    let hole = Rect::from_min_max(
        pos2(glide("left", wanted.left()), glide("top", wanted.top())),
        pos2(
            glide("right", wanted.right()),
            glide("bottom", wanted.bottom()),
        ),
    );
    let hole = Rect::from_min_max(hole.min, hole.max.max(hole.min));
    let radius = tokens::SPOT_RADIUS.min(hole.width().min(hole.height()) * 0.5);
    let dark = Color32::from_black_alpha(alpha);
    let painter = ui.painter();

    // One mesh: four bands round the hole, and the hole's corners rounded
    // (each the corner's square less a quarter circle). One mesh with
    // shared edges, not shapes of their own: egui smooths each shape's
    // edges, and where two smoothed edges met a faint light line showed.
    let mut mesh = Mesh::default();
    for band in [
        Rect::from_min_max(screen.min, pos2(screen.right(), hole.top())),
        Rect::from_min_max(pos2(screen.left(), hole.bottom()), screen.max),
        Rect::from_min_max(
            pos2(screen.left(), hole.top()),
            pos2(hole.left(), hole.bottom()),
        ),
        Rect::from_min_max(
            pos2(hole.right(), hole.top()),
            pos2(screen.right(), hole.bottom()),
        ),
    ] {
        if band.is_positive() {
            mesh.add_colored_rect(band, dark);
        }
    }
    if radius > 0.5 {
        let corners = [
            (hole.left_top(), Vec2::new(1.0, 1.0)),
            (hole.right_top(), Vec2::new(-1.0, 1.0)),
            (hole.right_bottom(), Vec2::new(-1.0, -1.0)),
            (hole.left_bottom(), Vec2::new(1.0, -1.0)),
        ];
        for (corner, inward) in corners {
            corner_piece(&mut mesh, corner, inward, radius, dark);
        }
    }
    painter.add(mesh);
    if target.is_some() && hole.is_positive() {
        painter.rect_stroke(
            hole,
            radius,
            Stroke::new(tokens::RING, color::ACCENT),
            StrokeKind::Outside,
        );
    }
}

/// The dark between a hole's square `corner` and its rounded edge of
/// `radius`; `inward` points into the hole.
fn corner_piece(mesh: &mut Mesh, corner: Pos2, inward: Vec2, radius: f32, dark: Color32) {
    const STEPS: u32 = 8;
    let centre = corner + inward * radius;
    let base = u32::try_from(mesh.vertices.len()).unwrap_or(0);
    mesh.colored_vertex(corner, dark);
    for at in 0..=STEPS {
        #[allow(clippy::cast_precision_loss, reason = "a few steps")]
        let t = at as f32 / STEPS as f32 * std::f32::consts::FRAC_PI_2;
        // From along one edge to along the other, round the outside.
        let point = centre - Vec2::new(inward.x * t.cos(), inward.y * t.sin()) * radius;
        mesh.colored_vertex(point, dark);
    }
    for at in 0..STEPS {
        mesh.add_triangle(base, base + 1 + at, base + 2 + at);
    }
}

/// Draws the step's card beside `target` (in the middle with none): its
/// icon and title, its words, what `extra` adds, the step dots and the
/// buttons. What the buttons asked.
pub(super) fn card(
    ui: &mut egui::Ui,
    id: Id,
    screen: Rect,
    target: Option<Rect>,
    card: &Card<'_>,
    extra: impl FnOnce(&mut egui::Ui),
) -> Asked {
    let ctx = ui.ctx().clone();
    let width = if card.wide {
        tokens::WIDE
    } else {
        tokens::CALLOUT
    };
    // Last frame's height of this step's card; a guess the first time.
    let measured = id.with(("card-height", card.index));
    let height = ctx
        .data(|d| d.get_temp::<f32>(measured))
        .unwrap_or(tokens::CALLOUT * 0.6);
    let wanted = place(screen, target, Vec2::new(width, height));
    let glide =
        |name: &str, to: f32| motion::animate(&ctx, id.with(("card", name)), to, Preset::Smooth);
    let rect = Rect::from_min_size(
        pos2(glide("x", wanted.left()), glide("y", wanted.top())),
        Vec2::new(glide("w", width), height),
    );
    let _ = popup::panel(
        ui,
        id.with("card"),
        rect,
        tokens::RADIUS,
        motion::Presence {
            progress: 1.0,
            opacity: 1.0,
            visible: true,
        },
    );

    let inner = rect.shrink(tokens::PAD);
    let mut content = ui.new_child(
        UiBuilder::new()
            .id_salt(("welcome-card", card.index))
            .max_rect(Rect::from_min_size(
                inner.min,
                Vec2::new(inner.width(), f32::INFINITY),
            ))
            .layout(Layout::top_down(Align::Min)),
    );
    content.spacing_mut().item_spacing.y = space::S;
    let entering = motion::animate_from(
        &ctx,
        id.with(("enter", card.entered)),
        0.0,
        1.0,
        Preset::Smooth,
    )
    .clamp(0.0, 1.0);
    content.set_opacity(entering);
    title_row(&mut content, card);
    content.add(
        egui::Label::new(
            egui::RichText::new(card.words)
                .font(text::body())
                .color(color::PANEL_SECONDARY),
        )
        .wrap(),
    );
    content.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        extra(ui);
    });
    content.add_space(space::XS);
    let asked = footer(&mut content, card);

    let used = content.min_rect().height() + 2.0 * tokens::PAD;
    if (used - height).abs() > 0.5 {
        ctx.data_mut(|d| d.insert_temp(measured, used));
        ctx.request_repaint();
    }
    asked
}

/// Where a card `size` big goes: under `target` if there is room, else
/// over it, else beside it, kept inside the window; in the middle with no
/// target.
fn place(screen: Rect, target: Option<Rect>, size: Vec2) -> Rect {
    let room = screen.shrink(tokens::MARGIN);
    let Some(target) = target else {
        return Rect::from_center_size(screen.center(), size);
    };
    let target = target.expand(tokens::SPOT_PAD);
    let gap = tokens::CALLOUT_GAP;
    let centred_x = (target.center().x - size.x * 0.5)
        .clamp(room.left(), (room.right() - size.x).max(room.left()));
    let centred_y = (target.center().y - size.y * 0.5)
        .clamp(room.top(), (room.bottom() - size.y).max(room.top()));
    let candidates = [
        pos2(centred_x, target.bottom() + gap),
        pos2(centred_x, target.top() - gap - size.y),
        pos2(target.right() + gap, centred_y),
        pos2(target.left() - gap - size.x, centred_y),
    ];
    candidates
        .into_iter()
        .map(|at| Rect::from_min_size(at, size))
        .find(|rect| room.contains_rect(*rect))
        // Nowhere beside it: over its lower part, at the window's foot.
        .unwrap_or_else(|| {
            Rect::from_min_size(
                pos2(centred_x, (room.bottom() - size.y).max(room.top())),
                size,
            )
        })
}

/// The step's glyph, in the accent colour, and its title.
fn title_row(ui: &mut egui::Ui, card: &Card<'_>) {
    let font = text::heading();
    let line = text::line_height(font.size);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), line), Sense::hover());
    label::draw(
        ui.painter(),
        rect.left_center(),
        Align2::LEFT_CENTER,
        &card.glyph.to_string(),
        icon::font(font.size),
        color::ACCENT,
    );
    label::draw(
        ui.painter(),
        rect.left_center() + Vec2::new(font.size + space::S, 0.0),
        Align2::LEFT_CENTER,
        card.title,
        font,
        color::TEXT,
    );
}

/// The step dots at the left; Skip, Back and Next at the right.
fn footer(ui: &mut egui::Ui, card: &Card<'_>) -> Asked {
    let mut asked = Asked::default();
    let height = Size::Small.height();
    let (row, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    let dots = Rect::from_min_size(
        pos2(
            row.left(),
            row.center().y - crate::ui::tokens::dots::DOT * 0.5,
        ),
        Vec2::new(step_dots::width(card.parts), crate::ui::tokens::dots::DOT),
    );
    let _ = ui.put(dots, StepDots::new(card.part, card.parts, DOTS));
    let last = card.index + 1 == card.count;
    let mut buttons = ui.new_child(
        UiBuilder::new()
            .max_rect(row)
            .layout(Layout::right_to_left(Align::Center)),
    );
    buttons.spacing_mut().item_spacing.x = space::XS;
    let next = Button::new(if last { DONE } else { NEXT })
        .kind(ButtonKind::Prominent)
        .size(Size::Small);
    asked.next = buttons.add(next).clicked();
    if card.index > 0 {
        asked.back = buttons
            .add(Button::new(BACK).kind(ButtonKind::Plain).size(Size::Small))
            .clicked();
    }
    if !last {
        asked.skip = buttons
            .add(Button::new(SKIP).kind(ButtonKind::Plain).size(Size::Small))
            .clicked();
    }
    asked
}
