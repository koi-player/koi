//! The pieces the three card designs are built from — each fact drawn in
//! one place, all on the card's one spacing scale (`tokens::home::CARD_*`).

use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, Rect, Role, Sense, Vec2, WidgetInfo, pos2,
};

use super::Shown;
use crate::about::{self, Person, Scene};
use crate::home::hero;
use crate::tracks::{self, Choice, Streams};
use crate::ui::components::{Badge, Button, IconButton, Select};
use crate::ui::label;
use crate::ui::marks::{self, Mark};
use crate::ui::tokens::color::on_picture;
use crate::ui::tokens::{Size, color, home as tokens, space, text};
use crate::widgets::icon::lucide;
use crate::widgets::shapes;

/// The names of the card's controls — for a screen reader and the tests.
pub(crate) const AUDIO: &str = "Audio";
pub(crate) const SUBTITLES: &str = "Subtitles";
pub(crate) const START_OVER: &str = "Start from beginning";

// ---- the title block -----------------------------------------------------

/// The logo, or the name.
pub(super) fn title(ui: &mut egui::Ui, shown: &Shown<'_>) {
    hero::title(ui, shown.card, shown.images);
}

/// The line of facts: the scores, the year, the length, then the badges —
/// the age rating and the quality. Each fact once, nothing between them
/// but room.
pub(super) fn facts(ui: &mut egui::Ui, shown: &Shown<'_>) {
    let card = shown.card;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(tokens::CARD_META, space::S);
        if let Some(score) = card.community_rating.filter(|s| *s > 0.0) {
            rating(ui, Mark::Imdb, &format!("{score:.1}"));
        }
        if let Some(score) = card.critic_rating.filter(|s| *s > 0.0) {
            let mark = if score >= tokens::FRESH_FROM {
                Mark::Fresh
            } else {
                Mark::Rotten
            };
            rating(ui, mark, &format!("{score:.0}%"));
        }
        if let Some(year) = card.year {
            words(ui, &year.to_string(), &text::body(), on_picture::PRIMARY);
        }
        let is_series = shown.about.is_some_and(|about| about.series);
        let length = match shown.about.and_then(|about| about.seasons) {
            Some(seasons) if is_series || card.runtime_minutes.is_none() => Some(match seasons {
                1 => "1 season".to_owned(),
                n => format!("{n} seasons"),
            }),
            _ => card
                .runtime_minutes
                .filter(|m| *m > 0)
                .map(crate::media::format_runtime),
        };
        if let Some(length) = length {
            words(ui, &length, &text::body(), on_picture::PRIMARY);
        }
        // A continuing series: when its next episode airs.
        if let Some(airing) = shown.series.and_then(crate::series::Series::next_airing)
            && let Some(airs) = airing.airs.as_deref()
        {
            let when = crate::series::when(airs, &crate::tasks::today_utc());
            words(
                ui,
                &format!("{} airs {when}", airing.code()),
                &text::body(),
                on_picture::PRIMARY,
            );
        }
        let badges = badge_words(ui.ctx(), shown);
        if !badges.is_empty() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = space::XS + 2.0;
                // On the card's picture: drawn as dark mode in either.
                color::drawn_as(color::Appearance::Dark, || {
                    for badge in &badges {
                        ui.add(Badge::new(badge));
                    }
                });
            });
        }
    });
}

/// The age rating, then the quality (from the chosen audio track).
fn badge_words(ctx: &egui::Context, shown: &Shown<'_>) -> Vec<String> {
    let mut out = Vec::new();
    if !shown.card.official_rating.is_empty() {
        out.push(shown.card.official_rating.clone());
    }
    if let Some(streams) = shown.streams {
        out.extend(streams.badges(streams.chosen(ctx, shown.tracks_of)));
    }
    out
}

