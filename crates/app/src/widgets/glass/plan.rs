//! Which glass takes a new picture of what is behind it, and which shares
//! one already taken (ADR-0010, docs/17 §17.7).
//!
//! Taking the picture — copying part of the frame being drawn into a
//! texture — is what glass costs: about as much for a small button as for a
//! panel, because it is the graphics card stopping to hand over what it has
//! drawn so far that takes the time, not the pixels. Sixty buttons in a row
//! do not need sixty pictures. Nothing is drawn under the second button
//! between the first one's picture and its own, so one picture, taken once
//! and covering all of them, serves the whole row.
//!
//! That is decided here, at the end of each pass, from what was really
//! drawn: every glass panel says where it is as it is painted, and
//! [`settle`] then walks each layer's shapes in the order they will be
//! drawn. A panel **shares** the picture of the panels before it as long as
//! nothing drawn since that picture lies under it; the first thing that
//! does — a label, an image, another piece of glass — makes it the start of
//! a new **group** with a picture of its own. So glass on glass (a lens on
//! a bar), a thumb over its track, a bar over a page that scrolled under it
//! all come out as they did when every panel took its own.
//!
//! What a group shares is a picture, taken once, of all its members' areas;
//! whichever member is drawn first takes it (the first in the list may be
//! clipped away and never drawn).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use eframe::egui::layers::ShapeIdx;
use eframe::egui::{self, Id, LayerId, Rect, Shape};

/// Panels closer together than this, in points, are pictured in one piece.
const NEAR: f32 = 48.0;

/// What a group of glass panels shares: where the picture behind them is
/// taken, how many levels of blur are made from it, and whether that has
/// been done yet this frame.
#[derive(Debug)]
pub(super) struct Group {
    /// The areas to picture, in points.
    pub(super) regions: Vec<Rect>,
    /// How many blur levels the most frosted member reads.
    pub(super) levels: u8,
    taken: AtomicBool,
}

impl Group {
    pub(super) fn new(regions: Vec<Rect>, levels: u8) -> Self {
        Self {
            regions,
            levels,
            taken: AtomicBool::new(false),
        }
    }

    /// Whether this caller is the one to take the picture: true once.
    pub(super) fn take(&self) -> bool {
        !self.taken.swap(true, Ordering::Relaxed)
    }
}

/// Where a panel's group is put once the pass has been settled. Empty until
/// then — and for good if it never is, in which case the panel takes a
/// picture of its own.
pub(super) type Slot = Arc<OnceLock<Arc<Group>>>;

/// One glass panel, as it said it would be painted.
struct Entry {
    pass: u64,
    layer: LayerId,
    idx: ShapeIdx,
    panel: Panel,
    slot: Slot,
}

/// What deciding needs to know of a panel, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Panel {
    /// The glass itself.
    pub(super) body: Rect,
    /// What must be as it is on screen when the panel is drawn: the body
    /// and the little way past it that its blur reads.
    pub(super) must: Rect,
    /// What the picture should cover for this panel: `must`, and room for
    /// the blur levels to be made cleanly.
    pub(super) want: Rect,
    /// The blur levels it reads.
    pub(super) levels: u8,
}

#[derive(Default)]
struct Registry {
    hooked: bool,
    entries: Vec<Entry>,
}

fn registry(ctx: &egui::Context) -> Arc<Mutex<Registry>> {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Arc<Mutex<Registry>>>(Id::unique("jellyrs.glass.plan"))
            .clone()
    })
}

/// Notes a glass panel painted at `idx` of `layer` on this pass, and
/// returns where its group will be put. The first call on a context also
/// asks egui to call [`settle`] at the end of every pass.
pub(super) fn note(ctx: &egui::Context, layer: LayerId, idx: ShapeIdx, panel: Panel) -> Slot {
    let registry = registry(ctx);
    let slot = Slot::default();
    let hook = {
        let mut registry = registry
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        registry.entries.push(Entry {
            pass: ctx.cumulative_pass_nr(),
            layer,
            idx,
            panel,
            slot: Arc::clone(&slot),
        });
        !std::mem::replace(&mut registry.hooked, true)
    };
    if hook {
        ctx.on_end_pass("glass: share captures", Arc::new(|ui| settle(ui.ctx())));
    }
    slot
}

