//! The settings page: the title, and the settings in a group — what the
//! search button opens (features/0013), and what a poster on Home opens
//! (features/0014). The shell draws it (and its way back, in the bar); a
//! change goes to the app to keep in the config.

use eframe::egui::{self, Align2, Rect, UiBuilder, Vec2};

use crate::config::{ItemView, Prefs, SearchButton};
use crate::ui::components::{ListRow, Segmented};
use crate::ui::label;
use crate::ui::tokens::{Size, color, list, settings as tokens, text};
use crate::widgets::icon::lucide;

/// The settings' names, and their choices.
pub(crate) const SEARCH_BUTTON: &str = "The search button opens";
pub(crate) const CHOICES: [&str; 2] = ["Quick search", "Search page"];
pub(crate) const ITEM_VIEW: &str = "Opening an item shows";
pub(crate) const ITEM_CHOICES: [&str; 2] = ["Detail card", "Detail page"];

/// What the page gives back.
#[derive(Debug, Default)]
pub(crate) struct Shown {
    /// The settings, when one changed on this frame.
    pub(crate) prefs: Option<Prefs>,
}

/// Draws the page in `ui`, showing `prefs` as they are now.
pub(crate) fn show(ui: &mut egui::Ui, prefs: Prefs) -> Shown {
    let mut shown = Shown::default();
    let page = ui.max_rect();
    let side = Size::Large.height();

    // A centred column: the title, and the group of settings.
    let width = tokens::WIDTH.min(page.width());
    let column = Rect::from_min_size(
        egui::pos2(page.center().x - width * 0.5, page.top()),
        Vec2::new(width, page.height()),
    );
    let title = egui::pos2(column.left(), column.top() + side * 0.5);
    label::draw(
        ui.painter(),
        title,
        Align2::LEFT_CENTER,
        "Settings",
        text::title(),
        color::TEXT,
    );

    // The rows sit on the page itself: the choices in them are glass, and
    // glass never goes on glass.
    let rows = Rect::from_min_size(
        egui::pos2(column.left(), column.top() + side + tokens::GAP),
        Vec2::new(width, 2.0 * list::ROW_TALL),
    );
    let mut ui = ui.new_child(
        UiBuilder::new()
            .id_salt("settings-rows")
            .max_rect(rows)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    ui.spacing_mut().item_spacing.y = 0.0;
    let mut changed = prefs;

    let mut chosen = usize::from(prefs.search_button == SearchButton::Page);
    if choice(
        &mut ui,
        SEARCH_BUTTON,
        "Right-click it for the other",
        lucide::SEARCH,
        &CHOICES,
        &mut chosen,
    ) {
        changed.search_button = if chosen == 1 {
            SearchButton::Page
        } else {
            SearchButton::Quick
        };
    }
    let mut chosen = usize::from(prefs.item_view == ItemView::Page);
    if choice(
        &mut ui,
        ITEM_VIEW,
        "A card's Enlarge opens the page too",
        lucide::MAXIMIZE_2,
        &ITEM_CHOICES,
        &mut chosen,
    ) {
        changed.item_view = if chosen == 1 {
            ItemView::Page
        } else {
            ItemView::Card
        };
    }
    if changed != prefs {
        shown.prefs = Some(changed);
    }
    shown
}

/// One setting's row: its name, a line under it, and its choices. Returns
/// whether the choice changed.
fn choice(
    ui: &mut egui::Ui,
    name: &str,
    line: &str,
    glyph: char,
    choices: &[&str],
    chosen: &mut usize,
) -> bool {
    let mut changed = false;
    let _ = ListRow::new(name)
        .subtitle(line)
        .icon(glyph)
        .show_with(ui, |ui| {
            changed = ui.add(Segmented::new(chosen, choices, name)).changed();
        });
    changed
}
