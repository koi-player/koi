//! The examples at the top of What's new's steps: small mock-ups of what
//! changed, built from the design system's own components so they look as
//! the real thing does, and that can be tried — a section chosen, a menu
//! opened, a colour picked. Not the real screens: those need a server and
//! a signed-in session, and a mock-up shows only the part that changed.
//!
//! Each release adds its own examples here and the old ones go
//! (`.claude/skills/whats-new/SKILL.md`).

use eframe::egui::{
    self, Align, Align2, Layout, Rect, Sense, Shape, UiBuilder, Vec2, WidgetInfo, pos2,
};

use crate::ratings::{self, Badge};
use crate::ui::components::{Button, IconButton, KeyCombo, ListRow, avatar_button::face};
use crate::ui::label;
use crate::ui::marks::Mark;
use crate::ui::tokens::{Size, color, radius, text};
use crate::widgets::icon::{self, lucide};

/// Which example a highlight shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Demo {
    /// A film's scores from several sites, each opening its page.
    Ratings,
    /// Posters that stay when you leave and come back, and a film's art
    /// loading while you point at it.
    Pictures,
    /// Windows' media flyout playing and pausing a film.
    MediaControls,
    /// Settings' new sections: profile, servers, shortcuts.
    Settings,
    /// A heads-up before an intro, then the intro skipped.
    Skips,
}

/// What has been tried in the examples, while the card is open.
#[derive(Clone, Debug)]
pub(crate) struct State {
    /// The rating chosen, as an index into [`SITES`].
    rating: Option<usize>,
    /// The poster pointed at last, as an index into [`POSTERS`], and when.
    pointed: Option<(usize, f64)>,
    /// When the pictures example last came back to Home.
    returned: Option<f64>,
    playing: bool,
    /// How far the film in the media flyout is, 0 to 1.
    played: f32,
    /// The Settings section chosen, as an index into [`SECTIONS`].
    section: usize,
    /// When the skip example's countdown began.
    skip_from: Option<f64>,
    /// The heads-up was pressed: the intro plays.
    intro_kept: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            rating: None,
            pointed: None,
            returned: None,
            playing: true,
            played: 0.35,
            section: 0,
            skip_from: None,
            intro_kept: false,
        }
    }
}

/// Room kept between an example and the stage's edge.
const INSET: f32 = 22.0;

/// Draws `demo` in `rect`.
pub(crate) fn show(ui: &mut egui::Ui, rect: Rect, demo: Demo, state: &mut State) {
    match demo {
        Demo::Ratings => ratings_demo(ui, rect, state),
        Demo::Pictures => pictures(ui, rect, state),
        Demo::MediaControls => media_controls(ui, rect, state),
        Demo::Settings => settings(ui, rect, state),
        Demo::Skips => skips(ui, rect, state),
    }
}

/// A child `Ui` over `rect`, laid out by `layout`.
fn within(ui: &mut egui::Ui, rect: Rect, layout: Layout) -> egui::Ui {
    ui.new_child(UiBuilder::new().max_rect(rect).layout(layout))
}

/// `glyph` then `words` on one line, its left edge at `left` and centred on
/// `middle`: icons have their own font, which text never falls back to.
fn icon_line(
    painter: &egui::Painter,
    left: f32,
    middle: f32,
    glyph: char,
    words: &str,
    font: egui::FontId,
    tone: egui::Color32,
) -> Rect {
    let mark = label::draw(
        painter,
        pos2(left, middle),
        Align2::LEFT_CENTER,
        &glyph.to_string(),
        icon::font(font.size),
        tone,
    );
    let words = label::draw(
        painter,
        pos2(mark.right() + 6.0, middle),
        Align2::LEFT_CENTER,
        words,
        font,
        tone,
    );
    mark.union(words)
}

/// The film's scores: its mark, its score, its site's name.
const SITES: [(Mark, &str, &str); 5] = [
    (Mark::Imdb, "8.5", "IMDb"),
    (Mark::Fresh, "92%", "Rotten Tomatoes"),
    (Mark::Popcorn, "95%", "Rotten Tomatoes' audience"),
    (Mark::Metacritic, "79", "Metacritic"),
    (Mark::Letterboxd, "4.4", "Letterboxd"),
];

/// The name of each score in the ratings example.
pub(crate) fn rating_name(site: &str) -> String {
    format!("Example rating: {site}")
}

