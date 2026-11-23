//! Button: a label, optionally with an icon, that does something at once.

use eframe::egui::{self, Align2, CursorIcon, Response, Role, Sense, Vec2, Widget, WidgetInfo};

use crate::ui::label;
use crate::ui::material::{self, Body, CAPSULE, Glass, Liquid};
use crate::ui::motion;
use crate::ui::state::Interaction;
use crate::ui::tokens::{Size, color, text};
use crate::widgets::{icon, shapes};

/// What a button is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum Kind {
    /// Liquid Glass — for a button floating over artwork or video.
    #[default]
    Glass,
    /// Solid and bright — the one main action of a view.
    Prominent,
    /// Accent-tinted glass — a primary action that should stay glass.
    Tinted,
    /// No body until hovered — for quiet actions and lists of links.
    Plain,
}

impl Kind {
    pub(crate) const ALL: [Self; 4] = [Self::Glass, Self::Prominent, Self::Tinted, Self::Plain];

    #[must_use]
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Glass => "glass",
            Self::Prominent => "prominent",
            Self::Tinted => "tinted",
            Self::Plain => "plain",
        }
    }
}

/// A button. `ui.add(Button::new("Play").icon(icon::lucide::PLAY))`.
#[must_use = "a Button does nothing until it is added to a Ui"]
pub(crate) struct Button<'a> {
    label: &'a str,
    icon: Option<char>,
    kind: Kind,
    size: Size,
    min_width: f32,
}

impl<'a> Button<'a> {
    pub(crate) fn new(label: &'a str) -> Self {
        Self {
            label,
            icon: None,
            kind: Kind::default(),
            size: Size::default(),
            min_width: 0.0,
        }
    }

    /// A leading icon (a Lucide glyph).
    pub(crate) fn icon(mut self, icon: char) -> Self {
        self.icon = Some(icon);
        self
    }

    pub(crate) fn kind(mut self, kind: Kind) -> Self {
        self.kind = kind;
        self
    }

    pub(crate) fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// The button is at least this wide.
    pub(crate) fn min_width(mut self, width: f32) -> Self {
        self.min_width = width;
        self
    }
}

/// Gap between a leading icon and the label.
const ICON_GAP: f32 = 7.0;

impl Widget for Button<'_> {
    fn ui(self, ui: &mut egui::Ui) -> Response {
        let font = text::control(self.size.text());
        let label_size = label::measure(ui, self.label, font.clone());
        let icon_width = self.icon.map_or(0.0, |_| self.size.icon() + ICON_GAP);
        let content_width = label_size.x + icon_width;
        let height = self.size.height();
        let width = (content_width + 2.0 * self.size.pad_x())
            .max(self.min_width)
            .max(height);

        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
        let enabled = ui.is_enabled();
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, self.label));
        let id = response.id;
        let ix = Interaction::track(ui, id, rect, &response);

        if ui.is_rect_visible(rect.expand(16.0)) {
            let body = match self.kind {
                Kind::Glass => Liquid::new(Glass::Control).paint(ui, id, rect, &ix),
                Kind::Tinted => Liquid::new(Glass::Control)
                    .tint(color::ACCENT)
                    .paint(ui, id, rect, &ix),
                Kind::Prominent => material::solid(ui, rect, CAPSULE, color::PROMINENT, &ix, true),
                Kind::Plain => plain_body(ui, rect, &ix),
            };
            let painter = ui.painter();
            material::focus_ring(painter, body, ix.focus);

            let on_glass = matches!(self.kind, Kind::Glass | Kind::Tinted);
            let ink = match self.kind {
                Kind::Prominent => color::TEXT_ON_PROMINENT,
                _ => color::TEXT,
            }
            .gamma_multiply(ix.opacity());
            let centre = body.rect.center();
            let mut x = centre.x - content_width * 0.5;
            if let Some(glyph) = self.icon {
                let glyph = glyph.to_string();
                let icon_font = icon::font(self.size.icon());
                let pos = egui::pos2(x, centre.y);
                if on_glass {
                    label::draw_on_glass(
                        painter,
                        pos,
                        Align2::LEFT_CENTER,
                        &glyph,
                        &icon_font,
                        ink,
                    );
                } else {
                    label::draw(painter, pos, Align2::LEFT_CENTER, &glyph, icon_font, ink);
                }
                x += icon_width;
            }
            let pos = egui::pos2(x, centre.y);
            if on_glass {
                label::draw_on_glass(painter, pos, Align2::LEFT_CENTER, self.label, &font, ink);
            } else {
                label::draw(painter, pos, Align2::LEFT_CENTER, self.label, font, ink);
            }
        }

        if enabled {
            response.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            response
        }
    }
}

/// A plain button's body: nothing at rest, a faint fill under the pointer.
fn plain_body(ui: &egui::Ui, rect: egui::Rect, ix: &Interaction) -> Body {
    let body_rect = material::deform(rect, ix, motion::elasticity(ui.ctx()), false);
    let body = Body {
        rect: body_rect,
        radius: body_rect.height() * 0.5,
    };
    let strength = 26.0 * ix.hover + 22.0 * ix.press.clamp(0.0, 1.0);
    if strength > 0.5 {
        shapes::fill_continuous_rect(
            ui.painter(),
            body.rect,
            body.radius,
            egui::Color32::from_white_alpha(material::to_u8(strength)),
        );
    }
    body
}
