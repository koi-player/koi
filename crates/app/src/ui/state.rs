//! Interaction state: what a control knows about the pointer, the keyboard
//! and the glass around it on this frame.
//!
//! A component does not read `Response::hovered()` and friends itself. It
//! calls [`Interaction::track`], which turns the raw response into smoothly
//! animated amounts (through the motion presets, so the policy applies) and
//! adds the two things that make the material feel liquid: how close the
//! pointer is even when it is not over the control, and light spilling over
//! from a neighbour that is being pressed.
//!
//! The gallery and tests can [`force`] a state, which is how every state of
//! a component can be drawn side by side without a pointer (ADR-0009).

use eframe::egui::{self, CursorIcon, EventFilter, Id, Key, Rect, Response, Vec2};

use super::motion::{self, Preset};
use super::tokens::liquid;

/// A state to draw a component in regardless of the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Forced {
    Rest,
    Hover,
    Pressed,
    Focused,
    Disabled,
}

impl Forced {
    /// The five states every interactive component has, in display order.
    pub(crate) const ALL: [Self; 5] = [
        Self::Rest,
        Self::Hover,
        Self::Pressed,
        Self::Focused,
        Self::Disabled,
    ];

    #[must_use]
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Rest => "rest",
            Self::Hover => "hover",
            Self::Pressed => "pressed",
            Self::Focused => "focused",
            Self::Disabled => "disabled",
        }
    }
}

/// Forces every component drawn after this call into `state` (or back to
/// normal with `None`). For the gallery's state grid and for tests.
pub(crate) fn force(ctx: &egui::Context, state: Option<Forced>) {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Field>(field_id()).forced = state);
}

/// Allocates room for a control that is pressed like a button, and returns
/// its rectangle and response.
///
/// egui on its own gives up on a press as soon as the pointer moves a few
/// points or the button has been down for most of a second: the control
/// stops being "pressed" and no click follows. A control here stays pressed
/// for as long as the button is held on it — so the glass keeps answering
/// while you hold and move — and it acts when the button is let go over it,
/// however long that took. Let go somewhere else and nothing happens.
/// `response.clicked()` is true in both cases.
pub(crate) fn pressable(ui: &mut egui::Ui, size: Vec2) -> (Rect, Response) {
    let (rect, mut response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
    if response.drag_stopped() && !response.clicked() && ui.rect_contains_pointer(rect) {
        response
            .flags
            .insert(egui::response::Flags::FAKE_PRIMARY_CLICKED);
    }
    (rect, response)
}

/// Keeps the arrow keys for the focused control `id` — a slider, a segmented
/// control — instead of letting them move keyboard focus to a neighbour.
/// Tab still moves on. Call it every frame the control has focus.
pub(crate) fn keep_arrows(ui: &egui::Ui, id: Id, vertical: bool) {
    ui.memory_mut(|memory| {
        memory.set_focus_lock_filter(
            id,
            EventFilter {
                horizontal_arrows: true,
                vertical_arrows: vertical,
                ..EventFilter::default()
            },
        );
    });
}

/// A hold on a control that is chosen from by holding and letting go — a
/// segmented control, a tab bar. The choice is made where the pointer is
/// when the control is let go, not while it is held.
///
/// The pill goes to the option that was pressed, lined up with it — so a
/// press on the current one leaves it where it is, and a press on another
/// moves it there. Once the pointer has moved [`liquid::DRAG_START`] it
/// follows the pointer from there, by however far it has moved: it never
/// jumps to centre itself under the pointer (the owner, 2026-11-26).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Hold {
    /// The pointer's horizontal position, for as long as the control is
    /// held.
    pub(crate) at: Option<f32>,
    /// Where the pointer was when the control was let go — on that one
    /// frame only.
    pub(crate) let_go_at: Option<f32>,
    /// Where the press began; while held, and on the frame it is let go.
    pub(crate) from: Option<f32>,
    /// Whether the pointer has moved far enough to be a drag (once it has,
    /// it stays one until let go).
    pub(crate) dragged: bool,
}

