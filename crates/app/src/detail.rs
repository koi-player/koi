//! An item's detail page: the page that search opens, and
//! that the detail card will enlarge into. A first version, for films:
//! the backdrop over the whole window, and down its left side the logo (or
//! the title), a line of facts, how far it has been watched, the synopsis,
//! and Play or Resume — and Trailer, which opens the trailer in the user's
//! browser (the in-app trailer preview went with yt-dlp).
//!
//! The item is fetched
//! by the app (`tasks::load_item`); this module only draws it.

use eframe::egui::{self, Align, Color32, Layout, Mesh, Rect, UiBuilder, Vec2, pos2};

use api::{BaseItemDto, ImageType};

use crate::images::{ImageKey, ImageStore};
use crate::media::MediaCard;
use crate::ui::components::{Button, Progress};
use crate::ui::label;
use crate::ui::layout;
use crate::ui::motion::{self, Preset};
use crate::ui::tokens::{Size, color, space, text};
use crate::widgets::icon::lucide;
use crate::widgets::shapes;

/// How wide the backdrop and the logo are asked for, in pixels.
pub(crate) const BACKDROP_W: u32 = 1920;
pub(crate) const LOGO_W: u32 = 800;

/// The largest the logo is drawn, in points.
const LOGO_MAX: Vec2 = Vec2::new(380.0, 120.0);
/// How wide the column of text is at most, and where it starts down the
/// page (a part of its height).
const COLUMN: f32 = 560.0;
const COLUMN_TOP: f32 = 0.28;
/// How dark the scrim behind the column is at its darkest, of 255.
const SCRIM: f32 = 235.0;

/// The names of the page's controls — for a screen reader and the tests.
pub(crate) const PLAY_LABEL: &str = "Play";
pub(crate) const RESUME_LABEL: &str = "Resume";
pub(crate) const TRAILER_LABEL: &str = "Trailer";

/// Where an item's page is.
#[derive(Debug)]
pub(crate) enum State {
    Loading,
    Ready(Box<Detail>),
    /// The server didn't give it (gone, or no access, or unreachable).
    Failed,
}

/// An item, as its page shows it.
#[derive(Debug, Clone)]
pub(crate) struct Detail {
    pub(crate) card: MediaCard,
    /// What kind of item, in words ("Film", "Series"…).
    pub(crate) kind: &'static str,
    /// Whether Play can start it: films and episodes; not a series or a
    /// collection, which are lists of things to play.
    pub(crate) playable: bool,
    /// Its audio and subtitle tracks and quality, when it has a file.
    pub(crate) streams: Option<crate::tracks::Streams>,
    /// Cast, scenes, where to resume.
    pub(crate) about: crate::about::About,
    /// The pictures over the player's bar, when the server made them.
    pub(crate) trickplay: Option<crate::trickplay::Trickplay>,
    /// How the player names it while it plays: an episode by its own name,
    /// with its series and number under it ("The Nanny · S1E2"); anything
    /// else by its name, with its year under it.
    pub(crate) playing_title: (String, Option<String>),
}

impl Detail {
    pub(crate) fn from_item(item: &BaseItemDto) -> Self {
        let (kind, playable) = match item.item_type.as_deref() {
            Some("Movie") => ("Film", true),
            Some("Episode") => ("Episode", true),
            Some("Video" | "MusicVideo") => ("Video", true),
            Some("Series") => ("Series", false),
            Some("BoxSet") => ("Collection", false),
            _ => ("Item", false),
        };
        Self {
            card: MediaCard::poster(item),
            kind,
            playable,
            streams: crate::tracks::Streams::from_item(item),
            about: crate::about::About::from_item(item),
            trickplay: crate::trickplay::Trickplay::from_item(item),
            playing_title: playing_title(item),
        }
    }

    /// The line of facts under the title: kind, year, runtime, rating,
    /// genres.
    fn facts(&self) -> String {
        let card = &self.card;
        let mut parts = vec![self.kind.to_owned()];
        parts.extend(card.year.map(|year| year.to_string()));
        parts.extend(card.runtime_minutes.map(crate::media::format_runtime));
        if !card.official_rating.is_empty() {
            parts.push(card.official_rating.clone());
        }
        parts.extend(card.genres.iter().take(3).cloned());
        parts.join("  ·  ")
    }

