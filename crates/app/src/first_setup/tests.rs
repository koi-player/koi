//! Headless tests of the first-run setup (see `crate::ui_test`). There is
//! no mpv here, so the film behind stays black; the card is what is tested.

use super::*;
use crate::segments::SkipMode;
use crate::ui_test::{self, Queryable as _, Role};

struct State {
    setup: FirstSetup,
    prefs: Prefs,
    images: ImageStore,
    group: crate::together_ui::GroupView,
    outcomes: Vec<Outcome>,
}

fn setup<'a>() -> egui_kittest::Harness<'a, State> {
    let state = State {
        setup: FirstSetup::default(),
        prefs: Prefs::default(),
        images: ImageStore::new(),
        group: crate::together_ui::GroupView::default(),
        outcomes: Vec::new(),
    };
    let mut harness = ui_test::harness([1280.0, 760.0], state, |ui, s| {
        s.setup.opening(ui.ctx());
        for outcome in s.setup.show(ui, s.prefs, &s.images, &s.group) {
            if let Outcome::Prefs(prefs) = outcome {
                s.prefs = prefs;
            }
            s.outcomes.push(outcome);
        }
    });
    let ctx = harness.ctx.clone();
    harness.state_mut().setup.open(&ctx);
    harness
}

fn next(harness: &mut egui_kittest::Harness<'_, State>) {
    harness.get_by_role_and_label(Role::Button, NEXT).click();
    harness.run_steps(30);
}

/// A choice on a step is the setting; Done plays the finale and ends the
/// setup.
#[test]
fn choices_are_settings_and_done_ends_it() {
    let mut harness = setup();
    harness.run_steps(30);
    harness
        .get_by_role_and_label(Role::RadioButton, "Skip automatically")
        .click();
    harness.run_steps(5);
    assert_eq!(harness.state().prefs.skip, SkipMode::Auto);

    next(&mut harness);
    ui_test::snapshot(&mut harness, "first_setup_subtitles");
    next(&mut harness);
    next(&mut harness);
    harness
        .get_by_role_and_label(Role::Switch, settings::DISCORD)
        .click();
    harness.run_steps(5);
    assert!(!harness.state().prefs.discord.on);

    // Done: the finale (the logo flies to the middle and lights), then the
    // setup ends.
    harness.get_by_role_and_label(Role::Button, DONE).click();
    harness.run_steps(120);
    assert!(harness.state().setup.is_open(), "the finale is playing");
    ui_test::snapshot(&mut harness, "first_setup_finale");
    harness.run_steps(40);
    assert_eq!(harness.state().outcomes.last(), Some(&Outcome::Done));
    // The end: the logo's O grows into the glass that opens onto Home.
    harness.run_steps(10);
    ui_test::snapshot(&mut harness, "first_setup_opening");
    assert!(!harness.state().setup.is_open());
}

/// Skip setup ends it at once, with nothing changed.
#[test]
fn skip_ends_it() {
    let mut harness = setup();
    harness.run_steps(30);
    harness.get_by_role_and_label(Role::Button, SKIP).click();
    harness.run_steps(10);
    assert_eq!(harness.state().outcomes, vec![Outcome::Done]);
}
