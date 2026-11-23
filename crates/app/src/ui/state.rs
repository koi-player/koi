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

use eframe::egui::{self, Id, Rect, Response, Vec2};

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

fn forced_id() -> Id {
    Id::unique("jellyrs.ui.forced_state")
}

/// Forces every component drawn after this call into `state` (or back to
/// normal with `None`). For the gallery's state grid and for tests.
pub(crate) fn force(ctx: &egui::Context, state: Option<Forced>) {
    ctx.data_mut(|d| match state {
        Some(state) => {
            d.insert_temp(forced_id(), state);
        }
        None => d.remove::<Forced>(forced_id()),
    });
}

/// The state components are currently forced into, if any.
#[must_use]
pub(crate) fn forced(ctx: &egui::Context) -> Option<Forced> {
    ctx.data(|d| d.get_temp::<Forced>(forced_id()))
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
    pub(crate) fn track(ui: &egui::Ui, id: Id, rect: Rect, response: &Response) -> Self {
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

    /// Like [`track`](Self::track), for a control whose hover, press and
    /// focus do not come from one response — a text field, whose editable
    /// part sits on top of its body.
    pub(crate) fn track_signals(ui: &egui::Ui, id: Id, rect: Rect, signals: Signals) -> Self {
        let ctx = ui.ctx();
        if let Some(state) = forced(ctx) {
            return Self::of_forced(state, rect);
        }

        let enabled = ui.is_enabled();
        let hovered = enabled && signals.hovered;
        let pressed = enabled && signals.pressed;
        let focused = enabled && signals.focused;

        let amount = |on: bool| if on { 1.0 } else { 0.0 };
        let hover = motion::animate(ctx, id.with("ix-hover"), amount(hovered), Preset::Hover);
        let press = motion::animate(ctx, id.with("ix-press"), amount(pressed), Preset::Press);
        let hold = motion::animate(ctx, id.with("ix-hold"), amount(pressed), Preset::Smooth);
        let focus = motion::animate(ctx, id.with("ix-focus"), amount(focused), Preset::FadeQuick);

        // Something else is being dragged: this control stays asleep.
        let busy_elsewhere = ctx.dragged_id().is_some_and(|dragged| dragged != id);
        let pointer_pos = if enabled && !busy_elsewhere {
            ctx.pointer_latest_pos()
        } else {
            None
        };
        let near = pointer_pos.map_or(0.0, |pos| nearness(rect.distance_to_pos(pos)));
        let near = if pressed { 1.0 } else { near };
        let proximity = motion::animate(ctx, id.with("ix-near"), near, Preset::Hover);
        let pointer = pointer_pos
            .filter(|_| proximity > 0.001)
            .map(|pos| pos - rect.center());

        let (spill, spill_from) = exchange_light(ctx, id, rect, press.max(hold));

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

/// The controls that were lit on the last frame and on this one. Only
/// pressed controls are ever in here, so both lists are almost always empty.
#[derive(Clone, Debug, Default)]
struct Field {
    frame_plus_one: u64,
    previous: Vec<Lit>,
    current: Vec<Lit>,
}

fn field_id() -> Id {
    Id::unique("jellyrs.ui.light_field")
}

/// Records how lit this control is, and returns the light reaching it from
/// neighbours that were lit on the previous frame: `(amount, entry point)`.
///
/// Apple describes pressed glass as lighting up from the contact point and
/// the light carrying onto nearby glass (WWDC25 session 219). One frame late
/// by construction — controls are drawn in order, so a control cannot know
/// what one drawn after it is doing this frame.
fn exchange_light(ctx: &egui::Context, id: Id, rect: Rect, energy: f32) -> (f32, Vec2) {
    let frame_plus_one = ctx.cumulative_frame_nr() + 1;
    ctx.data_mut(|d| {
        let field = d.get_temp_mut_or_default::<Field>(field_id());
        if field.frame_plus_one != frame_plus_one {
            field.previous = std::mem::take(&mut field.current);
            field.frame_plus_one = frame_plus_one;
        }
        if energy > 0.02 {
            field.current.push(Lit { id, rect, energy });
        }
        let mut best = (0.0_f32, Vec2::ZERO);
        for lit in field.previous.iter().filter(|lit| lit.id != id) {
            let amount = spill_amount(rect, lit.rect, lit.energy);
            if amount > best.0 {
                let entry = rect.clamp(lit.rect.center()) - rect.center();
                best = (amount, entry);
            }
        }
        best
    })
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