/// A site's mark and its score.
fn rating(ui: &mut egui::Ui, mark: Mark, score: &str) {
    let font = text::body();
    let ctx = ui.ctx().clone();
    let Some((texture, size)) = marks::texture(&ctx, mark, tokens::RATING_MARK) else {
        words(ui, score, &font, on_picture::PRIMARY);
        return;
    };
    let gap = space::XS + 2.0;
    let score_size = label::measure(ui, score, font.clone());
    let height = size.y.max(text::line_height(font.size));
    let (place, _) = ui.allocate_exact_size(
        Vec2::new(size.x + gap + score_size.x, height),
        Sense::hover(),
    );
    let ppp = ctx.pixels_per_point();
    let snap = |v: f32| (v * ppp).round() / ppp;
    let at = pos2(snap(place.left()), snap(place.center().y - size.y * 0.5));
    ui.painter().image(
        texture.id(),
        Rect::from_min_size(at, size),
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    label::draw(
        ui.painter(),
        pos2(place.left() + size.x + gap, place.center().y),
        Align2::LEFT_CENTER,
        score,
        font,
        on_picture::PRIMARY,
    );
}

/// One line of words, no wrapping.
pub(super) fn words(ui: &mut egui::Ui, words: &str, font: &FontId, ink: Color32) {
    let size = label::measure(ui, words, font.clone());
    let (place, _) = ui.allocate_exact_size(
        Vec2::new(size.x, text::line_height(font.size)),
        Sense::hover(),
    );
    label::draw(
        ui.painter(),
        place.left_center(),
        Align2::LEFT_CENTER,
        words,
        font.clone(),
        ink,
    );
}

/// Running text, wrapped to the column, all of it.
pub(super) fn paragraph(ui: &mut egui::Ui, words: &str, font: FontId, ink: Color32) {
    hero::paragraph(ui, words, font, ink, usize::MAX);
}

// ---- playing -------------------------------------------------------------

/// Play or Resume — with Start over and the time left when it has been
/// started — and the tracks. Returns whether it is to play. They sit on the
/// card's picture, so they are drawn as dark mode in either.
pub(super) fn play_row(ui: &mut egui::Ui, shown: &Shown<'_>) -> bool {
    color::drawn_as(color::Appearance::Dark, || play_row_on_picture(ui, shown))
}

fn play_row_on_picture(ui: &mut egui::Ui, shown: &Shown<'_>) -> bool {
    let card = shown.card;
    let is_series = shown.about.is_some_and(|about| about.series);
    // A series plays its next episode: "Play S1 E1", "Resume S2 E5".
    let next = shown.series.and_then(crate::series::Series::next_episode);
    let (resume, minutes) = match next {
        Some(episode) => (episode.resume, episode.minutes),
        None => (
            shown.about.and_then(|about| about.resume),
            card.runtime_minutes,
        ),
    };
    let started = resume.is_some() || (!is_series && card.progress > 0.0);
    // What Play starts: the next episode, with its own resume point (the
    // app knows a film's, not an episode's).
    let go = |ui: &egui::Ui, from: Option<f64>| {
        if let Some(episode) = next {
            let title = format!("{} {}", card.title, episode.code());
            about::play_instead(ui.ctx(), &card.item_id, (episode.id.clone(), title));
            if let Some(at) = from {
                about::play_from(ui.ctx(), &episode.id, at);
            }
        } else if let Some(at) = from {
            about::play_from(ui.ctx(), &card.item_id, at);
        }
    };
    let mut play = false;
    // Wraps rather than running out of the card: the tracks go under Play
    // when they do not fit beside it.
    let row = ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(space::S, space::S);
        // A wrapped row is as tall as this, and its things centred on it:
        // the controls' own height, so they all sit on one line.
        ui.spacing_mut().interact_size.y = Size::Large.height();
        let verb = if started { "Resume" } else { "Play" };
        let name = match next {
            Some(episode) if !episode.code().is_empty() => format!("{verb} {}", episode.code()),
            _ => verb.to_owned(),
        };
        // A series' Play waits for its episodes.
        let ready = !is_series || next.is_some();
        if ui
            .add_enabled(ready, Button::prominent(&name).icon(lucide::PLAY))
            .clicked()
        {
            go(ui, resume);
            play = true;
        }
        if started {
            let again = ui.add(IconButton::glass(lucide::ROTATE_CCW, START_OVER).size(Size::Large));
            crate::ui::components::Tooltip::new(START_OVER).show(ui, &again);
            if again.clicked() {
                go(ui, Some(0.0));
                play = true;
            }
        }
        // Watched or not: a series' own flag when the card shows a series.
        // (A card made from one episode doesn't know its series' state, so
        // it starts from "not watched".)
        let series_of = card.series_id.as_deref();
        crate::watched::button(
            ui,
            series_of.unwrap_or(&card.item_id),
            series_of.is_none() && card.played,
        );
        if started && let (Some(at), Some(minutes)) = (resume, minutes) {
            let left = (f64::from(minutes) * 60.0 - at).max(60.0);
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "minutes"
            )]
            let left = crate::media::format_runtime((left / 60.0).round() as u32);
            words(
                ui,
                &format!("{left} left"),
                &text::body(),
                on_picture::SECONDARY,
            );
        }
        if let Some(streams) = shown.streams {
            // A series': those of the episode Play starts — and what is
            // chosen there goes for the series' other episodes too.
            let series = (shown.tracks_of != card.item_id).then_some(card.item_id.as_str());
            drop_downs(ui, streams, shown.tracks_of, series);
        }
    });
    // How often it was watched, and when last.
    if crate::watched::history_stands(ui.ctx(), &shown.card.item_id)
        && let Some(history) = shown
            .about
            .and_then(|about| about.history(&crate::tasks::today_utc()))
    {
        ui.add_space(space::S);
        words(ui, &history, &text::caption(), on_picture::SECONDARY);
    }
    // Where the welcome tour points (features/0023).
    crate::welcome::spot(ui.ctx(), crate::welcome::Spot::FilmPlay, row.response.rect);
    play
}

