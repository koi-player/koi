//! The settings page: the title, and the settings in a group — what the
//! search button opens (features/0013), what a poster on Home opens
//! (features/0014), and how frosted the glass is (features/0016). The shell
//! draws it (and its way back, in the bar); a change goes to the app to
//! keep in the config.

use eframe::egui::{self, Align2, Rect, UiBuilder, Vec2};

use api::releases::Channel;

use crate::config::{ItemView, Prefs, SearchButton};
use crate::segments::SkipMode;
use crate::ui::components::{ListRow, Segmented, Slider};
use crate::ui::label;
use crate::ui::material;
use crate::ui::tokens::{Size, color, list, settings as tokens, text};
use crate::widgets::icon::lucide;

/// The settings' names, and their choices.
pub(crate) const SEARCH_BUTTON: &str = "The search button opens";
pub(crate) const CHOICES: [&str; 2] = ["Quick search", "Search page"];
pub(crate) const ITEM_VIEW: &str = "Opening an item shows";
pub(crate) const ITEM_CHOICES: [&str; 2] = ["Detail card", "Detail page"];
pub(crate) const GLASS: &str = "Glass";
pub(crate) const SKIP: &str = "Skipping";
pub(crate) const SKIP_CHOICES: [&str; 3] = ["Button", "Automatic", "Never"];
pub(crate) const UPDATES: &str = "Updates";
pub(crate) const UPDATE_CHOICES: [&str; 2] = ["Stable", "Beta"];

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
        Vec2::new(width, 5.0 * list::ROW_TALL),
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
    let mut chosen = match prefs.skip {
        SkipMode::Ask => 0,
        SkipMode::Auto => 1,
        SkipMode::Off => 2,
    };
    if choice(
        &mut ui,
        SKIP,
        "Intros, recaps and credits",
        lucide::SKIP_FORWARD,
        &SKIP_CHOICES,
        &mut chosen,
    ) {
        changed.skip = match chosen {
            1 => SkipMode::Auto,
            2 => SkipMode::Off,
            _ => SkipMode::Ask,
        };
    }
    if let Some(glass) = glass(&mut ui) {
        changed.glass = glass;
    }
    if let Some(updates) = updates(&mut ui, prefs.updates) {
        changed.updates = updates;
    }
    if changed != prefs {
        shown.prefs = Some(changed);
    }
    shown
}

/// The updates row: Stable or Beta. Moving to Beta updates at once to the
/// newest beta; back to Stable, nothing older than what is installed is ever
/// installed — it waits for the next release (owner, 2026-11-29: a downgrade
/// might not be compatible, so it is done by hand). The new channel, when
/// it changed.
fn updates(ui: &mut egui::Ui, now: Channel) -> Option<Channel> {
    let mut chosen = usize::from(now == Channel::Beta);
    let line = if now == Channel::Beta {
        "Nightly builds of what's in progress. Back to Stable waits for its next release"
    } else {
        "Finished releases. Beta also gets nightly builds of what's in progress"
    };
    choice(
        ui,
        UPDATES,
        line,
        lucide::DOWNLOAD,
        &UPDATE_CHOICES,
        &mut chosen,
    )
    .then_some(if chosen == 1 {
        Channel::Beta
    } else {
        Channel::Stable
    })
}

/// The glass setting's row: a slider from clear to frosted. The glass
/// follows it as it moves; the new amount (of 100) is given back once, when
/// the slider is let go, so the config is not written on every frame of a
/// drag.
fn glass(ui: &mut egui::Ui) -> Option<u8> {
    let ctx = ui.ctx().clone();
    let mut amount = material::glassiness(&ctx);
    // With the system's transparency effects off the glass is frosted
    // whatever this says (`ui::material::system`): say so.
    let line = if material::system::transparency() {
        "From clear to frosted"
    } else {
        "Frosted while the system's transparency effects are off"
    };
    let mut moved = false;
    let _ = ListRow::new(GLASS)
        .subtitle(line)
        .icon(lucide::BLEND)
        .show_with(ui, |ui| {
            moved = ui
                .add(Slider::new(&mut amount, 0.0..=1.0, GLASS).width(tokens::SLIDER))
                .changed();
        });
    if moved {
        material::set_glassiness(&ctx, amount);
    }
    let waiting = ui.scope_id().with("glass moved, not yet kept");
    let unkept = moved || ui.data(|d| d.get_temp::<bool>(waiting)).unwrap_or(false);
    let held = ui.input(|i| i.pointer.any_down());
    if unkept && !held {
        ui.data_mut(|d| d.remove::<bool>(waiting));
        Some(material::to_u8(amount * 100.0))
    } else {
        if unkept {
            ui.data_mut(|d| d.insert_temp(waiting, true));
        }
        None
    }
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