impl Hold {
    /// Where the pill's centre is while held: on the option pressed (whose
    /// centre `centre_of` gives for a position), moved by however far the
    /// pointer has been dragged.
    pub(crate) fn pill_centre(&self, centre_of: impl Fn(f32) -> f32) -> Option<f32> {
        let (at, from) = (self.at?, self.from?);
        Some(self.moved(centre_of(from), at, from))
    }

    /// Where the choice is made on letting go: under the pill, as
    /// [`Hold::pill_centre`] placed it.
    pub(crate) fn chosen_at(&self, centre_of: impl Fn(f32) -> f32) -> Option<f32> {
        let (at, from) = (self.let_go_at?, self.from?);
        Some(self.moved(centre_of(from), at, from))
    }

    fn moved(&self, centre: f32, at: f32, from: f32) -> f32 {
        if self.dragged {
            centre + at - from
        } else {
            centre
        }
    }
}

/// What is kept between frames for a hold: where it began, and whether it
/// has become a drag.
#[derive(Clone, Copy)]
struct Held {
    at: f32,
    from: f32,
    dragged: bool,
}

/// Follows a hold on the control `id`. Call it every frame.
pub(crate) fn hold(ui: &egui::Ui, id: Id, response: &Response) -> Hold {
    let key = id.with("held-at");
    let enabled = ui.is_enabled();
    let at = if enabled && response.is_pointer_button_down_on() {
        response.interact_pointer_pos().map(|pos| pos.x)
    } else {
        None
    };
    let was = ui.data(|d| d.get_temp::<Held>(key));
    match (at, was) {
        (Some(x), _) => {
            let from = was.map_or(x, |held| held.from);
            let dragged =
                was.is_some_and(|held| held.dragged) || (x - from).abs() >= liquid::DRAG_START;
            ui.data_mut(|d| {
                d.insert_temp(
                    key,
                    Held {
                        at: x,
                        from,
                        dragged,
                    },
                );
            });
            Hold {
                at,
                let_go_at: None,
                from: Some(from),
                dragged,
            }
        }
        (None, Some(held)) => {
            ui.data_mut(|d| d.remove::<Held>(key));
            Hold {
                at: None,
                let_go_at: enabled.then_some(held.at),
                from: Some(held.from),
                dragged: held.dragged,
            }
        }
        (None, None) => Hold::default(),
    }
}

/// Whether the focused control is being pressed from the keyboard: Space or
/// Enter is down. (egui turns the key press into a click by itself; this is
/// what lets the control *look* pressed for as long as the key is held.)
#[must_use]
pub(crate) fn key_held(ui: &egui::Ui, response: &Response) -> bool {
    response.has_focus() && ui.input(|i| i.key_down(Key::Space) || i.key_down(Key::Enter))
}

/// Shows the cursor that says what the control under the pointer will do:
/// `icon` over a control that can be used (and for as long as it is held,
/// wherever the pointer goes), "not allowed" over one that is disabled.
pub(crate) fn cursor(ui: &egui::Ui, response: Response, icon: CursorIcon) -> Response {
    if !ui.is_enabled() {
        if ui.rect_contains_pointer(response.rect) {
            ui.ctx().set_cursor_icon(CursorIcon::NotAllowed);
        }
    } else if response.hovered() || response.is_pointer_button_down_on() {
        ui.ctx().set_cursor_icon(icon);
    }
    response
}

/// Adds `add`'s controls enabled or disabled. Use this rather than egui's
/// own `add_enabled_ui`: the components already draw themselves disabled,
/// and egui's would fade them a second time on top of that.
pub(crate) fn enabled<R>(
    ui: &mut egui::Ui,
    enabled: bool,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    ui.scope(|ui| {
        if !enabled {
            ui.visuals_mut().disabled_alpha = 1.0;
            ui.disable();
        }
        add(ui)
    })
    .inner
}

