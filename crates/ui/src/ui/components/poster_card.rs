//! Poster card: a film's or a series' poster with its title under it, and a
//! second line (a year, "Series · 2008") under that — or, [square], an
//! album's cover — pressed as a whole to
//! open the thing. While the picture is on its way the poster's place shows
//! a blurred likeness of it (its `BlurHash`), and the picture fades in over
//! that; with no likeness, or no picture at all, an icon for the kind of
//! thing.
//!
//! Not glass: a picture with rounded corners, which lightens a little under
//! the pointer. The one being chosen from the keyboard has the focus ring.
//! A title too long for the card ends in "…" — and, while the pointer is on
//! the card, scrolls round to show all of it (not with motion off).

use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, Rect, Response, Role, TextureId, Vec2, Widget,
    WidgetInfo, pos2, text::LayoutJob,
};

use crate::ui::label;
use crate::ui::material::{self, Body};
use crate::ui::motion::{self, Policy, Preset};
use crate::ui::state::{self, Interaction};
use crate::ui::tokens::{color, poster, text};
use crate::widgets::icon;
use crate::widgets::shapes;

/// A poster card `width` points wide.
/// `ui.add(PosterCard::new("Dune", lucide::FILM).subtitle("Film · 2021").picture(art))`.
#[must_use = "a PosterCard does nothing until it is added to a Ui"]
pub struct PosterCard<'a> {
    title: &'a str,
    subtitle: Option<&'a str>,
    icon: char,
    picture: Option<(TextureId, Vec2)>,
    placeholder: Option<TextureId>,
    width: f32,
    selected: bool,
    /// The picture's height to its width: a poster's 2:3, 1 for a cover,
    /// 9:16 for a wide still.
    aspect: f32,
    /// How much has been watched, 0 to 1: a bar along the picture's foot.
    progress: f32,
    /// Watched: the blue check in the picture's corner.
    watched: bool,
    /// With no picture, a cover drawn from these posters instead.
    collage: &'a [(TextureId, Vec2)],
}

mod collage;

impl<'a> PosterCard<'a> {
    /// A card for `title`, with `icon` in the poster's place until there is
    /// a picture.
    pub fn new(title: &'a str, icon: char) -> Self {
        Self {
            title,
            subtitle: None,
            icon,
            picture: None,
            placeholder: None,
            width: 110.0,
            selected: false,
            aspect: poster::ASPECT,
            progress: 0.0,
            watched: false,
            collage: &[],
        }
    }

    /// With no picture, a cover drawn from `posters` (texture and size in
    /// pixels): them side by side on the [placeholder](Self::placeholder),
    /// with the icon in the corner. For a library, which shows what is in
    /// it rather than a picture of its own.
    pub fn collage(mut self, posters: &'a [(TextureId, Vec2)]) -> Self {
        self.collage = posters;
        self
    }

    /// Whether it has been watched: shows the blue check
    /// ([`watched_check`](crate::ui::watched_check)) in the
    /// picture's top right corner.
    pub fn watched(mut self, watched: bool) -> Self {
        self.watched = watched;
        self
    }

    /// A square picture — an album's cover, an artist's photo.
    pub fn square(mut self) -> Self {
        self.aspect = 1.0;
        self
    }

    /// A wide (16:9) picture — an episode's still, a film's backdrop.
    pub fn wide(mut self) -> Self {
        self.aspect = poster::WIDE_ASPECT;
        self
    }

    /// How much of it has been watched, 0 to 1; nothing shows at 0.
    pub fn progress(mut self, progress: f32) -> Self {
        self.progress = progress.clamp(0.0, 1.0);
        self
    }

    /// How tall a [wide](Self::wide) card `width` wide is.
    pub fn wide_height(width: f32) -> f32 {
        Self::tall(width, poster::WIDE_ASPECT)
    }

    pub fn subtitle(mut self, subtitle: &'a str) -> Self {
        self.subtitle = Some(subtitle);
        self
    }

