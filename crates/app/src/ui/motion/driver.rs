//! The egui side of the motion system: one clock, the three entry points
//! every animation goes through, and where the policy is applied.
//!
//! State is four numbers per animation (start value, start velocity, target,
//! start time) kept in egui's memory under the caller's `Id`. The value on
//! any frame is computed from the motion clock — nothing is advanced per
//! frame, so a dropped frame costs nothing and a test that supplies the
//! clock gets the same numbers every run.

use eframe::egui::{self, Id};

use super::policy::{self, Appear, Follow, Policy, Setting};
use super::preset::{Preset, Timing};
use super::spring::Spring;

/// Targets closer than this are the same target.
const SAME: f32 = 1e-6;
/// A `presence` whose progress or opacity is below this is not there.
const GONE: f32 = 1e-3;
/// One tick of the dev "step" control.
const STEP_SECONDS: f64 = 1.0 / 60.0;

/// What the motion system is set to. Lives in egui's memory; the app writes
/// the user's choice once, the dev gallery and tests adjust the rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Settings {
    /// The user's choice (config file, or `JELLYRS_MOTION`).
    pub(crate) setting: Setting,
    /// Overrides `setting` when set — the dev gallery's switch, and what a
    /// test uses so it never inherits the machine's own setting.
    pub(crate) forced: Option<Policy>,
    /// Slow motion: `1.0` is real time, `0.25` a quarter speed.
    pub(crate) time_scale: f32,
    /// Freezes the motion clock.
    pub(crate) paused: bool,
    /// Advance the clock one 1/60 s tick on the next frame, then clear.
    pub(crate) step: bool,
    /// A/B switch (features/0008 §6 answer 3): run the `expand` preset on
    /// Apple's `.snappy` spring instead of the zoom's own.
    pub(crate) zoom_snappy: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            setting: Setting::System,
            forced: None,
            time_scale: 1.0,
            paused: false,
            step: false,
            zoom_snappy: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Clock {
    /// Motion time in seconds: egui's time, scaled and pausable.
    now: f64,
    /// egui's time on the frame the clock last advanced.
    last_input: Option<f64>,
    /// The frame the clock last advanced on (+1, so 0 means "never").
    frame_plus_one: u64,
    /// The policy in force this frame.
    policy: Policy,
    paused: bool,
    zoom_snappy: bool,
    /// egui's own `animation_time` as it was before the off policy zeroed it.
    saved_egui_time: Option<f32>,
    /// The last frame on which any animation was still moving (+1).
    moving_frame_plus_one: u64,
}

/// One animation's stored state.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Anim {
    from: f32,
    velocity: f32,
    target: f32,
    start: f64,
    /// `None` while resting on `target`.
    timing: Option<Timing>,
    settle: f32,
}

impl Anim {
    fn resting(value: f32) -> Self {
        Self {
            from: value,
            velocity: 0.0,
            target: value,
            start: 0.0,
            timing: None,
            settle: 0.0,
        }
    }

    fn moving(from: f32, velocity: f32, target: f32, timing: Timing, now: f64) -> Self {
        let velocity = match timing {
            Timing::Spring(_) => velocity,
            Timing::Ease { .. } => 0.0,
        };
        Self {
            from,
            velocity,
            target,
            start: now,
            timing: Some(timing),
            settle: timing.settle_time(from, velocity, target),
        }
    }

    /// `(value, velocity, finished)` at motion time `now`.
    fn sample(&self, now: f64) -> (f32, f32, bool) {
        let Some(timing) = self.timing else {
            return (self.target, 0.0, true);
        };
        #[allow(
            clippy::cast_possible_truncation,
            reason = "seconds since this animation started: small"
        )]
        let t = (now - self.start).max(0.0) as f32;
        if t >= self.settle {
            return (self.target, 0.0, true);
        }
        let (value, velocity) = timing.sample(self.from, self.velocity, self.target, t);
        (value, velocity, false)
    }
}

