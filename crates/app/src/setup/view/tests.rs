//! The setup screen, headless (features/0011): walked through every step by
//! its real buttons, with the server's answers fed in by hand, and each step
//! compared with a stored screenshot.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui_kittest::Harness;

use super::*;
use crate::setup::{Event, Found};
use crate::ui_test::{self, Queryable, Role};

const WINDOW: [f32; 2] = [1100.0, 720.0];

struct Screen {
    setup: Setup,
    commands: Vec<Command>,
}

fn screen() -> Harness<'static, Screen> {
    let state = Screen {
        setup: Setup::new(),
        commands: Vec::new(),
    };
    ui_test::harness(WINDOW, state, |ui, s| {
        if let Some(command) = show(ui, &mut s.setup) {
            s.commands.push(command);
        }
    })
}

fn found(address: &str, quick_connect: bool) -> Box<Found> {
    let auth = api::AuthContext::new("JellyRS", "test", "device".to_owned(), "0");
    Box::new(Found {
        client: api::Client::new(address, auth).unwrap(),
        name: "Living Room".to_owned(),
        version: Some("12.4.0".to_owned()),
        quick_connect,
    })
}

fn click(harness: &mut Harness<'_, Screen>, label: &str) {
    harness.get_by_role_and_label(Role::Button, label).click();
    harness.step();
    // Off the window again, so no hover is left lit where the next step's
    // controls appear.
    harness.remove_cursor();
}

/// The last command the screen asked for.
fn last<'a>(harness: &'a Harness<'_, Screen>) -> &'a Command {
    harness.state().commands.last().expect("a command")
}

/// Where the widget called `label` is on screen.
fn place_of(harness: &Harness<'_, Screen>, label: &str) -> egui::Rect {
    harness.get_by_label(label).rect()
}

/// The owner's rule (2026-11-25): an error or a wait appearing, changing
/// or going moves nothing else on the screen — not the fields, not the
/// buttons.
#[test]
fn errors_and_waits_move_nothing() {
    let mut harness = screen();
    ui_test::settle(&mut harness, 1.0);
    // The title above the field and the button below it: if either moves,
    // the field between them has moved too.
    let title = place_of(&harness, "Welcome");
    let button = place_of(&harness, CONTINUE_LABEL);
    let unmoved = |harness: &Harness<'_, Screen>, when: &str| {
        assert_eq!(place_of(harness, "Welcome"), title, "the title, {when}");
        assert_eq!(
            place_of(harness, CONTINUE_LABEL),
            button,
            "the button, {when}"
        );
    };

    // A short error.
    click(&mut harness, CONTINUE_LABEL);
    ui_test::settle(&mut harness, 0.5);
    unmoved(&harness, "with a short error");

    // A long one — longer than the slot holds.
    harness.state_mut().setup.address = "nowhere.example.com".to_owned();
    click(&mut harness, CONTINUE_LABEL);
    let Command::FindServer { attempt, .. } = *last(&harness) else {
        panic!("expected a lookup");
    };
    ui_test::settle(&mut harness, 0.6);
    unmoved(&harness, "while looking");
    harness.state_mut().setup.on_event(Event::ServerFailed {
        attempt,
        message: "Couldn't reach the server. Check the address and that it's online, \
                  that nothing between here and there is blocking it, and try again."
            .to_owned(),
    });
    ui_test::settle(&mut harness, 0.5);
    unmoved(&harness, "with a long error");
}

/// Moving on to the next step leaves the step dots where they are — only
/// the current step changes (the owner saw them animate in again).
#[test]
fn the_step_dots_stay_put_from_step_to_step() {
    let mut harness = screen();
    ui_test::settle(&mut harness, 1.0);
    let dots = harness
        .get_by_label(&format!("{DOTS_LABEL}: step 1 of 2"))
        .rect();

    harness.state_mut().setup.address = "jf.example.com".to_owned();
    click(&mut harness, CONTINUE_LABEL);
    let Command::FindServer { attempt, .. } = *last(&harness) else {
        panic!("expected a lookup");
    };
    harness.state_mut().setup.on_event(Event::ServerFound {
        attempt,
        found: found("https://jf.example.com", true),
    });
    ui_test::settle(&mut harness, 1.0);
    let moved_on = harness
        .get_by_label(&format!("{DOTS_LABEL}: step 2 of 2"))
        .rect();
    assert_eq!(moved_on, dots, "the dots moved");
}