/// The tracks as two drop-downs, each after its icon.
fn drop_downs(ui: &mut egui::Ui, streams: &Streams, item_id: &str, series: Option<&str>) {
    let before = streams.chosen(ui.ctx(), item_id);
    let mut choice = before;
    // Short on the button, in full in the list: two "English" tracks are
    // told apart there.
    let audio_full: Vec<&str> = streams.audio.iter().map(|t| t.label.as_str()).collect();
    let audio_short: Vec<&str> = streams.audio.iter().map(|t| t.short.as_str()).collect();
    let subs_full = subtitle_names(streams, true);
    let subs_short = subtitle_names(streams, false);
    let subs_icon = if choice.subtitle == 0 {
        lucide::CAPTIONS_OFF
    } else {
        lucide::CAPTIONS
    };
    let pairs = [
        (
            !streams.audio.is_empty(),
            lucide::MUSIC_2,
            &audio_full,
            &audio_short,
            AUDIO,
        ),
        (
            !streams.subtitles.is_empty(),
            subs_icon,
            &subs_full,
            &subs_short,
            SUBTITLES,
        ),
    ];
    // Each a chip — its icon inside, smaller than Play so it reads as a
    // setting, not an action — on the line if it fits there, otherwise on
    // the next: a wrapped row moves single widgets only, so the chips are
    // measured first and the line ended by hand. Both go down together
    // when they do not fit side by side, rather than part.
    let chip_width = |ui: &egui::Ui, icon: char, full: &[&str], short: &[&str]| {
        let mut probe = 0;
        Select::new(&mut probe, full, "")
            .short(short)
            .icon(icon)
            .size(TRACK_SIZE)
            .width(ui)
    };
    let together: f32 = pairs
        .iter()
        .filter(|pair| pair.0)
        .map(|pair| chip_width(ui, pair.1, pair.2, pair.3) + space::S)
        .sum::<f32>()
        + space::L;
    if ui.available_size_before_wrap().x < together {
        ui.end_row();
    }
    for (has, icon, full, short, label_) in pairs {
        if !has {
            continue;
        }
        let chosen = if label_ == AUDIO {
            &mut choice.audio
        } else {
            &mut choice.subtitle
        };
        let select = Select::new(chosen, full, label_)
            .short(short)
            .icon(icon)
            .size(TRACK_SIZE);
        let width = chip_width(ui, icon, full, short);
        if ui.available_size_before_wrap().x < width + space::L {
            ui.end_row();
        }
        // The same gap as between every other control on the line.
        // Centred on the line's height, which Play sets.
        ui.add(select);
    }
    keep(ui, item_id, before, choice);
    if choice != before
        && let Some(series) = series
    {
        tracks::choose_for_series(ui.ctx(), series, streams, choice);
    }
}

/// "Off", then each subtitle track — in full or short.
fn subtitle_names(streams: &Streams, full: bool) -> Vec<&str> {
    std::iter::once(tracks::OFF)
        .chain(streams.subtitles.iter().map(|t| {
            if full {
                t.label.as_str()
            } else {
                t.short.as_str()
            }
        }))
        .collect()
}

/// Remembers a changed choice.
fn keep(ui: &egui::Ui, item_id: &str, before: Choice, choice: Choice) {
    if choice != before {
        tracks::choose(ui.ctx(), item_id, choice);
    }
}

/// The audio and subtitle chips: a step down from Play's size.
const TRACK_SIZE: Size = Size::Large;

// ---- sections ------------------------------------------------------------