/// Something that appears and disappears, as [`presence`] reports it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Presence {
    /// Geometry: `0.0` closed, `1.0` open. May overshoot slightly with a
    /// bouncy preset; under the reduced policy it is `1.0` for as long as
    /// the thing is visible.
    pub(crate) progress: f32,
    /// How opaque to draw it, `0.0..=1.0`. `1.0` under the full policy.
    pub(crate) opacity: f32,
    /// Whether there is anything to draw this frame.
    pub(crate) visible: bool,
}

fn settings_id() -> Id {
    Id::unique("jellyrs.motion.settings")
}

fn clock_id() -> Id {
    Id::unique("jellyrs.motion.clock")
}

/// The current settings.
#[must_use]
pub(crate) fn settings(ctx: &egui::Context) -> Settings {
    ctx.data(|d| d.get_temp::<Settings>(settings_id()))
        .unwrap_or_default()
}

/// Changes the settings. Takes effect on the next frame.
pub(crate) fn update_settings(ctx: &egui::Context, change: impl FnOnce(&mut Settings)) {
    let mut current = settings(ctx);
    change(&mut current);
    ctx.data_mut(|d| d.insert_temp(settings_id(), current));
    ctx.request_repaint();
}

/// Advances the clock if this is a new frame, and returns it.
fn tick(ctx: &egui::Context) -> Clock {
    let frame_plus_one = ctx.cumulative_frame_nr() + 1;
    let mut clock = ctx
        .data(|d| d.get_temp::<Clock>(clock_id()))
        .unwrap_or_default();
    if clock.frame_plus_one == frame_plus_one {
        return clock;
    }

    let mut current = settings(ctx);
    let input_time = ctx.input(|i| i.time);
    let elapsed = clock
        .last_input
        .map_or(0.0, |last| (input_time - last).max(0.0));
    clock.last_input = Some(input_time);
    if current.step {
        clock.now += STEP_SECONDS;
        current.step = false;
        ctx.data_mut(|d| d.insert_temp(settings_id(), current));
    } else if !current.paused {
        clock.now += elapsed * f64::from(current.time_scale.clamp(0.01, 10.0));
    }
    clock.frame_plus_one = frame_plus_one;
    clock.paused = current.paused;
    clock.zoom_snappy = current.zoom_snappy;
    clock.policy = current.forced.unwrap_or_else(|| current.setting.resolve());

    // egui's own built-in animations only obey `Style::animation_time`.
    match (clock.policy, clock.saved_egui_time) {
        (Policy::Off, None) => {
            clock.saved_egui_time = Some(ctx.global_style().animation_time);
            ctx.all_styles_mut(|style| style.animation_time = 0.0);
        }
        (Policy::Full | Policy::Reduced, Some(saved)) => {
            ctx.all_styles_mut(|style| style.animation_time = saved);
            clock.saved_egui_time = None;
        }
        _ => {}
    }

    ctx.data_mut(|d| d.insert_temp(clock_id(), clock));
    clock
}

/// The policy in force this frame.
#[must_use]
pub(crate) fn policy(ctx: &egui::Context) -> Policy {
    tick(ctx).policy
}

/// How much the material may deform this frame, `0.0` or `1.0` — see
/// [`policy::elasticity`].
#[must_use]
pub(crate) fn elasticity(ctx: &egui::Context) -> f32 {
    policy::elasticity(tick(ctx).policy)
}

/// Motion time in seconds.
#[must_use]
pub(crate) fn now(ctx: &egui::Context) -> f64 {
    tick(ctx).now
}

/// Whether any animation was still moving on this frame or the last one.
/// A test running under the full policy steps frames until this is false.
#[must_use]
#[allow(dead_code, reason = "an ADR-0008 entry point; see `ui::motion`")]
pub(crate) fn is_animating(ctx: &egui::Context) -> bool {
    let clock = tick(ctx);
    clock.moving_frame_plus_one + 1 >= clock.frame_plus_one && clock.moving_frame_plus_one != 0
}

fn timing_for(preset: Preset, clock: &Clock) -> Preset {
    if preset == Preset::Expand && clock.zoom_snappy {
        Preset::Snappy
    } else {
        preset
    }
}

fn load(ctx: &egui::Context, id: Id) -> Option<Anim> {
    ctx.data(|d| d.get_temp::<Anim>(id))
}