/// The raw facts an [`Interaction`] is built from.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Signals {
    pub(crate) hovered: bool,
    pub(crate) pressed: bool,
    pub(crate) focused: bool,
}

/// What a control knows about this frame. Amounts are `0.0..=1.0` and
/// already animated; `press` can overshoot a little on release.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Interaction {
    /// The pointer is over the control.
    pub(crate) hover: f32,
    /// The pointer button is down on the control.
    pub(crate) press: f32,
    /// Builds up while the control stays pressed — the light spreading
    /// through it — and drains after release.
    pub(crate) hold: f32,
    /// The control has keyboard focus.
    pub(crate) focus: f32,
    /// The control accepts input.
    pub(crate) enabled: bool,
    /// How near the pointer is: `1.0` over the control, falling to `0.0` at
    /// [`liquid::REACH`] points away.
    pub(crate) proximity: f32,
    /// Where the pointer is relative to the control's centre, in points —
    /// present whenever `proximity` is above zero.
    pub(crate) pointer: Option<Vec2>,
    /// Light arriving from a pressed neighbour, and the point on this
    /// control (relative to its centre) nearest that neighbour.
    pub(crate) spill: f32,
    pub(crate) spill_from: Vec2,
}

impl Interaction {
    /// A control nobody is near.
    #[must_use]
    pub(crate) fn rest() -> Self {
        Self {
            hover: 0.0,
            press: 0.0,
            hold: 0.0,
            focus: 0.0,
            enabled: true,
            proximity: 0.0,
            pointer: None,
            spill: 0.0,
            spill_from: Vec2::ZERO,
        }
    }

    /// The fixed picture of a forced state. The pointer is placed a third of
    /// the way in from the left so its light is visible in a still.
    #[must_use]
    pub(crate) fn of_forced(state: Forced, rect: Rect) -> Self {
        let pointer = Some(Vec2::new(-rect.width() / 6.0, 0.0));
        match state {
            Forced::Rest => Self::rest(),
            Forced::Hover => Self {
                hover: 1.0,
                proximity: 1.0,
                pointer,
                ..Self::rest()
            },
            Forced::Pressed => Self {
                hover: 1.0,
                press: 1.0,
                hold: 0.6,
                proximity: 1.0,
                pointer,
                ..Self::rest()
            },
            Forced::Focused => Self {
                focus: 1.0,
                ..Self::rest()
            },
            Forced::Disabled => Self {
                enabled: false,
                ..Self::rest()
            },
        }
    }

    /// Reads this frame's interaction for the control `id` occupying `rect`.
    ///
    /// A control that has just been given keyboard focus is scrolled into
    /// view — egui does not do that by itself, and focus on something off
    /// screen is focus lost.
    pub(crate) fn track(ui: &egui::Ui, id: Id, rect: Rect, response: &Response) -> Self {
        if response.gained_focus() {
            response.scroll_to_me(None);
        }
        Self::track_signals(
            ui,
            id,
            rect,
            Signals {
                hovered: response.hovered(),
                pressed: response.is_pointer_button_down_on(),
                focused: response.has_focus(),
            },
        )
    }

    /// Like [`track`](Self::track), for a control that is pressed like a
    /// button: holding Space or Enter on it presses it just as holding the
    /// pointer button does.
    pub(crate) fn track_pressable(ui: &egui::Ui, id: Id, rect: Rect, response: &Response) -> Self {
        if response.gained_focus() {
            response.scroll_to_me(None);
        }
        Self::track_signals(
            ui,
            id,
            rect,
            Signals {
                hovered: response.hovered(),
                pressed: response.is_pointer_button_down_on() || key_held(ui, response),
                focused: response.has_focus(),
            },
        )
    }

