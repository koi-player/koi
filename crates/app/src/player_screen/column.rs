//! The column of things that float over the right of the picture, above
//! the bar (owner, 2026-11-28: "a fix that always works"): Skip intro, who
//! is watching, and anything added later. Nothing there places itself:
//! each asks the column for its size and is given the next free place, one
//! above another, from the floor up — so two can never overlap, and what
//! has no room left is simply not shown.
//!
//! The floor is what the controls leave free: the window's foot while they
//! are hidden, just above the bar while they show, above the chapter strip
//! while it is open — and nothing at all while the episode list fills the
//! side (`cinema::floor`).

use eframe::egui::{Rect, Vec2, pos2};

/// The room between two things in the column.
const GAP: f32 = 10.0;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Column {
    /// Everything is right-aligned on this edge.
    right: f32,
    /// The bottom of the next place.
    floor: f32,
    /// Nothing may reach above this (the top corner's buttons).
    ceiling: f32,
}

impl Column {
    pub(crate) fn new(right: f32, floor: f32, ceiling: f32) -> Self {
        Self {
            right,
            floor,
            ceiling,
        }
    }

    /// The next free place for something `size` big — right-aligned, just
    /// above the last one — or `None` if there is no room left.
    pub(crate) fn place(&mut self, size: Vec2) -> Option<Rect> {
        let top = self.floor - size.y;
        if top < self.ceiling {
            return None;
        }
        let rect = Rect::from_min_size(pos2(self.right - size.x, top), size);
        self.floor = top - GAP;
        Some(rect)
    }
}
