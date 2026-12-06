//! The credits: when a film's or an episode's credits play
//! — a credits segment the server marked — the picture shrinks to the top
//! left, rounded, and keeps playing, over large art filling the window;
//! beside it what to watch next, and under it more. For a film: the
//! server's picks of what is like it, the main one's art behind it all. For
//! an episode: the next one — its still, what it is, its story — over the
//! show's art. A pick plays at once. Watch credits (or Escape, or a click on
//! the small picture) puts the picture back; "What's next" over the picture
//! brings the view back.
//!
//! Only with a credits segment: a guess at where the
//! credits start would shrink the film during its last scene.

use eframe::egui::{
    self, Align, Align2, Color32, Id, Key, Layout, Mesh, Rect, Sense, TextureId, UiBuilder, Vec2,
    pos2,
};

use super::{Act, Extras, Now};
use crate::images::{ImageKey, ImageStore};
use crate::media::MediaCard;
use crate::ui::components::{Button, PosterCard};
use crate::ui::label;
use crate::ui::motion::{self, Preset};
use crate::ui::tokens::{Size, color, credits as tokens, space, text};
use crate::widgets::icon::lucide;

/// The names of its controls.
pub(crate) const WATCH_CREDITS: &str = "Watch credits";
pub(crate) const PLAY_PICK: &str = "Play";
pub(crate) const PLAY_NEXT: &str = "Play now";
pub(crate) const WHATS_NEXT: &str = "What's next";