    /// Like [`track`](Self::track), for a control whose hover, press and
    /// focus do not come from one response — a text field, whose editable
    /// part sits on top of its body.
    pub(crate) fn track_signals(ui: &egui::Ui, id: Id, rect: Rect, signals: Signals) -> Self {
        let ctx = ui.ctx();
        // A control that cannot be seen, and is neither held nor focused,
        // has nothing to answer: no pointer can be near it. A long page
        // lays out far more controls than it shows, and this spares each of
        // them the look-up below. (One that was mid-animation when it left
        // simply finishes when it is next seen.)
        let in_play =
            signals.pressed || signals.focused || ui.is_rect_visible(rect.expand(liquid::REACH));
        if !in_play {
            return Self {
                enabled: ui.is_enabled(),
                ..Self::rest()
            };
        }
        // One look at the shared field tells this control everything the
        // rest of the UI has to say to it.
        let seen = look(ctx, id, rect);
        if let Some(state) = seen.forced {
            return Self::of_forced(state, rect);
        }

        let enabled = ui.is_enabled();
        let hovered = enabled && signals.hovered;
        let pressed = enabled && signals.pressed;
        let focused = enabled && signals.focused;

        // Something else is being dragged: this control stays asleep —
        // unless it is the one being pressed. (A text field's editable part
        // is a widget of its own; dragging a selection in it must not make
        // the field lose sight of the pointer.)
        let busy_elsewhere = !pressed && ctx.dragged_id().is_some_and(|dragged| dragged != id);
        let pointer_pos = if enabled && !busy_elsewhere {
            ctx.pointer_latest_pos()
        } else {
            None
        };
        let near = pointer_pos.map_or(0.0, |pos| nearness(rect.distance_to_pos(pos)));
        let near = if pressed { 1.0 } else { near };

        // Most controls, most of the time: nothing near, nothing settling.
        // They cost one lookup and no animation work at all.
        let quiet = !(hovered || pressed || focused) && near <= 0.0 && seen.spill <= 0.0;
        if quiet && !seen.awake {
            return Self {
                enabled,
                ..Self::rest()
            };
        }

        let amount = |on: bool| if on { 1.0 } else { 0.0 };
        let hover = motion::animate(ctx, id.with("ix-hover"), amount(hovered), Preset::Hover);
        let press = motion::animate(ctx, id.with("ix-press"), amount(pressed), Preset::Press);
        let hold = motion::animate(ctx, id.with("ix-hold"), amount(pressed), Preset::Smooth);
        let focus = motion::animate(ctx, id.with("ix-focus"), amount(focused), Preset::FadeQuick);
        let proximity = motion::animate(ctx, id.with("ix-near"), near, Preset::Hover);
        let pointer = pointer_pos
            .filter(|_| proximity > 0.001)
            .map(|pos| pos - rect.center());

        let settled = quiet
            && hover < SETTLED
            && press.abs() < SETTLED
            && hold < SETTLED
            && focus < SETTLED
            && proximity < SETTLED;
        report(ctx, id, rect, press.max(hold), !settled);
        let (spill, spill_from) = (seen.spill, seen.spill_from);

        Self {
            hover,
            press,
            hold,
            focus,
            enabled,
            proximity,
            pointer,
            spill,
            spill_from,
        }
    }

    /// `1.0` normally, [`liquid::DISABLED`] when the control is disabled.
    #[must_use]
    pub(crate) fn opacity(&self) -> f32 {
        if self.enabled { 1.0 } else { liquid::DISABLED }
    }
}

/// `1.0` at the control's edge, easing to `0.0` at [`liquid::REACH`].
#[must_use]
pub(crate) fn nearness(distance: f32) -> f32 {
    let t = (distance / liquid::REACH).clamp(0.0, 1.0);
    let eased = t * t * (3.0 - 2.0 * t);
    1.0 - eased
}

/// One lit control, as its neighbours see it.
#[derive(Clone, Copy, Debug)]
struct Lit {
    id: Id,
    rect: Rect,
    energy: f32,
}