/// A section's heading, with the section gap above it when `after` (it
/// follows another).
pub(super) fn heading(ui: &mut egui::Ui, words_: &str, after: bool) {
    if after {
        ui.add_space(tokens::CARD_SECTION);
    }
    words(ui, words_, &text::heading(), on_picture::PRIMARY);
    ui.add_space(tokens::CARD_HEADING);
}

/// The tagline and the whole synopsis.
pub(super) fn synopsis(ui: &mut egui::Ui, shown: &Shown<'_>) {
    if let Some(tagline) = shown.about.and_then(|about| about.tagline.as_deref()) {
        paragraph(ui, tagline, text::headline(), on_picture::PRIMARY);
        ui.add_space(space::S);
    }
    if !shown.card.overview.is_empty() {
        paragraph(
            ui,
            &shown.card.overview,
            text::body(),
            on_picture::SECONDARY,
        );
    }
}

/// Whether there is a synopsis to show.
pub(super) fn has_synopsis(shown: &Shown<'_>) -> bool {
    !shown.card.overview.is_empty() || shown.about.and_then(|a| a.tagline.as_ref()).is_some()
}

/// The details, a label and its value per line: who made it, the studio,
/// the genres, a series' status.
pub(super) fn details(ui: &mut egui::Ui, shown: &Shown<'_>) {
    for (label_, value) in detail_lines(shown) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = space::M;
            let (place, _) = ui.allocate_exact_size(
                Vec2::new(tokens::DETAIL_LABEL, text::line_height(text::body().size)),
                Sense::hover(),
            );
            label::draw(
                ui.painter(),
                place.left_center(),
                Align2::LEFT_CENTER,
                label_,
                text::body(),
                on_picture::SECONDARY,
            );
            paragraph(ui, &value, text::body(), on_picture::PRIMARY);
        });
        ui.add_space(space::XS);
    }
}

pub(super) fn has_details(shown: &Shown<'_>) -> bool {
    !detail_lines(shown).is_empty()
}

fn detail_lines(shown: &Shown<'_>) -> Vec<(&'static str, String)> {
    let mut lines: Vec<(&'static str, String)> = Vec::new();
    if let Some(about) = shown.about {
        lines.extend(about.crew.iter().cloned());
        lines.extend(about.studio.clone().map(|s| ("Studio", s)));
    }
    if !shown.card.genres.is_empty() {
        lines.push(("Genres", shown.card.genres.join(", ")));
    }
    if let Some(status) = shown.about.and_then(|a| a.status.clone()) {
        lines.push(("Status", status));
    }
    lines
}

/// The cast as a row of faces that scrolls sideways.
pub(super) fn cast_row(ui: &mut egui::Ui, shown: &Shown<'_>) {
    let Some(about) = shown.about.filter(|a| !a.cast.is_empty()) else {
        return;
    };
    egui::ScrollArea::horizontal()
        .id_salt(("card-cast", &shown.card.item_id, shown.session))
        .auto_shrink([false, true])
        // A bar under the row whenever there is more of it sideways.
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = tokens::CARD_ITEM;
                for person in &about.cast {
                    face(ui, person, shown);
                }
            });
            ui.add_space(tokens::ROW_BAR_ROOM);
        });
}