/// Decides, for every glass panel noted on this pass, which group it is in.
/// Runs at the end of the pass, when every shape is where it will be drawn.
fn settle(ctx: &egui::Context) {
    let pass = ctx.cumulative_pass_nr();
    let entries = {
        let registry = registry(ctx);
        let mut registry = registry
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        std::mem::take(&mut registry.entries)
    };
    // Panels of an earlier pass (the one this was first hooked in, or one
    // egui threw away) say where shapes *were*: they keep to themselves.
    let mut entries: Vec<Entry> = entries.into_iter().filter(|e| e.pass == pass).collect();
    if entries.is_empty() {
        return;
    }
    entries.sort_by_key(|e| (e.layer.order, e.layer.id.value(), e.idx.0));
    for layer in entries.chunk_by(|a, b| a.layer == b.layer) {
        let Some(first) = layer.first() else {
            continue;
        };
        // A layer that is moved or scaled as a whole is drawn somewhere
        // other than where its shapes say: its panels keep to themselves.
        if ctx.layer_transform_to_global(first.layer).is_some() {
            continue;
        }
        let groups = ctx.graphics(|graphics| {
            let list = graphics.get(first.layer)?;
            let mut panels = layer.iter().peekable();
            let from = first.idx.0;
            let items = list
                .all_entries()
                .enumerate()
                .skip(from)
                .map(|(at, clipped)| {
                    if panels.peek().is_some_and(|entry| entry.idx.0 == at) {
                        panels
                            .next()
                            .map_or(Item::Nothing, |e| Item::Panel(e.panel))
                    } else {
                        Item::Other(drawn(&clipped.shape, clipped.clip_rect))
                    }
                });
            Some(group(items))
        });
        let Some(groups) = groups else {
            continue;
        };
        // One per panel, in the order they are drawn. Fewer than there are
        // panels means a panel's shape was not where it said: all of them
        // then keep to themselves.
        if groups.len() != layer.len() {
            continue;
        }
        for (entry, group) in layer.iter().zip(groups) {
            let _ = entry.slot.set(group);
        }
    }
}

/// The area a shape is drawn in, or nothing.
fn drawn(shape: &Shape, clip: Rect) -> Rect {
    if matches!(shape, Shape::Noop) {
        return Rect::NOTHING;
    }
    shape.visual_bounding_rect().intersect(clip)
}

/// One thing in a layer's list, in drawing order.
#[derive(Clone, Copy, Debug)]
pub(super) enum Item {
    /// A glass panel.
    Panel(Panel),
    /// Anything else, and where it is drawn.
    Other(Rect),
    /// Nothing that is drawn.
    Nothing,
}

/// Groups the panels among `items`: one group per panel, in order, shared
/// between the panels that are in it.
pub(super) fn group(items: impl Iterator<Item = Item>) -> Vec<Arc<Group>> {
    /// A group being gathered.
    struct Open {
        members: Vec<Panel>,
        /// Everything drawn since the group began, glass included.
        since: Vec<Rect>,
    }
    fn close(open: &Open, out: &mut Vec<Arc<Group>>) {
        let wants: Vec<Rect> = open.members.iter().map(|p| p.want).collect();
        let levels = open.members.iter().map(|p| p.levels).max().unwrap_or(0);
        let group = Arc::new(Group::new(near(&wants), levels));
        out.extend(open.members.iter().map(|_| Arc::clone(&group)));
    }

    let mut out = Vec::new();
    let mut open: Option<Open> = None;
    for item in items {
        match item {
            Item::Nothing => {}
            Item::Other(rect) => {
                if let Some(open) = &mut open
                    && rect.is_positive()
                {
                    open.since.push(rect);
                }
            }
            Item::Panel(panel) => {
                let shares = open
                    .as_ref()
                    .is_some_and(|open| !open.since.iter().any(|r| r.intersects(panel.must)));
                if !shares && let Some(done) = open.take() {
                    close(&done, &mut out);
                }
                let gathering = open.get_or_insert_with(|| Open {
                    members: Vec::new(),
                    since: Vec::new(),
                });
                gathering.members.push(panel);
                // Glass is itself something later glass may be lying on.
                gathering.since.push(panel.body);
            }
        }
    }
    if let Some(done) = open {
        close(&done, &mut out);
    }
    out
}

