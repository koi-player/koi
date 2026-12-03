//! The part of a chosen picture that becomes the profile picture: a
//! square, moved and scaled over the picture, never past its edges. Pure:
//! the dialog in `profile.rs` draws it and the app cuts the picture to it.

use eframe::egui::{Rect, Vec2};

/// The most the square can be scaled in: a quarter of the shorter side.
pub(crate) const MOST: f32 = 4.0;

/// The square over a picture of a given size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Crop {
    /// The square's middle, in the picture's pixels.
    middle: Vec2,
    /// 1: the square is as large as the picture's shorter side; up to
    /// [`MOST`].
    zoom: f32,
}

impl Crop {
    /// The largest square, in the picture's middle.
    pub(crate) fn new(size: Vec2) -> Self {
        Self {
            middle: size * 0.5,
            zoom: 1.0,
        }
    }

    pub(crate) fn zoom(self) -> f32 {
        self.zoom
    }

    /// The square's side, in the picture's pixels.
    fn side(self, size: Vec2) -> f32 {
        size.min_elem() / self.zoom
    }

    /// Dragged by `by` points on a stage `stage` points across: the
    /// picture follows the pointer, so the square goes the other way.
    pub(crate) fn dragged(self, size: Vec2, stage: f32, by: Vec2) -> Self {
        let pixels = self.side(size) / stage.max(1.0);
        Self {
            middle: self.middle - by * pixels,
            ..self
        }
        .kept_in(size)
    }

    /// Scaled to `zoom` (kept between 1 and [`MOST`]), about its middle.
    pub(crate) fn zoomed(self, size: Vec2, zoom: f32) -> Self {
        Self {
            zoom: zoom.clamp(1.0, MOST),
            ..self
        }
        .kept_in(size)
    }

    /// Moved back inside the picture.
    fn kept_in(self, size: Vec2) -> Self {
        let half = self.side(size) * 0.5;
        let clamp = |at: f32, length: f32| at.clamp(half, (length - half).max(half));
        Self {
            middle: Vec2::new(clamp(self.middle.x, size.x), clamp(self.middle.y, size.y)),
            ..self
        }
    }

    /// The square in whole pixels, `[left, top, side]`, inside a picture
    /// of `width` × `height`.
    pub(crate) fn square(self, width: u32, height: u32) -> [u32; 3] {
        #[allow(clippy::cast_precision_loss, reason = "a picture's pixel count")]
        let picture = Vec2::new(width as f32, height as f32);
        let exact = self.side(picture);
        let min = self.middle - Vec2::splat(exact * 0.5);
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "rounded and clamped to the picture"
        )]
        let whole = |value: f32| value.round().max(0.0) as u32;
        let side = whole(exact).clamp(1, width.min(height).max(1));
        let left = whole(min.x).min(width.saturating_sub(side));
        let top = whole(min.y).min(height.saturating_sub(side));
        [left, top, side]
    }

    /// Where the whole picture is drawn so that the square fills `stage`.
    pub(crate) fn placed(self, size: Vec2, stage: Rect) -> Rect {
        let scale = stage.width() / self.side(size);
        Rect::from_min_size(stage.center() - self.middle * scale, size * scale)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_starts_as_the_largest_square_in_the_middle() {
        let crop = Crop::new(Vec2::new(400.0, 200.0));
        assert_eq!(crop.square(400, 200), [100, 0, 200]);
    }

    #[test]
    fn it_never_goes_past_the_pictures_edges() {
        let size = Vec2::new(400.0, 200.0);
        // Dragged far to the right: the picture follows, the square goes
        // to the left edge and stops there.
        let crop = Crop::new(size).dragged(size, 200.0, Vec2::new(10_000.0, 0.0));
        assert_eq!(crop.square(400, 200), [0, 0, 200]);
        // Scaled in, out of range, then dragged down: still inside.
        let crop =
            Crop::new(size)
                .zoomed(size, 9.0)
                .dragged(size, 200.0, Vec2::new(0.0, -10_000.0));
        assert!((crop.zoom() - MOST).abs() < f32::EPSILON);
        assert_eq!(crop.square(400, 200), [175, 150, 50]);
    }
}