/// Below this an animated amount counts as back at rest.
const SETTLED: f32 = 1e-3;

/// How many frames a settling control may go unheard before the field
/// forgets it: more than one, so a control that misses a single frame
/// carries on where it was.
const AWAKE_FRAMES: u64 = 4;

/// What the controls share: which were lit on the last frame and on this
/// one, which still have something settling, and any forced state. All of
/// it is almost always empty — which is what lets a control at rest find
/// that out with one lookup.
#[derive(Clone, Debug, Default)]
struct Field {
    frame_plus_one: u64,
    previous: Vec<Lit>,
    current: Vec<Lit>,
    /// Controls whose interaction amounts are not all back at zero, and
    /// the frame each last said so. One that stops being drawn while it
    /// is settling — the button that led to another screen — never says
    /// it is done, so those not heard from for a few frames are dropped.
    awake: Vec<(Id, u64)>,
    forced: Option<Forced>,
}

fn field_id() -> Id {
    Id::unique("jellyrs.ui.field")
}

/// What one look at the field tells a control.
struct Seen {
    forced: Option<Forced>,
    /// Light reaching it from a neighbour that was lit on the previous
    /// frame, and where on this control it arrives.
    spill: f32,
    spill_from: Vec2,
    /// Whether this control still has an animation settling.
    awake: bool,
}

/// Reads what the field has for the control `id` at `rect`.
///
/// Apple describes pressed glass as lighting up from the contact point and
/// the light carrying onto nearby glass (WWDC25 session 219). The light is
/// one frame late by construction — controls are drawn in order, so a
/// control cannot know what one drawn after it is doing this frame.
fn look(ctx: &egui::Context, id: Id, rect: Rect) -> Seen {
    let frame_plus_one = ctx.cumulative_frame_nr() + 1;
    ctx.data_mut(|d| {
        let field = d.get_temp_mut_or_default::<Field>(field_id());
        if field.frame_plus_one != frame_plus_one {
            field.previous = std::mem::take(&mut field.current);
            field.frame_plus_one = frame_plus_one;
            field
                .awake
                .retain(|&(_, heard)| heard + AWAKE_FRAMES >= frame_plus_one);
        }
        let mut seen = Seen {
            forced: field.forced,
            spill: 0.0,
            spill_from: Vec2::ZERO,
            awake: field.awake.iter().any(|&(other, _)| other == id),
        };
        for lit in field.previous.iter().filter(|lit| lit.id != id) {
            let amount = spill_amount(rect, lit.rect, lit.energy);
            if amount > seen.spill {
                seen.spill = amount;
                seen.spill_from = rect.clamp(lit.rect.center()) - rect.center();
            }
        }
        seen
    })
}

/// Tells the field how lit the control is and whether it is still settling.
fn report(ctx: &egui::Context, id: Id, rect: Rect, energy: f32, awake: bool) {
    ctx.data_mut(|d| {
        let field = d.get_temp_mut_or_default::<Field>(field_id());
        if energy > 0.02 {
            field.current.push(Lit { id, rect, energy });
        }
        let frame = field.frame_plus_one;
        let known = field.awake.iter().position(|&(other, _)| other == id);
        match (awake, known) {
            (true, None) => field.awake.push((id, frame)),
            (true, Some(index)) => {
                if let Some(entry) = field.awake.get_mut(index) {
                    entry.1 = frame;
                }
            }
            (false, Some(index)) => {
                field.awake.swap_remove(index);
            }
            (false, None) => {}
        }
    });
}

