//! The scenario's hands: pointer events fed to egui as if a mouse had made
//! them, and the real mouse and keyboard kept out while a scenario runs.
//!
//! Both happen in `eframe::App::raw_input_hook`, which eframe calls with the
//! frame's input *before* egui processes it — so an injected click goes
//! through hit-testing, hover, press and release like any other and lands on
//! whatever widget is really there. (Adding events from inside `App::ui`
//! does nothing: by then the frame's pointer state has been worked out.
//! That was tried first, and is why the tool this replaced poked app state
//! instead of clicking.) Nothing here touches the OS: the window needs no
//! focus, and the real cursor never moves.

use std::collections::VecDeque;

use eframe::egui;

/// Events waiting to be fed in, one batch per frame — a click is a move, a
/// press, a release and "pointer gone" on four consecutive frames, the way
/// a hand would do it.
#[derive(Default)]
pub(super) struct Synthetic {
    batches: VecDeque<Vec<egui::Event>>,
    /// What a person did to the window during the run; all of it ignored.
    pub(super) ignored: Ignored,
    /// Whether the window had OS focus last frame, to count gaining it.
    was_focused: bool,
}

/// Real input dropped while the scenario ran, and how often the window
/// became the focused one. A clean run shows zeros.
#[derive(Default, Clone, Copy)]
pub(super) struct Ignored {
    pub(super) events: u32,
    pub(super) clicks: u32,
    pub(super) key_presses: u32,
    pub(super) focus_gained: u32,
}

impl Synthetic {
    /// A primary-button click at `pos` (points).
    pub(super) fn click(&mut self, pos: egui::Pos2) {
        self.batches.push_back(vec![egui::Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.batches.push_back(vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            }]);
        }
        self.batches.push_back(vec![egui::Event::PointerGone]);
    }

    /// A turn of the mouse wheel with the pointer at `pos`.
    pub(super) fn scroll(&mut self, pos: egui::Pos2, delta: egui::Vec2) {
        self.batches.push_back(vec![egui::Event::PointerMoved(pos)]);
        self.batches.push_back(vec![egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: egui::Modifiers::NONE,
        }]);
        self.batches.push_back(vec![egui::Event::PointerGone]);
    }

    /// Whether everything queued has been handed to egui.
    pub(super) fn is_idle(&self) -> bool {
        self.batches.is_empty()
    }

    /// Call from `raw_input_hook`: drops what the real mouse and keyboard
    /// sent this frame and adds the next batch of our own.
    pub(super) fn apply(&mut self, raw_input: &mut egui::RawInput) {
        if raw_input.focused && !self.was_focused {
            self.ignored.focus_gained += 1;
        }
        self.was_focused = raw_input.focused;

        let ignored = &mut self.ignored;
        raw_input.events.retain(|event| {
            // Held modifier keys arrive as an event of their own (egui 0.37);
            // dropped like the rest, so our clicks are never Ctrl- or
            // Shift-clicks, but not counted: a key held is not an action.
            if matches!(event, egui::Event::ModifiersChanged(_)) {
                return false;
            }
            let from_a_person = match event {
                egui::Event::PointerButton { pressed, .. } => {
                    ignored.clicks += u32::from(*pressed);
                    true
                }
                egui::Event::Key { pressed, .. } => {
                    ignored.key_presses += u32::from(*pressed);
                    true
                }
                egui::Event::PointerMoved(_)
                | egui::Event::MouseMoved(_)
                | egui::Event::PointerGone
                | egui::Event::MouseWheel { .. }
                | egui::Event::Zoom(_)
                | egui::Event::Touch { .. }
                | egui::Event::Text(_)
                | egui::Event::Copy
                | egui::Event::Cut
                | egui::Event::Paste(_) => true,
                _ => false,
            };
            ignored.events += u32::from(from_a_person);
            !from_a_person
        });
        raw_input.dropped_files.clear();
        raw_input.hovered_files.clear();

        if let Some(batch) = self.batches.pop_front() {
            raw_input.events.extend(batch);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_input_is_dropped_and_counted_while_ours_goes_in_a_frame_at_a_time() {
        let mut synthetic = Synthetic::default();
        synthetic.click(egui::pos2(10.0, 20.0));

        let mut frame = egui::RawInput {
            focused: true,
            events: vec![
                egui::Event::PointerMoved(egui::pos2(500.0, 500.0)),
                egui::Event::PointerButton {
                    pos: egui::pos2(500.0, 500.0),
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::ModifiersChanged(egui::Modifiers::CTRL),
                egui::Event::WindowFocused(true),
            ],
            ..Default::default()
        };
        synthetic.apply(&mut frame);

        // The person's move and click are gone, and the held Ctrl key
        // (dropped, not counted); the window event and our own first batch
        // (the move) remain.
        assert_eq!(
            frame.events,
            vec![
                egui::Event::WindowFocused(true),
                egui::Event::PointerMoved(egui::pos2(10.0, 20.0)),
            ]
        );
        let ignored = synthetic.ignored;
        assert_eq!(
            (ignored.events, ignored.clicks, ignored.focus_gained),
            (2, 1, 1)
        );

        // Press, release, gone: three more frames.
        for _ in 0..3 {
            assert!(!synthetic.is_idle());
            synthetic.apply(&mut egui::RawInput::default());
        }
        assert!(synthetic.is_idle());
    }
}