/// `rects` with those near each other joined into one area each, so that a
/// row of buttons is pictured in one piece and two panels at opposite ends
/// of the window are not pictured along with everything between them.
fn near(rects: &[Rect]) -> Vec<Rect> {
    let mut areas: Vec<Rect> = Vec::new();
    for &rect in rects {
        let mut joined = rect;
        // Joining may bring another area within reach: go round again.
        loop {
            let before = areas.len();
            areas.retain(|area| {
                let close = area.expand(NEAR).intersects(joined);
                if close {
                    joined = joined.union(*area);
                }
                !close
            });
            if areas.len() == before {
                break;
            }
        }
        areas.push(joined);
    }
    areas
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{pos2, vec2};

    fn panel(x: f32, y: f32) -> Panel {
        let body = Rect::from_min_size(pos2(x, y), vec2(60.0, 28.0));
        Panel {
            body,
            must: body.expand(1.0),
            want: body.expand(2.0),
            levels: 0,
        }
    }

    fn label_on(panel: Panel) -> Item {
        Item::Other(panel.body.shrink(6.0))
    }

    /// The whole point: a row of buttons, each with its label drawn on it,
    /// is one picture — a label is on its own button, not under the next.
    #[test]
    fn a_row_of_buttons_shares_one_picture() {
        let row: Vec<Panel> = (0..6u8).map(|i| panel(f32::from(i) * 70.0, 10.0)).collect();
        let items = row.iter().flat_map(|&p| [Item::Panel(p), label_on(p)]);
        let groups = group(items);
        assert_eq!(groups.len(), 6);
        assert!(groups.iter().all(|g| Arc::ptr_eq(g, &groups[0])));
        assert_eq!(groups[0].regions.len(), 1, "near each other: one area");
        assert!(groups[0].regions[0].contains_rect(row[5].want));
        // Taken once, by whoever is drawn first.
        assert!(groups[3].take());
        assert!(!groups[0].take());
    }

    /// Glass sees what is under it: anything drawn under a panel since the
    /// last picture — a page that scrolled under a bar, a track under a
    /// thumb — means a new picture.
    #[test]
    fn something_drawn_under_a_panel_gets_it_a_new_picture() {
        let (first, second) = (panel(0.0, 0.0), panel(200.0, 0.0));
        let poster = Item::Other(Rect::from_min_size(pos2(180.0, -20.0), vec2(120.0, 90.0)));
        let groups = group([Item::Panel(first), poster, Item::Panel(second)].into_iter());
        assert!(!Arc::ptr_eq(&groups[0], &groups[1]));
        // Drawn elsewhere, it changes nothing.
        let elsewhere = Item::Other(Rect::from_min_size(pos2(0.0, 300.0), vec2(500.0, 90.0)));
        let groups = group([Item::Panel(first), elsewhere, Item::Panel(second)].into_iter());
        assert!(Arc::ptr_eq(&groups[0], &groups[1]));
    }

    /// A lens on a bar shows the bar: glass lying on glass does not share
    /// the picture taken before that glass was drawn.
    #[test]
    fn glass_on_glass_sees_the_glass_under_it() {
        let bar = Panel {
            body: Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 44.0)),
            must: Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 44.0)),
            want: Rect::from_min_size(pos2(-20.0, -20.0), vec2(440.0, 84.0)),
            levels: 3,
        };
        let (lens, other) = (panel(40.0, 8.0), panel(140.0, 8.0));
        let groups = group([Item::Panel(bar), Item::Panel(lens), Item::Panel(other)].into_iter());
        assert!(
            !Arc::ptr_eq(&groups[0], &groups[1]),
            "the lens is on the bar"
        );
        assert!(
            Arc::ptr_eq(&groups[1], &groups[2]),
            "two things on the bar, not on each other, share one picture of it"
        );
        assert_eq!(groups[0].levels, 3);
        assert_eq!(
            groups[1].levels, 0,
            "blur is made only for those that read it"
        );
    }

    #[test]
    fn panels_far_apart_are_pictured_apart() {
        let (here, there) = (panel(0.0, 0.0), panel(900.0, 600.0));
        let groups = group([Item::Panel(here), Item::Panel(there)].into_iter());
        assert!(Arc::ptr_eq(&groups[0], &groups[1]), "one group");
        assert_eq!(
            groups[0].regions.len(),
            2,
            "but not the window between them"
        );
    }
}