fn store(ctx: &egui::Context, id: Id, anim: Anim) {
    store_changed(ctx, id, load(ctx, id), anim);
}

/// Stores `anim` under `id` unless it is what was there (`was`). An
/// animation's stored state only changes when it is given a new target or
/// comes to rest, but it is asked for on every frame — and each write is an
/// allocation and an exclusive lock on egui's memory.
fn store_changed(ctx: &egui::Context, id: Id, was: Option<Anim>, anim: Anim) {
    if was != Some(anim) {
        ctx.data_mut(|d| d.insert_temp(id, anim));
    }
}

/// Asks for another frame because something is still moving.
fn keep_going(ctx: &egui::Context, clock: &Clock) {
    if clock.paused {
        return;
    }
    ctx.request_repaint();
    if clock.moving_frame_plus_one != clock.frame_plus_one {
        let mut updated = *clock;
        updated.moving_frame_plus_one = clock.frame_plus_one;
        ctx.data_mut(|d| d.insert_temp(clock_id(), updated));
    }
}

fn drive(
    ctx: &egui::Context,
    clock: &Clock,
    id: Id,
    initial: f32,
    target: f32,
    follow: Follow,
) -> f32 {
    let Follow::Animate(timing) = follow else {
        store(ctx, id, Anim::resting(target));
        return target;
    };
    let was = load(ctx, id);
    let mut anim = was.unwrap_or_else(|| Anim::resting(initial));
    let (value, velocity, finished) = anim.sample(clock.now);
    let retarget = (anim.target - target).abs() > SAME;
    let retime = !finished && anim.timing != Some(timing);
    if retarget || retime {
        anim = Anim::moving(value, velocity, target, timing, clock.now);
    } else if finished && anim.timing.is_some() {
        anim = Anim::resting(target);
    }
    let (value, _, finished) = anim.sample(clock.now);
    if !finished {
        keep_going(ctx, clock);
    }
    store_changed(ctx, id, was, anim);
    value
}

/// A value that follows a target: a hover amount, a press amount, the
/// position of a sliding pill. The first time `id` is seen the value starts
/// on the target — there is nothing to animate yet.
pub(crate) fn animate(ctx: &egui::Context, id: Id, target: f32, preset: Preset) -> f32 {
    animate_from(ctx, id, target, target, preset)
}

/// Like [`animate`], but the first time `id` is seen the value starts at
/// `initial` and animates to `target`.
pub(crate) fn animate_from(
    ctx: &egui::Context,
    id: Id,
    initial: f32,
    target: f32,
    preset: Preset,
) -> f32 {
    let clock = tick(ctx);
    let follow = policy::follow(timing_for(preset, &clock), clock.policy);
    drive(ctx, &clock, id, initial, target, follow)
}

/// A value that follows a target on a spring the caller brings itself — for
/// the screens that predate the presets and still carry their own constants
/// (see `crate::motion`). New code names a [`Preset`] instead.
///
/// A spring with the `expand` preset's constants *is* the card zoom, so it
/// is treated as that preset and the zoom A/B switch applies to it. Any
/// other spring counts as movement: it jumps under the reduced and off
/// policies.
pub(crate) fn animate_spring(ctx: &egui::Context, id: Id, target: f32, spring: Spring) -> f32 {
    let clock = tick(ctx);
    let is_expand = matches!(
        Preset::Expand.timing(),
        Timing::Spring(expand)
            if (expand.omega - spring.omega).abs() < 1e-3
                && (expand.zeta - spring.zeta).abs() < 1e-3
    );
    let follow = if is_expand {
        policy::follow(timing_for(Preset::Expand, &clock), clock.policy)
    } else {
        match clock.policy {
            Policy::Full => Follow::Animate(Timing::Spring(spring)),
            Policy::Reduced | Policy::Off => Follow::Jump,
        }
    };
    drive(ctx, &clock, id, target, target, follow)
}

