//! The ratings beside a film or show: which sites' (Settings → Ratings),
//! and what each says. Jellyfin gives a community and a critic rating
//! without saying whose (the user says, in Settings); with Koi Enhanced's
//! `ratings` feature the server adds every site's from `MDBList`.
//!
//! The app keeps what the server answered ([`Ratings`]) and hands it to the
//! screens through egui's memory ([`publish`]), so the hero, the detail
//! card and the player read it where they draw a card, without each being
//! handed it.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use eframe::egui::{self, Color32, Painter, Rect, Vec2, pos2};

use api::koi_enhanced::Rating;
pub(crate) use koi_config::RatingSource;

use crate::media::MediaCard;
use crate::ui::marks::{self, Mark};
use crate::ui::tokens::home as tokens;
use crate::widgets::icon::{self, lucide};

/// The feature's id in the plugin.
pub(crate) const FEATURE: &str = "ratings";

/// Which sites show: as the Settings screen holds it (`Copy`, like the rest
/// of its choices).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Choice {
    /// Every site, each once, in the order they show in.
    order: [RatingSource; RatingSource::ALL.len()],
    /// Whether each site is switched on, by its place in
    /// [`RatingSource::ALL`].
    on: [bool; RatingSource::ALL.len()],
    /// The sites Jellyfin's community and critic ratings are from, as
    /// the user says (Jellyfin doesn't).
    pub(crate) community: RatingSource,
    pub(crate) critic: RatingSource,
}

impl Default for Choice {
    fn default() -> Self {
        Self::from_config(&koi_config::Ratings::default())
    }
}

/// `source`'s place in [`RatingSource::ALL`].
fn index(source: RatingSource) -> usize {
    RatingSource::ALL
        .iter()
        .position(|s| *s == source)
        .unwrap_or_default()
}

impl Choice {
    pub(crate) fn from_config(kept: &koi_config::Ratings) -> Self {
        let mut on = [false; RatingSource::ALL.len()];
        for source in &kept.on {
            on[index(*source)] = true;
        }
        let mut choice = Self {
            order: RatingSource::ALL,
            on,
            community: kept.community,
            critic: kept.critic,
        };
        choice.set_order(&kept.order);
        choice
    }

    pub(crate) fn to_config(self) -> koi_config::Ratings {
        koi_config::Ratings {
            order: self.order.to_vec(),
            on: self.shown(),
            community: self.community,
            critic: self.critic,
        }
    }

    /// Whether `source` can show on this server: any site with Koi
    /// Enhanced, else only the two Jellyfin's own ratings are from.
    pub(crate) fn offered(self, source: RatingSource, extended: bool) -> bool {
        extended || source == self.community || source == self.critic
    }

    /// Every site, in order.
    pub(crate) const fn order(self) -> [RatingSource; RatingSource::ALL.len()] {
        self.order
    }

    pub(crate) fn is_on(self, source: RatingSource) -> bool {
        self.on[index(source)]
    }

    /// Every site switched on, in order.
    pub(crate) fn shown(self) -> Vec<RatingSource> {
        self.order.into_iter().filter(|s| self.is_on(*s)).collect()
    }

    /// Switches `source` on or off, where it is in the order.
    pub(crate) fn toggle(&mut self, source: RatingSource) {
        let at = index(source);
        self.on[at] = !self.on[at];
    }

    /// The sites in this order, each once; those `list` leaves out follow,
    /// in the order they had.
    pub(crate) fn set_order(&mut self, list: &[RatingSource]) {
        let mut order = Vec::with_capacity(RatingSource::ALL.len());
        for source in list.iter().chain(&self.order) {
            if !order.contains(source) {
                order.push(*source);
            }
        }
        for (slot, source) in self.order.iter_mut().zip(order) {
            *slot = source;
        }
    }
}

/// A site's name, as Settings and a screen reader say it.
pub(crate) fn name(source: RatingSource) -> &'static str {
    match source {
        RatingSource::Imdb => "IMDb",
        RatingSource::Tomatoes => "Rotten Tomatoes",
        RatingSource::TomatoesAudience => "Rotten Tomatoes audience",
        RatingSource::Metacritic => "Metacritic",
        RatingSource::MetacriticUsers => "Metacritic users",
        RatingSource::Letterboxd => "Letterboxd",
        RatingSource::Trakt => "Trakt",
        RatingSource::Tmdb => "TMDB",
        RatingSource::RogerEbert => "Roger Ebert",
        RatingSource::MyAnimeList => "MyAnimeList",
    }
}