    /// The poster: its texture and its size in pixels.
    pub fn picture(mut self, picture: Option<(TextureId, Vec2)>) -> Self {
        self.picture = picture;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Shown as the one being chosen (from the keyboard).
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// What shows until the picture arrives: a blurred likeness of it (a
    /// texture stretched over the poster's place, from its `BlurHash`).
    /// Without one, the kind's icon on grey.
    pub fn placeholder(mut self, placeholder: Option<TextureId>) -> Self {
        self.placeholder = placeholder;
        self
    }

    /// The picture, `shown` of the way in over what waits for it — or,
    /// with no picture and posters to draw from, the collage.
    fn paint_art(&self, painter: &egui::Painter, art: Rect, opacity: f32, shown: f32) {
        if self.picture.is_none() && !self.collage.is_empty() {
            collage::paint(
                painter,
                art,
                self.placeholder,
                self.collage,
                self.icon,
                opacity,
            );
        } else if shown < 1.0 {
            self.paint_waiting(painter, art, opacity);
        }
        if let Some((texture, pixels)) = self.picture {
            shapes::paint_continuous_texture_cover_tinted(
                painter,
                art,
                poster::RADIUS,
                texture,
                pixels.x / pixels.y.max(1.0),
                Color32::WHITE.gamma_multiply(opacity * shown),
            );
        }
    }

    /// The poster's place while there is no picture.
    fn paint_waiting(&self, painter: &egui::Painter, art: Rect, opacity: f32) {
        if let Some(blur) = self.placeholder {
            // Stretched, not cropped: a BlurHash is drawn to any shape.
            shapes::paint_continuous_texture_cover_tinted(
                painter,
                art,
                poster::RADIUS,
                blur,
                art.width() / art.height().max(1.0),
                Color32::WHITE.gamma_multiply(opacity),
            );
            return;
        }
        shapes::fill_continuous_rect(painter, art, poster::RADIUS, color::track());
        label::draw(
            painter,
            art.center(),
            Align2::CENTER_CENTER,
            &self.icon.to_string(),
            icon::font(poster::ICON),
            color::secondary().gamma_multiply(opacity),
        );
    }

    /// How tall a card `width` wide is: the poster, the gap, two lines.
    pub fn height(width: f32) -> f32 {
        Self::tall(width, poster::ASPECT)
    }

    /// How tall a [square](Self::square) card `width` wide is.
    pub fn square_height(width: f32) -> f32 {
        Self::tall(width, 1.0)
    }

    fn tall(width: f32, aspect: f32) -> f32 {
        width * aspect
            + poster::GAP
            + text::line_height(text::callout_medium().size)
            + text::line_height(text::caption().size)
    }
}

/// One line of `words` in `font`, cut short with "…" if it is wider than
/// `width`.
fn one_line(
    painter: &egui::Painter,
    words: &str,
    font: FontId,
    width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = LayoutJob::simple_singleline(words.to_owned(), font, Color32::PLACEHOLDER);
    job.wrap.max_width = width;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    painter.layout_job(job)
}

/// How far a title `width` long has scrolled, `seconds` after the pointer
/// came onto the card: nothing during the wait, then round and round.
#[must_use]
fn scrolled(seconds: f64, width: f32) -> f32 {
    let moving = seconds - poster::SCROLL_DELAY;
    if moving <= 0.0 {
        return 0.0;
    }
    let lap = f64::from(width + poster::SCROLL_GAP).max(1.0);
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a distance within one lap, a few hundred points"
    )]
    let along = ((moving * poster::SCROLL_SPEED) % lap) as f32;
    along
}

