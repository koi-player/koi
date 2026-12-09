//! The equalizer's curve: the bands as a line over a grid of decibels and
//! frequencies, with a handle on each band to drag up or down. A double
//! click sets a band back to 0; with keyboard focus on a handle, the up and
//! down arrows move it a decibel at a time. A new shape (a preset chosen)
//! glides to its place rather than jumping.

use eframe::egui::{
    self, Align2, Color32, CursorIcon, Key, Pos2, Rect, Sense, Shape, Stroke, WidgetInfo, pos2,
    vec2,
};

use crate::config::EQ_BANDS;
use crate::player::{EQ_FREQUENCIES, EQ_MOST};
use crate::ui::state::Interaction;
use crate::ui::tokens::{color, list, text};
use crate::ui::{label, material, motion};

/// The panel's height, and the room its labels take: decibels to the
/// left, frequencies under it.
const HEIGHT: f32 = 168.0;
const LEFT: f32 = 44.0;
const BOTTOM: f32 = 22.0;
const TOP: f32 = 14.0;
/// The frequencies at the panel's ends, a little beyond the outer bands
/// so their handles aren't on the edge.
const LOWEST: f32 = 40.0;
const HIGHEST: f32 = 18_000.0;
/// A handle's radius: solid at rest, and the glass lens it lifts into
/// while held, as a slider's thumb does, large enough to see the line
/// through it.
const HANDLE: f32 = 8.0;
const HANDLE_HELD: f32 = 15.0;
/// How wide a band's grip is: the column around its handle.
const GRIP: f32 = 44.0;
/// How long a new shape takes to glide into place, in seconds.
const GLIDE: f32 = 0.25;
/// How many points the line is drawn through.
const SAMPLES: usize = 160;

/// The curve, a band's width of room on each side, taking the group's
/// width. `name` names the handles ("Equalizer 60 Hz"). Whether a band
/// moved.
pub(super) fn show(ui: &mut egui::Ui, name: &str, gains: &mut [i8; EQ_BANDS]) -> bool {
    let width = ui.available_width() - 2.0 * list::PAD_X;
    let mut moved = false;
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.add_space(list::PAD_X);
        let (rect, _) = ui.allocate_exact_size(vec2(width, HEIGHT), Sense::hover());
        moved = draw(ui, rect, name, gains);
    });
    ui.add_space(10.0);
    moved
}

/// Where things are on the panel.
struct Plot {
    rect: Rect,
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "frequencies, decibels and points, all small"
)]
impl Plot {
    fn x(&self, frequency: f32) -> f32 {
        let along = (frequency / LOWEST).ln() / (HIGHEST / LOWEST).ln();
        self.rect.left() + self.rect.width() * along
    }

    fn y(&self, gain: f32) -> f32 {
        self.rect.center().y - gain / f32::from(EQ_MOST) * self.rect.height() * 0.5
    }

    /// The whole decibel under `y`, within the range.
    fn gain(&self, y: f32) -> i8 {
        let most = f32::from(EQ_MOST);
        let gain = (self.rect.center().y - y) / (self.rect.height() * 0.5) * most;
        gain.round().clamp(-most, most) as i8
    }
}