    /// The images the page shows, to fetch once the item is here.
    pub(crate) fn images(&self) -> Vec<(ImageKey, Option<String>)> {
        let card = &self.card;
        let mut wanted = vec![(
            ImageKey::new(&card.item_id, ImageType::Primary, BACKDROP_W),
            card.image_tag.clone(),
        )];
        if card.backdrop_tag.is_some() {
            wanted.push((
                ImageKey::new(&card.item_id, ImageType::Backdrop, BACKDROP_W),
                card.backdrop_tag.clone(),
            ));
        }
        if card.logo_tag.is_some() {
            wanted.push((
                ImageKey::new(&card.item_id, ImageType::Logo, LOGO_W),
                card.logo_tag.clone(),
            ));
        }
        wanted
    }
}

/// See [`Detail::playing_title`].
fn playing_title(item: &BaseItemDto) -> (String, Option<String>) {
    let name = item.name.clone().filter(|name| !name.is_empty());
    let Some(series) = item.series_name.clone() else {
        return (
            name.unwrap_or_default(),
            item.production_year.map(|year| year.to_string()),
        );
    };
    let number = crate::media::episode_code(item.parent_index_number, item.index_number);
    match (name, number) {
        (Some(name), Some(number)) => (name, Some(format!("{series} · {number}"))),
        (Some(name), None) => (name, Some(series)),
        (None, number) => (series, number),
    }
}

/// What the page asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Play {
        id: String,
        title: String,
    },
    /// Open this trailer link in the user's browser.
    Trailer(String),
}

/// Draws the page for the item `title` (the name known before it loads)
/// in `ui`, from `state` — nothing loaded yet when `None`.
pub(crate) fn show(
    ui: &mut egui::Ui,
    title: &str,
    state: Option<&State>,
    images: &ImageStore,
) -> Option<Action> {
    let page = ui.max_rect();
    let detail = match state {
        Some(State::Ready(detail)) => Some(detail.as_ref()),
        _ => None,
    };
    if let Some(detail) = detail {
        backdrop(ui, detail, images);
    }
    // Back and forward are the shell's, in the bar at the top.
    let mut action = None;

    let width = COLUMN.min(page.width() - 2.0 * space::XXL).max(1.0);
    let column = Rect::from_min_size(
        pos2(
            page.left() + space::XXL,
            page.top() + page.height() * COLUMN_TOP,
        ),
        Vec2::new(
            width,
            page.bottom() - page.top() - page.height() * COLUMN_TOP,
        ),
    );
    let mut ui = ui.new_child(
        UiBuilder::new()
            .id_salt("detail-column")
            .max_rect(column)
            .layout(Layout::top_down(Align::Min)),
    );
    ui.spacing_mut().item_spacing.y = space::S;
    match (state, detail) {
        (_, Some(detail)) => {
            if let Some(chosen) = column_for(&mut ui, detail, images) {
                action = Some(chosen);
            }
        }
        (Some(State::Failed), None) => {
            label::show(&mut ui, title, text::title(), color::primary());
            label::show(
                &mut ui,
                "Couldn't load this item.",
                text::body(),
                color::secondary(),
            );
        }
        _ => {
            label::show(&mut ui, title, text::title(), color::primary());
            let _ = ui.add(Progress::spinner("Loading"));
        }
    }
    action
}

