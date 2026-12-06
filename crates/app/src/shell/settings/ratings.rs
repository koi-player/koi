//! Settings → Ratings: which sites' ratings show, for each place on its
//! own: Home's featured films, a card or page, the player. Each place is a
//! list of every site, as the top bar's libraries are: switch one on to
//! show it, drag it to change the order. Without Koi Enhanced's `ratings`
//! feature only Jellyfin's own two can be switched on, as the sites the user
//! says they are from; the rest stay in the list, dimmed, under a banner
//! saying what the plugin would add.

use eframe::egui::{self, Rect, Sense, Stroke, Vec2};

use super::reorder;
use super::rows::{select, toggle};
use super::{RATING, Section, Seen, Shown, group, note, separator};
use crate::config::Prefs;
use crate::enhanced::Status;
use crate::ratings::{self, Choice, Place, RatingSource};
use crate::ui::components::Button;
use crate::ui::tokens::{color, radius, settings as tokens, text};
use crate::widgets::icon::{self, lucide};

/// The groups' headings, which the search finds them by.
pub(crate) const HOME: &str = "On Home";
pub(crate) const DETAIL: &str = "On cards and pages";
const PLAYER: &str = "In the player";
pub(crate) const COMMUNITY: &str = "Community rating";
pub(crate) const CRITIC: &str = "Critic rating";
/// The banner's button, to the plugin's own page.
const ABOUT_ENHANCED: &str = "About Koi Enhanced";

pub(super) fn show(ui: &mut egui::Ui, prefs: &mut Prefs, seen: &Seen<'_>, shown: &mut Shown) {
    let status = seen.enhanced.status(ratings::FEATURE);
    let extended = status == Status::On;
    if !extended {
        banner(ui, status, prefs.ratings, shown);
        jellyfin(ui, &mut prefs.ratings);
    }
    for (place, heading) in [(Place::Home, HOME), (Place::Detail, DETAIL)] {
        group(ui, Some(heading), |ui| {
            sites(ui, &mut prefs.ratings, place, extended);
        });
        note(ui, &limit(place));
    }
    group(ui, Some(PLAYER), |ui| {
        let _ = toggle(
            ui,
            RATING,
            "Over the film, with its controls",
            lucide::STAR,
            &mut prefs.show_rating,
        );
        separator(ui);
        crate::ui::state::enabled(ui, prefs.show_rating, |ui| {
            sites(ui, &mut prefs.ratings, Place::Player, extended);
        });
    });
    note(ui, &limit(Place::Player));
}

/// Every site for `place` as a list: those switched on first, in their
/// order, then the rest; those this server can't show at the end, dimmed.
fn sites(ui: &mut egui::Ui, choice: &mut Choice, place: Place, extended: bool) {
    let fixed = *choice;
    let can = |source: RatingSource| fixed.offered(source, extended);
    // A site switched on while the server had the plugin is kept for when
    // it has it again; meanwhile it is off, and takes no room.
    let kept = choice.sources(place);
    let on: Vec<RatingSource> = kept.iter().copied().filter(|s| can(*s)).collect();
    let full = on.len() >= place.most();
    let mut order = on.clone();
    order.extend(
        RatingSource::ALL
            .into_iter()
            .filter(|s| can(*s) && !on.contains(s)),
    );
    order.extend(RatingSource::ALL.into_iter().filter(|s| !can(*s)));

    // Named with the place, as each place lists the same sites.
    let ids: Vec<String> = order
        .iter()
        .map(|s| format!("{}:{}", place_name(place), ratings::name(*s)))
        .collect();
    let draws: Vec<Draw> = order.iter().map(|source| logo(*source)).collect();
    let rows: Vec<reorder::Row<'_>> = order
        .iter()
        .zip(&ids)
        .zip(&draws)
        .map(|((source, id), draw)| {
            let is_on = on.contains(source);
            reorder::Row {
                id,
                name: ratings::name(*source),
                icon: reorder::Icon::Drawn(LOGO_BOX, draw.as_ref()),
                on: is_on,
                // Full: the rest wait until one is switched off.
                open: is_on || !full,
                enabled: can(*source),
            }
        })
        .collect();
    let done = reorder::show(ui, &rows);
    let at = |id: &str| ids.iter().position(|i| i == id).map(|n| order[n]);
    if let Some(moved) = done.order {
        // Only the order of those switched on is kept.
        let mut now: Vec<RatingSource> = moved
            .iter()
            .filter_map(|id| at(id))
            .filter(|s| on.contains(s))
            .collect();
        now.extend(kept.iter().copied().filter(|s| !can(*s)));
        choice.set(place, &now);
    }
    if let Some((id, switched_on)) = done.switched
        && let Some(source) = at(&id)
    {
        // Sites kept from the plugin can fill the list unseen: a new one
        // takes the place of the first of them.
        if switched_on
            && kept.len() >= place.most()
            && let Some(hidden) = kept.iter().find(|s| !can(**s))
        {
            choice.toggle(place, *hidden);
        }
        choice.toggle(place, source);
    }
}

/// A site's logo, drawn into its room at an opacity.
type Draw = Box<dyn Fn(&egui::Painter, Rect, f32)>;