/// How much of a neighbour's light arrives, by the gap between the two.
#[must_use]
fn spill_amount(mine: Rect, theirs: Rect, energy: f32) -> f32 {
    let gap_x = (mine.left() - theirs.right())
        .max(theirs.left() - mine.right())
        .max(0.0);
    let gap_y = (mine.top() - theirs.bottom())
        .max(theirs.top() - mine.bottom())
        .max(0.0);
    let gap = gap_x.hypot(gap_y);
    let t = (gap / liquid::SPILL_REACH).clamp(0.0, 1.0);
    let falloff = 1.0 - t * t * (3.0 - 2.0 * t);
    energy.clamp(0.0, 1.0) * falloff * liquid::SPILL
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{pos2, vec2};

    #[test]
    fn nearness_is_full_at_the_edge_and_gone_at_reach() {
        assert!((nearness(0.0) - 1.0).abs() < f32::EPSILON);
        assert!(nearness(liquid::REACH).abs() < f32::EPSILON);
        assert!(nearness(liquid::REACH * 3.0).abs() < f32::EPSILON);
        let mid = nearness(liquid::REACH * 0.5);
        assert!((mid - 0.5).abs() < 1e-4, "{mid}");
    }

    #[test]
    fn light_spills_onto_close_neighbours_only() {
        let mine = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 40.0));
        let touching = Rect::from_min_size(pos2(108.0, 0.0), vec2(100.0, 40.0));
        let far = Rect::from_min_size(
            pos2(100.0 + liquid::SPILL_REACH + 5.0, 0.0),
            vec2(100.0, 40.0),
        );
        let near_amount = spill_amount(mine, touching, 1.0);
        assert!(
            near_amount > 0.4 && near_amount <= liquid::SPILL,
            "{near_amount}"
        );
        assert!(spill_amount(mine, far, 1.0).abs() < f32::EPSILON);
        assert!(spill_amount(mine, touching, 0.0).abs() < f32::EPSILON);
    }

    #[test]
    fn forced_states_are_fixed_pictures() {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(120.0, 44.0));
        let pressed = Interaction::of_forced(Forced::Pressed, rect);
        assert!((pressed.press - 1.0).abs() < f32::EPSILON && pressed.pointer.is_some());
        let disabled = Interaction::of_forced(Forced::Disabled, rect);
        assert!(!disabled.enabled && disabled.opacity() < 1.0);
        assert_eq!(
            Interaction::of_forced(Forced::Rest, rect),
            Interaction::rest()
        );
    }
}

#[cfg(test)]
mod drag_tests {
    use super::*;
    use crate::ui::testing::{Stage, button, moved};
    use eframe::egui::{Sense, pos2, vec2};

    /// A text field is two widgets: its body, and the editable text on top
    /// of it. Dragging a selection drags the text widget — and the body,
    /// which is the one being pressed, must go on knowing where the pointer
    /// is. It used to lose it, and its light jumped to the middle.
    #[test]
    fn a_pressed_control_keeps_the_pointer_while_a_part_of_it_is_dragged() {
        let mut stage = Stage::new();
        let show = |stage: &mut Stage, events: Vec<egui::Event>, pressed: bool| {
            stage.frame(events, |ui| {
                let (rect, inner) = ui.allocate_exact_size(vec2(200.0, 36.0), Sense::drag());
                let body = ui.scope_id().with("body");
                let signals = Signals {
                    hovered: true,
                    pressed,
                    focused: false,
                };
                let ix = Interaction::track_signals(ui, body, rect, signals);
                (ix, inner.dragged())
            })
        };
        let start = pos2(180.0, 20.0);
        show(&mut stage, vec![moved(start)], false);
        show(&mut stage, vec![button(start, true)], true);
        show(&mut stage, vec![moved(pos2(150.0, 22.0))], true);
        let (ix, inner_dragged) = show(&mut stage, vec![moved(pos2(120.0, 22.0))], true);
        assert!(inner_dragged, "the part on top is what egui calls dragged");
        assert!(ix.press > 0.2, "{ix:?}");
        assert!(
            ix.pointer.is_some(),
            "the body still knows where the pointer is"
        );
    }
}

