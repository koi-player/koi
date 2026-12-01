//! Settings → Updates (features/0019, 0022): this version and what the last
//! check found, the release on offer with its notes and Update now, and
//! how Koi looks for updates.

use eframe::egui;

use api::releases::Channel;

use super::rows::{choice, toggle};
use super::{CHANNEL, CHECK, CHECK_ON_START, UPDATE_NOW, group, note, separator, words};
use crate::config::Prefs;
use crate::storage::format_size;
use crate::ui::components::{Button, ButtonKind, ListRow, Progress};
use crate::ui::tokens::{color, list};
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
            let _ = ListRow::new(&title)
                .subtitle(&facts.join(" · "))
                .icon(lucide::CIRCLE_ARROW_DOWN)
                .show_with(ui, |ui| match (view.installs, view.downloading) {
                    (_, Some(_)) => {
                        let _ = ui.add(Progress::spinner("Downloading"));
                    }
                    (Installs::Itself, None) => {
                        shown.install_update = ui
                            .add(Button::new(UPDATE_NOW).kind(ButtonKind::Tinted))
                            .clicked();
                    }
                    (Installs::ByHand, None) => {
                        shown.install_update = ui
                            .add(Button::new("Get the zip").kind(ButtonKind::Tinted))
                            .clicked();
                    }
                    (Installs::Never, None) => {}
                });
            if let Some(of) = view.downloading {
                let inset = list::PAD_X * 2.0 + list::ICON;
                ui.horizontal(|ui| {
                    ui.add_space(inset);
                    let width = ui.available_width() - list::PAD_X;
                    let _ = ui.add(Progress::bar(f32::from(of) / 1000.0, "Download").width(width));
                });
            }
            if !found.notes.is_empty() {
                separator(ui);
                words(ui, &found.notes, color::TEXT_SECONDARY);
            }
            separator(ui);
            if super::rows::button(
                ui,
                "Release notes",
                "Read everything in this release on GitHub",
                lucide::EXTERNAL_LINK,
                "Open",
            ) {
                shown.link = Some(found.page.clone());
            }
        });
        let after = match view.installs {
            Installs::Itself => "Koi downloads and installs it, then starts again on its own.",
            Installs::ByHand => {
                "This Koi is portable: unpack the release's zip over its folder to update it."
            }
            Installs::Never => "This dev build shows what's out but never installs it.",
        };
        note(ui, after);
    }
    group(ui, Some("How Koi updates"), |ui| {
        let mut chosen = usize::from(prefs.updates == Channel::Beta);
        let line = match prefs.updates {
            Channel::Stable => "Get tested releases only",
            Channel::Beta => "Get every night's build too: newest, may have bugs",
        };
        if choice(
            ui,
            CHANNEL,
            line,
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
            "Look for a new version each time Koi starts",
            lucide::REFRESH_CW,
            &mut prefs.check_updates,
        );
    });
    note(
        ui,
        "If you switch back to Stable, Koi waits for the next stable release. It never downgrades.",
    );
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
        let _ = ListRow::new(&title)
            .subtitle(&line)
            .icon(icon)
            .show_with(ui, |ui| {
                if view.status == Status::Checking {
                    let _ = ui.add(Progress::spinner("Checking"));
                } else if view.downloading.is_none() {
                    shown.check_updates =
                        ui.add(Button::new(CHECK).kind(ButtonKind::Plain)).clicked();
                }
            });
    });
}
