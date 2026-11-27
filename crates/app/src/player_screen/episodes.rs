//! The player's episode list (features/0017): a panel that pops out above
//! the right pill, at most half the window wide and half as high. It has
//! two pages, as a menu does:
//!
//! - a season's episodes, under a back button named for the season — in the
//!   detail card's rows, compact (a smaller still, two lines of synopsis);
//! - the seasons, each with how many episodes it has and how much of it has
//!   been watched; pressing one opens its episodes.
//!
//! It opens on the season playing, scrolled to the episode playing, which is
//! lit. Pressing another episode plays it in place. It closes from its
//! button, on Escape (which first goes back from the seasons), on a click
//! outside it, and once an episode is chosen.

use eframe::egui::{
    self, Align, Align2, Color32, Id, Key, Layout, Rect, ScrollArea, Sense, UiBuilder, Vec2, pos2,
    vec2,
};

use super::{Act, Shown};
use crate::images::ImageStore;
use crate::series::Series;
use crate::ui::components::{Button, ButtonKind};
use crate::ui::label;
use crate::ui::material::{Glass, Liquid};
use crate::ui::motion::{self, Preset};
use crate::ui::state::Interaction;
use crate::ui::tokens::{Size, color, home, space, text};
use crate::widgets::icon::lucide;

/// The button's name, and the seasons page's heading.
pub(crate) const LABEL: &str = "Episodes";
pub(crate) const SEASONS: &str = "Seasons";
/// How wide the panel is at most, and the most of the window it takes each
/// way; its corner and its padding.
const WIDTH: f32 = 520.0;
const OF_WINDOW: f32 = 0.5;
const RADIUS: f32 = 24.0;
const PAD: f32 = 16.0;
/// How far it rises as it comes.
const RISE: f32 = 16.0;
/// How much the film through the panel is darkened (`Liquid::dim`).
const DIM: f32 = 0.7;
/// How far a page slides as it comes or goes, of the panel's width.
const SLIDE: f32 = 0.35;
/// A season's row: its height, and its bar of how much is watched.
const SEASON_ROW: f32 = 60.0;
const SEASON_BAR: Vec2 = Vec2::new(96.0, 4.0);

pub(super) fn open_id() -> Id {
    Id::unique("player-episodes-open")
}

fn season_id() -> Id {
    Id::unique("player-episodes-season")
}

/// Whether the seasons page is showing (rather than a season's episodes).
fn seasons_page_id() -> Id {
    Id::unique("player-episodes-seasons-page")
}

/// Whether the list should scroll to the episode playing (once, as it
/// opens).
fn scroll_id() -> Id {
    Id::unique("player-episodes-scroll")
}

pub(super) fn is_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(open_id()).unwrap_or(false))
}

/// Opens or closes it. Opening starts on the season playing, scrolled to
/// the episode playing.
pub(super) fn set_open(ctx: &egui::Context, open: bool) {
    ctx.data_mut(|d| {
        d.insert_temp(open_id(), open);
        if open {
            d.remove::<usize>(season_id());
            d.insert_temp(seasons_page_id(), false);
            d.insert_temp(scroll_id(), true);
        }
    });
}

