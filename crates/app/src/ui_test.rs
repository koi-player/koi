//! Headless UI tests — tier one of the agent test harness: build a screen or
//! a single component with no window on screen, find its widgets by what
//! they are called, click and type through egui's ordinary input path, and
//! check what happened. Nothing is drawn, so no GPU is needed; everything
//! runs under plain `cargo test`, on CI too.
//!
//! ```ignore
//! // `state` is whatever the screen needs; the test reads it back afterwards.
//! let mut harness = ui_test::harness([900.0, 600.0], state, |ui, s| my_screen(ui, s));
//! harness.get_by_role_and_label(Role::Button, "Play").click();
//! harness.run_steps(10);
//! assert!(harness.state().play_requested);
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
//! **Time.** A test's clock only moves when the harness steps
//! ([`STEP_DT`] per step), so animations are deterministic. A screen that
//! animates forever (anything calling `request_repaint` every frame) never
//! "settles": step it with `Harness::run_steps`, not
//! `Harness::run`.

#![cfg(test)]

use eframe::egui;
use egui_kittest::Harness;

pub(crate) use egui::accesskit::Role;
pub(crate) use egui_kittest::kittest::Queryable;

/// Simulated time per harness step: one frame at 60Hz.
pub(crate) const STEP_DT: f32 = 1.0 / 60.0;

/// A harness around `screen`, which is called once per step with a `Ui`
/// covering the whole (simulated) window — set up the way `eframe` hands
/// one to `App::ui`, with the app's fonts and visuals, at one pixel per
/// point — and with `state`, which the test can read back afterwards
/// (`harness.state()`).
pub(crate) fn harness<'a, S>(
    size: [f32; 2],
    state: S,
    mut screen: impl FnMut(&mut egui::Ui, &mut S) + 'a,
) -> Harness<'a, S> {
    let mut prepared = false;
    Harness::builder()
        .with_size(egui::Vec2::from(size))
        .with_pixels_per_point(1.0)
        .with_step_dt(STEP_DT)
        .build_ui_state(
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
/// springs and fades come to rest before checking.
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
