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
pub struct SearchField<'a> {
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
    pub fn new(query: &'a mut String, hint: &'a str) -> Self {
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
    pub fn debounce(mut self, seconds: f64) -> Self {
        self.debounce = Some(seconds);
        self
    }

    /// The glass it is made of: [`Glass::Bar`] when it is part of the
    /// app's chrome (the quick switcher's field).
    pub fn glass(mut self, glass: Glass) -> Self {
        self.glass = glass;
        self
    }

    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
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