/// Draws it in the right-hand part of `room`, its foot on `room`'s, `seen`
/// of the way in.
pub(super) fn show(
    ui: &mut egui::Ui,
    room: Rect,
    shown: &Shown<'_>,
    seen: f32,
    acts: &mut Vec<Act>,
) {
    let Some(series) = shown.series else {
        return;
    };
    let ctx = ui.ctx().clone();
    let open = is_open(&ctx);
    let on_seasons = ctx.data(|d| d.get_temp::<bool>(seasons_page_id()).unwrap_or(false));
    if open && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape)) {
        if on_seasons {
            ctx.data_mut(|d| d.insert_temp(seasons_page_id(), false));
        } else {
            set_open(&ctx, false);
        }
    }

    let window = ctx.content_rect();
    let width = WIDTH.min(window.width() * OF_WINDOW).min(room.width());
    let height = (window.height() * OF_WINDOW).min(room.height());
    let rise = (1.0 - seen) * RISE;
    let place = Rect::from_min_max(
        pos2(room.right() - width, room.bottom() - height + rise),
        pos2(room.right(), room.bottom() + rise),
    );
    // Clicks on it are its own; a click anywhere else closes it.
    let absorb = ui.interact(place, Id::unique("player-episodes-absorb"), Sense::click());
    if open
        && ctx.input(|i| i.pointer.any_click())
        && !absorb.contains_pointer()
        && !over_its_button(&ctx)
    {
        set_open(&ctx, false);
    }
    // Words over a moving picture: a panel's glass, frosted, and the film
    // through it darkened so they read on anything.
    let _ = Liquid::new(Glass::Panel)
        .dim(DIM)
        .radius(RADIUS)
        .opacity(seen * shown.seen)
        .shadow(0.6)
        .paint(
            ui,
            Id::unique("player-episodes-glass"),
            place,
            &Interaction::rest(),
        );

    let playing_season = shown
        .episode
        .and_then(|at| series.episodes.get(at))
        .and_then(|e| series.seasons.iter().position(|s| s.id == e.season_id));
    let season = ctx
        .data(|d| d.get_temp::<usize>(season_id()))
        .or(playing_season)
        .unwrap_or_else(|| series.next_season())
        .min(series.seasons.len().saturating_sub(1));

    // The pages slide as a menu's do: the seasons (the way back) come in
    // from the left as the episodes go out to the right, fading.
    let to_seasons = on_seasons && series.seasons.len() > 1;
    let page = motion::animate(
        &ctx,
        Id::unique("player-episodes-page"),
        if to_seasons { 1.0 } else { 0.0 },
        Preset::Smooth,
    )
    .clamp(0.0, 1.0);
    let clip = place.intersect(ui.clip_rect());
    let content = place.shrink(PAD);
    let slide = content.width() * SLIDE;
    let page_ui = |ui: &mut egui::Ui, salt: &str, shift: f32, shown_by: f32| {
        let mut child = ui.new_child(
            UiBuilder::new()
                .id_salt(salt)
                .max_rect(content.translate(vec2(shift, 0.0)))
                .layout(Layout::top_down(Align::Min)),
        );
        child.set_opacity(seen * shown_by);
        child.set_clip_rect(clip);
        child
    };
    if page < 1.0 {
        let mut episodes = page_ui(ui, "player-episodes", page * slide, 1.0 - page);
        episodes_page(&mut episodes, shown, series, season, acts);
    }
    if page > 0.0 {
        let mut seasons = page_ui(ui, "player-seasons", (page - 1.0) * slide, page);
        seasons_page(&mut seasons, series, season, playing_season);
    }
    let scroll_to_playing = ctx.data(|d| d.get_temp::<bool>(scroll_id()).unwrap_or(false));
    if scroll_to_playing && seen >= 1.0 {
        ctx.data_mut(|d| d.insert_temp(scroll_id(), false));
    }
}

/// A season's episodes under a back button named for it (to the seasons —
/// a heading only, when there is one season), scrolling, the one playing
/// lit. Pressing another plays it.
fn episodes_page(
    ui: &mut egui::Ui,
    shown: &Shown<'_>,
    series: &Series,
    season: usize,
    acts: &mut Vec<Act>,
) {
    let ctx = ui.ctx().clone();
    let name = series
        .seasons
        .get(season)
        .map_or(LABEL, |s| s.name.as_str());
    if series.seasons.len() > 1 {
        // Plain: it sits on the panel's glass.
        let back = ui.add(
            Button::new(name)
                .icon(lucide::CHEVRON_LEFT)
                .kind(ButtonKind::Plain)
                .size(Size::Medium),
        );
        if back.clicked() {
            ctx.data_mut(|d| d.insert_temp(seasons_page_id(), true));
        }
    } else {
        heading(ui, name);
    }
    ui.add_space(space::S);

    let in_season: Vec<(usize, &crate::series::Episode)> = series
        .episodes
        .iter()
        .enumerate()
        .filter(|(_, e)| {
            series
                .seasons
                .get(season)
                .is_some_and(|s| s.id == e.season_id)
        })
        .collect();
    ImageStore::want(&ctx, in_season.iter().filter_map(|(_, e)| e.image()));
    let scroll_to_playing = ctx.data(|d| d.get_temp::<bool>(scroll_id()).unwrap_or(false));
    crate::ui::layout::scroll_bar(ui);
    ScrollArea::vertical()
        .id_salt(("player-episodes-list", season))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // Room for the first row's highlight, which reaches past it.
            ui.add_space(home::EPISODE_LIT.y + space::XS);
            for (n, episode) in in_season {
                let current = shown.episode == Some(n);
                #[allow(clippy::cast_possible_truncation, reason = "a margin of a few points")]
                let margin = egui::Margin::symmetric(home::EPISODE_LIT.x as i8, 0);
                let row = egui::Frame::NONE.inner_margin(margin).show(ui, |ui| {
                    crate::home::zoom::episode_entry(ui, shown.images, episode, current, true)
                });
                if current && scroll_to_playing {
                    ui.scroll_to_rect(row.response.rect, Some(Align::Center));
                }
                if row.inner {
                    acts.push(Act::Episode(n));
                    set_open(&ctx, false);
                }
                ui.add_space(home::EPISODE_GAP);
            }
        });
}

