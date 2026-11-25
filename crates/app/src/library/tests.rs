//! Headless tests of the card screen (see `crate::ui_test` for how these
//! work): the grid, the expand-to-detail interaction, and what its controls
//! do — driven by real clicks on widgets found by name, with no window on
//! screen and no server.

use super::*;
use crate::ui_test::{self, Queryable as _, Role};

const WINDOW: [f32; 2] = [1000.0, 700.0];

/// The card screen as `app.rs` hosts it, plus what it asked the app to do.
struct Screen {
    library: LibraryState,
    home: HomeData,
    images: ImageStore,
    /// The `(item_id, title)` of the last `UiAction::Play`.
    play_requested: Option<(String, String)>,
}

/// The screen with no server behind it: the six built-in demo cards.
fn demo_screen<'a>() -> egui_kittest::Harness<'a, Screen> {
    let state = Screen {
        library: LibraryState::new(),
        home: HomeData::default(),
        images: ImageStore::new(),
        play_requested: None,
    };
    ui_test::harness(WINDOW, state, |ui, s| {
        if let UiAction::Play(item_id, title) = screen(ui, &mut s.library, &s.home, &s.images, None)
        {
            s.play_requested = Some((item_id, title));
        }
    })
}

/// Clicks the card called `title` and waits for its detail view to finish
/// opening.
fn open_card(harness: &mut egui_kittest::Harness<'_, Screen>, title: &str) {
    harness.get_by_role_and_label(Role::Button, title).click();
    ui_test::run_until(harness, "the detail card's Play button", |h| {
        h.query_by_role_and_label(Role::Button, "Play").is_some()
    });
    ui_test::settle(harness, 2.0);
}

#[test]
fn the_grid_shows_every_card_by_name() {
    let mut harness = demo_screen();

    for card in demo_items() {
        harness.get_by_role_and_label(Role::Button, &card.title);
    }
    assert!(harness.state().library.selected.is_none());
    ui_test::snapshot(&mut harness, "library_grid");
}

#[test]
fn clicking_a_card_opens_its_detail_view() {
    let mut harness = demo_screen();

    open_card(&mut harness, "Night City");

    let selected = harness.state().library.selected.as_ref();
    assert_eq!(
        selected.map(|s| s.item_id.as_str()),
        Some("demo-night-city")
    );
    harness.get_by_role_and_label(Role::Button, "Close");
    harness.get_by_role_and_label(Role::Button, "Add to list");
    ui_test::snapshot(&mut harness, "library_detail_open");
}

#[test]
fn play_zooms_to_fullscreen_and_then_asks_the_app_to_play() {
    let mut harness = demo_screen();
    open_card(&mut harness, "Drift");

    harness.get_by_role_and_label(Role::Button, "Play").click();
    harness.step();
    // Not straight away: the card zooms to fill the window first.
    assert_eq!(harness.state().play_requested, None);

    ui_test::run_until(&mut harness, "the Play request", |h| {
        h.state().play_requested.is_some()
    });
    assert_eq!(
        harness.state().play_requested,
        Some(("demo-drift".to_owned(), "Drift".to_owned()))
    );
}

#[test]
fn the_close_button_and_a_click_outside_both_put_the_card_back() {
    let mut harness = demo_screen();

    open_card(&mut harness, "Glasswing");
    harness.get_by_role_and_label(Role::Button, "Close").click();
    ui_test::run_until(&mut harness, "the card to close", |h| {
        h.state().library.selected.is_none()
    });

    open_card(&mut harness, "Glasswing");
    ui_test::click_at(&harness, egui::pos2(12.0, WINDOW[1] - 12.0));
    ui_test::run_until(&mut harness, "the card to close", |h| {
        h.state().library.selected.is_none()
    });
}
