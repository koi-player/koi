//! The credits (features/0024): when a film's or an episode's credits play
//! — a credits segment the server marked — the picture shrinks to the top
//! left and keeps playing, and the rest of the window says what to watch
//! next: for a film, the server's picks of what is like it (a large one,
//! then a row); for an episode, the next one. A pick plays at once. Watch
//! credits (or Escape, or a click on the small picture) puts the picture
//! back, for the rest of this item.
//!
//! Only with a credits segment (owner, 2026-11-30): a guess at where the
//! credits start would shrink the film during its last scene.

use eframe::egui::{
    self, Align, Align2, Color32, Id, Key, Layout, Rect, Sense, UiBuilder, Vec2, pos2,
};

use super::{Act, Extras, Now};
use crate::images::ImageStore;
use crate::media::MediaCard;
use crate::ui::components::{Button, ButtonKind, PosterCard};
use crate::ui::label;
use crate::ui::motion::{self, Preset};
use crate::ui::tokens::{Size, color, credits as tokens, space, text};
use crate::widgets::icon::lucide;

/// The names of its controls.
pub(crate) const WATCH_CREDITS: &str = "Watch credits";
pub(crate) const PLAY_PICK: &str = "Play";
pub(crate) const PLAY_NEXT: &str = "Play now";

/// How far the credits view is in (0: the full picture, 1: shrunk with
/// the picks beside it), and where the picture goes.
#[derive(Clone, Copy, Debug)]
pub(super) struct Credits {
    pub(super) shown: f32,
    pub(super) video: Rect,
    /// The next episode's place in its series, for an episode.
    next: Option<usize>,
}

fn dismissed_id(item_id: &str) -> Id {
    Id::unique(("player-credits-dismissed", item_id))
}

/// Whether the credits view is up for `item_id` at `now`, and where the
/// picture is, in `rect` (the window).
pub(super) fn place(
    ctx: &egui::Context,
    rect: Rect,
    item_id: &str,
    now: Now,
    extras: Extras<'_>,
    next: Option<usize>,
) -> Credits {
    let in_credits = crate::segments::at(extras.segments, now.position)
        .is_some_and(|segment| segment.kind == api::SegmentKind::Outro);
    let something = !extras.picks.is_empty() || next.is_some();
    let dismissed = ctx.data(|d| d.get_temp::<bool>(dismissed_id(item_id)).unwrap_or(false));
    let wanted = in_credits && something && !dismissed;
    let shown = motion::animate(
        ctx,
        Id::unique(("player-credits", item_id)),
        if wanted { 1.0 } else { 0.0 },
        Preset::Smooth,
    )
    .clamp(0.0, 1.0);
    let small = small(rect);
    let video = Rect::from_min_max(
        rect.min.lerp(small.min, shown),
        rect.max.lerp(small.max, shown),
    );
    Credits { shown, video, next }
}

/// Where the picture goes while the credits view is up: the top left, in
/// the window's own proportions.
fn small(rect: Rect) -> Rect {
    let width = rect.width() * tokens::SHRINK;
    let height = width * rect.height() / rect.width().max(1.0);
    Rect::from_min_size(
        rect.min + Vec2::splat(tokens::MARGIN),
        Vec2::new(width, height),
    )
}

/// Puts the picture back for the rest of `item_id`.
pub(super) fn dismiss(ctx: &egui::Context, item_id: &str) {
    ctx.data_mut(|d| d.insert_temp(dismissed_id(item_id), true));
}

