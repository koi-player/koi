//! Key combo: a keyboard shortcut as key caps, one a key held ("Ctrl"
//! "Shift" "F"), as System Settings shows one. Pressing it is the caller's
//! to answer (wait for a new shortcut). [`KeyCombo::recording`] is it
//! waiting for keys, ringed in the accent; [`KeyCombo::clash`] marks it in
//! red, for a shortcut another command has too.

use eframe::egui::{self, CursorIcon, Rect, Response, Role, Vec2, Widget, WidgetInfo};

use crate::ui::label;
use crate::ui::material::{self, Body};
use crate::ui::state::{self, Interaction};
use crate::ui::tokens::{Size, color, key_combo, text};

/// `ui.add(KeyCombo::new(&["Ctrl", "F"], "Quick search: Ctrl+F"))`.
#[must_use = "a KeyCombo does nothing until it is added to a Ui"]
pub struct KeyCombo<'a> {
    caps: &'a [&'a str],
    name: &'a str,
    recording: bool,
    clash: bool,
}

impl<'a> KeyCombo<'a> {
    /// `caps` are the keys, in the order they are held; `name` is what a
    /// screen reader (and a test) finds it by.
    pub fn new(caps: &'a [&'a str], name: &'a str) -> Self {
        Self {
            caps,
            name,
            recording: false,
            clash: false,
        }
    }

    /// Waiting for keys: one field saying so, in place of the caps.
    pub fn recording(mut self, recording: bool) -> Self {
        self.recording = recording;
        self
    }

    /// In red: another command has this shortcut too.
    pub fn clash(mut self, clash: bool) -> Self {
        self.clash = clash;
        self
    }
}

/// What the field says while it waits for keys.
pub const RECORDING: &str = "Type shortcut";

impl Widget for KeyCombo<'_> {
    fn ui(self, ui: &mut egui::Ui) -> Response {
        let font = text::control(Size::Small.text());
        let caps: &[&str] = if self.recording {
            &[RECORDING]
        } else {
            self.caps
        };
        let widths: Vec<f32> = caps
            .iter()
            .map(|cap| {
                (label::measure(ui, cap, font.clone()).x + 2.0 * key_combo::PAD).max(key_combo::CAP)
            })
            .collect();
        let width = widths.iter().map(|w| w + key_combo::GAP).sum::<f32>() - key_combo::GAP;
        let size = Vec2::new(width.max(0.0), key_combo::CAP);
        let (rect, response) = state::pressable(ui, size);
        let enabled = ui.is_enabled();
        let name = self.name;
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, name));
        let ix = Interaction::track_pressable(ui, response.id, rect, &response);

        if ui.is_rect_visible(rect.expand(4.0)) {
            let painter = ui.painter();
            let whole = Body {
                rect: rect.expand(key_combo::HOVER_PAD),
                radius: key_combo::RADIUS + key_combo::HOVER_PAD,
            };
            let hover = 26.0 * ix.hover + 22.0 * ix.press.clamp(0.0, 1.0);
            if hover > 0.5 {
                painter.rect_filled(
                    whole.rect,
                    whole.radius,
                    color::wash(material::to_u8(hover)),
                );
            }
            let (edge, ink) = if self.recording {
                (color::ACCENT, color::secondary())
            } else if self.clash {
                (color::DESTRUCTIVE, color::DESTRUCTIVE)
            } else {
                (color::separator(), color::primary())
            };
            let ink = ink.gamma_multiply(ix.opacity());
            let mut x = rect.left();
            for (cap, width) in caps.iter().zip(widths) {
                let cap_rect =
                    Rect::from_min_size(egui::pos2(x, rect.top()), Vec2::new(width, rect.height()));
                // A key's lower edge, so it reads as a key rather than a tag.
                painter.rect_filled(
                    cap_rect.translate(Vec2::new(0.0, key_combo::DEPTH)),
                    key_combo::RADIUS,
                    color::wash(key_combo::SHADE),
                );
                painter.rect_filled(cap_rect, key_combo::RADIUS, color::wash(key_combo::FILL));
                painter.rect_stroke(
                    cap_rect,
                    key_combo::RADIUS,
                    egui::Stroke::new(key_combo::EDGE, edge),
                    egui::StrokeKind::Inside,
                );
                label::draw_centred_caps(painter, cap_rect.center(), cap, font.clone(), ink);
                x += width + key_combo::GAP;
            }
            material::focus_ring(painter, whole, ix.focus);
        }

        state::cursor(ui, response, CursorIcon::PointingHand)
    }
}