/// The room a site's logo is drawn in: as wide as the widest logo, so the
/// names line up.
const LOGO_BOX: f32 = tokens::RATING_LOGO * ratings::WIDEST;

fn logo(source: RatingSource) -> Draw {
    let badge = ratings::logo(source);
    Box::new(move |painter: &egui::Painter, room: Rect, opacity: f32| {
        let mut painter = painter.clone();
        painter.multiply_opacity(opacity);
        let ctx = painter.ctx().clone();
        let wide = ratings::badge_width(&ctx, badge, tokens::RATING_LOGO);
        let _ = ratings::paint_badge(
            &ctx,
            &painter,
            badge,
            room.center().x - wide * 0.5,
            room.center().y,
            tokens::RATING_LOGO,
        );
    })
}

/// What Koi Enhanced adds, while this server hasn't got it: a banner in the
/// accent over the page, the extra sites' logos, and the way to the
/// plugin's own page.
fn banner(ui: &mut egui::Ui, status: Status, choice: Choice, shown: &mut Shown) {
    ui.add_space(tokens::GROUP_GAP);
    egui::Frame::NONE
        .fill(color::ACCENT.gamma_multiply(0.14))
        .stroke(Stroke::new(1.0, color::ACCENT.gamma_multiply(0.5)))
        .corner_radius(radius::PANEL)
        .inner_margin(egui::Margin::same(BANNER_PAD))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(lucide::SPARKLES.to_string())
                        .font(icon::font(text::headline().size))
                        .color(color::ACCENT),
                );
                ui.label(
                    egui::RichText::new("Koi Enhanced unlocks more ratings")
                        .font(text::headline())
                        .color(color::primary()),
                );
            });
            ui.add(
                egui::Label::new(
                    egui::RichText::new(
                        "Show each site's own score, from IMDb, Rotten Tomatoes' \
                         audience, Metacritic, Letterboxd, Trakt and more, kept up \
                         to date by your server. It's a plugin your server's \
                         admin installs.",
                    )
                    .font(text::callout())
                    .color(color::secondary()),
                )
                .wrap(),
            );
            extra_logos(ui, choice);
            if let Some(why) = status.explained() {
                ui.label(
                    egui::RichText::new(why)
                        .font(text::caption())
                        .color(color::tertiary()),
                );
            }
            if ui
                .add(Button::tinted(ABOUT_ENHANCED).icon(lucide::PLUG))
                .clicked()
            {
                shown.section = Some(Section::Enhanced);
            }
        });
}

/// The room inside the banner.
const BANNER_PAD: i8 = 16;

/// The logos of the sites only the plugin brings, in a row.
fn extra_logos(ui: &mut egui::Ui, choice: Choice) {
    let extra: Vec<RatingSource> = RatingSource::ALL
        .into_iter()
        .filter(|s| !choice.offered(*s, false))
        // Metacritic's users have Metacritic's logo: once is enough.
        .filter(|s| *s != RatingSource::MetacriticUsers)
        .collect();
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), tokens::RATING_LOGO + 4.0),
        Sense::hover(),
    );
    let ctx = ui.ctx().clone();
    let mut left = rect.left();
    for source in extra {
        let badge = ratings::logo(source);
        let wide = ratings::badge_width(&ctx, badge, tokens::RATING_LOGO);
        if left + wide > rect.right() {
            break;
        }
        left += ratings::paint_badge(
            &ctx,
            ui.painter(),
            badge,
            left,
            rect.center().y,
            tokens::RATING_LOGO,
        ) + tokens::RATING_GAP * 1.5;
    }
}

/// Which sites Jellyfin's own two ratings are from: Jellyfin doesn't say,
/// so the user picks, from what their admin set up.
fn jellyfin(ui: &mut egui::Ui, choice: &mut Choice) {
    let names: Vec<&str> = RatingSource::ALL
        .iter()
        .map(|s| ratings::name(*s))
        .collect();
    let at = |source: RatingSource| RatingSource::ALL.iter().position(|s| *s == source);
    group(ui, Some("Your server's ratings"), |ui| {
        let mut community = at(choice.community).unwrap_or(0);
        if select(
            ui,
            COMMUNITY,
            "The rating out of 10",
            lucide::USERS,
            &names,
            &mut community,
        ) && let Some(source) = RatingSource::ALL.get(community)
        {
            choice.community = *source;
        }
        separator(ui);
        let mut critic = at(choice.critic).unwrap_or(0);
        if select(
            ui,
            CRITIC,
            "The critics' score",
            lucide::STAR,
            &names,
            &mut critic,
        ) && let Some(source) = RatingSource::ALL.get(critic)
        {
            choice.critic = *source;
        }
    });
    note(
        ui,
        "Jellyfin gives a community rating and a critic rating, but not which \
         site each is from: your server's admin decides. Out of the box they \
         are TMDB and Rotten Tomatoes' critics.",
    );
}

fn limit(place: Place) -> String {
    const ORDER: &str = "Drag them into the order they show in.";
    if place.most() < RatingSource::ALL.len() {
        format!("Up to {} on. {ORDER}", place.most())
    } else {
        ORDER.to_owned()
    }
}

fn place_name(place: Place) -> &'static str {
    match place {
        Place::Home => HOME,
        Place::Detail => DETAIL,
        Place::Player => PLAYER,
    }
}