/// Draws the picks (or the next episode) beside and under the shrunk
/// picture, `credits.shown` of the way in. What was asked.
pub(super) fn show(
    ui: &mut egui::Ui,
    rect: Rect,
    credits: Credits,
    item_id: &str,
    extras: Extras<'_>,
    images: &ImageStore,
    acts: &mut Vec<Act>,
) {
    let next = credits.next;
    if credits.shown <= 0.01 {
        return;
    }
    let ctx = ui.ctx().clone();
    if credits.shown > 0.5 && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape)) {
        dismiss(&ctx, item_id);
    }
    let small = small(rect);
    let mut layer = ui.new_child(UiBuilder::new().id_salt("player-credits").max_rect(rect));
    layer.set_opacity(credits.shown);
    // Beside the picture: the main pick, or the next episode.
    let feature = Rect::from_min_max(
        pos2(small.right() + tokens::GAP, small.top()),
        pos2(rect.right() - tokens::MARGIN, small.bottom()),
    );
    let next_episode = next.and_then(|n| {
        extras
            .series
            .and_then(|s| s.episodes.get(n))
            .map(|e| (n, e))
    });
    if let Some((n, episode)) = next_episode {
        next_up(&mut layer, feature, item_id, n, episode, acts);
    } else if let Some(first) = extras.picks.first() {
        featured(&mut layer, feature, item_id, first, images, acts);
        row(
            &mut layer,
            rect,
            small,
            extras.picks.get(1..).unwrap_or(&[]),
            images,
            acts,
        );
    }
}

/// The main pick, large: its backdrop, its name, what it is, a little of
/// its story, Play and Watch credits.
fn featured(
    ui: &mut egui::Ui,
    area: Rect,
    item_id: &str,
    pick: &MediaCard,
    images: &ImageStore,
    acts: &mut Vec<Act>,
) {
    let painter = ui.painter().clone();
    let backdrop = images.texture(&crate::home::zoom::backdrop_key(&pick.item_id));
    match backdrop {
        Some(texture) => crate::widgets::shapes::paint_continuous_texture_cover_tinted(
            &painter,
            area,
            tokens::RADIUS,
            texture.id(),
            texture.aspect_ratio(),
            Color32::from_gray(tokens::BACKDROP_SHADE),
        ),
        None => {
            painter.rect_filled(area, tokens::RADIUS, color::TRACK);
        }
    }
    let inner = area.shrink(tokens::PAD);
    let mut words = ui.new_child(
        UiBuilder::new()
            .id_salt("player-credits-feature")
            .max_rect(inner)
            .layout(Layout::top_down(Align::Min)),
    );
    words.spacing_mut().item_spacing.y = space::XS;
    label::show(
        &mut words,
        "Up next for you",
        text::caption(),
        color::PANEL_SECONDARY,
    );
    label::show(&mut words, &pick.title, text::title(), color::TEXT);
    let mut facts: Vec<String> = Vec::new();
    if let Some(year) = pick.year {
        facts.push(year.to_string());
    }
    if let Some(minutes) = pick.runtime_minutes {
        facts.push(crate::media::format_runtime(minutes));
    }
    if let Some(genre) = pick.genres.first() {
        facts.push(genre.clone());
    }
    label::show(
        &mut words,
        facts.join(" · "),
        text::body(),
        color::PANEL_SECONDARY,
    );
    if !pick.overview.is_empty() {
        let mut job = egui::text::LayoutJob::simple(
            pick.overview.clone(),
            text::body(),
            color::TEXT,
            inner.width().min(tokens::OVERVIEW_WIDTH),
        );
        job.wrap.max_rows = 2;
        let galley = words.fonts_mut(|fonts| fonts.layout_job(job));
        let (at, _) = words.allocate_exact_size(galley.size(), Sense::hover());
        words.painter().galley(at.min, galley, color::TEXT);
    }
    buttons(ui, inner, item_id, acts, |ui, acts| {
        if ui
            .add(
                Button::new(PLAY_PICK)
                    .icon(lucide::PLAY)
                    .kind(ButtonKind::Prominent),
            )
            .clicked()
        {
            acts.push(Act::Play(pick.item_id.clone(), pick.title.clone()));
        }
    });
}

