//! Search field: a text field for finding things — a capsule with a
//! magnifying glass at its start and, once something is typed, a button at
//! its end that clears it. Escape clears it too.
//!
//! This is the one text field Apple itself makes of glass (in a toolbar).
//! Everything about typing in it is a [`TextField`]'s.

use eframe::egui::{self, Key, Response, Widget};

use crate::ui::material::Glass;

use super::text_field::TextField;
use crate::ui::tokens::Size;
use crate::widgets::icon::lucide;

/// A search field. `ui.add(SearchField::new(&mut query, "Search your library"))`.
#[must_use = "a SearchField does nothing until it is added to a Ui"]
pub(crate) struct SearchField<'a> {
    query: &'a mut String,
    hint: &'a str,
    size: Size,
    width: f32,
    glass: Glass,
    debounce: Option<f64>,
}

impl<'a> SearchField<'a> {
    /// `hint` is shown while the field is empty and names it for
    /// accessibility and tests.
    pub(crate) fn new(query: &'a mut String, hint: &'a str) -> Self {
        Self {
            query,
            hint,
            size: Size::default(),
            width: 280.0,
            glass: Glass::Standard,
            debounce: None,
        }
    }

    /// Waits for typing to pause before saying the search has settled
    /// ([`text_field::settled`](super::text_field::settled)).
    pub(crate) fn debounce(mut self, seconds: f64) -> Self {
        self.debounce = Some(seconds);
        self
    }

    /// The glass it is made of: [`Glass::Bar`] when it is part of the
    /// app's chrome (the quick switcher's field).
    pub(crate) fn glass(mut self, glass: Glass) -> Self {
        self.glass = glass;
        self
    }

    pub(crate) fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    pub(crate) fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
}

impl Widget for SearchField<'_> {
    fn ui(self, ui: &mut egui::Ui) -> Response {
        let mut field = TextField::new(&mut *self.query, self.hint)
            .icon(lucide::SEARCH)
            .capsule()
            .clearable(true)
            .size(self.size)
            .width(self.width)
            .glass(self.glass);
        if let Some(pause) = self.debounce {
            field = field.debounce(pause);
        }
        let mut response = ui.add(field);
        // Escape leaves the field (egui's doing) and empties it (ours).
        if response.lost_focus()
            && ui.input(|i| i.key_pressed(Key::Escape))
            && !self.query.is_empty()
        {
            self.query.clear();
            response.mark_changed();
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::testing::{Stage, button, key, moved};
    use eframe::egui::{Event, pos2};

    #[test]
    fn the_button_at_its_end_and_escape_both_clear_it() {
        let mut stage = Stage::new();
        let mut query = String::new();
        let mut show = |stage: &mut Stage, events: Vec<Event>| {
            stage.frame(events, |ui| {
                let response = ui.add(SearchField::new(&mut query, "Search").width(240.0));
                (response.changed(), query.clone())
            })
        };
        // The field is the first thing on the stage: 240 wide, from the
        // stage's margin. Click into it and type.
        let inside = pos2(90.0, 24.0);
        show(&mut stage, vec![moved(inside)]);
        show(&mut stage, vec![button(inside, true)]);
        show(&mut stage, vec![button(inside, false)]);
        show(&mut stage, vec![Event::Text("alien".to_owned())]);
        let (_, typed) = show(&mut stage, vec![]);
        assert_eq!(typed, "alien");

        // The clear button sits at the field's right end.
        let glass_right = stage
            .glass
            .iter()
            .map(egui::Rect::right)
            .fold(0.0_f32, f32::max);
        let clear = pos2(glass_right - 12.0 - 24.0, 24.0);
        show(&mut stage, vec![moved(clear)]);
        show(&mut stage, vec![button(clear, true)]);
        let (changed, typed) = show(&mut stage, vec![button(clear, false)]);
        assert!(
            typed.is_empty() && changed,
            "cleared by its button: {typed:?}"
        );

        show(&mut stage, vec![Event::Text("x".to_owned())]);
        let (_, typed) = show(&mut stage, vec![]);
        assert_eq!(typed, "x", "still focused after clearing");
        let (changed, typed) = show(&mut stage, vec![key(Key::Escape, true)]);
        assert!(typed.is_empty() && changed, "cleared by Escape");
    }
}