/// The site `MDBList`'s word `source` names; `None` for one Koi doesn't show.
fn source_of(word: &str) -> Option<RatingSource> {
    Some(match word {
        "imdb" => RatingSource::Imdb,
        "tomatoes" => RatingSource::Tomatoes,
        "popcorn" => RatingSource::TomatoesAudience,
        "metacritic" => RatingSource::Metacritic,
        "metacriticuser" => RatingSource::MetacriticUsers,
        "letterboxd" => RatingSource::Letterboxd,
        "trakt" => RatingSource::Trakt,
        "tmdb" => RatingSource::Tmdb,
        "rogerebert" => RatingSource::RogerEbert,
        "myanimelist" | "mal" => RatingSource::MyAnimeList,
        _ => return None,
    })
}

/// A score of 0–100 in the site's own form: IMDb's 8.1, Rotten Tomatoes'
/// 94%, Letterboxd's 4.2, Roger Ebert's 3.5/4. Never converted to one
/// scale: people know each site by its own numbers.
pub(crate) fn words(source: RatingSource, score: u8) -> String {
    let score = f32::from(score);
    match source {
        RatingSource::Imdb | RatingSource::MetacriticUsers | RatingSource::MyAnimeList => {
            format!("{:.1}", score / 10.0)
        }
        RatingSource::Letterboxd => format!("{:.1}", score / 20.0),
        RatingSource::RogerEbert => {
            // Half stars, as Ebert gave them.
            let stars = (score / 25.0 * 2.0).round() / 2.0;
            format!("{stars}/4")
        }
        RatingSource::Metacritic => format!("{score:.0}"),
        RatingSource::Tomatoes
        | RatingSource::TomatoesAudience
        | RatingSource::Trakt
        | RatingSource::Tmdb => format!("{score:.0}%"),
    }
}

/// What stands before a score: a site's own mark where Koi has one, else
/// a small tinted chip with a glyph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Badge {
    Mark(Mark),
    Chip(Chip),
    /// Metacritic's own way: the score itself, in a box coloured by it
    /// (users' out of 10, in a rounder one). It says the score, so no
    /// words follow it.
    Metascore {
        score: u8,
        users: bool,
    },
}

/// Metacritic's colours: favourable from 61, mixed from 40, else
/// unfavourable. Users' scores out of 10 split the same way.
fn metascore_fill(score: u8) -> Color32 {
    match score {
        61.. => Color32::from_rgb(0x00, 0xce, 0x7a),
        40..=60 => Color32::from_rgb(0xff, 0xbd, 0x3f),
        _ => Color32::from_rgb(0xff, 0x68, 0x74),
    }
}