/// The column of a loaded item: logo or title, facts, progress, synopsis,
/// and its buttons.
fn column_for(ui: &mut egui::Ui, detail: &Detail, images: &ImageStore) -> Option<Action> {
    let card = &detail.card;
    let top = ui.cursor().top();
    let logo = card
        .logo_tag
        .as_ref()
        .and_then(|_| images.texture(&ImageKey::new(&card.item_id, ImageType::Logo, LOGO_W)));
    if let Some(logo) = logo {
        let size = logo.size_vec2();
        let scale = (LOGO_MAX.x / size.x.max(1.0)).min(LOGO_MAX.y / size.y.max(1.0));
        let (rect, _) = ui.allocate_exact_size(size * scale, egui::Sense::hover());
        ui.painter().image(
            logo.id(),
            Rect::from_min_size(rect.min, size * scale),
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        label::show(ui, &card.title, text::title(), color::on_picture::PRIMARY);
    }
    // The column sits on the backdrop and its dark scrim, a picture in both
    // modes, so its words stay white.
    label::show(
        ui,
        detail.facts(),
        text::caption(),
        color::on_picture::SECONDARY,
    );
    if card.progress > 0.0 {
        let _ = ui.add(Progress::bar(card.progress, "Watched").width(240.0));
    }
    if crate::watched::history_stands(ui.ctx(), &card.item_id)
        && let Some(history) = detail.about.history(&crate::tasks::today_utc())
    {
        label::show(ui, history, text::caption(), color::on_picture::SECONDARY);
    }
    if !card.overview.is_empty() {
        ui.add_space(space::XS);
        label::show(ui, &card.overview, text::body(), color::on_picture::PRIMARY);
    }
    // Where the welcome tour points: what the film is,
    // then its buttons.
    let about = Rect::from_x_y_ranges(ui.min_rect().x_range(), top..=ui.cursor().top());
    crate::welcome::spot(ui.ctx(), crate::welcome::Spot::FilmAbout, about);
    ui.add_space(space::M);

    let mut action = None;
    let buttons_top = ui.cursor().top();
    let buttons_left = ui.cursor().left();
    let mut buttons_right = buttons_left;
    // The buttons sit on the backdrop: drawn as dark mode in either.
    crate::ui::tokens::color::drawn_as(crate::ui::tokens::color::Appearance::Dark, || {
        layout::row_tall(ui, Size::Large.worded_height(), space::M, |ui| {
            if detail.playable {
                let words = if card.progress > 0.0 {
                    RESUME_LABEL
                } else {
                    PLAY_LABEL
                };
                if ui
                    .add(Button::prominent(words).icon(lucide::PLAY))
                    .clicked()
                {
                    action = Some(Action::Play {
                        id: card.item_id.clone(),
                        title: card.title.clone(),
                    });
                }
            }
            if let Some(url) = card.trailer_urls.first()
                && ui
                    .add(
                        Button::glass(TRAILER_LABEL)
                            .icon(lucide::EXTERNAL_LINK)
                            .size(Size::Large),
                    )
                    .clicked()
            {
                action = Some(Action::Trailer(url.clone()));
            }
            if detail.kind != "Item" {
                crate::watched::button(ui, &card.item_id, card.played);
            }
            buttons_right = ui.min_rect().right();
        });
    });
    crate::welcome::spot(
        ui.ctx(),
        crate::welcome::Spot::FilmPlay,
        Rect::from_min_max(
            pos2(buttons_left, buttons_top),
            pos2(buttons_right, buttons_top + Size::Large.worded_height()),
        ),
    );
    action
}

/// The item's backdrop over the whole window (its poster if it has no
/// backdrop), faded in when it arrives, with a dark scrim down the left and
/// along the bottom so the text over it reads.
fn backdrop(ui: &egui::Ui, detail: &Detail, images: &ImageStore) {
    let card = &detail.card;
    let window = ui.ctx().content_rect();
    let painter = ui.painter().with_clip_rect(window);
    // The words over it are white, so under a picture still loading (or
    // none) light mode's pale page must not show through.
    if color::appearance() == color::Appearance::Light {
        painter.rect_filled(window, 0.0, Color32::BLACK);
    }
    let picture = card
        .backdrop_tag
        .as_ref()
        .and_then(|_| {
            images.texture(&ImageKey::new(
                &card.item_id,
                ImageType::Backdrop,
                BACKDROP_W,
            ))
        })
        .or_else(|| {
            images.texture(&ImageKey::new(
                &card.item_id,
                ImageType::Primary,
                BACKDROP_W,
            ))
        });
    let shown = motion::animate(
        ui.ctx(),
        egui::Id::unique(("detail-backdrop", &card.item_id)),
        if picture.is_some() { 1.0 } else { 0.0 },
        Preset::Fade,
    )
    .clamp(0.0, 1.0);
    if let Some(picture) = picture {
        shapes::paint_continuous_texture_cover_tinted(
            &painter,
            window,
            0.0,
            picture.id(),
            picture.aspect_ratio(),
            Color32::WHITE.gamma_multiply(shown),
        );
    }
    scrim(&painter, window);
}

/// Darkens the window from its left edge to two thirds across, and from its
/// bottom edge up to half way.
fn scrim(painter: &egui::Painter, window: Rect) {
    let dark = Color32::from_black_alpha(crate::ui::material::to_u8(SCRIM));
    let clear = Color32::TRANSPARENT;
    let mut mesh = Mesh::default();
    let across = Rect::from_min_max(
        window.min,
        pos2(window.left() + window.width() * 0.66, window.bottom()),
    );
    gradient(&mut mesh, across, [dark, clear, clear, dark]);
    let up = Rect::from_min_max(pos2(window.left(), window.center().y), window.max);
    gradient(&mut mesh, up, [clear, clear, dark, dark]);
    painter.add(mesh);
}

/// Adds `rect` to `mesh`, its corners coloured top-left, top-right,
/// bottom-right, bottom-left.
pub(crate) fn gradient(mesh: &mut Mesh, rect: Rect, colors: [Color32; 4]) {
    let base = u32::try_from(mesh.vertices.len()).unwrap_or(0);
    let corners = [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
    ];
    for (corner, color) in corners.into_iter().zip(colors) {
        mesh.colored_vertex(corner, color);
    }
    mesh.add_triangle(base, base + 1, base + 2);
    mesh.add_triangle(base, base + 2, base + 3);
}
