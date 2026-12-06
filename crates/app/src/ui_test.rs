//! Headless UI tests — tier one of the agent test harness: build a screen or a single component with no window on
//! screen, find its widgets by what they are called, click and type through
//! egui's ordinary input path, and compare the rendered frame with a stored
//! PNG. Everything runs under plain `cargo test`.
//!
//! ```ignore
//! // `state` is whatever the screen needs; the test reads it back afterwards.
//! let mut harness = ui_test::harness([900.0, 600.0], state, |ui, s| my_screen(ui, s));
//! harness.get_by_role_and_label(Role::Button, "Play").click();
//! harness.run_steps(10);
//! assert!(harness.state().play_requested);
//! ui_test::snapshot(&mut harness, "my_screen_playing");
//! ```
//!
//! `crate::shell::tests` is a worked example.
//!
//! **Finding widgets.** Through egui's accessibility tree (`egui_kittest`
//! wraps it), so a widget is findable exactly when it says what it is: stock
//! egui widgets do; a custom-painted one must call
//! `response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Play"))`.
//! The live scenario runner (`dev_scenario`) finds widgets the same way, so
//! one label serves both tiers — and a screen reader.
//!
//! **Screenshots.** Stored in `crates/app/tests/snapshots/<name>.png`. When
//! a frame differs, the test fails and leaves `<name>.new.png` (what was
//! rendered) and `<name>.diff.png` beside it: open both. If the new frame
//! is the right one, accept it:
//!
//! ```text
//! cargo test -p koi accept_new_snapshots -- --ignored
//! ```
//!
//! **Time.** A test's clock only moves when the harness steps
//! ([`STEP_DT`] per step), so animations are deterministic. A screen that
//! animates forever (anything calling `request_repaint` every frame) never
//! "settles": step it with `Harness::run_steps`, not
//! `Harness::run`.

#![cfg(test)]

use std::path::Path;

use eframe::egui;
use egui_kittest::Harness;

pub(crate) use egui::accesskit::Role;
pub(crate) use egui_kittest::kittest::Queryable;

/// Simulated time per harness step: one frame at 60Hz.
pub(crate) const STEP_DT: f32 = 1.0 / 60.0;

/// Where stored screenshots live, relative to the crate (the directory
/// `cargo test` runs this crate's tests from).
const SNAPSHOT_DIR: &str = "tests/snapshots";

/// Whether screenshots are skipped: `KOI_UI_TEST_NO_GL` is set where there
/// is no OpenGL 2.0 to draw them with (GitHub's Windows runners). The tests
/// still find, click and check everything; only the picture comparison is
/// left out, so the pictures are checked on a developer's machine.
fn pictures_off() -> bool {
    std::env::var_os("KOI_UI_TEST_NO_GL").is_some()
}

/// A harness around `screen`, which is called once per step with a `Ui`
/// covering the whole (simulated) window — set up the way `eframe` hands
/// one to `App::ui`, with the app's fonts and visuals, at one pixel per
/// point — and with `state`, which the test can read back afterwards
/// (`harness.state()`).
pub(crate) fn harness<'a, S>(
    size: [f32; 2],
    state: S,
    screen: impl FnMut(&mut egui::Ui, &mut S) + 'a,
) -> Harness<'a, S> {
    harness_at(size, 1.0, state, screen)
}