/// A face in a circle, the name and the part under it.
fn face(ui: &mut egui::Ui, person: &Person, shown: &Shown<'_>) {
    let name_font = text::callout_medium();
    let role_font = text::caption();
    let tall = tokens::FACE
        + space::S
        + text::line_height(name_font.size)
        + text::line_height(role_font.size);
    let (place, response) =
        ui.allocate_exact_size(Vec2::new(tokens::FACE_ROOM, tall), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &person.name));
    let circle = Rect::from_center_size(
        pos2(place.center().x, place.top() + tokens::FACE * 0.5),
        Vec2::splat(tokens::FACE),
    );
    // Under the pointer, as a poster card: the picture lightens, and a
    // name too long for its room scrolls round instead of being cut.
    let hover = crate::ui::motion::animate(
        ui.ctx(),
        response.id.with("hover"),
        if response.hovered() { 1.0 } else { 0.0 },
        crate::ui::motion::Preset::Hover,
    );
    let painter = ui.painter();
    if let Some(picture) = shown.images.texture(&person.image()) {
        smooth_picture(
            painter,
            circle,
            tokens::FACE * 0.5,
            picture.id(),
            picture.aspect_ratio(),
            Color32::WHITE,
        );
    } else {
        painter.circle_filled(circle.center(), tokens::FACE * 0.5, on_picture::TRACK);
        let initial: String = person.name.chars().take(1).collect();
        label::draw(
            painter,
            circle.center(),
            Align2::CENTER_CENTER,
            &initial,
            text::heading(),
            on_picture::SECONDARY,
        );
    }
    let lift = crate::ui::tokens::poster::HOVER * hover;
    if lift > 0.5 {
        painter.circle_filled(
            circle.center(),
            tokens::FACE * 0.5,
            Color32::from_white_alpha(crate::ui::material::to_u8(lift)),
        );
    }
    // The name: centred when it fits; otherwise the whole room, cut short
    // or (under the pointer) scrolling round.
    let line = text::line_height(name_font.size);
    let top = circle.bottom() + space::S;
    let width = label::measure(ui, &person.name, name_font.clone())
        .x
        .min(tokens::FACE_ROOM);
    let name_line = Rect::from_min_size(
        pos2(place.center().x - width * 0.5, top),
        Vec2::new(width, line),
    );
    crate::ui::components::poster_card::title_line(
        ui,
        response.id,
        response.hovered(),
        &person.name,
        name_line,
        on_picture::PRIMARY,
    );
    let role_line = text::line_height(role_font.size);
    label::draw(
        &ui.painter().with_clip_rect(place),
        pos2(place.center().x, top + line + role_line * 0.5),
        Align2::CENTER_CENTER,
        &fit(ui, &person.role, &role_font, tokens::FACE_ROOM),
        role_font,
        on_picture::SECONDARY,
    );
}

/// The scenes as a row of stills that scrolls sideways. Returns whether
/// one was pressed (and is to play from).
pub(super) fn scenes_row(ui: &mut egui::Ui, shown: &Shown<'_>) -> bool {
    let Some(about) = shown.about.filter(|a| !a.scenes.is_empty()) else {
        return false;
    };
    let mut played = false;
    egui::ScrollArea::horizontal()
        .id_salt(("card-scenes", &shown.card.item_id, shown.session))
        .auto_shrink([false, true])
        // A bar under the row whenever there is more of it sideways.
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = tokens::CARD_ITEM;
                for scene in &about.scenes {
                    played |= scene_card(ui, scene, tokens::SCENE, shown);
                }
            });
            ui.add_space(tokens::ROW_BAR_ROOM);
        });
    played
}

/// A scene: its still (or a plain tile), its time and name under it.
/// Pressing it plays from there.
fn scene_card(ui: &mut egui::Ui, scene: &Scene, width: f32, shown: &Shown<'_>) -> bool {
    let item_id = &shown.card.item_id;
    let font = text::callout_medium();
    let small = text::caption();
    let still_h = width * 9.0 / 16.0;
    let tall = still_h + space::S + text::line_height(font.size) + text::line_height(small.size);
    let (place, response) = ui.allocate_exact_size(Vec2::new(width, tall), Sense::click());
    let name = if scene.name.is_empty() {
        format!("Scene {}", scene.index + 1)
    } else {
        scene.name.clone()
    };
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("Play from {name}")));
    let still = Rect::from_min_size(place.min, Vec2::new(width, still_h));
    let painter = ui.painter();
    let radius = crate::ui::tokens::poster::RADIUS;
    match shown.images.texture(&scene.image(item_id)) {
        Some(picture) => smooth_picture(
            painter,
            still,
            radius,
            picture.id(),
            picture.aspect_ratio(),
            Color32::WHITE,
        ),
        None => shapes::fill_continuous_rect(painter, still, radius, on_picture::TRACK),
    }
    let clip = painter.with_clip_rect(place);
    let mut y = still.bottom() + space::S;
    for (words, font, ink) in [
        (name, font, on_picture::PRIMARY),
        (scene.at(), small, on_picture::SECONDARY),
    ] {
        let line = text::line_height(font.size);
        label::draw(
            &clip,
            pos2(place.left(), y + line * 0.5),
            Align2::LEFT_CENTER,
            &fit(ui, &words, &font, width),
            font,
            ink,
        );
        y += line;
    }
    hover_play(ui, response.id, still, response.hovered());
    let pressed = response.clicked();
    let _ = response.on_hover_cursor(CursorIcon::PointingHand);
    if pressed {
        about::play_from(ui.ctx(), item_id, scene.start);
    }
    pressed
}