/// Every season: its name, how many episodes, how much is watched (in
/// words and a bar). The one shown is marked; pressing one opens it.
fn seasons_page(ui: &mut egui::Ui, series: &Series, shown_season: usize, playing: Option<usize>) {
    let ctx = ui.ctx().clone();
    heading(ui, SEASONS);
    ui.add_space(space::S);
    crate::ui::layout::scroll_bar(ui);
    ScrollArea::vertical()
        .id_salt("player-seasons-list")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // A lit row clear of the next.
            ui.spacing_mut().item_spacing.y = space::S;
            for (n, season) in series.seasons.iter().enumerate() {
                let (count, watched) = series.watched(n);
                let (row, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), SEASON_ROW), Sense::click());
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, &season.name)
                });
                let marks = (n == shown_season, playing == Some(n));
                season_row(ui, row, &response, season, count, watched, marks);
                if response.clicked() {
                    ctx.data_mut(|d| {
                        d.insert_temp(season_id(), n);
                        d.insert_temp(seasons_page_id(), false);
                        // Its own episodes from the top, unless it is the
                        // one playing.
                        d.insert_temp(scroll_id(), playing == Some(n));
                    });
                }
                if response.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
            }
        });
}

/// One season's row in `row`.
fn season_row(
    ui: &egui::Ui,
    row: Rect,
    response: &egui::Response,
    season: &crate::series::Season,
    count: usize,
    watched: f32,
    (shown, playing): (bool, bool),
) {
    let painter = ui.painter();
    let lit = if shown {
        22
    } else if response.hovered() {
        14
    } else {
        0
    };
    if lit > 0 {
        painter.rect_filled(row, 12.0, Color32::from_white_alpha(lit));
    }
    let left = row.left() + space::M;
    label::draw(
        painter,
        pos2(left, row.center().y - 9.0),
        Align2::LEFT_CENTER,
        &season.name,
        text::subheading(),
        color::TEXT,
    );
    let mut under = match count {
        // Only episodes still to air.
        0 => "Not out yet".to_owned(),
        1 => "1 episode".to_owned(),
        _ => format!("{count} episodes"),
    };
    if playing {
        under.push_str(" · Now playing");
    }
    label::draw(
        painter,
        pos2(left, row.center().y + 11.0),
        Align2::LEFT_CENTER,
        &under,
        text::caption(),
        color::ON_GLASS_SECONDARY,
    );
    // How much is watched: a bar, and the percentage before it.
    if count == 0 {
        return;
    }
    let right = row.right() - space::M;
    let bar = Rect::from_min_size(
        pos2(right - SEASON_BAR.x, row.center().y - SEASON_BAR.y * 0.5),
        SEASON_BAR,
    );
    painter.rect_filled(bar, SEASON_BAR.y * 0.5, color::ON_GLASS_TRACK);
    let done = Rect::from_min_size(
        bar.min,
        vec2(bar.width() * watched.clamp(0.0, 1.0), bar.height()),
    );
    if done.width() > 0.0 {
        painter.rect_filled(done, SEASON_BAR.y * 0.5, color::TEXT);
    }
    let words = if watched >= 1.0 {
        "Watched".to_owned()
    } else {
        format!("{:.0}%", watched * 100.0)
    };
    label::draw(
        painter,
        pos2(bar.left() - space::S, row.center().y),
        Align2::RIGHT_CENTER,
        &words,
        text::caption(),
        color::ON_GLASS_SECONDARY,
    );
}

fn heading(ui: &mut egui::Ui, words: &str) {
    let (rect, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), Size::Medium.height()),
        Sense::hover(),
    );
    label::draw(
        ui.painter(),
        pos2(rect.left() + space::S, rect.center().y),
        Align2::LEFT_CENTER,
        words,
        text::heading(),
        color::TEXT,
    );
}

/// Whether the pointer is over the Episodes button — its own click opens
/// and closes the list.
fn over_its_button(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(button_hovered_id()).unwrap_or(false))
}

pub(super) fn button_hovered_id() -> Id {
    Id::unique("player-episodes-button-hovered")
}