/// How far the credits view is in (0: the full picture, 1: shrunk with
/// the picks beside it), and where the picture goes.
#[derive(Clone, Copy, Debug)]
pub(super) struct Credits {
    pub(super) shown: f32,
    pub(super) video: Rect,
    /// The next episode's place in its series, for an episode.
    next: Option<usize>,
    /// The view was put away during the credits, at this time: "What's
    /// next" brings it back.
    put_away: Option<f64>,
    /// The credits began and the view comes in a moment: until then the
    /// skip button stays away, so its countdown doesn't start and vanish.
    pub(super) coming: bool,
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
    (next, chapters, going_on): (Option<usize>, Option<f64>, bool),
) -> Credits {
    // A credits segment from the server; else the last chapter, if it is
    // named and timed like the credits (`segments::credits_from_chapters`).
    let credits = crate::segments::credits_running(extras.segments, now.position)
        .map(|s| (s.start, s.end))
        .or_else(|| {
            chapters
                .filter(|start| now.position >= *start)
                .map(|start| (start, now.duration))
        });
    // The view comes a few seconds into them, not the moment they start.
    let wait = credits
        .map(|(start, end)| tokens::OPEN_AFTER.min((end - start) / 2.0) - (now.position - start));
    let in_credits = wait.is_some_and(|wait| wait <= 0.0);
    let something = !extras.picks.is_empty() || next.is_some();
    let dismissed = ctx.data(|d| d.get_temp::<f64>(dismissed_id(item_id)));
    let could = extras.credits_view && in_credits && something && !going_on;
    let wanted = could && dismissed.is_none();
    let coming = extras.credits_view
        && wait.is_some_and(|wait| wait > 0.0)
        && something
        && !going_on
        && dismissed.is_none();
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
    Credits {
        shown,
        video,
        next,
        put_away: dismissed.filter(|_| could),
        coming,
    }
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

/// Puts the picture back, until "What's next" ([`reopen`]).
pub(super) fn dismiss(ctx: &egui::Context, item_id: &str) {
    let now = ctx.input(|i| i.time);
    ctx.data_mut(|d| d.insert_temp(dismissed_id(item_id), now));
}

/// "What's next", over the picture while the credits play with the view
/// put away: up for a few seconds after, then with the controls. Brings
/// the view back (there was no way to get back).
pub(super) fn reopen(
    ui: &mut egui::Ui,
    column: &mut super::column::Column,
    credits: Credits,
    item_id: &str,
    seen: f32,
) {
    let ctx = ui.ctx().clone();
    let now = ctx.input(|i| i.time);
    let recent = credits
        .put_away
        .is_some_and(|at| now - at < tokens::REOPEN_SHOWN);
    if recent {
        ctx.request_repaint();
    }
    let wanted = credits.put_away.is_some() && credits.shown <= 0.01 && (recent || seen > 0.5);
    let presence = motion::presence(
        &ctx,
        Id::unique(("player-credits-reopen", item_id)),
        wanted,
        Preset::Pop,
    );
    if !presence.visible {
        return;
    }
    let Some(place) = column.place(Vec2::new(tokens::REOPEN_ROOM, Size::Large.height())) else {
        return;
    };
    let mut child = ui.new_child(
        UiBuilder::new()
            .id_salt("player-credits-reopen")
            .max_rect(place)
            .layout(Layout::right_to_left(Align::Center)),
    );
    child.set_opacity(presence.opacity * presence.progress.clamp(0.0, 1.0));
    let response = child.add(
        Button::glass(WHATS_NEXT)
            .icon(lucide::LAYOUT_GRID)
            .size(Size::Large),
    );
    if wanted && response.clicked() {
        ctx.data_mut(|d| d.remove::<f64>(dismissed_id(item_id)));
    }
}

/// The art behind the credits view: a texture and its width to height.
#[derive(Clone, Copy)]
pub(super) struct Art {
    texture: TextureId,
    aspect: f32,
}

/// The art for the background: the main pick's for a film; the next
/// episode's still for an episode, else the show's — `current` are the
/// keys this film's or show's art may be cached under; the first found
/// wins.
pub(super) fn art(
    images: &ImageStore,
    extras: Extras<'_>,
    credits: Credits,
    current: &[ImageKey],
) -> Option<Art> {
    let first = match credits.next {
        // The next episode's own still, large.
        Some(n) => extras
            .series
            .and_then(|s| s.episodes.get(n))
            .map(crate::series::Episode::image_key),
        None => extras
            .picks
            .first()
            .map(|pick| crate::home::zoom::backdrop_key(&pick.item_id)),
    };
    first
        .into_iter()
        .chain(current.iter().cloned())
        .find_map(|key| images.texture(&key))
        .map(|texture| Art {
            texture: texture.id(),
            aspect: texture.aspect_ratio(),
        })
}

/// Draws the art over the window, under the picture: how much shows is how
/// far the view is in.
pub(super) fn background(ui: &egui::Ui, rect: Rect, art: Option<Art>, shown: f32) {
    if shown <= 0.01 {
        return;
    }
    let painter = ui.painter();
    if let Some(art) = art {
        crate::widgets::shapes::paint_continuous_texture_cover_tinted(
            painter,
            rect,
            0.0,
            art.texture,
            art.aspect,
            tint(shown),
        );
    }
    // Darker toward the foot, under the row of picks.
    let foot = Rect::from_min_max(pos2(rect.left(), small(rect).bottom()), rect.max);
    let dark = Color32::from_black_alpha(crate::ui::material::to_u8(
        255.0 * tokens::FOOT_DARK * shown,
    ));
    let mut mesh = Mesh::default();
    crate::detail::gradient(
        &mut mesh,
        foot,
        [Color32::TRANSPARENT, Color32::TRANSPARENT, dark, dark],
    );
    painter.add(mesh);
}

/// How the art is drawn: darkened so words read on it, faded in by `shown`.
fn tint(shown: f32) -> Color32 {
    Color32::from_gray(tokens::BACKDROP_SHADE).gamma_multiply(shown)
}

/// Rounds the picture's corners: the art (or the black) drawn over them,
/// as it is drawn round them — the picture is mpv's, and can't be clipped
/// round itself.
pub(super) fn round_corners(ui: &egui::Ui, rect: Rect, video: Rect, art: Option<Art>, shown: f32) {
    const STEPS: u32 = 10;
    let radius = tokens::RADIUS * shown;
    if radius < 0.5 {
        return;
    }
    // Where each point of the window is in the art, drawn to cover it.
    let uv_of = art.map(|art| {
        let target = rect.width() / rect.height().max(1.0);
        let uv = if art.aspect > target {
            let w = target / art.aspect;
            Rect::from_min_size(pos2((1.0 - w) * 0.5, 0.0), Vec2::new(w, 1.0))
        } else {
            let h = art.aspect / target.max(1e-4);
            Rect::from_min_size(pos2(0.0, (1.0 - h) * 0.5), Vec2::new(1.0, h))
        };
        move |p: egui::Pos2| {
            let t = (p - rect.min) / rect.size();
            uv.min + uv.size() * t
        }
    });
    let colour = if art.is_some() {
        tint(shown)
    } else {
        Color32::BLACK
    };
    let mut mesh = art.map_or_else(Mesh::default, |art| Mesh::with_texture(art.texture));
    let corners = [
        (video.left_top(), Vec2::new(1.0, 1.0)),
        (video.right_top(), Vec2::new(-1.0, 1.0)),
        (video.right_bottom(), Vec2::new(-1.0, -1.0)),
        (video.left_bottom(), Vec2::new(1.0, -1.0)),
    ];
    for (corner, inward) in corners {
        let centre = corner + inward * radius;
        let base = u32::try_from(mesh.vertices.len()).unwrap_or(0);
        let mut vertex = |p: egui::Pos2| {
            let uv = uv_of.as_ref().map_or(egui::epaint::WHITE_UV, |f| f(p));
            mesh.vertices.push(egui::epaint::Vertex {
                pos: p,
                uv,
                color: colour,
            });
        };
        vertex(corner);
        for at in 0..=STEPS {
            #[allow(clippy::cast_precision_loss, reason = "a few steps")]
            let t = at as f32 / STEPS as f32 * std::f32::consts::FRAC_PI_2;
            vertex(centre - Vec2::new(inward.x * t.cos(), inward.y * t.sin()) * radius);
        }
        for at in 0..STEPS {
            mesh.add_triangle(base, base + 1 + at, base + 2 + at);
        }
    }
    ui.painter().add(mesh);
}

/// Draws what to watch next beside and under the shrunk picture,
/// `credits.shown` of the way in. What was asked.
pub(super) fn show(
    ui: &mut egui::Ui,
    rect: Rect,
    credits: Credits,
    item_id: &str,
    extras: Extras<'_>,
    images: &ImageStore,
    acts: &mut Vec<Act>,
) {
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
    // Beside the picture: what is next, its words on the art.
    // (Its top right is the player's: Watch together.)
    let beside = Rect::from_min_max(
        pos2(small.right() + tokens::GAP * 1.5, small.top()),
        pos2(
            rect.right() - tokens::MARGIN - tokens::CORNER_ROOM,
            small.bottom(),
        ),
    );
    let next_episode = credits.next.zip(extras.series);
    if let Some((n, series)) = next_episode {
        next_up(
            &mut layer,
            (beside, rect),
            item_id,
            (n, series),
            (extras.autoplay_next.then_some(extras.autoplay_secs), images),
            acts,
        );
    } else if let Some(first) = extras.picks.first() {
        featured(&mut layer, beside, item_id, first, acts);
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

/// Words in a column down `area`: a small line over a title, what it is,
/// and a few lines of its story.
fn words(ui: &mut egui::Ui, area: Rect, above: &str, title: &str, facts: &str, story: &str) {
    let mut words = ui.new_child(
        UiBuilder::new()
            .id_salt(("player-credits-words", title))
            .max_rect(area)
            .layout(Layout::top_down(Align::Min)),
    );
    words.spacing_mut().item_spacing.y = space::XS;
    label::show(
        &mut words,
        above,
        text::caption(),
        color::on_picture::SECONDARY,
    );
    label::show(&mut words, title, text::title(), color::on_picture::PRIMARY);
    if !facts.is_empty() {
        label::show(
            &mut words,
            facts,
            text::body(),
            color::on_picture::SECONDARY,
        );
    }
    if !story.is_empty() {
        words.add_space(space::XS);
        let mut job = egui::text::LayoutJob::simple(
            story.to_owned(),
            text::body(),
            color::on_picture::PRIMARY,
            area.width().min(tokens::OVERVIEW_WIDTH),
        );
        job.wrap.max_rows = tokens::STORY_LINES;
        let galley = words.fonts_mut(|fonts| fonts.layout_job(job));
        let (at, _) = words.allocate_exact_size(galley.size(), Sense::hover());
        words
            .painter()
            .galley(at.min, galley, color::on_picture::PRIMARY);
    }
}

/// The main pick: its name, what it is, a little of its story, Play and
/// Watch credits — on its own art, behind everything.
fn featured(ui: &mut egui::Ui, area: Rect, item_id: &str, pick: &MediaCard, acts: &mut Vec<Act>) {
    let mut facts: Vec<String> = Vec::new();
    if let Some(year) = pick.year {
        facts.push(year.to_string());
    }
    if let Some(minutes) = pick.runtime_minutes {
        facts.push(crate::media::format_runtime(minutes));
    }
    if !pick.official_rating.is_empty() {
        facts.push(pick.official_rating.clone());
    }
    facts.extend(pick.genres.iter().take(2).cloned());
    words(
        ui,
        area,
        "Up next for you",
        &pick.title,
        &facts.join(" · "),
        &pick.overview,
    );
    buttons(ui, area, item_id, acts, |ui, acts| {
        // The view is a dark picture in both modes, so its buttons are the
        // dark mode's.
        let play =
            super::parts::on_clear(|| ui.add(Button::prominent(PLAY_PICK).icon(lucide::PLAY)));
        if play.clicked() {
            acts.push(Act::Play(pick.item_id.clone(), pick.title.clone()));
        }
    });
}

/// The next episode, as a series' end screen: its still large behind it
/// all (`art`); beside the picture its number, length and air date, its
/// story, and Play — counting down while autoplay is on, the button filling
/// as it goes; under the picture the season's episodes after it.
fn next_up(
    ui: &mut egui::Ui,
    (area, rect): (Rect, Rect),
    item_id: &str,
    (n, series): (usize, &crate::series::Series),
    (autoplay, images): (Option<f64>, &ImageStore),
    acts: &mut Vec<Act>,
) {
    let Some(episode) = series.episodes.get(n) else {
        return;
    };
    // Its still, for the art behind (`art`).
    if let Some(wanted) = episode.image() {
        ImageStore::want(ui.ctx(), [wanted]);
    }
    let mut facts: Vec<String> = Vec::new();
    if !episode.code().is_empty() {
        facts.push(episode.code());
    }
    if let Some(minutes) = episode.minutes {
        facts.push(crate::media::format_runtime(minutes));
    }
    if let Some(airs) = &episode.airs {
        facts.push(airs.clone());
    }
    words(
        ui,
        area,
        "Next episode",
        &episode.name,
        &facts.join(" · "),
        &episode.overview,
    );
    let autoplay = autoplay.filter(|_| !super::skip::cancelled(ui.ctx(), item_id));
    let length = autoplay.unwrap_or(tokens::COUNTDOWN);
    let left = autoplay.map(|seconds| countdown(ui.ctx(), item_id, seconds));
    // Once, when it runs out.
    let fired = Id::unique(("player-credits-countdown-fired", item_id));
    if left.is_some_and(|left| left <= 0.0)
        && !ui
            .ctx()
            .data(|d| d.get_temp::<bool>(fired).unwrap_or(false))
    {
        ui.ctx().data_mut(|d| d.insert_temp(fired, true));
        acts.push(Act::Episode(n));
    }
    buttons(ui, area, item_id, acts, |ui, acts| {
        let words = left.map_or_else(
            || PLAY_NEXT.to_owned(),
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a few seconds"
            )]
            |left| format!("Play in {}", left.ceil() as u32),
        );
        let response =
            super::parts::on_clear(|| ui.add(Button::prominent(&words).icon(lucide::PLAY)));
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, PLAY_NEXT));
        // The countdown fills the button from the left.
        if let Some(left) = left {
            #[allow(clippy::cast_possible_truncation, reason = "a fraction")]
            // A countdown of none (0 s) is done at once: no 0 / 0.
            let done = if length > 0.0 {
                (1.0 - left / length).clamp(0.0, 1.0) as f32
            } else {
                1.0
            };
            let fill = Rect::from_min_size(
                response.rect.min,
                Vec2::new(response.rect.width() * done, response.rect.height()),
            );
            ui.painter().with_clip_rect(fill).rect_filled(
                response.rect,
                response.rect.height() * 0.5,
                Color32::from_black_alpha(tokens::COUNTDOWN_FILL),
            );
        }
        if response.clicked() {
            acts.push(Act::Episode(n));
        }
        // Stay on this one: the countdown stops, the view stays.
        if left.is_some()
            && ui
                .add(
                    crate::ui::components::IconButton::clear(lucide::X, super::skip::CANCEL)
                        .size(Size::Large),
                )
                .clicked()
        {
            super::skip::cancel_next(ui.ctx(), item_id);
        }
    });
    episodes_row(ui, rect, series, n, images, acts);
}