/// Under the pointer, a still says it plays: a light veil the shape of the
/// still (its own corners), and the glass play badge the Continue watching
/// cards use, faded in and out. Nothing moves.
fn hover_play(ui: &mut egui::Ui, id: egui::Id, still: Rect, hovered: bool) {
    let seen = crate::ui::motion::animate(
        ui.ctx(),
        id.with("hover-play"),
        if hovered { 1.0 } else { 0.0 },
        crate::ui::motion::Preset::Fade,
    );
    if seen < 0.01 {
        return;
    }
    ui.painter().add(egui::epaint::RectShape::filled(
        still,
        corner(crate::ui::tokens::poster::RADIUS),
        Color32::from_white_alpha(crate::ui::material::to_u8(24.0 * seen)),
    ));
    crate::home::shelf::play_badge(ui, id.with("badge"), still.center(), seen);
}

/// A corner `radius` points round, as egui's rounded shapes take it.
fn corner(radius: f32) -> egui::CornerRadius {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a corner of a few dozen points"
    )]
    let r = radius.round().clamp(0.0, 255.0) as u8;
    egui::CornerRadius::same(r)
}

/// `words` cut to fit `width`, ending in "…" if it had to be.
fn fit(ui: &egui::Ui, words: &str, font: &FontId, width: f32) -> String {
    if label::measure(ui, words, font.clone()).x <= width {
        return words.to_owned();
    }
    let mut cut: String = words.to_owned();
    while !cut.is_empty() {
        cut.pop();
        let tried = format!("{}…", cut.trim_end());
        if label::measure(ui, &tried, font.clone()).x <= width {
            return tried;
        }
    }
    String::new()
}

/// A picture covering `rect` with round corners `radius`, its edge
/// smoothed: drawn by egui's own rounded rectangle, which feathers its
/// outline (the continuous shapes in `widgets::shapes` don't, and a small
/// circle's edge showed every pixel step).
fn smooth_picture(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    texture: egui::TextureId,
    aspect: f32,
    tint: Color32,
) {
    let wanted = rect.width() / rect.height().max(1.0);
    // The middle part of the picture with the rect's proportions.
    let uv = if aspect > wanted {
        let part = wanted / aspect;
        Rect::from_min_max(pos2(0.5 - part * 0.5, 0.0), pos2(0.5 + part * 0.5, 1.0))
    } else {
        let part = aspect / wanted.max(f32::EPSILON);
        Rect::from_min_max(pos2(0.0, 0.5 - part * 0.5), pos2(1.0, 0.5 + part * 0.5))
    };
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a corner of a few dozen points"
    )]
    let corner = egui::CornerRadius::same(radius.round().clamp(0.0, 255.0) as u8);
    painter.add(egui::epaint::RectShape::filled(rect, corner, tint).with_texture(texture, uv));
}

/// The names of the season picker — for a screen reader and the tests.
pub(crate) const SEASON: &str = "Season";

/// A series' episodes: a heading with the season picker beside it, then a
/// row per episode of that season — its still (with how far it has been
/// watched), its number and name, its length, its whole synopsis. Pressing
/// a row plays it. Returns whether one was pressed.
pub(super) fn episodes(ui: &mut egui::Ui, shown: &Shown<'_>) -> bool {
    let Some(series) = shown.series.filter(|s| !s.episodes.is_empty()) else {
        return false;
    };
    let ctx = ui.ctx().clone();
    let card = shown.card;
    let key = egui::Id::unique(("card-season", &card.item_id, shown.session));
    // Opened from an episode or a season (Latest, Continue watching): that
    // season; otherwise the one with the next episode.
    let focused = shown.focus.and_then(|id| {
        series.seasons.iter().position(|s| s.id == id).or_else(|| {
            let episode = series.episodes.iter().find(|e| e.id == id)?;
            series
                .seasons
                .iter()
                .position(|s| s.id == episode.season_id)
        })
    });
    let mut season = ctx
        .data(|d| d.get_temp::<usize>(key))
        .or(focused)
        .unwrap_or_else(|| series.next_season())
        .min(series.seasons.len().saturating_sub(1));

    ui.add_space(tokens::CARD_SECTION);
    // The row as tall as the drop-down, the heading centred on it (a plain
    // horizontal row is as tall as its first item, and would leave the
    // heading at the top).
    let row = Vec2::new(ui.available_width(), Size::default().height());
    ui.allocate_ui_with_layout(
        row,
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = space::M;
            words(ui, "Episodes", &text::heading(), on_picture::PRIMARY);
            if series.seasons.len() > 1 {
                let names: Vec<&str> = series.seasons.iter().map(|s| s.name.as_str()).collect();
                ui.add(Select::new(&mut season, &names, SEASON));
            }
        },
    );
    ctx.data_mut(|d| d.insert_temp(key, season));
    // The first row's highlight clear of the season picker too.
    ui.add_space(tokens::CARD_HEADING + tokens::EPISODE_LIT.y);

    let shown_now: Vec<&crate::series::Episode> = series.in_season(season).collect();
    crate::images::ImageStore::want(&ctx, shown_now.iter().filter_map(|e| e.image()));
    let mut played = false;
    for episode in shown_now {
        played |= episode_row(ui, shown, episode);
        ui.add_space(tokens::EPISODE_GAP);
    }
    played
}