#[cfg(test)]
mod press_tests {
    use super::*;
    use eframe::egui::{Event, PointerButton, RawInput, pos2, vec2};

    /// One frame with a pressable control at the top-left; returns what it
    /// saw: `(interaction, clicked)`.
    fn frame(ctx: &egui::Context, time: f64, events: Vec<Event>) -> (Interaction, bool) {
        let input = RawInput {
            time: Some(time),
            events,
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0))),
            ..Default::default()
        };
        let mut seen = None;
        let mut output = ctx.run_ui(input, |ui| {
            let (rect, response) = pressable(ui, vec2(120.0, 44.0));
            let ix = Interaction::track(ui, response.id, rect, &response);
            seen = Some((ix, response.clicked()));
        });
        output.textures_delta.clear();
        seen.unwrap()
    }

    fn button(pos: egui::Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        }
    }

    fn context() -> egui::Context {
        let ctx = egui::Context::default();
        crate::ui::motion::update_settings(&ctx, |s| {
            s.forced = Some(crate::ui::motion::Policy::Full);
        });
        ctx
    }

    /// The bug the owner found: holding the button and moving the pointer
    /// switched the control's light off, because egui stopped calling it
    /// pressed.
    #[test]
    fn a_control_stays_pressed_while_the_pointer_moves_and_long_after() {
        let ctx = context();
        let inside = pos2(40.0, 25.0);
        frame(&ctx, 0.0, vec![Event::PointerMoved(inside)]);
        frame(&ctx, 0.1, vec![button(inside, true)]);
        frame(&ctx, 0.2, vec![]);
        // Moved well past egui's click distance, still over the control.
        let (moved, _) = frame(&ctx, 0.6, vec![Event::PointerMoved(pos2(90.0, 30.0))]);
        assert!(moved.press > 0.9, "press dropped on move: {moved:?}");
        // Held for seconds: still pressed, the light fully spread.
        let (held, clicked) = frame(&ctx, 3.0, vec![]);
        assert!(held.press > 0.99 && held.hold > 0.99, "{held:?}");
        assert!(held.pointer.is_some() && !clicked);
        // Dragged off while held: still pressed, and it knows where to.
        let (off, _) = frame(&ctx, 3.1, vec![Event::PointerMoved(pos2(260.0, 30.0))]);
        assert!(off.press > 0.99, "{off:?}");
        assert!(off.pointer.is_some_and(|pointer| pointer.x > 100.0));
    }

    #[test]
    fn letting_go_over_the_control_acts_however_long_the_hold() {
        let ctx = context();
        let inside = pos2(40.0, 25.0);
        frame(&ctx, 0.0, vec![Event::PointerMoved(inside)]);
        frame(&ctx, 0.1, vec![button(inside, true)]);
        frame(&ctx, 0.5, vec![Event::PointerMoved(pos2(95.0, 30.0))]);
        let (_, clicked) = frame(&ctx, 2.5, vec![button(pos2(95.0, 30.0), false)]);
        assert!(
            clicked,
            "a long, wandering press let go over the control must act"
        );
    }

    #[test]
    fn letting_go_somewhere_else_cancels() {
        let ctx = context();
        let inside = pos2(40.0, 25.0);
        let outside = pos2(300.0, 200.0);
        frame(&ctx, 0.0, vec![Event::PointerMoved(inside)]);
        frame(&ctx, 0.1, vec![button(inside, true)]);
        frame(&ctx, 0.3, vec![Event::PointerMoved(outside)]);
        let (_, clicked) = frame(&ctx, 0.5, vec![button(outside, false)]);
        assert!(!clicked, "letting go off the control must not act");
        // And a plain quick click still works.
        frame(&ctx, 1.0, vec![Event::PointerMoved(inside)]);
        frame(&ctx, 1.1, vec![button(inside, true)]);
        let (_, clicked) = frame(&ctx, 1.2, vec![button(inside, false)]);
        assert!(clicked);
    }
}