/// Quick Connect keeps one layout whether it is waiting or its code has
/// expired.
#[test]
fn an_expired_code_moves_nothing() {
    let mut harness = screen();
    harness.state_mut().setup.address = "jf.example.com".to_owned();
    click(&mut harness, CONTINUE_LABEL);
    let Command::FindServer { attempt, .. } = *last(&harness) else {
        panic!("expected a lookup");
    };
    harness.state_mut().setup.on_event(Event::ServerFound {
        attempt,
        found: found("https://jf.example.com", true),
    });
    ui_test::settle(&mut harness, 1.0);
    click(&mut harness, QUICK_CONNECT_LABEL);
    let Command::QuickConnect { attempt, .. } = *last(&harness) else {
        panic!("expected Quick Connect to start");
    };
    harness.state_mut().setup.on_event(Event::QuickCode {
        attempt,
        code: "123456".to_owned(),
    });
    ui_test::settle(&mut harness, 1.0);
    let back = place_of(&harness, USE_PASSWORD_LABEL);
    harness
        .state_mut()
        .setup
        .on_event(Event::QuickExpired { attempt });
    ui_test::settle(&mut harness, 0.5);
    harness.get_by_label(NEW_CODE_LABEL);
    assert_eq!(place_of(&harness, USE_PASSWORD_LABEL), back);
}

#[test]
fn walking_through_the_setup() {
    let mut harness = screen();
    ui_test::settle(&mut harness, 1.0);
    ui_test::snapshot(&mut harness, "setup_server");

    // Nothing typed: it asks, and starts nothing.
    click(&mut harness, CONTINUE_LABEL);
    assert!(harness.state().commands.is_empty());
    assert!(harness.state().setup.error().is_some());

    harness.state_mut().setup.address = "192.168.1.20:8096".to_owned();
    click(&mut harness, CONTINUE_LABEL);
    let Command::FindServer { attempt, .. } = *last(&harness) else {
        panic!("expected a lookup");
    };
    // Still looking after a moment: the screen says so.
    ui_test::settle(&mut harness, 0.6);
    harness.get_by_role_and_label(Role::ProgressIndicator, "Looking for your server…");
    ui_test::snapshot(&mut harness, "setup_looking");

    // Answered only over plain HTTP: a warning first.
    harness.state_mut().setup.on_event(Event::ServerFound {
        attempt,
        found: found("http://192.168.1.20:8096", true),
    });
    ui_test::settle(&mut harness, 1.0);
    ui_test::snapshot(&mut harness, "setup_insecure");

    click(&mut harness, CONTINUE_ANYWAY_LABEL);
    ui_test::settle(&mut harness, 1.0);
    assert_eq!(harness.state().setup.step(), Step::SignIn);
    ui_test::snapshot(&mut harness, "setup_sign_in");

    click(&mut harness, QUICK_CONNECT_LABEL);
    let Command::QuickConnect { attempt, .. } = *last(&harness) else {
        panic!("expected Quick Connect to start");
    };
    harness.state_mut().setup.on_event(Event::QuickCode {
        attempt,
        code: "482913".to_owned(),
    });
    ui_test::settle(&mut harness, 1.0);
    harness.get_by_label("Code 482913");
    ui_test::snapshot(&mut harness, "setup_quick_connect");

    // Leaving Quick Connect stops it.
    click(&mut harness, USE_PASSWORD_LABEL);
    assert!(matches!(last(&harness), Command::StopQuickConnect));
    assert_eq!(harness.state().setup.step(), Step::SignIn);
}