impl Score {
    /// The words drawn after the badge: none where the badge says the
    /// score itself.
    pub(crate) fn drawn_words(&self) -> &str {
        match self.badge {
            Badge::Metascore { .. } => "",
            _ => &self.words,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Chip {
    pub(crate) glyph: char,
    pub(crate) fill: Color32,
    pub(crate) ink: Color32,
}

/// The site's badge as Settings shows it, to pick it by: in its good
/// form (Rotten Tomatoes' fresh tomato, the full popcorn bucket), and
/// Metacritic's mark rather than a score.
pub(crate) fn logo(source: RatingSource) -> Badge {
    match source {
        // Critics and users share Metacritic's mark; the name beside it
        // tells them apart.
        RatingSource::Metacritic | RatingSource::MetacriticUsers => Badge::Mark(Mark::Metacritic),
        _ => badge(source, 90),
    }
}

/// The site's badge for `score`, which changes with it as on the site:
/// Rotten Tomatoes' fresh tomato or rotten splat, full bucket or spilled;
/// Metacritic's score in a green, yellow or red box.
fn badge(source: RatingSource, score: u8) -> Badge {
    let fresh = f32::from(score) >= tokens::FRESH_FROM;
    match source {
        RatingSource::Imdb => Badge::Mark(Mark::Imdb),
        RatingSource::Tomatoes => Badge::Mark(if fresh { Mark::Fresh } else { Mark::Rotten }),
        RatingSource::TomatoesAudience => {
            Badge::Mark(if fresh { Mark::Popcorn } else { Mark::Spilled })
        }
        RatingSource::Metacritic => Badge::Metascore {
            score,
            users: false,
        },
        RatingSource::MetacriticUsers => Badge::Metascore { score, users: true },
        RatingSource::Letterboxd => Badge::Mark(Mark::Letterboxd),
        RatingSource::Trakt => Badge::Mark(Mark::Trakt),
        RatingSource::Tmdb => Badge::Mark(Mark::Tmdb),
        RatingSource::MyAnimeList => Badge::Mark(Mark::MyAnimeList),
        // Roger Ebert's site has no mark of its own.
        RatingSource::RogerEbert => Badge::Chip(Chip {
            glyph: lucide::STAR,
            fill: Color32::from_rgb(140, 30, 40),
            ink: Color32::WHITE,
        }),
    }
}

/// One rating, ready to draw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Score {
    pub(crate) source: RatingSource,
    pub(crate) badge: Badge,
    pub(crate) words: String,
    /// The title's page on the site, when the server knows it.
    pub(crate) url: Option<String>,
}

/// The ratings to show for a card (on Home, a card or page, the player's
/// pause screen): each chosen site the card has a rating from, in the
/// chosen order. The server's `MDBList` ratings first; Jellyfin's own two
/// stand in for the sites the user says they are from when there are none.
pub(crate) fn scores(ctx: &egui::Context, card: &MediaCard) -> Vec<Score> {
    let view = view(ctx);
    let extended = view.known.get(&card.item_id).map(AsRef::as_ref);
    let choice = view.choice;
    scores_of(
        &choice.shown(),
        extended,
        Jellyfin {
            community: card.community_rating,
            community_from: choice.community,
            critic: card.critic_rating,
            critic_from: choice.critic,
        },
    )
}

/// Jellyfin's own two ratings of an item, and the sites they are from.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Jellyfin {
    /// Out of 10.
    pub(crate) community: Option<f32>,
    pub(crate) community_from: RatingSource,
    /// Out of 100.
    pub(crate) critic: Option<f32>,
    pub(crate) critic_from: RatingSource,
}

/// [`scores`], without the app: the sites, what the server said and
/// Jellyfin's own two.
pub(crate) fn scores_of(
    sources: &[RatingSource],
    extended: Option<&[Rating]>,
    jellyfin: Jellyfin,
) -> Vec<Score> {
    let from_server = |source: RatingSource| {
        extended?
            .iter()
            .find(|rating| source_of(&rating.source) == Some(source))
    };
    let from_jellyfin = |source: RatingSource| {
        let score = if source == jellyfin.community_from {
            jellyfin.community.map(|s| s * 10.0)
        } else if source == jellyfin.critic_from {
            jellyfin.critic
        } else {
            None
        }?;
        // 0–100 in a u8: the cast can't lose anything that is shown.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let score = score.round().clamp(0.0, 100.0) as u8;
        (score > 0).then_some(score)
    };
    sources
        .iter()
        .filter_map(|&source| {
            let server = from_server(source);
            let score = server
                .map(|rating| rating.score)
                .or_else(|| from_jellyfin(source))?;
            Some(Score {
                source,
                badge: badge(source, score),
                words: words(source, score),
                url: server.and_then(|rating| rating.url.clone()),
            })
        })
        .collect()
}

// ---- drawing ---------------------------------------------------------

/// A drawn score's name and behaviour: hovered, the site's name; with the
/// title's page there, a link that opens it, lit under the pointer.
pub(crate) fn linked(ui: &egui::Ui, score: &Score, response: &egui::Response, place: egui::Rect) {
    let name = name(score.source);
    let words = format!("{name}: {}", score.words);
    let Some(url) = &score.url else {
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &words));
        crate::ui::components::Tooltip::new(name).show(ui, response);
        return;
    };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, &words));
    if response.hovered() {
        ui.painter().rect_filled(
            place.expand2(egui::vec2(4.0, 2.0)),
            6.0,
            egui::Color32::from_white_alpha(22),
        );
    }
    if response.clicked() {
        crate::external::ask_to_open(ui.ctx(), url);
    }
    crate::ui::components::Tooltip::new(&format!("Open on {name}")).show(ui, response);
    let _ = response
        .clone()
        .on_hover_cursor(egui::CursorIcon::PointingHand);
}