/// A film's scores from five sites; one chosen says where it leads.
fn ratings_demo(ui: &mut egui::Ui, rect: Rect, state: &mut State) {
    let ctx = ui.ctx().clone();
    let inner = rect.shrink(INSET);
    let painter = ui.painter().with_clip_rect(rect);
    let _ = label::draw(
        &painter,
        inner.left_top(),
        Align2::LEFT_TOP,
        "Dune: Part Two",
        text::headline(),
        color::primary(),
    );
    let _ = label::draw(
        &painter,
        inner.left_top() + Vec2::new(0.0, text::line_height(text::headline().size)),
        Align2::LEFT_TOP,
        "2024 · Science fiction · 2 h 46 min",
        text::caption(),
        color::secondary(),
    );
    let middle = rect.center().y;
    let mut left = inner.left();
    for (n, (mark, score, site)) in SITES.into_iter().enumerate() {
        // The highlight goes under the badge, which is painted first to
        // learn its width.
        let under = painter.add(Shape::Noop);
        let start = left;
        left += ratings::paint_badge(&ctx, &painter, Badge::Mark(mark), left, middle, 20.0) + 6.0;
        let drawn = label::draw(
            &painter,
            pos2(left, middle),
            Align2::LEFT_CENTER,
            score,
            text::callout_medium(),
            color::primary(),
        );
        let spot = Rect::from_min_max(
            pos2(start, middle - 18.0),
            pos2(drawn.right(), middle + 18.0),
        )
        .expand2(Vec2::new(8.0, 0.0));
        left = drawn.right() + 22.0;
        let response = ui.interact(spot, ui.scope_id().with(("rating", n)), Sense::click());
        let chosen = state.rating == Some(n);
        response.widget_info(|| {
            WidgetInfo::selected(egui::Role::Button, true, chosen, rating_name(site))
        });
        if response.clicked() {
            state.rating = Some(n);
        }
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        if chosen || response.hovered() {
            let tint = if chosen {
                color::ACCENT.gamma_multiply(0.25)
            } else {
                color::separator()
            };
            painter.set(under, Shape::rect_filled(spot, radius::FIELD, tint));
        }
    }
    let foot = inner.bottom() - text::line_height(text::callout().size) * 0.5;
    match state.rating.and_then(|n| SITES.get(n)) {
        Some((_, _, site)) => {
            let _ = icon_line(
                &painter,
                inner.left(),
                foot,
                lucide::EXTERNAL_LINK,
                &format!("Koi opens {site}'s page for Dune: Part Two"),
                text::callout(),
                color::ACCENT,
            );
        }
        None => {
            let _ = label::draw(
                &painter,
                pos2(inner.left(), foot),
                Align2::LEFT_CENTER,
                "Click a score to open its site",
                text::callout(),
                color::tertiary(),
            );
        }
    }
}

/// The posters on the example's Home: a title and a colour standing in for
/// its art.
const POSTERS: [(&str, egui::Color32); 3] = [
    ("Dune: Part Two", egui::Color32::from_rgb(196, 118, 64)),
    ("Arrival", egui::Color32::from_rgb(70, 98, 164)),
    ("Severance", egui::Color32::from_rgb(118, 78, 150)),
];

/// The button that leaves the example's Home and comes back.
pub(crate) const COME_BACK: &str = "Leave and come back";

/// How long the art takes to fade in once pointed at, in seconds.
const FADE_IN: f64 = 0.35;

/// The art of the poster `pointed` at (and since when), fading in as it
/// arrives: loaded while the pointer rested on it.
fn art_panel(
    ctx: &egui::Context,
    painter: &egui::Painter,
    art: Rect,
    pointed: Option<(usize, f64)>,
    now: f64,
) {
    painter.rect_filled(art, radius::FIELD, color::page());
    let Some(((title, tone), at)) =
        pointed.and_then(|(n, at)| POSTERS.get(n).map(|poster| (poster, at)))
    else {
        let _ = label::draw(
            painter,
            art.center(),
            Align2::CENTER_CENTER,
            "Point at a poster",
            text::callout(),
            color::tertiary(),
        );
        return;
    };
    #[allow(clippy::cast_possible_truncation, reason = "an opacity")]
    let shown = ((now - at) / FADE_IN).clamp(0.0, 1.0) as f32;
    if shown < 1.0 {
        ctx.request_repaint();
    }
    painter.rect_filled(art, radius::FIELD, tone.gamma_multiply(0.75 * shown));
    let _ = label::draw(
        painter,
        art.left_bottom() + Vec2::new(10.0, -8.0),
        Align2::LEFT_BOTTOM,
        title,
        text::callout_medium(),
        egui::Color32::WHITE.gamma_multiply(shown),
    );
    let _ = label::draw(
        painter,
        art.center_bottom() + Vec2::new(0.0, 6.0),
        Align2::CENTER_TOP,
        "Ready before you open it",
        text::caption(),
        color::secondary(),
    );
}

