//! Settings → Ratings: which sites' ratings show, one list for Home's
//! featured films, a card or page and the player. It lists every site, as
//! the top bar's libraries are: switch one on to show it, drag it to change
//! the order. Without Koi Enhanced's `ratings`
//! feature only Jellyfin's own two can be switched on, as the sites the user
//! says they are from; the rest stay in the list, dimmed, under a banner
//! saying what the plugin would add.

use eframe::egui::{self, Rect, Sense, Stroke, Vec2};

use super::reorder;
use super::rows::select;
use super::{Section, Seen, Shown, group, scoped, separator};
use crate::config::Prefs;
use crate::enhanced::Status;
use crate::ratings::{self, Choice, RatingSource};
use crate::ui::components::Button;
use crate::ui::tokens::{color, radius, settings as tokens, text};
use crate::widgets::icon::{self, lucide};

/// The groups' headings, which the search finds them by.
pub(crate) const SITES: &str = "Sites";
pub(crate) const COMMUNITY: &str = "Community rating";
pub(crate) const CRITIC: &str = "Critic rating";
/// The banner's button, to the plugin's own page.
const ABOUT_ENHANCED: &str = "About Koi Enhanced";
/// The button making this server's sites every server's.
const EVERYWHERE: &str = "Use on all servers";

pub(super) fn show(ui: &mut egui::Ui, prefs: &mut Prefs, seen: &Seen<'_>, shown: &mut Shown) {
    let status = seen.enhanced.status(ratings::FEATURE);
    let extended = status == Status::On;
    if !extended {
        banner(ui, status, prefs.ratings, shown);
        jellyfin(ui, &mut prefs.ratings, seen);
    }
    // The sites are this server's only once changed here; until then they
    // are the default every server follows, and say nothing of a server.
    let own = prefs.ratings.own;
    let fill = |ui: &mut egui::Ui| sites(ui, &mut prefs.ratings, extended);
    if own {
        scoped::group_for(ui, SITES, seen, fill);
    } else {
        group(ui, Some(SITES), fill);
    }
    // Sites chosen here are this server's; with more than one server, they
    // can become everyone's starting point.
    if prefs.ratings.own && seen.accounts.len() > 1 {
        everywhere(ui, &mut prefs.ratings);
    }
}

/// The button that makes this server's sites the default: every other
/// server then shows them too, those it can give.
fn everywhere(ui: &mut egui::Ui, choice: &mut Choice) {
    ui.add_space(tokens::HEADING_GAP);
    ui.horizontal(|ui| {
        if ui
            .add(Button::glass(EVERYWHERE).size(crate::ui::tokens::Size::Small))
            .clicked()
        {
            choice.everywhere = true;
        }
        ui.add(
            egui::Label::new(
                egui::RichText::new(
                    "These sites are this server's own. Servers without Koi \
                     Enhanced show the ones they can.",
                )
                .font(text::caption())
                .color(color::secondary()),
            )
            .wrap(),
        );
    });
}

/// Every site as a list, in its order, those switched off among the rest:
/// switching one on leaves it in its place. Those this server can't show
/// go at the end, dimmed.
fn sites(ui: &mut egui::Ui, choice: &mut Choice, extended: bool) {
    let fixed = *choice;
    let can = |source: RatingSource| fixed.offered(source, extended);
    let mut order: Vec<RatingSource> = fixed.order().into_iter().filter(|s| can(*s)).collect();
    order.extend(fixed.order().into_iter().filter(|s| !can(*s)));

    let ids: Vec<String> = order
        .iter()
        .map(|s| format!("rating:{}", ratings::name(*s)))
        .collect();
    let draws: Vec<Draw> = order.iter().map(|source| logo(*source)).collect();
    let rows: Vec<reorder::Row<'_>> = order
        .iter()
        .zip(&ids)
        .zip(&draws)
        .map(|((source, id), draw)| {
            reorder::Row {
                id,
                name: ratings::name(*source),
                icon: reorder::Icon::Drawn(LOGO_BOX, draw.as_ref()),
                // A site switched on while the server had the plugin is
                // kept for when it has it again; meanwhile it shows off.
                on: fixed.is_on(*source) && can(*source),
                open: true,
                enabled: can(*source),
            }
        })
        .collect();
    let done = reorder::show(ui, &rows);
    let at = |id: &str| ids.iter().position(|i| i == id).map(|n| order[n]);
    if let Some(moved) = done.order {
        let now: Vec<RatingSource> = moved.iter().filter_map(|id| at(id)).collect();
        choice.set_order(&now);
    }
    if let Some((id, _)) = done.switched
        && let Some(source) = at(&id)
    {
        choice.toggle(source);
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
fn jellyfin(ui: &mut egui::Ui, choice: &mut Choice, seen: &Seen<'_>) {
    let names: Vec<&str> = RatingSource::ALL
        .iter()
        .map(|s| ratings::name(*s))
        .collect();
    let at = |source: RatingSource| RatingSource::ALL.iter().position(|s| *s == source);
    notice(
        ui,
        "Koi can't tell which sites the two ratings Jellyfin shares come from: \
         that's up to your server's admin. Out of the box they're TMDB and \
         Rotten Tomatoes' critics.",
    );
    scoped::group_for(ui, scoped::JELLYFIN_RATINGS, seen, |ui| {
        let mut community = at(choice.community).unwrap_or(0);
        if select(
            ui,
            COMMUNITY,
            "Choose where your score out of 10 comes from",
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
            "Choose where your critics' score comes from",
            lucide::STAR,
            &names,
            &mut critic,
        ) && let Some(source) = RatingSource::ALL.get(critic)
        {
            choice.critic = *source;
        }
    });
}

/// A small aside over a group: an info mark and a line or two, on a faint
/// panel. Quieter than the plugin's banner, which asks for something; this
/// only explains.
fn notice(ui: &mut egui::Ui, words: &str) {
    ui.add_space(tokens::GROUP_GAP);
    egui::Frame::NONE
        .fill(color::primary().gamma_multiply(0.05))
        .corner_radius(radius::PANEL)
        .inner_margin(egui::Margin::symmetric(NOTICE_PAD_X, NOTICE_PAD_Y))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let font = text::caption();
            let mark = font.size;
            // Laid out by hand, so the mark sits on the first line's middle
            // whatever the icon font's own metrics are.
            let job = egui::text::LayoutJob::simple(
                words.to_owned(),
                font,
                color::secondary(),
                (ui.available_width() - mark - NOTICE_MARK_GAP).max(1.0),
            );
            let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
            let first = galley.rows.first().map_or(mark, |row| row.height());
            let (rect, response) = ui.allocate_exact_size(
                Vec2::new(ui.available_width(), galley.size().y.max(first)),
                Sense::hover(),
            );
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
            ui.painter().text(
                egui::pos2(rect.left() + mark * 0.5, rect.top() + first * 0.5),
                egui::Align2::CENTER_CENTER,
                lucide::INFO,
                icon::font(mark),
                color::secondary(),
            );
            ui.painter().galley(
                egui::pos2(rect.left() + mark + NOTICE_MARK_GAP, rect.top()),
                galley,
                color::secondary(),
            );
        });
}

/// The notice's room inside, and between its mark and its words.
const NOTICE_MARK_GAP: f32 = 8.0;
const NOTICE_PAD_X: i8 = 12;
const NOTICE_PAD_Y: i8 = 8;