/// Something that appears and disappears: a card opening, a menu, a dialog,
/// glass materialising. The first time `id` is seen with `open` set it
/// animates in from closed — no seeding needed.
///
/// Under the reduced policy the geometry does not move: `progress` is `1.0`
/// while the thing is visible and `opacity` carries a cross-fade. Draw at
/// `progress` with `opacity` and the same code is right under every policy.
pub(crate) fn presence(ctx: &egui::Context, id: Id, open: bool, preset: Preset) -> Presence {
    let clock = tick(ctx);
    let target = if open { 1.0 } else { 0.0 };
    match policy::appear(timing_for(preset, &clock), clock.policy) {
        Appear::Jump => {
            store(ctx, id, Anim::resting(target));
            Presence {
                progress: target,
                opacity: target,
                visible: open,
            }
        }
        Appear::Move(timing) => {
            let progress = drive(ctx, &clock, id, 0.0, target, Follow::Animate(timing));
            let visible = open || progress.abs() > GONE;
            Presence {
                progress,
                opacity: if visible { 1.0 } else { 0.0 },
                visible,
            }
        }
        Appear::Fade(timing) => {
            let opacity = drive(ctx, &clock, id, 0.0, target, Follow::Animate(timing));
            let visible = open || opacity > GONE;
            Presence {
                progress: if visible { 1.0 } else { 0.0 },
                opacity: opacity.clamp(0.0, 1.0),
                visible,
            }
        }
    }
}

/// A drag being let go: carry on from `value`, moving at `velocity` (units
/// per second), toward `target`. Later frames call [`animate`] with the same
/// `id` and `target`.
#[allow(dead_code, reason = "an ADR-0008 entry point; see `ui::motion`")]
pub(crate) fn release(
    ctx: &egui::Context,
    id: Id,
    value: f32,
    velocity: f32,
    target: f32,
    preset: Preset,
) -> f32 {
    let clock = tick(ctx);
    match policy::follow(timing_for(preset, &clock), clock.policy) {
        Follow::Jump => {
            store(ctx, id, Anim::resting(target));
            target
        }
        Follow::Animate(timing) => {
            store(
                ctx,
                id,
                Anim::moving(value, velocity, target, timing, clock.now),
            );
            keep_going(ctx, &clock);
            value
        }
    }
}

/// Puts the value stored under `id` at `value`, at rest — for a value being
/// dragged directly, so a later [`animate`] or [`release`] starts from it.
pub(crate) fn set(ctx: &egui::Context, id: Id, value: f32) {
    let _ = tick(ctx);
    store(ctx, id, Anim::resting(value));
}