#[allow(
    clippy::cast_precision_loss,
    reason = "frequencies and a handful of samples"
)]
fn draw(ui: &mut egui::Ui, rect: Rect, name: &str, gains: &mut [i8; EQ_BANDS]) -> bool {
    let plot = Plot {
        rect: Rect::from_min_max(
            pos2(rect.left() + LEFT, rect.top() + TOP),
            pos2(rect.right() - HANDLE_HELD, rect.bottom() - BOTTOM),
        ),
    };
    let id = ui.scope_id().with("equalizer-curve");
    let mut moved = false;
    let mut shown = [0.0_f32; EQ_BANDS];
    let mut handles: [Option<Interaction>; EQ_BANDS] = [None; EQ_BANDS];
    for (at, frequency) in EQ_FREQUENCIES.iter().enumerate() {
        let x = plot.x(*frequency as f32);
        let grip = Rect::from_center_size(
            pos2(x, plot.rect.center().y),
            vec2(GRIP, plot.rect.height() + 2.0 * HANDLE_HELD),
        );
        let response = ui.interact(grip, id.with(at), Sense::click_and_drag());
        let band = band_name(*frequency);
        response.widget_info(|| {
            WidgetInfo::slider(
                ui.is_enabled(),
                f64::from(gains[at]),
                format!("{name} {band}"),
            )
        });
        let mut gain = gains[at];
        if (response.dragged() || response.drag_started())
            && let Some(at) = response.interact_pointer_pos()
        {
            gain = plot.gain(at.y);
        }
        if response.double_clicked() {
            gain = 0;
        }
        if response.has_focus() {
            // The arrows move the band, not keyboard focus to a neighbour.
            crate::ui::state::keep_arrows(ui, id.with(at), true);
            let (up, down) =
                ui.input(|i| (i.key_pressed(Key::ArrowUp), i.key_pressed(Key::ArrowDown)));
            if up {
                gain = gain.saturating_add(1).min(EQ_MOST);
            }
            if down {
                gain = gain.saturating_sub(1).max(-EQ_MOST);
            }
        }
        if gain != gains[at] {
            gains[at] = gain;
            moved = true;
        }
        if response.hovered() && ui.is_enabled() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
        }
        let held = response.dragged() || response.is_pointer_button_down_on();
        handles[at] = Some(Interaction::track(ui, id.with(at), grip, &response));
        // A held handle follows the pointer at once; anything else glides.
        let glide = if held { 0.0 } else { GLIDE };
        shown[at] =
            ui.ctx()
                .animate_value_with_time(id.with(("shown", at)), f32::from(gains[at]), glide);
    }
    if ui.is_rect_visible(rect) {
        paint(ui, &plot, rect, &shown, &handles);
        handles_on(ui, id, &plot, &shown, &handles);
    }
    moved
}

/// A band's name: "60 Hz", "1 kHz".
fn band_name(frequency: u32) -> String {
    if frequency >= 1000 {
        format!("{} kHz", frequency / 1000)
    } else {
        format!("{frequency} Hz")
    }
}

/// The wash between the line through `points` and 0 (at `zero`), as one
/// mesh: a strip of triangles from each point down (or up) to 0. Not
/// polygons: egui feathers a polygon's edges by the order of its corners,
/// and a stretch below 0 has them the other way round, which drew stray
/// lines while a band glided back to 0.
fn wash(points: &[Pos2], zero: f32, accent: Color32) -> egui::Mesh {
    let tint = accent.gamma_multiply(0.16);
    let mut mesh = egui::Mesh::default();
    for point in points {
        mesh.colored_vertex(*point, tint);
        mesh.colored_vertex(pos2(point.x, zero), tint);
    }
    #[allow(clippy::cast_possible_truncation, reason = "a few hundred points")]
    let count = points.len() as u32;
    for at in 1..count {
        let (line, base) = (2 * at, 2 * at + 1);
        let (line_before, base_before) = (line - 2, base - 2);
        mesh.add_triangle(line_before, base_before, line);
        mesh.add_triangle(line, base_before, base);
    }
    mesh
}

/// A gain as shown over its handle: "+4 dB", "0 dB", "−3 dB".
fn decibels(gain: f32) -> String {
    #[allow(clippy::cast_possible_truncation, reason = "within ±12")]
    let gain = gain.round() as i32;
    match gain {
        g if g > 0 => format!("+{g} dB"),
        g if g < 0 => format!("\u{2212}{} dB", g.unsigned_abs()),
        _ => "0 dB".to_owned(),
    }
}

/// The height of the line at `x`: through every handle, eased between
/// neighbours (half a cosine, so it never overshoots a handle), level
/// beyond the outer two.
fn level_at(plot: &Plot, shown: &[f32; EQ_BANDS], x: f32) -> f32 {
    #[allow(clippy::cast_precision_loss, reason = "a few frequencies")]
    let xs = EQ_FREQUENCIES.map(|f| plot.x(f as f32));
    if x <= xs[0] {
        return shown[0];
    }
    for at in 1..EQ_BANDS {
        if x <= xs[at] {
            let t = (x - xs[at - 1]) / (xs[at] - xs[at - 1]);
            let eased = (1.0 - (t * std::f32::consts::PI).cos()) * 0.5;
            return shown[at - 1] + (shown[at] - shown[at - 1]) * eased;
        }
    }
    shown[EQ_BANDS - 1]
}