/// How wide `badge` is drawn `tall` points high.
pub(crate) fn badge_width(ctx: &egui::Context, badge: Badge, tall: f32) -> f32 {
    match badge {
        Badge::Mark(mark) => fitted(ctx, mark, tall).map_or(0.0, |(_, size)| size.x),
        // A chip is a square: one glyph on it.
        Badge::Chip(_) => tall,
        Badge::Metascore { score, users } => metascore_width(ctx, score, users, tall),
    }
}

/// The text in a Metacritic box, and its font.
fn metascore_text(score: u8, users: bool, tall: f32) -> (String, egui::FontId) {
    let words = if users {
        format!("{:.1}", f32::from(score) / 10.0)
    } else {
        score.to_string()
    };
    // The control face, at the box's own size: the box is a mark, drawn
    // as tall as the others beside it, not text on the type scale.
    (words, crate::ui::tokens::text::control(tall * 0.62))
}

/// A Metacritic box: square for two digits, wider for more.
fn metascore_width(ctx: &egui::Context, score: u8, users: bool, tall: f32) -> f32 {
    let (words, font) = metascore_text(score, users, tall);
    let wide = ctx.fonts_mut(|f| f.layout_no_wrap(words, font, Color32::WHITE).size().x);
    (wide + tall * 0.36).max(tall)
}

/// How much wider than high a mark may be. Every mark fills the same box, so
/// a long wordmark doesn't dwarf the round ones beside it: one wider than
/// this is drawn lower.
pub(crate) const WIDEST: f32 = 2.4;

/// `mark` at most `tall` high and [`WIDEST`] times that wide.
fn fitted(ctx: &egui::Context, mark: Mark, tall: f32) -> Option<(egui::TextureHandle, Vec2)> {
    let (texture, size) = marks::texture(ctx, mark, tall)?;
    if size.x <= tall * WIDEST {
        return Some((texture, size));
    }
    marks::texture(ctx, mark, tall * tall * WIDEST / size.x)
}