/// Three posters: point at one and its art is there to the right; leave
/// and come back and they are all still there, at once.
fn pictures(ui: &mut egui::Ui, rect: Rect, state: &mut State) {
    let now = ui.input(|i| i.time);
    let inner = rect.shrink(INSET);
    let painter = ui.painter().with_clip_rect(rect);
    // Back on Home, the posters are there in the next frame: a blink, not
    // a reload.
    #[allow(clippy::cast_possible_truncation, reason = "an opacity")]
    let back = state
        .returned
        .map_or(1.0, |at| ((now - at) / 0.12).clamp(0.0, 1.0) as f32);
    let size = Vec2::new(80.0, 120.0);
    for (n, (title, tone)) in POSTERS.into_iter().enumerate() {
        #[allow(clippy::cast_precision_loss, reason = "three posters")]
        let poster =
            Rect::from_min_size(inner.min + Vec2::new(n as f32 * (size.x + 12.0), 0.0), size);
        let response = ui.interact(poster, ui.scope_id().with(("poster", n)), Sense::hover());
        response.widget_info(|| {
            WidgetInfo::labeled(egui::Role::Image, true, format!("Example poster: {title}"))
        });
        if response.hovered() && state.pointed.is_none_or(|(was, _)| was != n) {
            state.pointed = Some((n, now));
        }
        painter.rect_filled(poster, radius::FIELD, tone.gamma_multiply(back));
        if state.pointed.is_some_and(|(was, _)| was == n) {
            painter.rect_stroke(
                poster,
                radius::FIELD,
                egui::Stroke::new(2.0, color::ACCENT),
                egui::StrokeKind::Outside,
            );
        }
        let _ = label::draw(
            &painter,
            poster.center_bottom() + Vec2::new(0.0, 6.0),
            Align2::CENTER_TOP,
            title,
            text::caption(),
            color::secondary(),
        );
    }
    let art = Rect::from_min_max(
        pos2(inner.left() + 3.0 * (size.x + 12.0) + 6.0, inner.top()),
        pos2(inner.right(), inner.top() + size.y),
    );
    art_panel(ui.ctx(), &painter, art, state.pointed, now);
    let foot = Rect::from_min_max(
        pos2(inner.left(), inner.bottom() - Size::Small.height()),
        inner.max,
    );
    let mut row = within(ui, foot, Layout::left_to_right(Align::Center));
    row.spacing_mut().item_spacing.x = 12.0;
    if row
        .add(
            Button::glass(COME_BACK)
                .icon(lucide::UNDO_2)
                .size(Size::Small),
        )
        .clicked()
    {
        state.returned = Some(now);
    }
    if let Some(at) = state.returned {
        if now - at < 0.2 {
            ui.ctx().request_repaint();
        }
        let left = row.cursor().left();
        let _ = icon_line(
            &painter,
            left,
            foot.center().y,
            lucide::CHECK,
            "Every poster is still here",
            text::callout_medium(),
            color::POSITIVE,
        );
    }
}

