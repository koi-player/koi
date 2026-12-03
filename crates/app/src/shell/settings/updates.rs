//! Settings → Updates (features/0019, 0022): this version and what the last
//! check found, the release on offer with its notes and Update now, and
//! how Koi looks for updates.

use eframe::egui;

use api::releases::Channel;

use super::rows::{choice, toggle};
use super::{CHANNEL, CHECK, CHECK_ON_START, UPDATE_NOW, group, note, separator, words};
use crate::config::Prefs;
use crate::storage::format_size;
use crate::ui::components::{Button, Progress};
use crate::ui::tokens::{Size, color, list};
use crate::update::{Installs, Status, View};
use crate::widgets::icon::lucide;

pub(super) fn show(ui: &mut egui::Ui, prefs: &mut Prefs, view: &View, shown: &mut super::Shown) {
    current(ui, prefs.updates, view, shown);
    if let Some(found) = &view.found {
        group(ui, Some("Available"), |ui| {
            let mut facts = vec![if found.beta { "Beta" } else { "Stable" }.to_owned()];
            if !found.published.is_empty() {
                facts.push(format!("released {}", found.published));
            }
            if found.size > 0 {
                facts.push(format_size(found.size));
            }
            let title = format!("Koi {}", found.version);
            let _ = super::row(&title)
                .subtitle(&facts.join(" · "))
                .icon(lucide::CIRCLE_ARROW_DOWN)
                .show_with(ui, |ui| match (view.installs, view.downloading) {
                    (_, Some(_)) => {
                        let _ = ui.add(Progress::spinner("Downloading"));
                    }
                    (Installs::Itself, None) => {
                        shown.install_update = ui.add(Button::tinted(UPDATE_NOW)).clicked();
                    }
                    (Installs::ByHand, None) => {
                        shown.install_update = ui.add(Button::tinted("Get the zip")).clicked();
                    }
                    (Installs::Never, None) => {}
                });
            if let Some(of) = view.downloading {
                let inset = list::tiled_inset();
                ui.horizontal(|ui| {
                    ui.add_space(inset);
                    let width = ui.available_width() - list::PAD_X;
                    let _ = ui.add(Progress::bar(f32::from(of) / 1000.0, "Download").width(width));
                });
            }
            if !found.notes.is_empty() {
                separator(ui);
                words(ui, &found.notes, color::secondary());
            }
            separator(ui);
            if super::rows::button(
                ui,
                "Release notes",
                "Read them on GitHub",
                lucide::EXTERNAL_LINK,
                "Open",
            ) {
                shown.link = Some(found.page.clone());
            }
        });
        // A portable Koi can't replace itself: without this, "Get the zip"
        // would leave the user with a download and no idea what to do next.
        if matches!(view.installs, Installs::ByHand) {
            note(ui, "This Koi is portable: unpack the zip over its folder.");
        }
    }
    group(ui, None, |ui| {
        let mut chosen = usize::from(prefs.updates == Channel::Beta);
        if choice(
            ui,
            CHANNEL,
            "Tested releases, or nightly too",
            lucide::FLASK_CONICAL,
            &["Stable", "Beta"],
            &mut chosen,
        ) {
            prefs.updates = if chosen == 1 {
                Channel::Beta
            } else {
                Channel::Stable
            };
        }
        separator(ui);
        let _ = toggle(
            ui,
            CHECK_ON_START,
            "Check for updates when Koi starts",
            lucide::REFRESH_CW,
            &mut prefs.check_updates,
        );
    });
}

/// This version, what the last check found and when, and Check now.
fn current(ui: &mut egui::Ui, channel: Channel, view: &View, shown: &mut super::Shown) {
    group(ui, None, |ui| {
        let kind = if !crate::config::OFFICIAL {
            "Dev"
        } else if channel == Channel::Beta {
            "Beta"
        } else {
            "Stable"
        };
        let title = format!("Koi {} · {kind}", env!("CARGO_PKG_VERSION"));
        let (icon, found) = match view.status {
            Status::Unchecked => (lucide::CIRCLE_ARROW_DOWN, "Koi hasn't checked yet"),
            Status::Off => (lucide::INFO, "Dev builds don't update by themselves"),
            Status::Checking => (lucide::REFRESH_CW, "Checking for updates…"),
            Status::UpToDate => (lucide::BADGE_CHECK, "You're up to date"),
            Status::Available => (lucide::CIRCLE_ARROW_DOWN, "A new version is out"),
            Status::Unreachable => (lucide::WIFI_OFF, "Couldn't reach GitHub"),
        };
        let when = match (view.status, view.checked_minutes_ago) {
            (Status::Checking, _) | (_, None) => None,
            (_, Some(0)) => Some("checked just now".to_owned()),
            (_, Some(1)) => Some("checked a minute ago".to_owned()),
            (_, Some(n)) if n < 60 => Some(format!("checked {n} minutes ago")),
            (_, Some(n)) if n < 120 => Some("checked an hour ago".to_owned()),
            (_, Some(n)) => Some(format!("checked {} hours ago", n / 60)),
        };
        let line = when.map_or_else(|| found.to_owned(), |when| format!("{found} · {when}"));
        let _ = super::row(&title)
            .subtitle(&line)
            .icon(icon)
            .show_with(ui, |ui| {
                if view.status == Status::Checking {
                    let _ = ui.add(Progress::spinner("Checking"));
                } else if view.downloading.is_none() {
                    shown.check_updates = ui.add(Button::plain(CHECK).size(Size::Medium)).clicked();
                }
            });
    });
}