fn paint(
    ui: &egui::Ui,
    plot: &Plot,
    rect: Rect,
    shown: &[f32; EQ_BANDS],
    handles: &[Option<Interaction>; EQ_BANDS],
) {
    let painter = ui.painter();
    let enabled = ui.is_enabled();
    let accent = if enabled {
        color::ACCENT
    } else {
        color::tertiary()
    };
    let small = text::caption();
    // The grid: every 6 dB, 0 a little stronger, each named at the left.
    for gain in [-12_i8, -6, 0, 6, 12] {
        let y = plot.y(f32::from(gain));
        let ink = if gain == 0 {
            color::tertiary()
        } else {
            color::separator()
        };
        painter.hline(plot.rect.x_range(), y, Stroke::new(1.0, ink));
        let words = match gain {
            g if g > 0 => format!("+{g}"),
            g if g < 0 => format!("\u{2212}{}", g.unsigned_abs()),
            _ => "0 dB".to_owned(),
        };
        label::draw(
            painter,
            pos2(plot.rect.left() - 8.0, y),
            Align2::RIGHT_CENTER,
            &words,
            small.clone(),
            color::tertiary(),
        );
    }
    // Each band's frequency under it.
    for frequency in EQ_FREQUENCIES {
        #[allow(clippy::cast_precision_loss, reason = "a frequency")]
        let x = plot.x(frequency as f32);
        let short = if frequency >= 1000 {
            format!("{}k", frequency / 1000)
        } else {
            frequency.to_string()
        };
        label::draw(
            painter,
            pos2(x, rect.bottom() - 4.0),
            Align2::CENTER_BOTTOM,
            &short,
            small.clone(),
            color::tertiary(),
        );
    }
    // The line, and a wash between it and 0, so a lift and a cut read at
    // a glance.
    #[allow(clippy::cast_precision_loss, reason = "a few hundred samples")]
    let points: Vec<Pos2> = (0..=SAMPLES)
        .map(|n| {
            let x = plot.rect.left() + plot.rect.width() * n as f32 / SAMPLES as f32;
            pos2(x, plot.y(level_at(plot, shown, x)))
        })
        .collect();
    painter.add(Shape::mesh(wash(&points, plot.y(0.0), accent)));
    painter.add(Shape::line(points, Stroke::new(2.5, accent)));
    // The handles' solid part, under the lenses: white, as a slider's thumb
    // is, so a handle reads as something to take hold of.
    for (at, ix) in handles.iter().enumerate() {
        let Some(ix) = ix else { continue };
        let (_, knob, lifted) = handle(ui, plot, shown, at, ix);
        material::knob_fill(painter, knob, material::CAPSULE, lifted, color::KNOB, ix);
    }
}

/// Where a handle is, its size this frame, and how far it has lifted into
/// glass: held, it grows into a lens as a slider's thumb does.
fn handle(
    ui: &egui::Ui,
    plot: &Plot,
    shown: &[f32; EQ_BANDS],
    at: usize,
    ix: &Interaction,
) -> (Pos2, Rect, f32) {
    #[allow(clippy::cast_precision_loss, reason = "a frequency")]
    let centre = pos2(plot.x(EQ_FREQUENCIES[at] as f32), plot.y(shown[at]));
    let lifted = ix.press.clamp(0.0, 1.0);
    let grow = lifted * motion::elasticity(ui.ctx());
    let radius = HANDLE + (HANDLE_HELD - HANDLE) * grow;
    (
        centre,
        Rect::from_center_size(centre, vec2(radius, radius) * 2.0),
        lifted,
    )
}

/// The handles' glass, over the line so it shows through them bent, and
/// the value over the one under the pointer, held or focused.
fn handles_on(
    ui: &mut egui::Ui,
    id: egui::Id,
    plot: &Plot,
    shown: &[f32; EQ_BANDS],
    handles: &[Option<Interaction>; EQ_BANDS],
) {
    for (at, ix) in handles.iter().enumerate() {
        let Some(ix) = ix else { continue };
        let (centre, knob, lifted) = handle(ui, plot, shown, at, ix);
        // The pointer as the lens sees it: from its own centre, not the
        // band's column's.
        let grip_centre = pos2(centre.x, plot.rect.center().y);
        let lens_ix = Interaction {
            pointer: ix.pointer.map(|p| p - (centre - grip_centre)),
            ..*ix
        };
        let body = material::knob_lens(
            ui,
            id.with(("lens", at)),
            knob,
            material::CAPSULE,
            lifted,
            &lens_ix,
        );
        material::focus_ring(ui.painter(), body, ix.focus);
        if ui.is_enabled() && (ix.hover > 0.5 || lifted > 0.05 || ix.focus > 0.5) {
            label::draw(
                ui.painter(),
                pos2(centre.x, knob.top() - 6.0),
                Align2::CENTER_BOTTOM,
                &decibels(shown[at]),
                text::caption(),
                color::primary(),
            );
        }
    }
}