/// Seconds left of the next episode's countdown for `item_id`, started the
/// first frame the end screen is up.
fn countdown(ctx: &egui::Context, item_id: &str, seconds: f64) -> f64 {
    let id = Id::unique(("player-credits-countdown", item_id));
    let now = ctx.input(|i| i.time);
    let since = ctx.data_mut(|d| *d.get_temp_mut_or_insert_with(id, || now));
    ctx.request_repaint();
    seconds - (now - since)
}

/// The season's episodes after the next one, as wide stills in a row that
/// scrolls sideways; one plays at once.
fn episodes_row(
    ui: &mut egui::Ui,
    rect: Rect,
    series: &crate::series::Series,
    next: usize,
    images: &ImageStore,
    acts: &mut Vec<Act>,
) {
    let Some(this) = series.episodes.get(next) else {
        return;
    };
    let after: Vec<(usize, &crate::series::Episode)> = series
        .episodes
        .iter()
        .enumerate()
        .skip(next + 1)
        .filter(|(_, e)| e.season_id == this.season_id && !e.upcoming)
        .collect();
    if after.is_empty() {
        return;
    }
    let small = small(rect);
    let top = small.bottom() + tokens::GAP;
    let heading = this.season.map_or_else(
        || "More episodes".to_owned(),
        |s| format!("More in season {s}"),
    );
    label::draw(
        ui.painter(),
        pos2(rect.left() + tokens::MARGIN, top),
        Align2::LEFT_TOP,
        &heading,
        text::headline(),
        color::on_picture::PRIMARY,
    );
    let area = Rect::from_min_max(
        pos2(
            rect.left() + tokens::MARGIN,
            top + text::line_height(text::headline().size) + space::S,
        ),
        pos2(
            rect.right() - tokens::MARGIN,
            rect.bottom() - tokens::MARGIN,
        ),
    );
    let width = ((area.height() - tokens::ROW_FOOT - PosterCard::wide_height(0.0))
        / crate::ui::tokens::poster::WIDE_ASPECT)
        .clamp(tokens::STILL_LEAST, tokens::STILL_MOST);
    let mut row = ui.new_child(
        UiBuilder::new()
            .id_salt("player-credits-episodes")
            .max_rect(area),
    );
    crate::ui::layout::scroll_bar(&mut row);
    egui::ScrollArea::horizontal()
        .id_salt("player-credits-episodes-scroll")
        .auto_shrink([false, true])
        .show(&mut row, |ui| {
            ui.horizontal_top(|stills| {
                stills.spacing_mut().item_spacing.x = tokens::ROW_GAP;
                for (n, episode) in after {
                    if let Some(wanted) = episode.image() {
                        ImageStore::want(stills.ctx(), [wanted]);
                    }
                    let picture = images
                        .texture(&episode.image_key())
                        .map(|texture| (texture.id(), texture.size_vec2()));
                    let title = format!("{} · {}", episode.code(), episode.name);
                    let card = PosterCard::new(&title, lucide::TV)
                        .wide()
                        .picture(picture)
                        .width(width);
                    if super::parts::on_clear(|| stills.add(card)).clicked() {
                        acts.push(Act::Episode(n));
                    }
                }
            });
        });
}