/// An episode's still at `place`, with a check in the corner once watched
/// or, once started, how far along its foot.
fn episode_still(
    painter: &egui::Painter,
    place: Rect,
    images: &crate::images::ImageStore,
    episode: &crate::series::Episode,
    empty: Color32,
) {
    let radius = crate::ui::tokens::poster::RADIUS;
    match images.texture(&episode.image_key()) {
        Some(picture) => smooth_picture(
            painter,
            place,
            radius,
            picture.id(),
            picture.aspect_ratio(),
            Color32::WHITE,
        ),
        None => shapes::fill_continuous_rect(painter, place, radius, empty),
    }
    if crate::watched::is(painter.ctx(), &episode.id, episode.played) {
        // Watched: the shared check in the corner.
        crate::ui::watched_check::paint_in_corner(painter, place, 1.0);
    } else if episode.progress > 0.0 {
        // Started: how far, along its foot.
        let bar = Rect::from_min_size(
            pos2(place.left() + space::S, place.bottom() - space::S - 3.0),
            Vec2::new(place.width() - 2.0 * space::S, 3.0),
        );
        painter.rect_filled(bar, 1.5, Color32::from_white_alpha(70));
        let done = Rect::from_min_size(
            bar.min,
            Vec2::new(bar.width() * episode.progress.clamp(0.0, 1.0), bar.height()),
        );
        // Over the still, a picture: white in either mode.
        painter.rect_filled(done, 1.5, on_picture::PRIMARY);
    }
}

/// An episode's words beside its still: the name, how long (or when it
/// airs, and how much is left), and its synopsis.
fn episode_words(
    ui: &mut egui::Ui,
    episode: &crate::series::Episode,
    current: bool,
    overview_rows: Option<usize>,
    (primary, secondary): (Color32, Color32),
) {
    ui.spacing_mut().item_spacing.y = space::XS;
    let name = match episode.number {
        Some(n) => format!("{n}. {}", episode.name),
        None => episode.name.clone(),
    };
    paragraph(ui, &name, text::headline(), primary);
    let mut facts = Vec::new();
    if current {
        facts.push(NOW_PLAYING.to_owned());
    }
    if episode.upcoming {
        // Not out yet: when it is, instead of how long.
        let today = crate::tasks::today_utc();
        facts.extend(
            episode
                .airs
                .as_deref()
                .map(|airs| format!("Airs {}", crate::series::when(airs, &today))),
        );
    } else {
        facts.extend(episode.minutes.map(crate::media::format_runtime));
    }
    if let (Some(at), Some(minutes)) = (episode.resume, episode.minutes) {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "minutes"
        )]
        let left = ((f64::from(minutes) * 60.0 - at).max(60.0) / 60.0).round() as u32;
        facts.push(format!("{} left", crate::media::format_runtime(left)));
    }
    if !facts.is_empty() {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = tokens::CARD_META;
            for fact in &facts {
                words(ui, fact, &text::caption(), secondary);
            }
        });
    }
    if episode.overview.is_empty() {
        return;
    }
    if let Some(rows) = overview_rows {
        // Cut to a few lines, ending in "…".
        let mut job = egui::text::LayoutJob::single_section(
            episode.overview.clone(),
            egui::TextFormat::simple(text::body(), secondary),
        );
        job.wrap = egui::text::TextWrapping {
            max_width: ui.available_width(),
            max_rows: rows,
            break_anywhere: false,
            overflow_character: Some('…'),
        };
        ui.label(job);
    } else {
        paragraph(ui, &episode.overview, text::body(), secondary);
    }
}