/// Windows' media flyout beside the film it plays: play and pause it
/// there, as with a keyboard's media keys.
fn media_controls(ui: &mut egui::Ui, rect: Rect, state: &mut State) {
    let inner = rect.shrink(INSET);
    if state.playing {
        let dt = ui.input(|i| i.stable_dt).min(0.1);
        state.played = (state.played + dt / 60.0) % 1.0;
        ui.ctx().request_repaint();
    }
    let painter = ui.painter().with_clip_rect(rect);
    // The film, playing or paused.
    let film = Rect::from_min_size(inner.min, Vec2::new(inner.width() * 0.42, inner.height()));
    painter.rect_filled(film, radius::FIELD, color::page());
    let glyph = if state.playing {
        lucide::PLAY
    } else {
        lucide::PAUSE
    };
    let _ = label::draw(
        &painter,
        film.center() - Vec2::new(0.0, 10.0),
        Align2::CENTER_CENTER,
        &glyph.to_string(),
        icon::font(34.0),
        color::primary(),
    );
    let _ = label::draw(
        &painter,
        film.center_bottom() - Vec2::new(0.0, 14.0),
        Align2::CENTER_BOTTOM,
        if state.playing { "Playing" } else { "Paused" },
        text::caption(),
        color::secondary(),
    );
    // The flyout.
    let flyout = Rect::from_min_max(pos2(film.right() + 18.0, inner.top()), inner.max);
    painter.rect_filled(flyout, radius::CARD, egui::Color32::from_gray(36));
    let pad = flyout.shrink(16.0);
    let _ = label::draw(
        &painter,
        pad.left_top(),
        Align2::LEFT_TOP,
        "Koi",
        text::caption(),
        color::secondary(),
    );
    let title_at = pad.left_top() + Vec2::new(0.0, 26.0);
    let _ = label::draw(
        &painter,
        title_at,
        Align2::LEFT_TOP,
        "Dune: Part Two",
        text::headline(),
        egui::Color32::WHITE,
    );
    let bar = Rect::from_min_size(
        pos2(pad.left(), title_at.y + 36.0),
        Vec2::new(pad.width(), 4.0),
    );
    painter.rect_filled(bar, 2.0, egui::Color32::from_gray(80));
    painter.rect_filled(
        Rect::from_min_size(bar.min, Vec2::new(bar.width() * state.played, bar.height())),
        2.0,
        egui::Color32::WHITE,
    );
    let row = Rect::from_min_max(pos2(pad.left(), bar.bottom() + 8.0), pad.max);
    let mut buttons = within(ui, row, Layout::left_to_right(Align::Center));
    buttons.spacing_mut().item_spacing.x = 10.0;
    let _ = buttons.add(IconButton::plain(lucide::SKIP_BACK, "Example previous").size(Size::Small));
    let toggle = if state.playing {
        IconButton::glass(lucide::PAUSE, "Example play or pause")
    } else {
        IconButton::glass(lucide::PLAY, "Example play or pause")
    };
    if buttons.add(toggle.size(Size::Small)).clicked() {
        state.playing = !state.playing;
    }
    let _ = buttons.add(IconButton::plain(lucide::SKIP_FORWARD, "Example next").size(Size::Small));
}

/// Settings' new sections, and a glimpse of each.
const SECTIONS: [(&str, char); 3] = [
    ("Profile", lucide::CIRCLE_USER),
    ("Servers", lucide::SERVER),
    ("Shortcuts", lucide::KEYBOARD),
];

/// The sections at the left; the chosen one's glimpse at the right.
fn settings(ui: &mut egui::Ui, rect: Rect, state: &mut State) {
    let inner = rect.shrink(16.0);
    let side = Rect::from_min_size(inner.min, Vec2::new(150.0, inner.height()));
    let mut list = within(ui, side, Layout::top_down(Align::Min));
    list.spacing_mut().item_spacing.y = 4.0;
    for (n, (name, glyph)) in SECTIONS.into_iter().enumerate() {
        let row = ListRow::new(name).icon(glyph).selected(state.section == n);
        if list.add(row).clicked() {
            state.section = n;
        }
    }
    let page = Rect::from_min_max(pos2(side.right() + 16.0, inner.top()), inner.max);
    let mut glimpse = within(ui, page, Layout::top_down(Align::Min));
    glimpse.spacing_mut().item_spacing.y = 4.0;
    match state.section {
        0 => {
            let painter = glimpse.painter().with_clip_rect(rect);
            let disc =
                Rect::from_center_size(pos2(page.center().x, page.top() + 52.0), Vec2::splat(76.0));
            face(&painter, disc, "alex", None, 1.0);
            let _ = label::draw(
                &painter,
                disc.center_bottom() + Vec2::new(0.0, 12.0),
                Align2::CENTER_TOP,
                "alex",
                text::headline(),
                color::primary(),
            );
            let _ = label::draw(
                &painter,
                disc.center_bottom() + Vec2::new(0.0, 40.0),
                Align2::CENTER_TOP,
                "Change your picture, password and devices",
                text::caption(),
                color::secondary(),
            );
        }
        1 => {
            for (server, address) in [
                ("Home server", "jellyfin.example"),
                ("Sam's server", "media.example"),
            ] {
                let _ = ListRow::new(server)
                    .subtitle(address)
                    .icon(lucide::SERVER)
                    .show_with(&mut glimpse, |ui| {
                        let _ = ui.add(Button::plain("Accounts").size(Size::Small));
                    });
            }
        }
        _ => {
            for (action, keys) in [
                ("Play or pause", ["Space"]),
                ("Skip intro", ["S"]),
                ("Full screen", ["F"]),
            ] {
                let name = format!("Example shortcut: {action}");
                let _ = ListRow::new(action).show_with(&mut glimpse, |ui| {
                    let _ = ui.add(KeyCombo::new(&keys, &name));
                });
            }
        }
    }
}