/// [`harness`] at `pixels_per_point` pixels a point — for pictures made
/// at more than the screen's resolution (the logo's, `brand.rs`).
pub(crate) fn harness_at<'a, S>(
    size: [f32; 2],
    pixels_per_point: f32,
    state: S,
    mut screen: impl FnMut(&mut egui::Ui, &mut S) + 'a,
) -> Harness<'a, S> {
    let mut prepared = false;
    let mut builder = Harness::builder()
        .with_size(egui::Vec2::from(size))
        .with_pixels_per_point(pixels_per_point)
        .with_step_dt(STEP_DT);
    if !pictures_off() {
        // egui_glow on a hidden GL context, so the glass is in the picture;
        // cleared to the page, as the app clears its window
        // (`App::clear_color`).
        builder = builder.renderer(koi_glass::offscreen::GlowRenderer::new(
            crate::ui::tokens::color::page(),
        ));
    }
    builder.build_ui_state(
        move |ui, state| {
            let ctx = ui.ctx().clone();
            if !prepared {
                prepared = true;
                crate::app::prepare_context(&ctx);
                // Full motion whatever this machine's animation setting
                // is: a test must not depend on it.
                crate::ui::motion::update_settings(&ctx, |settings| {
                    settings.forced = Some(crate::ui::motion::Policy::Full);
                });
            }
            // Not the `ui` kittest hands over: that one sits inside a
            // panel frame with a margin, which the app's screens never
            // have. `Context::run_ui` — what eframe calls — builds its
            // root `Ui` exactly like this, and that is what `App::ui`
            // receives.
            let mut root = egui::Ui::new(
                ctx.clone(),
                egui::Id::unique("ui_test_root"),
                egui::UiBuilder::new()
                    .layer_id(egui::LayerId::background())
                    .max_rect(ctx.content_rect()),
            );
            screen(&mut root, state);
        },
        state,
    )
}

/// Steps the harness through `seconds` of simulated time — for letting
/// springs and fades come to rest before a screenshot.
pub(crate) fn settle<S>(harness: &mut Harness<'_, S>, seconds: f32) {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a small, positive number of steps"
    )]
    harness.run_steps((seconds / STEP_DT).ceil() as usize);
}

/// A primary-button click at `pos` (window coordinates, in points) — for
/// "anywhere that is not a widget", which has no name to find it by.
pub(crate) fn click_at<S>(harness: &Harness<'_, S>, pos: egui::Pos2) {
    harness.hover_at(pos);
    harness.drag_at(pos);
    harness.drop_at(pos);
}

/// Compares the current frame with `tests/snapshots/<name>.png` (see the
/// module doc for what happens when they differ). The pointer is taken off
/// the window first, so a hover highlight left by the last click is not
/// part of the picture.
#[track_caller]
pub(crate) fn snapshot<S>(harness: &mut Harness<'_, S>, name: &str) {
    harness.remove_cursor();
    harness.step();
    if pictures_off() {
        return;
    }
    if let Err(error) = harness.try_snapshot(name) {
        // kittest's own advice here is an environment variable; ours is a
        // cargo command, and to look first.
        panic!(
            "screenshot {name:?} does not match {SNAPSHOT_DIR}/{name}.png ({error}).\n\
             Look at {name}.new.png (what was rendered) and {name}.diff.png in \
             crates/app/{SNAPSHOT_DIR}/.\n\
             If the new picture is the right one, accept it with:\n    \
             cargo test -p koi accept_new_snapshots -- --ignored"
        );
    }
}

/// Not a test of anything: the way to accept changed screenshots without a
/// shell. Promotes every `<name>.new.png` a failing snapshot test left
/// behind to `<name>.png`, and removes its `.diff.png`.
#[test]
#[ignore = "run on purpose, to accept new screenshots: cargo test -p koi accept_new_snapshots -- --ignored"]
fn accept_new_snapshots() {
    let dir = Path::new(SNAPSHOT_DIR);
    let mut accepted = 0;
    for entry in std::fs::read_dir(dir).expect("no tests/snapshots directory") {
        let path = entry.expect("unreadable directory entry").path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let Some(stem) = name.strip_suffix(".new.png") else {
            continue;
        };
        let target = dir.join(format!("{stem}.png"));
        std::fs::rename(&path, &target).expect("couldn't replace the stored screenshot");
        let _ = std::fs::remove_file(dir.join(format!("{stem}.diff.png")));
        println!("accepted {}", target.display());
        accepted += 1;
    }
    println!("{accepted} screenshot(s) accepted");
}
