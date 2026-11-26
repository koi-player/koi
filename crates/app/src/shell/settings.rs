//! The settings page: the title, and the settings in a group — one so far,
//! what the search button opens (features/0013). The shell draws it (and
//! its way back, in the bar); a change goes to the app to keep in the
//! config.

use eframe::egui::{self, Align2, Rect, UiBuilder, Vec2};

use crate::config::SearchButton;
use crate::ui::components::{ListRow, Segmented};
use crate::ui::label;
use crate::ui::tokens::{Size, color, list, settings as tokens, text};
use crate::widgets::icon::lucide;

/// The setting's name, and its two choices.
pub(crate) const SEARCH_BUTTON: &str = "The search button opens";
pub(crate) const CHOICES: [&str; 2] = ["Quick search", "Search page"];

/// What the page gives back.
#[derive(Debug, Default)]
pub(crate) struct Shown {
    /// The search button's setting, changed on this frame.
    pub(crate) search_button: Option<SearchButton>,
}

/// Draws the page in `ui`, showing `search_button` as it is now.
pub(crate) fn show(ui: &mut egui::Ui, search_button: SearchButton) -> Shown {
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

    // The rows sit on the page itself: the choice in them is glass, and
    // glass never goes on glass.
    let rows = Rect::from_min_size(
        egui::pos2(column.left(), column.top() + side + tokens::GAP),
        Vec2::new(width, list::ROW_TALL),
    );
    let mut ui = ui.new_child(UiBuilder::new().id_salt("settings-rows").max_rect(rows));
    let mut chosen = usize::from(search_button == SearchButton::Page);
    let _ = ListRow::new(SEARCH_BUTTON)
        .subtitle("Right-click it for the other")
        .icon(lucide::SEARCH)
        .show_with(&mut ui, |ui| {
            if ui
                .add(Segmented::new(&mut chosen, &CHOICES, SEARCH_BUTTON))
                .changed()
            {
                shown.search_button = Some(if chosen == 1 {
                    SearchButton::Page
                } else {
                    SearchButton::Quick
                });
            }
        });
    shown
}
