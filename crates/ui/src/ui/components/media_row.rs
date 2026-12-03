//! Media row: a landscape picture — an episode's still — with a title and a
//! second line beside it ("Severance · S1 · E2"), pressed as a whole to
//! open the thing. For things whose picture is wide, not a poster: episodes
//! in search results, later an episode list. Until the picture arrives an
//! icon stands in.
//!
//! Not glass: rows on a panel, lightening under the pointer; the one being
//! chosen from the keyboard has a quiet highlight.

// Until the full search page lists episodes with it, only the dev gallery
// shows a MediaRow; a release build has no gallery.
#![cfg_attr(not(debug_assertions), allow(dead_code))]

use eframe::egui::{
    self, Align2, Color32, CursorIcon, Rect, Response, Role, TextureId, Vec2, Widget, WidgetInfo,
    pos2, text::LayoutJob,
};

use crate::ui::label;
use crate::ui::material;
use crate::ui::state::{self, Interaction};
use crate::ui::tokens::{color, list, media_row, text};
use crate::widgets::icon;
use crate::widgets::shapes;

/// A media row as wide as there is room for.
/// `ui.add(MediaRow::new("Good News About Hell", lucide::TV).subtitle("Severance · S1 · E1"))`.
#[must_use = "a MediaRow does nothing until it is added to a Ui"]
pub struct MediaRow<'a> {
    title: &'a str,
    subtitle: Option<&'a str>,
    icon: char,
    picture: Option<(TextureId, Vec2)>,
    selected: bool,
}

impl<'a> MediaRow<'a> {
    /// A row for `title`, with `icon` in the picture's place until there
    /// is one.
    pub fn new(title: &'a str, icon: char) -> Self {
        Self {
            title,
            subtitle: None,
            icon,
            picture: None,
            selected: false,
        }
    }

    pub fn subtitle(mut self, subtitle: &'a str) -> Self {
        self.subtitle = Some(subtitle);
        self
    }

    /// The picture: its texture and its size in pixels.
    pub fn picture(mut self, picture: Option<(TextureId, Vec2)>) -> Self {
        self.picture = picture;
        self
    }

    /// Shown as the one being chosen (from the keyboard).
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// How tall a row is.
    pub fn height() -> f32 {
        media_row::THUMB * media_row::ASPECT + 2.0 * media_row::PAD
    }
}

/// One line of `words`, cut short with "…" past `width`.
fn one_line(
    painter: &egui::Painter,
    words: &str,
    font: egui::FontId,
    width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = LayoutJob::simple_singleline(words.to_owned(), font, Color32::PLACEHOLDER);
    job.wrap.max_width = width.max(1.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    painter.layout_job(job)
}

impl Widget for MediaRow<'_> {
    fn ui(self, ui: &mut egui::Ui) -> Response {
        let size = Vec2::new(ui.available_width(), Self::height());
        let (rect, response) = state::pressable(ui, size);
        let enabled = ui.is_enabled();
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, self.title));
        let ix = Interaction::track_pressable(ui, response.id, rect, &response);

        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            let opacity = ix.opacity();
            let lift = media_row::HOVER * ix.hover + media_row::PRESS * ix.press.clamp(0.0, 1.0);
            let highlight = if self.selected { list::HOVER } else { 0.0 };
            if lift + highlight > 0.5 {
                painter.rect_filled(
                    rect,
                    list::RADIUS,
                    color::wash(material::to_u8(lift + highlight)),
                );
            }
            let thumb = Rect::from_min_size(
                rect.min + Vec2::splat(media_row::PAD),
                Vec2::new(media_row::THUMB, media_row::THUMB * media_row::ASPECT),
            );
            if let Some((texture, pixels)) = self.picture {
                shapes::paint_continuous_texture_cover_tinted(
                    painter,
                    thumb,
                    media_row::RADIUS,
                    texture,
                    pixels.x / pixels.y.max(1.0),
                    Color32::WHITE.gamma_multiply(opacity),
                );
            } else {
                shapes::fill_continuous_rect(painter, thumb, media_row::RADIUS, color::track());
                label::draw(
                    painter,
                    thumb.center(),
                    Align2::CENTER_CENTER,
                    &self.icon.to_string(),
                    icon::font(media_row::ICON),
                    color::secondary().gamma_multiply(opacity),
                );
            }

            let words_x = thumb.right() + media_row::GAP;
            let width = rect.right() - media_row::PAD - words_x;
            let (title_font, line_font) = (text::callout_medium(), text::caption());
            let title_line = text::line_height(title_font.size);
            let words_height = title_line
                + self
                    .subtitle
                    .map_or(0.0, |_| text::line_height(line_font.size));
            let mut y = rect.center().y - words_height * 0.5;
            let title = one_line(painter, self.title, title_font, width);
            painter.galley(
                pos2(words_x, y),
                title,
                color::primary().gamma_multiply(opacity),
            );
            y += title_line;
            if let Some(subtitle) = self.subtitle {
                let line = one_line(painter, subtitle, text::caption(), width);
                painter.galley(
                    pos2(words_x, y),
                    line,
                    color::secondary().gamma_multiply(opacity),
                );
            }
        }

        state::cursor(ui, response, CursorIcon::PointingHand)
    }
}
