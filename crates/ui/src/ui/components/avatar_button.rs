//! Avatar button: a round glass button showing a person — their picture
//! inside the glass's rim, or, until it arrives or when they have none, the
//! first letter of their name. It opens what belongs to them (the account
//! menu). Built as [`IconButton`](super::IconButton) is; only the face
//! differs.

use eframe::egui::{
    self, Color32, CursorIcon, Rect, Response, Role, TextureId, Vec2, Widget, WidgetInfo,
};

use crate::ui::label;
use crate::ui::material::{self, Glass, Liquid};
use crate::ui::state::{self, Interaction};
use crate::ui::tokens::{Size, color, splash, text};

/// A round glass button with someone's picture or initial.
/// `ui.add(AvatarButton::new("Alex", "Account").picture(texture))`.
///
/// The label is what a screen reader and a test know it by; the name gives
/// the initial.
#[must_use = "an AvatarButton does nothing until it is added to a Ui"]
pub struct AvatarButton<'a> {
    name: &'a str,
    label: &'a str,
    picture: Option<(TextureId, Vec2)>,
    size: Size,
    glass: Glass,
    plain: bool,
}

impl<'a> AvatarButton<'a> {
    pub fn new(name: &'a str, label: &'a str) -> Self {
        Self {
            name,
            label,
            picture: None,
            size: Size::default(),
            glass: Glass::Regular,
            plain: false,
        }
    }

    /// For a button on a toolbar's glass: no glass of its own, and no
    /// light of its own either — the toolbar answers for the group
    /// (`toolbar::GlassGroup`). The picture fills its round.
    pub fn plain(mut self) -> Self {
        self.plain = true;
        self
    }

    /// The glass it is made of: [`Glass::Regular`], or [`Glass::Clear`]
    /// over a picture.
    pub fn glass(mut self, glass: Glass) -> Self {
        self.glass = glass;
        self
    }

    /// The picture: its texture and its size in pixels. Any shape; the
    /// middle square of it is shown.
    pub fn picture(mut self, picture: Option<(TextureId, Vec2)>) -> Self {
        self.picture = picture;
        self
    }

    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }
}

/// The letter shown without a picture: the name's first, in capitals — or
/// none for a nameless user.
fn initial(name: &str) -> String {
    name.trim()
        .chars()
        .next()
        .map_or_default(|first| first.to_uppercase().collect())
}

/// A person's face in the round `disc`, not a button: their picture, or the
/// first letter of `name` on a faint round. What a list row and the account
/// menu show for an account.
pub fn face(
    painter: &egui::Painter,
    disc: Rect,
    name: &str,
    picture: Option<(TextureId, Vec2)>,
    opacity: f32,
) {
    if let Some((texture, size)) = picture {
        painter.add(
            egui::epaint::RectShape::filled(
                disc,
                disc.width() * 0.5,
                Color32::WHITE.gamma_multiply(opacity),
            )
            .with_texture(texture, crate::widgets::shapes::middle_square(size)),
        );
    } else {
        painter.circle_filled(
            disc.center(),
            disc.width() * 0.5,
            color::track().gamma_multiply(opacity),
        );
        label::draw_centred_ink(
            painter,
            disc.center(),
            &initial(name),
            text::control(disc.width() * 0.5),
            color::primary().gamma_multiply(opacity),
        );
    }
}

impl Widget for AvatarButton<'_> {
    fn ui(self, ui: &mut egui::Ui) -> Response {
        let side = self.size.height();
        let (rect, response) = state::pressable(ui, Vec2::splat(side));
        let enabled = ui.is_enabled();
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, self.label));
        let id = response.id;
        let ix = Interaction::track_pressable(ui, id, rect, &response);

        if ui.is_rect_visible(rect.expand(16.0)) {
            let body = if self.plain {
                super::button::plain_body(ui, rect, &ix)
            } else {
                Liquid::new(self.glass).paint(ui, id, rect, &ix)
            };
            let painter = ui.painter();
            let opacity = ix.opacity();
            if let Some((texture, size)) = self.picture {
                // Inside the glass's rim, as the splash's badge has it.
                let inset = if self.plain {
                    0.0
                } else {
                    splash::AVATAR_INSET
                };
                let disc_side = body.rect.width() - 2.0 * inset;
                let disc = Rect::from_center_size(body.rect.center(), Vec2::splat(disc_side));
                painter.add(
                    egui::epaint::RectShape::filled(
                        disc,
                        disc_side * 0.5,
                        Color32::WHITE.gamma_multiply(opacity),
                    )
                    .with_texture(texture, crate::widgets::shapes::middle_square(size)),
                );
            } else {
                // Plain, on a toolbar: a faint round, so it reads as a
                // person's button and not a stray letter.
                if self.plain {
                    painter.circle_filled(
                        body.rect.center(),
                        body.rect.width() * 0.5,
                        color::track().gamma_multiply(opacity),
                    );
                }
                // Centred by its ink: by its line box, a capital sat low.
                label::draw_centred_ink(
                    painter,
                    body.rect.center(),
                    &initial(self.name),
                    text::control(self.size.text()),
                    color::primary().gamma_multiply(opacity),
                );
            }
            material::focus_ring(painter, body, ix.focus);
        }

        state::cursor(ui, response, CursorIcon::PointingHand)
    }
}
