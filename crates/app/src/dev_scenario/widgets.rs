//! The scenario's eyes: which widgets are on screen, what they are called
//! and where they are — read from egui's accessibility tree, the same thing
//! `egui_kittest` reads in the headless tests. So a scenario says
//! `click "Play"`, never a pixel position, and the same name works in both
//! tiers.
//!
//! A widget is in the tree when it has said what it is: stock egui widgets
//! do, a custom-painted one must call `Response::widget_info` (see
//! `library::control_glass`).
//!
//! Building the tree costs egui a little every frame, so it is switched on
//! only while a step is looking for a widget ([`Widgets::watch`]) and off
//! again afterwards — a profiler segment that is just measuring does not
//! carry it.

use std::fmt::Write as _;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use eframe::egui;
use egui::accesskit;

/// One named thing on screen, as of the last finished frame.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Widget {
    pub(super) label: String,
    /// In points, window coordinates.
    pub(super) rect: egui::Rect,
    /// Whether it reacts to a click (a button or a card, as opposed to text).
    pub(super) clickable: bool,
}

#[derive(Default)]
struct Shared {
    watching: AtomicBool,
    /// The last frame's widgets, and how many frames have been captured
    /// since watching began — so a reader can tell fresh from stale.
    captured: Mutex<(u64, Vec<Widget>)>,
}

/// The UI thread's handle.
pub(super) struct Widgets {
    shared: Arc<Shared>,
}

/// Lives inside egui; sees each frame's output on its way to the backend.
struct Capture {
    shared: Arc<Shared>,
}

impl egui::Plugin for Capture {
    fn debug_name(&self) -> &'static str {
        "jellyrs scenario widget capture"
    }

    fn output_hook(&mut self, _ctx: &egui::Context, output: &mut egui::FullOutput) {
        if !self.shared.watching.load(Ordering::Relaxed) {
            return;
        }
        let Some(update) = &output.platform_output.accesskit_update else {
            return;
        };
        let widgets = update
            .nodes
            .iter()
            .filter_map(|(_, node)| {
                let label = node.label().filter(|label| !label.is_empty())?;
                let bounds = node.bounds()?;
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "accesskit's f64 points back to egui's f32"
                )]
                let rect = egui::Rect::from_min_max(
                    egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                    egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
                );
                Some(Widget {
                    label: label.to_owned(),
                    rect,
                    clickable: node.supports_action(accesskit::Action::Click),
                })
            })
            .collect();
        let mut captured = self
            .shared
            .captured
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        captured.0 += 1;
        captured.1 = widgets;
    }
}

impl Widgets {
    pub(super) fn new(ctx: &egui::Context) -> Self {
        let shared = Arc::new(Shared::default());
        ctx.add_plugin(Capture {
            shared: shared.clone(),
        });
        Self { shared }
    }

    /// Start (or stop) recording each frame's widgets. Nothing is known
    /// until a frame has been drawn after switching on: see [`Self::frame`].
    pub(super) fn watch(&self, ctx: &egui::Context, on: bool) {
        if self.shared.watching.swap(on, Ordering::Relaxed) == on {
            return;
        }
        if on {
            ctx.enable_accesskit();
        } else {
            ctx.disable_accesskit();
            let mut captured = self
                .shared
                .captured
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            *captured = (0, Vec::new());
        }
    }

    /// How many frames have been captured since watching began, and that
    /// last frame's widgets. Zero frames means "not known yet".
    pub(super) fn frame(&self) -> (u64, Vec<Widget>) {
        self.shared
            .captured
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// The widget called `name` — its whole name, ignoring case. Never part of
/// one: "Play" must not find "Close player". If several share the name (two
/// cards can have one title) it is the first, top to bottom. With
/// `clickable_only`, plain text is not considered: a card's title is also
/// written under it, and that label is not the card.
pub(super) fn find<'a>(
    widgets: &'a [Widget],
    name: &str,
    clickable_only: bool,
) -> Option<&'a Widget> {
    let wanted = name.to_lowercase();
    widgets
        .iter()
        .filter(|w| w.clickable || !clickable_only)
        .filter(|w| w.label.to_lowercase() == wanted)
        .min_by(|a, b| {
            (a.rect.top(), a.rect.left())
                .partial_cmp(&(b.rect.top(), b.rect.left()))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
}

/// The names of what can be clicked right now, for an error message that
/// lets the reader see what the scenario could have asked for instead.
pub(super) fn clickable_names(widgets: &[Widget]) -> String {
    /// More names than this is a wall of text, not a hint.
    const SHOWN: usize = 30;
    let mut names: Vec<&str> = widgets
        .iter()
        .filter(|w| w.clickable)
        .map(|w| w.label.as_str())
        .collect();
    names.dedup();
    if names.is_empty() {
        return "nothing clickable is on screen".to_owned();
    }
    let more = names.len().saturating_sub(SHOWN);
    let mut list = names
        .iter()
        .take(SHOWN)
        .map(|name| format!("{name:?}"))
        .collect::<Vec<_>>()
        .join(", ");
    if more > 0 {
        let _ = write!(list, ", and {more} more");
    }
    format!("clickable now: {list}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn widget(label: &str, top: f32, clickable: bool) -> Widget {
        Widget {
            label: label.to_owned(),
            rect: egui::Rect::from_min_size(egui::pos2(0.0, top), egui::vec2(10.0, 10.0)),
            clickable,
        }
    }

    #[test]
    fn a_widget_is_found_by_its_whole_name_and_text_is_not_a_button() {
        let widgets = [
            widget("Alien: Covenant", 300.0, false), // the title under the card
            widget("Alien: Covenant", 100.0, true),  // the card
            widget("Close player", 0.0, true),
        ];

        // Ignoring case, and the clickable one of the two.
        assert_eq!(find(&widgets, "alien: covenant", true), Some(&widgets[1]));
        // Part of a name is not a name: "Play" must never click "Close player".
        assert_eq!(find(&widgets, "Play", true), None);
        assert_eq!(find(&widgets, "Alien", true), None);
        // Text counts when the caller only wants to know it is on screen.
        assert_eq!(
            find(&widgets[..1], "Alien: Covenant", false),
            Some(&widgets[0])
        );
        assert_eq!(find(&widgets[..1], "Alien: Covenant", true), None);
    }
}
