//! Debounce: waits for typing to pause before acting on it — so a search,
//! a filter or a check runs once for "dune", not for "d", "du", "dun" and
//! "dune". Any text field can have one ([`TextField::debounce`]); this is
//! the timing on its own, kept apart so it can be tested.
//!
//! [`TextField::debounce`]: crate::ui::components::TextField::debounce

/// What a debounce says on a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Poll {
    /// Nothing typed since it last settled.
    Idle,
    /// Typing; it settles at this time (in seconds, the clock it is given),
    /// unless more is typed first.
    Waiting(f64),
    /// Typing paused long enough: act now. Said once per pause.
    Settled,
}

/// A debounce of `pause` seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Debounce {
    pause: f64,
    due: Option<f64>,
}

impl Debounce {
    pub(crate) fn new(pause: f64) -> Self {
        Self {
            pause: pause.max(0.0),
            due: None,
        }
    }

    /// Something was typed at `now`: wait a full pause from here.
    pub(crate) fn changed(&mut self, now: f64) {
        self.due = Some(now + self.pause);
    }

    /// Where it is at `now`.
    pub(crate) fn poll(&mut self, now: f64) -> Poll {
        match self.due {
            None => Poll::Idle,
            Some(due) if now < due => Poll::Waiting(due),
            Some(_) => {
                self.due = None;
                Poll::Settled
            }
        }
    }

    /// Whether something typed is still waiting to settle.
    pub(crate) fn pending(&self) -> bool {
        self.due.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_settles_once_a_pause_after_the_last_change() {
        let mut debounce = Debounce::new(0.3);
        assert_eq!(debounce.poll(0.0), Poll::Idle);
        debounce.changed(0.0);
        debounce.changed(0.2);
        assert_eq!(
            debounce.poll(0.4),
            Poll::Waiting(0.5),
            "the clock restarted at 0.2"
        );
        assert!(debounce.pending());
        assert_eq!(debounce.poll(0.5), Poll::Settled);
        assert_eq!(debounce.poll(0.6), Poll::Idle, "once per pause");
        assert!(!debounce.pending());
    }
}
