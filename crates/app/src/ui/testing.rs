//! A stage for tests: runs UI frames without a window and plays pointer and
//! keyboard events at it, so a component's behaviour under a mouse or a
//! keyboard can be checked without either.

use eframe::egui::{
    self, CursorIcon, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, pos2, vec2,
};

/// One simulated frame's worth of time, in seconds.
const FRAME: f64 = 1.0 / 60.0;

/// A headless UI that frames can be run on.
pub(crate) struct Stage {
    pub(crate) ctx: egui::Context,
    time: f64,
    /// The cursor the last frame asked for.
    pub(crate) cursor: CursorIcon,
    /// Where the last frame drew glass: the area of each glass panel.
    pub(crate) glass: Vec<Rect>,
}

impl Stage {
    /// A stage with the app's fonts and full motion.
    pub(crate) fn new() -> Self {
        let ctx = egui::Context::default();
        crate::ui::fonts::install(&ctx);
        crate::ui::motion::update_settings(&ctx, |s| {
            s.forced = Some(crate::ui::motion::Policy::Full);
        });
        Self {
            ctx,
            time: 0.0,
            cursor: CursorIcon::Default,
            glass: Vec::new(),
        }
    }

    /// Runs one frame with `events` and returns what `add` returned.
    pub(crate) fn frame<R>(
        &mut self,
        events: Vec<Event>,
        mut add: impl FnMut(&mut egui::Ui) -> R,
    ) -> R {
        self.time += FRAME;
        let input = RawInput {
            time: Some(self.time),
            events,
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 400.0))),
            ..Default::default()
        };
        let mut result = None;
        let mut output = self.ctx.run_ui(input, |ui| {
            result = Some(add(ui));
        });
        output.textures_delta.clear();
        self.cursor = output.platform_output.cursor_icon;
        self.glass = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                Shape::Callback(callback) => Some(callback.rect),
                _ => None,
            })
            .collect();
        result.unwrap()
    }

    /// Runs `frames` quiet frames — time for animations to settle — and
    /// returns what the last one returned.
    pub(crate) fn settle<R>(
        &mut self,
        frames: usize,
        mut add: impl FnMut(&mut egui::Ui) -> R,
    ) -> R {
        let mut last = self.frame(Vec::new(), &mut add);
        for _ in 1..frames {
            last = self.frame(Vec::new(), &mut add);
        }
        last
    }
}

/// The pointer moves to `pos`.
pub(crate) fn moved(pos: Pos2) -> Event {
    Event::PointerMoved(pos)
}

/// The primary button goes down (`true`) or up at `pos`.
pub(crate) fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::default(),
    }
}

/// `key` goes down (`true`) or up.
pub(crate) fn key(key: Key, pressed: bool) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::default(),
    }
}
