//! Trickplay: the small pictures shown over the player's bar while the
//! pointer moves along it, when the server has made them (Jellyfin 10.9+,
//! a library setting).
//!
//! The server keeps them as tile sheets — a grid of `columns × rows`
//! thumbnails per JPEG, one thumbnail every `interval`, sheets numbered from
//! 0. One picture is a part of one sheet.

use api::{BaseItemDto, ImageType};
use eframe::egui::{Rect, Vec2, pos2};

use crate::images::ImageKey;

/// The thumbnail width wanted: the smallest the server has at least this
/// wide, else its widest.
const WANTED_WIDTH: u32 = 320;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Trickplay {
    item_id: String,
    width: u32,
    /// One thumbnail's size, in pixels.
    pub(crate) size: Vec2,
    columns: u32,
    rows: u32,
    count: u32,
    /// Seconds between thumbnails.
    interval: f64,
}

impl Trickplay {
    /// The item's trickplay, if the server made any.
    pub(crate) fn from_item(item: &BaseItemDto) -> Option<Self> {
        let item_id = item.id.clone()?;
        let source = item
            .media_sources
            .first()
            .and_then(|s| s.id.as_ref())
            .and_then(|id| item.trickplay.get(id))
            .or_else(|| item.trickplay.values().next())?;
        let mut sizes: Vec<_> = source.values().collect();
        sizes.sort_by_key(|info| info.width);
        let info = sizes
            .iter()
            .find(|info| info.width >= WANTED_WIDTH)
            .or_else(|| sizes.last())?;
        (info.thumbnail_count > 0 && info.tile_width > 0 && info.tile_height > 0).then(|| Self {
            item_id,
            width: info.width,
            #[allow(clippy::cast_precision_loss, reason = "a thumbnail's pixels")]
            size: Vec2::new(info.width as f32, info.height as f32),
            columns: info.tile_width,
            rows: info.tile_height,
            count: info.thumbnail_count,
            interval: f64::from(info.interval.max(1)) / 1000.0,
        })
    }

    fn per_sheet(&self) -> u32 {
        self.columns * self.rows
    }

    /// The thumbnail nearest `seconds` in: its sheet's key and where it is
    /// on that sheet, in pixels.
    pub(crate) fn at(&self, seconds: f64) -> (ImageKey, Rect) {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a thumbnail's number in a film"
        )]
        let n = ((seconds.max(0.0) / self.interval) as u32).min(self.count - 1);
        let within = n % self.per_sheet();
        #[allow(clippy::cast_precision_loss, reason = "a few thousand pixels")]
        let min = pos2(
            (within % self.columns) as f32 * self.size.x,
            (within / self.columns) as f32 * self.size.y,
        );
        (
            self.sheet(n / self.per_sheet()),
            Rect::from_min_size(min, self.size),
        )
    }

    fn sheet(&self, sheet: u32) -> ImageKey {
        ImageKey::new(
            &self.item_id,
            ImageType::Trickplay {
                width: self.width,
                sheet,
            },
            self.width * self.columns,
        )
    }

    /// The sheets around `seconds`, for the app to fetch: the one it is on
    /// and the next, so a pointer moving along the bar finds them there.
    pub(crate) fn wanted_near(&self, seconds: f64) -> Vec<(ImageKey, Option<String>)> {
        let (key, _) = self.at(seconds);
        let ImageType::Trickplay { sheet, .. } = key.kind else {
            return Vec::new();
        };
        let last = (self.count - 1) / self.per_sheet();
        let mut wanted = vec![(key, None)];
        if sheet < last {
            wanted.push((self.sheet(sheet + 1), None));
        }
        wanted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_finds_its_tile_on_its_sheet() {
        let trickplay = Trickplay {
            item_id: "film".to_owned(),
            width: 320,
            size: Vec2::new(320.0, 180.0),
            columns: 10,
            rows: 10,
            count: 250,
            interval: 10.0,
        };
        // Thumbnail 123: the second sheet, row 2, column 3.
        let (key, place) = trickplay.at(1235.0);
        assert_eq!(
            key.kind,
            ImageType::Trickplay {
                width: 320,
                sheet: 1
            }
        );
        assert_eq!(place.min, pos2(960.0, 360.0));
        // Past the end: the last one.
        let (key, _) = trickplay.at(1.0e6);
        assert_eq!(
            key.kind,
            ImageType::Trickplay {
                width: 320,
                sheet: 2
            }
        );
    }
}
