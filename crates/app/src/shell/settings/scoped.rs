//! Settings kept per server: how every one of them looks, in one place.
//!
//! Such a setting lives in the section it is about (the top bar's
//! libraries in Browsing, Discord's posters in Discord, the ratings in
//! Ratings), where it is looked for, never on the server's page alone. Its
//! group's heading carries a badge naming the server, so it's plain the
//! choice is only that server's. The server's page then lists them all
//! ([`overview`]), each with what it is there, and opens its section.
//!
//! A new per-server setting is a [`group`] in its section and a line in
//! [`summaries`].

use eframe::egui::{self, Align2, Pos2, Rect, Vec2};

use super::{NAV_LIBRARIES, POSTERS, Section, Seen, Shown, group, group_on, separator};
use crate::ui::label;
use crate::ui::tokens::{color, text};
use crate::widgets::icon::{self, lucide};

/// The ratings' groups kept per server, as their headings say.
pub(super) const JELLYFIN_RATINGS: &str = "Your server's ratings";

/// What the server in this window is called, for the badge.
fn server_name(seen: &Seen<'_>) -> String {
    if seen.server.name.is_empty() {
        "this server".to_owned()
    } else {
        seen.server.name.clone()
    }
}

/// A group of settings that are the server in this window's alone: its
/// heading badged with the server's name.
pub(super) fn group_for(
    ui: &mut egui::Ui,
    heading: &str,
    seen: &Seen<'_>,
    add: impl FnOnce(&mut egui::Ui),
) {
    let badge = format!("On {}", server_name(seen));
    group_on(ui, Some(heading), Some(&badge), add);
}

/// The badge's room after the heading, between its mark and words, and
/// inside it; how strongly it is filled.
const BADGE_AFTER: f32 = 8.0;
const BADGE_GAP: f32 = 4.0;
const BADGE_PAD: Vec2 = Vec2::new(8.0, 2.0);
const BADGE_FILL: f32 = 0.08;

/// The badge after a heading that ends at `at` (its middle): a small
/// capsule with a server mark and `words`.
pub(super) fn badge(ui: &egui::Ui, at: Pos2, words: &str) {
    let font = text::caption();
    let mark = font.size;
    let (gap, pad) = (BADGE_GAP, BADGE_PAD);
    let size = label::measure(ui, words, font.clone());
    let at = Pos2::new(at.x + BADGE_AFTER, at.y);
    let rect = Rect::from_min_size(
        Pos2::new(at.x, at.y - size.y * 0.5 - pad.y),
        Vec2::new(pad.x * 2.0 + mark + gap + size.x, size.y + pad.y * 2.0),
    );
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        rect.height() * 0.5,
        color::primary().gamma_multiply(BADGE_FILL),
    );
    painter.text(
        Pos2::new(rect.left() + pad.x + mark * 0.5, rect.center().y),
        Align2::CENTER_CENTER,
        lucide::SERVER,
        icon::font(mark),
        color::secondary(),
    );
    let _ = label::draw(
        painter,
        Pos2::new(rect.left() + pad.x + mark + gap, rect.center().y),
        Align2::LEFT_CENTER,
        words,
        font,
        color::secondary(),
    );
}

/// One per-server setting as the server's page lists it.
struct Summary {
    name: &'static str,
    /// What it is about, the same whatever it is set to.
    about: &'static str,
    /// Its group's heading, which the section flashes when opened from here.
    heading: &'static str,
    icon: char,
    /// What it is set to on this server, in a word or two.
    value: String,
    section: Section,
}

/// Every setting kept per server, for the server in this window.
fn summaries(seen: &Seen<'_>) -> Vec<Summary> {
    let mut all = Vec::new();
    // Koi knows a server's libraries only once signed in to it.
    if !seen.libraries.is_empty() {
        let total = seen.libraries.len();
        let hidden = seen
            .libraries
            .iter()
            .filter(|library| seen.hidden.contains(&library.id))
            .count();
        all.push(Summary {
            name: "Top bar",
            about: "Its libraries and their order, in Browsing",
            heading: NAV_LIBRARIES,
            icon: lucide::LAYOUT_PANEL_TOP,
            value: format!("{} of {total}", total - hidden),
            section: Section::Browsing,
        });
    }
    all.push(Summary {
        name: "Discord posters",
        about: "The poster beside what you watch, in Discord",
        heading: POSTERS,
        icon: lucide::IMAGE,
        value: if seen.prefs.discord.on && seen.posters {
            "On"
        } else {
            "Off"
        }
        .to_owned(),
        section: Section::Discord,
    });
    all.push(Summary {
        name: "Ratings",
        about: "Which sites' ratings show, in Ratings",
        heading: super::ratings::SITES,
        icon: lucide::STAR,
        value: if seen.prefs.ratings.own {
            "Its own"
        } else {
            "Default"
        }
        .to_owned(),
        section: Section::Ratings,
    });
    all
}

/// On the server's page: every setting it has of its own, each opening
/// the section it is set in.
pub(super) fn overview(ui: &mut egui::Ui, seen: &Seen<'_>, shown: &mut Shown) {
    let all = summaries(seen);
    group(ui, Some("Set for this server"), |ui| {
        for (n, summary) in all.iter().enumerate() {
            if n > 0 {
                separator(ui);
            }
            let row = super::row(summary.name)
                .subtitle(summary.about)
                .value(&summary.value)
                .icon(summary.icon)
                .chevron(true);
            if ui.add(row).clicked() {
                shown.section = Some(summary.section);
                crate::ui::components::list_row::flash(ui.ctx(), summary.heading);
            }
        }
    });
}
