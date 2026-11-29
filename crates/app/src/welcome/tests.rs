//! Headless tests of the welcome tour (see `crate::ui_test`), over a
//! stand-in window whose parts say where they are as the real ones do.

use super::*;
use crate::segments::SkipMode;
use crate::ui_test::{self, Queryable as _, Role};
use eframe::egui::{Color32, Vec2, pos2};

struct State {
    welcome: Welcome,
    prefs: Prefs,
    film: Option<MediaCard>,
    images: ImageStore,
    outcomes: Vec<Outcome>,
}

/// A stand-in window: a bar along the top and three buttons at its right,
/// each saying where it is; no Continue watching, no hero.
fn window(ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    let screen = ui.max_rect();
    let bar = Rect::from_center_size(pos2(screen.center().x, 34.0), Vec2::new(520.0, 44.0));
    ui.painter().rect_filled(bar, 22.0, Color32::from_gray(60));
    spot(&ctx, Spot::Libraries, bar);
    for (at, which) in [(1, Spot::Account), (2, Spot::Search), (3, Spot::Together)] {
        #[allow(clippy::cast_precision_loss, reason = "three buttons")]
        let x = screen.right() - 34.0 - (at - 1) as f32 * 52.0;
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
        prefs: Prefs::default(),
        film: film.then(|| MediaCard::bare("dune", "Dune")),
        images: ImageStore::new(),
        outcomes: Vec::new(),
    };
    ui_test::harness([1280.0, 760.0], state, |ui, s| {
        window(ui);
        let showing = Showing {
            prefs: s.prefs,
            film: s.film.as_ref(),
            images: &s.images,
        };
        for outcome in s.welcome.show(ui.ctx(), &showing) {
            if let Outcome::Prefs(prefs) = &outcome {
                s.prefs = *prefs;
            }
            s.outcomes.push(outcome);
        }
    })
}

fn next(harness: &mut egui_kittest::Harness<'_, State>) {
    harness.get_by_role_and_label(Role::Button, NEXT).click();
    harness.run_steps(40);
}

/// Through the tour: the bar is lit; parts that aren't there (the hero,
/// Continue watching) are passed by; the film's page is opened and left
/// for its steps; the player's setup writes the settings; the last step
/// ends it.
#[test]
fn the_tour_lights_each_part_opens_the_film_and_sets_the_player_up() {
    let mut harness = tour(true);
    harness.run_steps(40);
    next(&mut harness);
    assert_eq!(harness.state().welcome.step, 1, "the library bar");
    ui_test::snapshot(&mut harness, "welcome_spotlight");

    // The hero and Continue watching aren't there: on to Search.
    next(&mut harness);
    harness.run_steps(MISSING_FRAMES as usize * 2 + 10);
    assert_eq!(
        current(harness.state().welcome.step).spot,
        Some(Spot::Search)
    );
    next(&mut harness);
    next(&mut harness);
    // The film's page: opened for its steps (the stand-in has none of
    // its parts, so they are passed by after a wait), then left.
    next(&mut harness);
    assert!(harness.state().outcomes.contains(&Outcome::OpenFilm));
    harness.run_steps(MISSING_FILM_FRAMES as usize * 3 + 30);
    assert!(harness.state().outcomes.contains(&Outcome::LeaveFilm));
    assert_eq!(current(harness.state().welcome.step).stage, Stage::Player);

    // The player's steps, then its setup.
    while current(harness.state().welcome.step).extra != Extra::PlayerSetup {
        next(&mut harness);
    }
    ui_test::snapshot(&mut harness, "welcome_player_setup");
    harness
        .get_by_role_and_label(Role::RadioButton, "Skip them")
        .click();
    harness.run_steps(5);
    assert_eq!(harness.state().prefs.skip, SkipMode::Auto);

    next(&mut harness);
    assert!(harness.state().welcome.is_open(), "the last step");
    harness.get_by_role_and_label(Role::Button, DONE).click();
    harness.run_steps(20);
    assert_eq!(harness.state().outcomes.last(), Some(&Outcome::Done));
    assert!(!harness.state().welcome.is_open());
}

/// Skip ends the tour at once; with no film, the film's steps are never
/// opened.
#[test]
fn skip_ends_the_tour_and_no_film_passes_its_steps_by() {
    let mut harness = tour(false);
    harness.run_steps(40);
    harness.get_by_role_and_label(Role::Button, SKIP).click();
    harness.run_steps(20);
    assert_eq!(harness.state().outcomes, vec![Outcome::Done]);

    let mut harness = tour(false);
    harness.run_steps(40);
    for _ in 0..6 {
        next(&mut harness);
        harness.run_steps(MISSING_FRAMES as usize * 2);
    }
    assert!(!harness.state().outcomes.contains(&Outcome::OpenFilm));
    assert_ne!(current(harness.state().welcome.step).stage, Stage::Film);
}
