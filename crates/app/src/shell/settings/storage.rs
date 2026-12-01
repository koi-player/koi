//! Settings → Storage (features/0027): what Koi keeps on this computer —
//! a bar of the whole, split by kind, then each kind with its size, a way
//! to see its folder, and a way to clear it.

use eframe::egui::{self, Align2, Rect, Sense, Vec2};

use super::{CLEAR, group, note, separator};
use crate::storage::{Ask, Kind, Usage, format_size};
use crate::ui::components::{Button, ButtonKind, IconButton, ListRow};
use crate::ui::label;
use crate::ui::tokens::{Size, color, list, settings as tokens, text};
use crate::widgets::icon::lucide;

/// The name of each kind's folder button: "Show Pictures in its folder".
fn open_name(kind: Kind) -> String {
    format!("Show {} in its folder", kind.name())
}

pub(super) fn show(ui: &mut egui::Ui, usage: &Usage, shown: &mut super::Shown) {
    if *usage == Usage::Unknown {
        shown.storage = Some(Ask::Measure);
    }
    // Downloads only once there is something to show: Koi doesn't download
    // yet, and an always-empty row is only noise.
    let kinds: Vec<Kind> = Kind::ALL
        .into_iter()
        .filter(|kind| *kind != Kind::Downloads || usage.of(*kind).is_some_and(|b| b > 0))
        .collect();
    group(ui, None, |ui| whole(ui, usage, &kinds));
    group(ui, Some("What Koi keeps"), |ui| {
        for (n, kind) in kinds.iter().enumerate() {
            if n > 0 {
                separator(ui);
            }
            let bytes = usage.of(*kind);
            let size = bytes.map_or_else(|| "…".to_owned(), format_size);
            let _ = ListRow::new(kind.name())
                .subtitle(kind.line())
                .icon(kind.icon())
                .value(&size)
                .show_with(ui, |ui| {
                    if kind.clearable()
                        && bytes.is_some_and(|b| b > 0)
                        && ui
                            .add(Button::new(CLEAR).kind(ButtonKind::Plain).size(Size::Small))
                            .clicked()
                    {
                        shown.storage = Some(Ask::Clear(*kind));
                    }
                    if bytes.is_some_and(|b| b > 0)
                        && ui
                            .add(
                                IconButton::new(lucide::FOLDER_OPEN, &open_name(*kind))
                                    .size(Size::Small)
                                    .plain(),
                            )
                            .clicked()
                    {
                        shown.storage = Some(Ask::Open(*kind));
                    }
                });
        }
    });
    note(
        ui,
        &format!(
            "Koi keeps up to {} of artwork and removes the oldest first. Clearing is safe: Koi downloads pictures again when it needs them, and nothing on your server changes. Clearing never touches your settings and accounts.",
            format_size(crate::images::DISK_MOST_BYTES)
        ),
    );
    let clearable: u64 = Kind::ALL
        .into_iter()
        .filter(|kind| kind.clearable())
        .filter_map(|kind| usage.of(kind))
        .sum();
    if clearable > 0 {
        group(ui, None, |ui| {
            let line = format!("Remove all pictures and logs ({})", format_size(clearable));
            let _ = ListRow::new("Clear everything")
                .subtitle(&line)
                .icon(lucide::TRASH_2)
                .show_with(ui, |ui| {
                    if ui
                        .add(Button::new("Clear all").kind(ButtonKind::Plain))
                        .clicked()
                    {
                        shown.storage = Some(Ask::ClearAll);
                    }
                });
        });
    }
}

/// The whole: how much in all, and a bar split by kind with a key under it.
/// While it is measured, the same layout as a skeleton — a placeholder for
/// the number, the bar's empty track, the key in grey — so nothing moves
/// when the numbers come.
fn whole(ui: &mut egui::Ui, usage: &Usage, kinds: &[Kind]) {
    let pad = list::PAD_X;
    let width = ui.available_width();
    let title = text::title();
    let (top, _) = ui.allocate_exact_size(
        Vec2::new(width, text::line_height(title.size) + pad),
        Sense::hover(),
    );
    let total = usage.total();
    if let Some(total) = total {
        label::draw(
            ui.painter(),
            egui::pos2(top.left() + pad, top.bottom()),
            Align2::LEFT_BOTTOM,
            &format_size(total),
            title,
            color::TEXT,
        );
    } else {
        let line = text::line_height(title.size);
        let number = Rect::from_min_size(
            egui::pos2(top.left() + pad, top.bottom() - line * 0.85),
            Vec2::new(tokens::STORAGE_SKELETON, line * 0.7),
        );
        ui.painter()
            .rect_filled(number, number.height() * 0.5, color::SEPARATOR);
    }
    let caption = if total.is_some() {
        "used on this computer"
    } else {
        "Measuring…"
    };
    label::draw(
        ui.painter(),
        egui::pos2(top.right() - pad, top.bottom()),
        Align2::RIGHT_BOTTOM,
        caption,
        text::caption(),
        color::TEXT_SECONDARY,
    );
    let total = total.unwrap_or(0);
    ui.add_space(tokens::HEADING_GAP + pad * 0.5);
    let (bar, _) = ui.allocate_exact_size(Vec2::new(width, tokens::STORAGE_BAR), Sense::hover());
    let bar = bar.shrink2(Vec2::new(pad, 0.0));
    let painter = ui.painter();
    painter.rect_filled(bar, tokens::STORAGE_BAR * 0.5, color::SEPARATOR);
    // Each kind its share, at least a sliver so a small one is still seen.
    let mut x = bar.left();
    #[allow(clippy::cast_precision_loss, reason = "a share of a bar")]
    for (kind, ink) in kinds.iter().zip(tokens::STORAGE_INKS) {
        let bytes = usage.of(*kind).unwrap_or(0);
        if bytes == 0 || total == 0 {
            continue;
        }
        let share = (bytes as f32 / total as f32 * bar.width()).max(tokens::STORAGE_SLIVER);
        let right = (x + share).min(bar.right());
        let part = Rect::from_min_max(egui::pos2(x, bar.top()), egui::pos2(right, bar.bottom()));
        painter.rect_filled(part, tokens::STORAGE_BAR * 0.5, ink);
        x = right;
    }
    ui.add_space(tokens::HEADING_GAP + pad * 0.5);
    // The key: a dot and a name for each kind.
    let font = text::caption();
    let (key, _) = ui.allocate_exact_size(
        Vec2::new(width, text::line_height(font.size) + pad),
        Sense::hover(),
    );
    let mut x = key.left() + pad;
    for (kind, ink) in kinds.iter().zip(tokens::STORAGE_INKS) {
        let ink = if usage.total().is_some() {
            ink
        } else {
            color::SEPARATOR
        };
        let dot = egui::pos2(
            x + tokens::STORAGE_DOT,
            key.top() + text::line_height(font.size) * 0.5,
        );
        ui.painter().circle_filled(dot, tokens::STORAGE_DOT, ink);
        let words = label::draw(
            ui.painter(),
            egui::pos2(x + tokens::STORAGE_DOT * 3.0, dot.y),
            Align2::LEFT_CENTER,
            kind.name(),
            font.clone(),
            color::TEXT_SECONDARY,
        );
        x = words.right() + tokens::STORAGE_KEY_GAP;
    }
}