/// The next episode, beside the picture: its name and Play now.
fn next_up(
    ui: &mut egui::Ui,
    area: Rect,
    item_id: &str,
    n: usize,
    episode: &crate::series::Episode,
    acts: &mut Vec<Act>,
) {
    ui.painter().rect_filled(area, tokens::RADIUS, color::TRACK);
    let inner = area.shrink(tokens::PAD);
    let mut words = ui.new_child(
        UiBuilder::new()
            .id_salt("player-credits-next")
            .max_rect(inner)
            .layout(Layout::top_down(Align::Min)),
    );
    words.spacing_mut().item_spacing.y = space::XS;
    label::show(
        &mut words,
        "Next episode",
        text::caption(),
        color::PANEL_SECONDARY,
    );
    let title = format!("{} — {}", episode.code(), episode.name);
    label::show(&mut words, &title, text::title(), color::TEXT);
    if let Some(left) = super::skip::countdown(ui.ctx(), item_id) {
        label::show(
            &mut words,
            format!("Starts in {left}"),
            text::body(),
            color::PANEL_SECONDARY,
        );
    }
    buttons(ui, inner, item_id, acts, |ui, acts| {
        if ui
            .add(
                Button::new(PLAY_NEXT)
                    .icon(lucide::PLAY)
                    .kind(ButtonKind::Prominent),
            )
            .clicked()
        {
            acts.push(Act::Episode(n));
        }
    });
}

/// The main button `add` draws, then Watch credits, along the foot of
/// `inner`.
fn buttons(
    ui: &mut egui::Ui,
    inner: Rect,
    item_id: &str,
    acts: &mut Vec<Act>,
    add: impl FnOnce(&mut egui::Ui, &mut Vec<Act>),
) {
    let height = Size::Medium.height();
    let row = Rect::from_min_max(pos2(inner.left(), inner.bottom() - height), inner.max);
    let mut buttons = ui.new_child(
        UiBuilder::new()
            .id_salt("player-credits-buttons")
            .max_rect(row)
            .layout(Layout::left_to_right(Align::Center)),
    );
    buttons.spacing_mut().item_spacing.x = space::S;
    add(&mut buttons, acts);
    if buttons
        .add(Button::new(WATCH_CREDITS).icon(lucide::MAXIMIZE_2))
        .clicked()
    {
        dismiss(ui.ctx(), item_id);
    }
}

/// The other picks, as posters in a row under the picture.
fn row(
    ui: &mut egui::Ui,
    rect: Rect,
    small: Rect,
    picks: &[MediaCard],
    images: &ImageStore,
    acts: &mut Vec<Act>,
) {
    if picks.is_empty() {
        return;
    }
    let top = small.bottom() + tokens::GAP;
    label::draw(
        ui.painter(),
        pos2(rect.left() + tokens::MARGIN, top),
        Align2::LEFT_TOP,
        "More like this",
        text::subheading(),
        color::TEXT,
    );
    let across = rect.width() - 2.0 * tokens::MARGIN;
    #[allow(clippy::cast_precision_loss, reason = "a few posters")]
    let count = picks.len().min(tokens::ROW_MOST) as f32;
    let width = ((across - tokens::ROW_GAP * (count - 1.0)) / count).min(tokens::POSTER_MOST);
    let posters_top = top + text::line_height(text::subheading().size) + space::S;
    let mut posters = ui.new_child(
        UiBuilder::new()
            .id_salt("player-credits-row")
            .max_rect(Rect::from_min_max(
                pos2(rect.left() + tokens::MARGIN, posters_top),
                pos2(
                    rect.right() - tokens::MARGIN,
                    rect.bottom() - tokens::MARGIN,
                ),
            ))
            .layout(Layout::left_to_right(Align::Min)),
    );
    posters.spacing_mut().item_spacing.x = tokens::ROW_GAP;
    for pick in picks.iter().take(tokens::ROW_MOST) {
        let picture = images
            .texture(&crate::home::poster_key(&pick.art_id))
            .map(|texture| (texture.id(), texture.size_vec2()));
        let card = PosterCard::new(&pick.title, lucide::FILM)
            .subtitle(&pick.subtitle)
            .picture(picture)
            .width(width);
        if posters.add(card).clicked() {
            acts.push(Act::Play(pick.item_id.clone(), pick.title.clone()));
        }
    }
}