/// One episode's row on the card. Returns whether it was pressed (and is to
/// play).
fn episode_row(ui: &mut egui::Ui, shown: &Shown<'_>, episode: &crate::series::Episode) -> bool {
    let card = shown.card;
    let pressed = episode_entry(ui, shown.images, episode, false, false);
    if pressed {
        let title = format!("{} {}", card.title, episode.code());
        about::play_instead(ui.ctx(), &card.item_id, (episode.id.clone(), title));
        about::play_from(ui.ctx(), &episode.id, episode.resume.unwrap_or(0.0));
    }
    pressed
}

/// What the episode playing says, in its row's facts.
pub(crate) const NOW_PLAYING: &str = "Now playing";

/// An episode's row — its still (with how far it has been watched), its
/// number and name, its length, its synopsis — as the detail card and the
/// player's episode list both show it, the full width of `ui`. `compact`
/// (the player's): a smaller still, the synopsis cut to two lines, and the
/// quieter words in white let through rather than grey (they sit on glass
/// over the film). The
/// one `current`ly playing is lit and says so, and is not pressed. Returns
/// whether it was pressed.
pub(crate) fn episode_entry(
    ui: &mut egui::Ui,
    images: &crate::images::ImageStore,
    episode: &crate::series::Episode,
    current: bool,
    compact: bool,
) -> bool {
    let width = ui.available_width();
    let still_w = if compact {
        tokens::EPISODE_STILL_COMPACT
    } else {
        tokens::EPISODE_STILL
    };
    let still = Vec2::new(still_w, still_w * 9.0 / 16.0);
    let overview_rows = compact.then_some(tokens::EPISODE_LINES_COMPACT);
    // On the player's glass, over the film, an empty picture is a faint
    // lift rather than the page's track.
    // The card is dark in both modes, so its rows keep white words; the
    // player's glass turns light in light mode, and its words follow.
    let ink = if compact {
        (color::primary(), color::secondary())
    } else {
        (on_picture::PRIMARY, on_picture::SECONDARY)
    };
    let empty = if compact {
        color::on_glass_track()
    } else {
        on_picture::TRACK
    };
    let highlight = |alpha: u8| {
        if compact {
            color::wash(alpha)
        } else {
            Color32::from_white_alpha(alpha)
        }
    };
    let behind = ui.painter().add(egui::Shape::Noop);
    let mut still_at = Rect::NOTHING;
    let top = ui.cursor().min;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(space::L, space::XS);
        if episode.upcoming {
            // Not out yet: dimmed.
            ui.multiply_opacity(tokens::UPCOMING);
        }
        let (place, _) = ui.allocate_exact_size(still, Sense::hover());
        still_at = place;
        episode_still(ui.painter(), place, images, episode, empty);
        ui.vertical(|ui| {
            ui.set_width((width - still.x - space::L).max(0.0));
            episode_words(ui, episode, current, overview_rows, ink);
        });
    });
    let bottom = ui.min_rect().bottom().max(top.y + still.y);
    let row = Rect::from_min_max(top, pos2(top.x + width, bottom));
    let lit = |ui: &egui::Ui, alpha: u8| {
        ui.painter().set(
            behind,
            egui::epaint::RectShape::filled(
                row.expand2(tokens::EPISODE_LIT),
                egui::CornerRadius::same(12),
                highlight(alpha),
            ),
        );
    };
    if current {
        // Playing: lit, and nothing to press.
        lit(ui, 22);
        let response = ui.interact(
            row,
            egui::Id::unique(("card-episode", &episode.id)),
            Sense::hover(),
        );
        let label_ = format!("{} {}, {NOW_PLAYING}", episode.code(), episode.name);
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &label_));
        return false;
    }
    // Not aired yet: shown, but nothing to play.
    if episode.upcoming {
        let response = ui.interact(
            row,
            egui::Id::unique(("card-episode", &episode.id)),
            Sense::hover(),
        );
        let label_ = format!("{} {}, not aired yet", episode.code(), episode.name);
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &label_));
        return false;
    }
    let response = ui.interact(
        row,
        egui::Id::unique(("card-episode", &episode.id)),
        Sense::click(),
    );
    hover_play(ui, response.id, still_at, response.hovered());
    let label_ = format!("Play {} {}", episode.code(), episode.name);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &label_));
    if response.hovered() {
        lit(ui, 14);
    }
    let pressed = response.clicked();
    let _ = response.on_hover_cursor(CursorIcon::PointingHand);
    pressed
}
