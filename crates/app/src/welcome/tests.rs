//! Headless tests of the welcome tour (see `crate::ui_test`), over a
//! stand-in window whose parts say where they are as the real ones do.

use super::*;
use crate::ui_test::{self, Queryable as _, Role};
use eframe::egui::{Color32, Vec2, pos2};

struct State {
    welcome: Welcome,
    film: Option<MediaCard>,
    outcomes: Vec<Outcome>,
}

/// A stand-in window: a bar along the top and three buttons at its right,
/// each saying where it is; no hero, no Continue watching.
fn window(ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    let screen = ui.max_rect();
    let bar = Rect::from_center_size(pos2(screen.center().x, 34.0), Vec2::new(520.0, 44.0));
    ui.painter().rect_filled(bar, 22.0, Color32::from_gray(60));
    spot(&ctx, Spot::Libraries, bar);
    for (at, which) in [
        (0.0, Spot::Account),
        (1.0, Spot::Search),
        (2.0, Spot::Together),
    ] {
        let x = screen.right() - 34.0 - at * 52.0;
        let button = Rect::from_center_size(pos2(x, 34.0), Vec2::splat(44.0));
        ui.painter()
            .circle_filled(button.center(), 22.0, Color32::from_gray(70));
        spot(&ctx, which, button);
    }
}

fn tour<'a>(film: bool) -> egui_kittest::Harness<'a, State> {
    let mut welcome = Welcome::default();
    welcome.open();
    let state = State {
        welcome,
        film: film.then(|| MediaCard::bare("dune", "Dune")),
        outcomes: Vec::new(),
    };
    ui_test::harness([1280.0, 760.0], state, |ui, s| {
        window(ui);
        let outcomes = s.welcome.show(ui.ctx(), s.film.as_ref(), true);
        s.outcomes.extend(outcomes);
    })
}

fn next(harness: &mut egui_kittest::Harness<'_, State>) {
    harness.get_by_role_and_label(Role::Button, NEXT).click();
    harness.run_steps(40);
}

/// Through the tour: the bar is lit; Home's missing parts (the hero,
/// Continue watching) are passed by at once, so the spotlight goes
/// straight on; the controls at the top right come in the order they are
/// on the screen; the film is opened for its steps, and left when they
/// can't be shown (the stand-in has none of its parts); the tour ends on a
/// card leading to the setup — after the player's steps, in the demo
/// player.
#[test]
fn the_tour_lights_each_part_and_opens_the_film() {
    let mut harness = tour(true);
    harness.run_steps(40);
    next(&mut harness);
    assert_eq!(
        current(harness.state().welcome.shown).spot,
        Some(Spot::Libraries)
    );
    ui_test::snapshot(&mut harness, "welcome_spotlight");

    let mut order = Vec::new();
    for _ in 0..3 {
        next(&mut harness);
        order.push(current(harness.state().welcome.shown).spot);
    }
    assert_eq!(
        order,
        [
            Some(Spot::Together),
            Some(Spot::Search),
            Some(Spot::Account)
        ],
        "left to right, as on the screen"
    );
    next(&mut harness);
    assert_eq!(harness.state().outcomes, vec![Outcome::OpenFilm]);
    // While the film "loads", the step before stays up.
    assert_eq!(
        current(harness.state().welcome.shown).spot,
        Some(Spot::Account)
    );
    // The film's steps, then the player's (the stand-in has neither's
    // parts, so each is passed by after its wait).
    harness.run_steps(FILM_WAIT as usize * 8 + 60);
    assert_eq!(
        harness.state().outcomes,
        vec![
            Outcome::OpenFilm,
            Outcome::LeaveFilm,
            Outcome::OpenDemo,
            Outcome::DemoToIntro,
            Outcome::CloseDemo,
        ]
    );
    assert_eq!(
        harness.state().welcome.step,
        STEPS.len() - 1,
        "the last card"
    );
    harness.get_by_role_and_label(Role::Button, DONE).click();
    harness.run_steps(10);
    assert_eq!(harness.state().outcomes.last(), Some(&Outcome::Done));
}

/// Skip ends the tour at once; with no film, its steps are never opened.
#[test]
fn skip_ends_the_tour_and_no_film_passes_its_steps_by() {
    let mut harness = tour(false);
    harness.run_steps(40);
    harness.get_by_role_and_label(Role::Button, SKIP).click();
    harness.run_steps(20);
    assert_eq!(harness.state().outcomes, vec![Outcome::Done]);

    let mut harness = tour(false);
    harness.run_steps(40);
    // Libraries, Together, Search, Account, then past the film's steps to
    // the player's.
    for _ in 0..5 {
        next(&mut harness);
    }
    assert_eq!(
        harness.state().outcomes,
        vec![Outcome::OpenDemo],
        "no film opened"
    );
}
