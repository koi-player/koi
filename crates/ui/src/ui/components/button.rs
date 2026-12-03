//! Button: a label, optionally with an icon, that does something at once.

use eframe::egui::{self, Align2, CursorIcon, Response, Role, Vec2, Widget, WidgetInfo};

use crate::ui::label;
use crate::ui::material::{self, Body, CAPSULE, Glass, Liquid};
use crate::ui::motion;
use crate::ui::state::{self, Interaction};
use crate::ui::tokens::{Size, color, text};
use crate::widgets::icon;

/// What a button is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Kind {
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

/// A button, made as one of its kinds:
/// `ui.add(Button::prominent("Play").icon(icon::lucide::PLAY))`. Each kind
/// comes at the size it is mostly used at; `size` is for the exceptions.
#[must_use = "a Button does nothing until it is added to a Ui"]
pub struct Button<'a> {
    label: &'a str,
    /// What it is called for tests and screen readers, when its words
    /// alone don't tell it from its neighbours; the label otherwise.
    name: Option<&'a str>,
    icon: Option<char>,
    /// A slash across the icon: the action it stands for, not done.
    struck: bool,
    kind: Kind,
    size: Size,
    min_width: f32,
}

impl<'a> Button<'a> {
    fn made(label: &'a str, kind: Kind, size: Size) -> Self {
        Self {
            label,
            name: None,
            icon: None,
            struck: false,
            kind,
            size,
            min_width: 0.0,
        }
    }

    /// Glass, medium: a button over artwork or video, or one of a few.
    pub fn glass(label: &'a str) -> Self {
        Self::made(label, Kind::Glass, Size::Medium)
    }

    /// Solid and bright, large: the one main action of a view (Play).
    pub fn prominent(label: &'a str) -> Self {
        Self::made(label, Kind::Prominent, Size::Large)
    }

    /// Accent-tinted glass, medium: a main action that stays glass.
    pub fn tinted(label: &'a str) -> Self {
        Self::made(label, Kind::Tinted, Size::Medium)
    }

    /// No body until hovered, small: a quiet action in a row or a list.
    pub fn plain(label: &'a str) -> Self {
        Self::made(label, Kind::Plain, Size::Small)
    }

    /// A button of `kind`, for a caller that is handed the kind (a dialog's
    /// row of answers).
    pub fn of(label: &'a str, kind: Kind) -> Self {
        match kind {
            Kind::Glass => Self::glass(label),
            Kind::Prominent => Self::prominent(label),
            Kind::Tinted => Self::tinted(label),
            Kind::Plain => Self::plain(label),
        }
    }

    /// A leading icon (a Lucide glyph).
    pub fn icon(mut self, icon: char) -> Self {
        self.icon = Some(icon);
        self
    }

    /// The icon with a slash across it, as Lucide's "-off" icons have —
    /// for an icon that has no "-off" of its own ("don't skip").
    pub fn struck(mut self) -> Self {
        self.struck = true;
        self
    }

    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// Named `name` rather than by its words, for tests and screen
    /// readers: one of several alike, such as a Sign out in each row of a
    /// list ("Sign out Living room TV").
    pub fn named(mut self, name: &'a str) -> Self {
        self.name = Some(name);
        self
    }

    /// The button is at least this wide.
    pub fn min_width(mut self, width: f32) -> Self {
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
        let icon_width = self
            .icon
            .map_or(0.0, |_| self.size.worded_icon() + ICON_GAP);
        let content_width = label_size.x + icon_width;
        let height = self.size.worded_height();
        let width = (content_width + 2.0 * self.size.pad_x())
            .max(self.min_width)
            .max(height);

        let (rect, response) = state::pressable(ui, Vec2::new(width, height));
        let enabled = ui.is_enabled();
        let name = self.name.unwrap_or(self.label);
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, name));
        let id = response.id;
        let ix = Interaction::track_pressable(ui, id, rect, &response);

        if ui.is_rect_visible(rect.expand(16.0)) {
            let body = match self.kind {
                Kind::Glass => Liquid::new(Glass::Regular).paint(ui, id, rect, &ix),
                Kind::Tinted => Liquid::new(Glass::Regular)
                    .tint(color::ACCENT)
                    .paint(ui, id, rect, &ix),
                Kind::Prominent => material::solid(ui, rect, CAPSULE, color::prominent(), &ix),
                Kind::Plain => plain_body(ui, rect, &ix),
            };
            let painter = ui.painter();
            material::focus_ring(painter, body, ix.focus);

            let ink = match self.kind {
                Kind::Prominent => color::on_prominent(),
                _ => color::primary(),
            }
            .gamma_multiply(ix.opacity());
            let centre = body.rect.center();
            let mut x = centre.x - content_width * 0.5;
            if let Some(glyph) = self.icon {
                label::draw(
                    painter,
                    egui::pos2(x, centre.y),
                    Align2::LEFT_CENTER,
                    &glyph.to_string(),
                    icon::font(self.size.worded_icon()),
                    ink,
                );
                if self.struck {
                    // Corner to corner, a little inside the glyph's box, as
                    // thick as Lucide's own strokes (2 of 24).
                    let side = self.size.worded_icon();
                    let inset = side * 0.1;
                    painter.line_segment(
                        [
                            egui::pos2(x + inset, centre.y - side * 0.5 + inset),
                            egui::pos2(x + side - inset, centre.y + side * 0.5 - inset),
                        ],
                        egui::Stroke::new(side / 12.0, ink),
                    );
                }
                x += icon_width;
            }
            if self.icon.is_none() {
                // Words alone: centred by their ink and capitals, not by the
                // line box.
                label::draw_centred_caps(painter, centre, self.label, font, ink);
            } else {
                label::draw(
                    painter,
                    egui::pos2(x, centre.y),
                    Align2::LEFT_CENTER,
                    self.label,
                    font,
                    ink,
                );
            }
        }

        state::cursor(ui, response, CursorIcon::PointingHand)
    }
}

/// A plain button's body: nothing at rest, a faint fill under the pointer.
pub(super) fn plain_body(ui: &egui::Ui, rect: egui::Rect, ix: &Interaction) -> Body {
    let body_rect = material::deform(rect, ix, motion::elasticity(ui.ctx()));
    let body = Body {
        rect: body_rect,
        radius: body_rect.height() * 0.5,
    };
    // On a toolbar or a pill: the glass answers for the group as a whole.
    if super::toolbar::in_group(ui.ctx(), ui.layer_id(), ix) {
        return body;
    }
    let strength = 26.0 * ix.hover + 22.0 * ix.press.clamp(0.0, 1.0);
    if strength > 0.5 {
        ui.painter().rect_filled(
            body.rect,
            body.radius,
            color::wash(material::to_u8(strength)),
        );
    }
    body
}