/// The main button `add` draws, then Watch credits, along the foot of
/// `area`.
fn buttons(
    ui: &mut egui::Ui,
    area: Rect,
    item_id: &str,
    acts: &mut Vec<Act>,
    add: impl FnOnce(&mut egui::Ui, &mut Vec<Act>),
) {
    let height = Size::Large.height();
    let row = Rect::from_min_max(pos2(area.left(), area.bottom() - height), area.max);
    let mut buttons = ui.new_child(
        UiBuilder::new()
            .id_salt("player-credits-buttons")
            .max_rect(row)
            .layout(Layout::left_to_right(Align::Center)),
    );
    buttons.spacing_mut().item_spacing.x = space::S;
    add(&mut buttons, acts);
    let watch = super::parts::on_clear(|| {
        buttons.add(
            Button::glass(WATCH_CREDITS)
                .icon(lucide::MAXIMIZE_2)
                .size(Size::Large),
        )
    });
    if watch.clicked() {
        dismiss(ui.ctx(), item_id);
    }
}

/// The other picks, as posters across the window under the picture, in a
/// row that scrolls sideways.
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
        text::headline(),
        color::on_picture::PRIMARY,
    );
    let posters_top = top + text::line_height(text::headline().size) + space::S;
    // Every pick, in a row that scrolls sideways when there are more than
    // fit (the row stopped at six).
    let area = Rect::from_min_max(
        pos2(rect.left() + tokens::MARGIN, posters_top),
        pos2(
            rect.right() - tokens::MARGIN,
            rect.bottom() - tokens::MARGIN,
        ),
    );
    // As tall as the room (less the scroll bar's), within bounds.
    let width = ((area.height() - tokens::ROW_FOOT - PosterCard::height(0.0))
        / crate::ui::tokens::poster::ASPECT)
        .clamp(tokens::POSTER_LEAST, tokens::POSTER_MOST);
    let mut row = ui.new_child(
        UiBuilder::new()
            .id_salt("player-credits-row")
            .max_rect(area),
    );
    crate::ui::layout::scroll_bar(&mut row);
    egui::ScrollArea::horizontal()
        .id_salt("player-credits-row-scroll")
        .auto_shrink([false, true])
        .show(&mut row, |ui| {
            ui.horizontal_top(|posters| {
                posters.spacing_mut().item_spacing.x = tokens::ROW_GAP;
                for pick in picks {
                    let key = crate::home::poster_key(&pick.art_id);
                    if pick.image_tag.is_some() {
                        ImageStore::want(posters.ctx(), [(key.clone(), pick.image_tag.clone())]);
                    }
                    let picture = images
                        .texture(&key)
                        .map(|texture| (texture.id(), texture.size_vec2()));
                    let card = PosterCard::new(&pick.title, lucide::FILM)
                        .subtitle(&pick.subtitle)
                        .picture(picture)
                        .width(width);
                    if super::parts::on_clear(|| posters.add(card)).clicked() {
                        acts.push(Act::Play(pick.item_id.clone(), pick.title.clone()));
                    }
                }
            });
        });
}