/// The value and velocity stored under `id` right now, if any.
#[must_use]
pub(crate) fn current(ctx: &egui::Context, id: Id) -> Option<(f32, f32)> {
    let clock = tick(ctx);
    load(ctx, id).map(|anim| {
        let (value, velocity, _) = anim.sample(clock.now);
        (value, velocity)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(ctx: &egui::Context, time: f64, mut body: impl FnMut(&egui::Context)) {
        let input = egui::RawInput {
            time: Some(time),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| body(ui.ctx()));
        // egui insists texture changes are either applied or explicitly
        // discarded; nothing is rendered here.
        output.textures_delta.clear();
    }

    fn with_policy(policy: Policy) -> egui::Context {
        let ctx = egui::Context::default();
        update_settings(&ctx, |s| s.forced = Some(policy));
        ctx
    }

    /// Runs `0 → 1` at a fixed frame interval and returns the value at 0.3s.
    fn value_at_300ms(frame_seconds: f64) -> f32 {
        let ctx = with_policy(Policy::Full);
        let id = Id::unique("v");
        let mut value = 0.0;
        let mut time = 0.0;
        frame(&ctx, time, |ctx| {
            value = animate_from(ctx, id, 0.0, 0.0, Preset::Smooth);
        });
        while time < 0.3 - 1e-9 {
            time = (time + frame_seconds).min(0.3);
            frame(&ctx, time, |ctx| {
                value = animate_from(ctx, id, 0.0, 1.0, Preset::Smooth);
            });
        }
        value
    }

    #[test]
    fn the_curve_does_not_depend_on_the_frame_rate() {
        // The first frame that sees the new target starts the move, so start
        // times differ by one frame interval; compare runs that begin the
        // move on the same instant by sampling the pure curve instead.
        let ctx = with_policy(Policy::Full);
        let id = Id::unique("v");
        frame(&ctx, 0.0, |ctx| {
            let _ = animate_from(ctx, id, 0.0, 1.0, Preset::Smooth);
        });
        for (time, hz) in [(0.1, "coarse"), (0.2, "coarse"), (0.3, "coarse")] {
            let mut value = 0.0;
            frame(&ctx, time, |ctx| {
                value = animate(ctx, id, 1.0, Preset::Smooth);
            });
            #[allow(clippy::cast_possible_truncation, reason = "test times")]
            let expected = Preset::Smooth.timing().sample(0.0, 0.0, 1.0, time as f32).0;
            assert!(
                (value - expected).abs() < 1e-5,
                "{hz} at {time}: {value} vs {expected}"
            );
        }
        // And the stepped runs agree with each other to within one frame's
        // worth of start-time difference.
        let slow = value_at_300ms(1.0 / 30.0);
        let fast = value_at_300ms(1.0 / 144.0);
        assert!((slow - fast).abs() < 0.2, "30Hz {slow} vs 144Hz {fast}");
    }

    #[test]
    fn retargeting_mid_flight_does_not_jump_and_keeps_its_speed() {
        let ctx = with_policy(Policy::Full);
        let id = Id::unique("v");
        frame(&ctx, 0.0, |ctx| {
            let _ = animate_from(ctx, id, 0.0, 1.0, Preset::Expand);
        });
        let mut before = 0.0;
        frame(&ctx, 0.15, |ctx| {
            before = animate(ctx, id, 1.0, Preset::Expand);
        });
        // Same instant, opposite target: the value must not move.
        let mut at_flip = 0.0;
        frame(&ctx, 0.15, |ctx| {
            at_flip = animate(ctx, id, 0.0, Preset::Expand);
        });
        assert!(
            (at_flip - before).abs() < 1e-5,
            "jumped {before} → {at_flip}"
        );
        // A moment later it is still travelling the way it was going.
        let mut after = 0.0;
        frame(&ctx, 0.16, |ctx| {
            after = animate(ctx, id, 0.0, Preset::Expand);
        });
        assert!(after > at_flip, "velocity was dropped: {at_flip} → {after}");
        // And it does come back.
        let mut end = 1.0;
        frame(&ctx, 3.0, |ctx| end = animate(ctx, id, 0.0, Preset::Expand));
        assert!(end.abs() < 1e-3, "ended at {end}");
    }

    #[test]
    fn off_is_final_on_the_first_frame_and_asks_for_nothing() {
        let ctx = with_policy(Policy::Off);
        let mut value = 0.0;
        let mut presence_now = None;
        let mut asked = true;
        // A few frames to let the settings change's own repaint request
        // drain (one request keeps egui awake for two frames).
        for time in [0.0, 0.01, 0.02] {
            frame(&ctx, time, |_| {});
        }
        frame(&ctx, 0.1, |ctx| {
            value = animate_from(ctx, Id::unique("v"), 0.0, 1.0, Preset::Expand);
            presence_now = Some(presence(ctx, Id::unique("p"), true, Preset::Expand));
            asked = ctx.has_requested_repaint();
        });
        assert!((value - 1.0).abs() < f32::EPSILON);
        assert_eq!(
            presence_now,
            Some(Presence {
                progress: 1.0,
                opacity: 1.0,
                visible: true
            })
        );
        assert!(!asked, "the off policy must not request frames");
        assert!(elasticity(&ctx).abs() < f32::EPSILON);
    }

    #[test]
    fn presence_animates_in_on_first_sight_without_seeding() {
        let ctx = with_policy(Policy::Full);
        let id = Id::unique("p");
        let mut first = None;
        frame(&ctx, 0.0, |ctx| {
            first = Some(presence(ctx, id, true, Preset::Expand));
        });
        let first = first.unwrap();
        assert!(first.progress.abs() < 1e-5, "must start closed: {first:?}");
        assert!(first.visible);
        let mut later = None;
        frame(&ctx, 0.2, |ctx| {
            later = Some(presence(ctx, id, true, Preset::Expand));
        });
        let later = later.unwrap();
        assert!(later.progress > 0.5 && later.progress < 1.05, "{later:?}");
        assert!((later.opacity - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn reduced_presence_cross_fades_in_place() {
        let ctx = with_policy(Policy::Reduced);
        let id = Id::unique("p");
        frame(&ctx, 0.0, |ctx| {
            let _ = presence(ctx, id, true, Preset::Expand);
        });
        let mut opening = None;
        frame(&ctx, 0.15, |ctx| {
            opening = Some(presence(ctx, id, true, Preset::Expand));
        });
        let opening = opening.unwrap();
        assert!(
            (opening.progress - 1.0).abs() < f32::EPSILON,
            "must not move"
        );
        assert!(
            opening.opacity > 0.2 && opening.opacity < 0.8,
            "{opening:?}"
        );

        frame(&ctx, 2.0, |ctx| {
            let _ = presence(ctx, id, true, Preset::Expand);
        });
        frame(&ctx, 2.0, |ctx| {
            let _ = presence(ctx, id, false, Preset::Expand);
        });
        let mut closing = None;
        frame(&ctx, 2.15, |ctx| {
            closing = Some(presence(ctx, id, false, Preset::Expand));
        });
        let closing = closing.unwrap();
        assert!(
            (closing.progress - 1.0).abs() < f32::EPSILON,
            "stays in place"
        );
        assert!(closing.visible && closing.opacity < 0.8);
        let mut gone = None;
        frame(&ctx, 3.0, |ctx| {
            gone = Some(presence(ctx, id, false, Preset::Expand));
        });
        assert!(!gone.unwrap().visible);
    }

    #[test]
    fn animations_stop_asking_for_frames_once_settled() {
        let ctx = with_policy(Policy::Full);
        let id = Id::unique("v");
        frame(&ctx, 0.0, |ctx| {
            let _ = animate_from(ctx, id, 0.0, 1.0, Preset::Press);
        });
        let mut moving = false;
        frame(&ctx, 0.05, |ctx| {
            let _ = animate(ctx, id, 1.0, Preset::Press);
            moving = is_animating(ctx);
        });
        assert!(moving);
        let mut asked = true;
        let mut value = 0.0;
        // The first settled frames still carry the last moving frame's
        // request (one request keeps egui awake for two frames).
        for time in [5.0, 5.01, 5.02, 5.03] {
            frame(&ctx, time, |ctx| {
                value = animate(ctx, id, 1.0, Preset::Press);
                asked = ctx.has_requested_repaint();
            });
        }
        assert!((value - 1.0).abs() < f32::EPSILON);
        assert!(!asked, "a settled animation must not keep the app awake");
    }

    #[test]
    fn slow_motion_and_pause_act_on_the_clock() {
        let ctx = with_policy(Policy::Full);
        update_settings(&ctx, |s| s.time_scale = 0.5);
        let id = Id::unique("v");
        frame(&ctx, 0.0, |ctx| {
            let _ = animate_from(ctx, id, 0.0, 1.0, Preset::Smooth);
        });
        let mut half_speed = 0.0;
        frame(&ctx, 0.2, |ctx| {
            half_speed = animate(ctx, id, 1.0, Preset::Smooth);
        });
        let expected = Preset::Smooth.timing().sample(0.0, 0.0, 1.0, 0.1).0;
        assert!((half_speed - expected).abs() < 1e-5);

        update_settings(&ctx, |s| s.paused = true);
        let mut frozen = 0.0;
        frame(&ctx, 0.3, |ctx| {
            frozen = animate(ctx, id, 1.0, Preset::Smooth);
        });
        frame(&ctx, 9.0, |ctx| {
            frozen = animate(ctx, id, 1.0, Preset::Smooth);
        });
        // The clock stopped where it was: 0.2s of real time at half speed.
        let expected = Preset::Smooth.timing().sample(0.0, 0.0, 1.0, 0.1).0;
        assert!((frozen - expected).abs() < 1e-4, "{frozen} vs {expected}");
    }
}