/// How long the skip example's heads-up counts down, and how long the
/// skip shows after, in seconds: it then begins again.
const HEADS_UP: f64 = 5.0;
const AFTER: f64 = 3.0;

/// Where the skip example's intro starts and ends, as parts of the episode.
const INTRO: (f32, f32) = (0.30, 0.48);

/// The episode's timeline along `inner`'s foot, its intro marked and played
/// up to `at`.
fn timeline(painter: &egui::Painter, inner: Rect, at: f32) {
    let bar = Rect::from_min_size(
        pos2(inner.left(), inner.bottom() - 4.0),
        Vec2::new(inner.width(), 4.0),
    );
    let x = |part: f32| bar.left() + bar.width() * part;
    painter.rect_filled(bar, 2.0, color::separator());
    painter.rect_filled(
        Rect::from_x_y_ranges(x(INTRO.0)..=x(INTRO.1), bar.y_range()),
        2.0,
        color::ACCENT.gamma_multiply(0.5),
    );
    painter.rect_filled(
        Rect::from_min_max(bar.min, pos2(x(at), bar.bottom())),
        2.0,
        color::primary(),
    );
    painter.circle_filled(pos2(x(at), bar.center().y), 6.0, color::primary());
}

/// A film nearing its intro: the heads-up counts down, then the intro is
/// skipped; pressed, the intro plays.
fn skips(ui: &mut egui::Ui, rect: Rect, state: &mut State) {
    let now = ui.input(|i| i.time);
    let from = *state.skip_from.get_or_insert(now);
    let elapsed = (now - from) % (HEADS_UP + AFTER);
    if !state.intro_kept {
        ui.ctx().request_repaint();
    }
    let inner = rect.shrink(INSET);
    let painter = ui.painter().with_clip_rect(rect);
    let _ = label::draw(
        &painter,
        inner.left_top(),
        Align2::LEFT_TOP,
        "Severance · S1E2",
        text::caption(),
        color::secondary(),
    );
    #[allow(clippy::cast_possible_truncation, reason = "a fraction")]
    let at = if state.intro_kept {
        INTRO.0 + 0.04
    } else if elapsed < HEADS_UP {
        INTRO.0 - 0.08 * (1.0 - (elapsed / HEADS_UP) as f32)
    } else {
        INTRO.1
    };
    timeline(&painter, inner, at);
    let corner = Rect::from_min_max(
        pos2(inner.left(), inner.bottom() - 24.0 - Size::Large.height()),
        pos2(inner.right(), inner.bottom() - 24.0),
    );
    let mut place = within(ui, corner, Layout::right_to_left(Align::Center));
    if state.intro_kept {
        let _ = label::draw(
            &painter,
            corner.left_center(),
            Align2::LEFT_CENTER,
            "You're watching the intro",
            text::callout(),
            color::secondary(),
        );
        if place
            .add(
                Button::glass("Try again")
                    .icon(lucide::REFRESH_CW)
                    .size(Size::Small),
            )
            .clicked()
        {
            state.intro_kept = false;
            state.skip_from = Some(now);
        }
    } else if elapsed < HEADS_UP {
        let watch = place.add(
            Button::glass("Watch intro")
                .icon(lucide::CHEVRONS_RIGHT)
                .struck()
                .size(Size::Large),
        );
        // What is left of the countdown, draining along the button's foot.
        #[allow(clippy::cast_possible_truncation, reason = "a fraction")]
        let left = (1.0 - elapsed / HEADS_UP) as f32;
        let foot = Rect::from_min_size(
            pos2(watch.rect.left() + 14.0, watch.rect.bottom() - 6.0),
            Vec2::new((watch.rect.width() - 28.0) * left, 2.0),
        );
        place.painter().rect_filled(foot, 1.0, color::ACCENT);
        if watch.clicked() {
            state.intro_kept = true;
        }
    } else {
        let _ = icon_line(
            &painter,
            corner.left(),
            corner.center().y,
            lucide::CHECK,
            "Koi skipped the intro",
            text::callout_medium(),
            color::POSITIVE,
        );
    }
}
