//! What is watched, as every card shows it (features/0025).
//!
//! A card carries what the server said when it was loaded (`played`). This
//! is what has happened since: a mark the user just put on, optimistically,
//! before the server answered, or one the server pushed (`UserDataChanged`).
//! Every card asks [`is`] with what it carries, so one change shows on every
//! card of that item at once — Home, the search results, the detail card
//! and the detail page.
//!
//! A button asks for a change with [`toggle`]; the app takes the asks each
//! frame ([`take_asked`]), tells the server, and [`revert`]s the mark if
//! that fails.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use eframe::egui;

#[derive(Debug, Default)]
struct Marks {
    /// Item id → watched, as last changed here or pushed.
    marks: HashMap<String, bool>,
    /// Changes the user asked for, not yet sent to the server.
    asked: Vec<(String, bool)>,
}

type Shared = Arc<Mutex<Marks>>;

/// This window's marks: kept in the egui context, so a card anywhere can
/// ask without being handed anything.
fn shared(ctx: &egui::Context) -> Shared {
    let id = egui::Id::unique("koi-watched-marks");
    ctx.data_mut(|d| d.get_temp_mut_or_insert_with(id, Shared::default).clone())
}

fn with<R>(ctx: &egui::Context, f: impl FnOnce(&mut Marks) -> R) -> R {
    let shared = shared(ctx);
    let mut marks = shared.lock().unwrap_or_else(PoisonError::into_inner);
    f(&mut marks)
}

/// Whether item `id` is watched: what was marked since it was loaded, else
/// `loaded`, what it carried.
pub(crate) fn is(ctx: &egui::Context, id: &str, loaded: bool) -> bool {
    with(ctx, |m| m.marks.get(id).copied().unwrap_or(loaded))
}

/// Whether the play history ("Watched 3 times · last …") still stands for
/// `id`: not once it has been marked unwatched here (the server then forgets
/// the count and the date).
pub(crate) fn history_stands(ctx: &egui::Context, id: &str) -> bool {
    is(ctx, id, true)
}

/// Flips item `id`, which shows as `now`, at once, and asks the app to tell
/// the server. Returns the new state.
pub(crate) fn toggle(ctx: &egui::Context, id: &str, now: bool) -> bool {
    with(ctx, |m| {
        m.marks.insert(id.to_owned(), !now);
        m.asked.push((id.to_owned(), !now));
    });
    ctx.request_repaint();
    !now
}

/// The names of the toggle button on the detail card and page.
pub(crate) const MARK_WATCHED: &str = "Mark as watched";
pub(crate) const MARK_UNWATCHED: &str = "Mark as unwatched";

/// The toggle button for item `id` (`loaded`: what its card carries): the
/// way round that changes it. Pressing it shows the change at once.
pub(crate) fn button(ui: &mut egui::Ui, id: &str, loaded: bool) {
    use crate::ui::components::IconButton;
    use crate::ui::tokens::Size;
    use crate::widgets::icon::lucide;
    let now = is(ui.ctx(), id, loaded);
    let (glyph, name) = if now {
        (lucide::EYE_OFF, MARK_UNWATCHED)
    } else {
        (lucide::EYE, MARK_WATCHED)
    };
    let response = ui.add(IconButton::glass(glyph, name).size(Size::Large));
    crate::ui::components::Tooltip::new(name).show(ui, &response);
    if response.clicked() {
        toggle(ui.ctx(), id, now);
    }
}

/// The right-click menu's row for an item that is `watched` or not: the
/// way round that changes it.
pub(crate) fn menu_item(watched: bool) -> crate::ui::components::MenuItem<'static> {
    use crate::ui::components::MenuItem;
    use crate::widgets::icon::lucide;
    if watched {
        MenuItem::new("Mark as unwatched").icon(lucide::CIRCLE)
    } else {
        MenuItem::new("Mark as watched").icon(lucide::CIRCLE_CHECK)
    }
}

/// Records that `id` is (or is not) watched, without asking anything: the
/// server pushed it, or a menu already told the app.
pub(crate) fn set(ctx: &egui::Context, id: &str, on: bool) {
    with(ctx, |m| {
        m.marks.insert(id.to_owned(), on);
    });
}

/// The server refused: `id` goes back to what it was before `tried`.
pub(crate) fn revert(ctx: &egui::Context, id: &str, tried: bool) {
    set(ctx, id, !tried);
}

/// The changes asked for since the last call.
pub(crate) fn take_asked(ctx: &egui::Context) -> Vec<(String, bool)> {
    with(ctx, |m| std::mem::take(&mut m.asked))
}

/// Forgets every mark: the cards carry the server's word again (a new
/// session, or a connection that was lost and may have missed changes).
pub(crate) fn forget_all(ctx: &egui::Context) {
    with(ctx, |m| m.marks.clear());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_toggle_shows_at_once_asks_once_and_a_failure_puts_it_back() {
        let ctx = egui::Context::default();
        assert!(!is(&ctx, "dune", false));
        assert!(toggle(&ctx, "dune", false));
        assert!(is(&ctx, "dune", false));
        assert_eq!(take_asked(&ctx), [("dune".to_owned(), true)]);
        assert_eq!(take_asked(&ctx).len(), 0);
        // The server said no.
        revert(&ctx, "dune", true);
        assert!(!is(&ctx, "dune", false));
    }
}