/// The title in `line`: all of it if it fits; cut short with "…" if not —
/// unless the card is `hovered`, when it scrolls round instead.
pub fn title_line(
    ui: &egui::Ui,
    id: egui::Id,
    hovered: bool,
    title: &str,
    line: Rect,
    ink: Color32,
) {
    let painter = ui.painter();
    let font = text::callout_medium();
    let full = painter.layout_no_wrap(title.to_owned(), font.clone(), Color32::PLACEHOLDER);
    let since_id = id.with("hovered-since");
    let ctx = ui.ctx();
    let since = if hovered {
        let now = motion::now(ctx);
        Some(ui.data_mut(|d| *d.get_temp_mut_or_insert_with(since_id, || now)))
    } else {
        ui.data_mut(|d| d.remove::<f64>(since_id));
        None
    };
    let too_long = full.size().x > line.width();
    match since {
        Some(since) if too_long && motion::policy(ctx) != Policy::Off => {
            ctx.request_repaint();
            let offset = scrolled(motion::now(ctx) - since, full.size().x);
            let clipped = painter.with_clip_rect(line.intersect(painter.clip_rect()));
            let lap = full.size().x + poster::SCROLL_GAP;
            clipped.galley(line.min - Vec2::new(offset, 0.0), full.clone(), ink);
            clipped.galley(line.min + Vec2::new(lap - offset, 0.0), full, ink);
        }
        _ => {
            let cut = one_line(painter, title, font, line.width());
            painter.galley(line.min, cut, ink);
        }
    }
}

impl Widget for PosterCard<'_> {
    fn ui(self, ui: &mut egui::Ui) -> Response {
        let size = Vec2::new(self.width, Self::tall(self.width, self.aspect));
        let (rect, response) = state::pressable(ui, size);
        let enabled = ui.is_enabled();
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, self.title));
        let ix = Interaction::track_pressable(ui, response.id, rect, &response);

        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            let opacity = ix.opacity();
            let art =
                Rect::from_min_size(rect.min, Vec2::new(self.width, self.width * self.aspect));
            // The picture fades in over the placeholder when it arrives
            // while the card is showing; a card first seen with its picture
            // shows it at once (the value starts on its target).
            let shown = motion::animate(
                ui.ctx(),
                response.id.with("picture-in"),
                if self.picture.is_some() { 1.0 } else { 0.0 },
                Preset::Fade,
            );
            self.paint_art(painter, art, opacity, shown);
            if self.progress > 0.0 {
                let track = Rect::from_min_max(
                    pos2(
                        art.left() + poster::PROGRESS_INSET,
                        art.bottom() - poster::PROGRESS_INSET - poster::PROGRESS,
                    ),
                    pos2(
                        art.right() - poster::PROGRESS_INSET,
                        art.bottom() - poster::PROGRESS_INSET,
                    ),
                );
                let round = poster::PROGRESS * 0.5;
                painter.rect_filled(
                    track,
                    round,
                    Color32::from_black_alpha(material::to_u8(poster::PROGRESS_TRACK * opacity)),
                );
                let mut done = track;
                done.set_right(track.left() + track.width() * self.progress);
                painter.rect_filled(done, round, color::ACCENT.gamma_multiply(opacity));
            }
            if self.watched {
                crate::ui::watched_check::paint_in_corner(painter, art, opacity);
            }
            let lift = poster::HOVER * ix.hover + poster::PRESS * ix.press.clamp(0.0, 1.0);
            if lift > 0.5 {
                shapes::fill_continuous_rect(
                    painter,
                    art,
                    poster::RADIUS,
                    Color32::from_white_alpha(material::to_u8(lift)),
                );
            }
            let ring = if self.selected { 1.0 } else { ix.focus };
            material::focus_ring(
                painter,
                Body {
                    rect: art,
                    radius: poster::RADIUS,
                },
                ring,
            );

            let mut y = art.bottom() + poster::GAP;
            let title_h = text::line_height(text::callout_medium().size);
            let line = Rect::from_min_size(pos2(art.left(), y), Vec2::new(self.width, title_h));
            title_line(
                ui,
                response.id,
                response.hovered(),
                self.title,
                line,
                color::primary().gamma_multiply(opacity),
            );
            y += title_h;
            if let Some(subtitle) = self.subtitle {
                let line = one_line(painter, subtitle, text::caption(), self.width);
                painter.galley(
                    pos2(art.left(), y),
                    line,
                    color::secondary().gamma_multiply(opacity),
                );
            }
        }

        state::cursor(ui, response, CursorIcon::PointingHand)
    }
}