/// Draws `badge` `tall` points high with its left edge at `left`, centred
/// on `middle`. Its width.
pub(crate) fn paint_badge(
    ctx: &egui::Context,
    painter: &Painter,
    badge: Badge,
    left: f32,
    middle: f32,
    tall: f32,
) -> f32 {
    let ppp = ctx.pixels_per_point();
    let snap = |v: f32| (v * ppp).round() / ppp;
    match badge {
        Badge::Mark(mark) => {
            let Some((texture, size)) = fitted(ctx, mark, tall) else {
                return 0.0;
            };
            // On a pixel edge, so each texel is one pixel.
            let place = Rect::from_min_size(pos2(snap(left), snap(middle - size.y * 0.5)), size);
            painter.image(
                texture.id(),
                place,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            size.x
        }
        Badge::Chip(chip) => {
            let size = Vec2::splat(tall);
            let place = Rect::from_min_size(pos2(snap(left), snap(middle - size.y * 0.5)), size);
            painter.rect_filled(place, size.y * 0.22, chip.fill);
            let galley =
                painter.layout_no_wrap(chip.glyph.to_string(), icon::font(tall * 0.7), chip.ink);
            let at = place.center() - galley.size() * 0.5;
            painter.galley(pos2(snap(at.x), snap(at.y)), galley, chip.ink);
            size.x
        }
        Badge::Metascore { score, users } => {
            let size = Vec2::new(metascore_width(ctx, score, users, tall), tall);
            let place = Rect::from_min_size(pos2(snap(left), snap(middle - size.y * 0.5)), size);
            // Critics' in a box, users' in a rounder one, as the site has.
            let round = if users { 0.5 } else { 0.18 };
            painter.rect_filled(place, size.y * round, metascore_fill(score));
            let (words, font) = metascore_text(score, users, tall);
            let ink = Color32::from_rgb(0x26, 0x26, 0x26);
            let galley = painter.layout_no_wrap(words, font, ink);
            let at = place.center() - galley.size() * 0.5;
            painter.galley(pos2(snap(at.x), snap(at.y)), galley, ink);
            size.x
        }
    }
}

// ---- what the app knows ------------------------------------------------

/// What the screens read: the server's ratings by item, and the choice.
#[derive(Clone, Default)]
struct View {
    known: Arc<HashMap<String, Arc<[Rating]>>>,
    choice: Choice,
}

fn key() -> egui::Id {
    egui::Id::unique("koi-ratings")
}

fn view(ctx: &egui::Context) -> View {
    ctx.data(|d| d.get_temp::<View>(key())).unwrap_or_default()
}

/// The ratings the server has given this session, and the items asked
/// about (so each is asked once).
#[derive(Default)]
pub(crate) struct Ratings {
    known: Arc<HashMap<String, Arc<[Rating]>>>,
    asked: HashSet<String>,
}

impl Ratings {
    /// Of `ids`, those not asked about yet; they count as asked from now.
    pub(crate) fn unasked<'a>(&mut self, ids: impl IntoIterator<Item = &'a str>) -> Vec<String> {
        ids.into_iter()
            .filter(|id| !id.is_empty() && self.asked.insert((*id).to_owned()))
            .map(str::to_owned)
            .collect()
    }

    /// The server's answer.
    pub(crate) fn add(&mut self, found: Vec<(String, Vec<Rating>)>) {
        let known = Arc::make_mut(&mut self.known);
        for (id, ratings) in found {
            known.insert(id, ratings.into());
        }
    }

    /// Another server or account: nothing known.
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    /// Hands what is known, and the choice, to the screens.
    pub(crate) fn publish(&self, ctx: &egui::Context, choice: Choice) {
        let view = View {
            known: Arc::clone(&self.known),
            choice,
        };
        ctx.data_mut(|d| d.insert_temp(key(), view));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rating(source: &str, score: u8) -> Rating {
        Rating {
            source: source.to_owned(),
            score,
            votes: None,
            url: None,
        }
    }

    #[test]
    fn each_site_keeps_its_own_scale() {
        assert_eq!(words(RatingSource::Imdb, 81), "8.1");
        assert_eq!(words(RatingSource::Tomatoes, 94), "94%");
        assert_eq!(words(RatingSource::Letterboxd, 84), "4.2");
        assert_eq!(words(RatingSource::RogerEbert, 88), "3.5/4");
        assert_eq!(words(RatingSource::Metacritic, 74), "74");
    }

    #[test]
    fn the_server_s_ratings_come_first_and_jellyfin_s_stand_in() {
        let sources = [
            RatingSource::Metacritic,
            RatingSource::Imdb,
            RatingSource::Tomatoes,
            RatingSource::Letterboxd,
        ];
        // This server's community rating is IMDb's (Jellyfin doesn't say).
        let jellyfin = |community, critic| Jellyfin {
            community,
            community_from: RatingSource::Imdb,
            critic,
            critic_from: RatingSource::Tomatoes,
        };
        // With the plugin: its IMDb, not Jellyfin's; Letterboxd has none.
        let extended = [rating("imdb", 82), rating("metacritic", 74)];
        let shown: Vec<_> = scores_of(&sources, Some(&extended), jellyfin(Some(7.9), Some(91.0)))
            .into_iter()
            .map(|s| s.words)
            .collect();
        assert_eq!(shown, ["74", "8.2", "91%"]);
        // Without it: Jellyfin's two, as the sites they are from.
        let shown: Vec<_> = scores_of(&sources, None, jellyfin(Some(7.9), None))
            .into_iter()
            .map(|s| s.words)
            .collect();
        assert_eq!(shown, ["7.9"]);
    }

    #[test]
    fn a_site_switched_on_stays_where_it_is() {
        let kept = koi_config::Ratings {
            // Repeated, and missing sites: each once, the rest after.
            order: vec![
                RatingSource::Tmdb,
                RatingSource::Letterboxd,
                RatingSource::Tmdb,
            ],
            on: vec![RatingSource::Tmdb, RatingSource::Imdb],
            ..koi_config::Ratings::default()
        };
        let mut choice = Choice::from_config(&kept);
        assert_eq!(choice.order().len(), RatingSource::ALL.len());
        assert_eq!(
            choice.order()[..3],
            [
                RatingSource::Tmdb,
                RatingSource::Letterboxd,
                RatingSource::Imdb
            ]
        );
        choice.toggle(RatingSource::Letterboxd);
        choice.toggle(RatingSource::Imdb);
        assert_eq!(
            choice.shown(),
            [RatingSource::Tmdb, RatingSource::Letterboxd]
        );
        assert_eq!(Choice::from_config(&choice.to_config()), choice);
    }
}
