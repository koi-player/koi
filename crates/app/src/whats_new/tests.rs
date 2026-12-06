//! Headless tests of the What's new card (see `crate::ui_test`).

use super::*;
use crate::ui_test::{self, Queryable as _, Role};

/// The card open over a stand-in app, and whether it has closed.
fn card<'a>() -> egui_kittest::Harness<'a, (WhatsNew, bool)> {
    let mut card = WhatsNew::default();
    card.open();
    let mut harness = ui_test::harness([900.0, 700.0], (card, false), |ui, (card, closed)| {
        *closed |= card.show(ui.ctx());
    });
    ui_test::settle(&mut harness, 1.0);
    harness
}

/// Through the newest notes: the first example can be tried, Next steps
/// through every highlight, and Done on the last closes the card.
#[test]
fn next_steps_through_every_highlight_and_done_closes() {
    let mut harness = card();
    let site = demos::rating_name("IMDb");
    harness.get_by_role_and_label(Role::Button, &site).click();
    ui_test::settle(&mut harness, 0.5);
    ui_test::snapshot(&mut harness, "whats_new_ratings");

    let count = releases::latest().map_or(0, |r| r.highlights.len());
    for _ in 1..count {
        harness.get_by_role_and_label(Role::Button, NEXT).click();
        harness.run_steps(20);
    }
    assert!(!harness.state().1);
    harness.get_by_role_and_label(Role::Button, DONE).click();
    harness.run_steps(5);
    assert!(harness.state().1);
    assert!(!harness.state().0.is_open());
}

/// Skip closes the card from a step in the middle, as Done does.
#[test]
fn skip_closes_it_from_any_step() {
    let mut harness = card();
    harness.get_by_role_and_label(Role::Button, NEXT).click();
    harness.run_steps(20);
    harness
        .get_by_role_and_label(Role::Button, SKIP_NAME)
        .click();
    harness.run_steps(5);
    assert!(harness.state().1);
    assert!(!harness.state().0.is_open());
}
