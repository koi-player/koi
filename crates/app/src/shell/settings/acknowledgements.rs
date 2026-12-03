//! Settings → About → Acknowledgements: the open-source software inside
//! Koi, each with its licence and a link to it. The crates come from
//! `assets/third-party.tsv`, written by `cargo run -p xtask -- licenses`
//! (the installer's `THIRD-PARTY-NOTICES.txt` gets the same list); what
//! isn't a crate is listed here by hand.

use eframe::egui;

use super::rows::button;
use super::{group, separator};
use crate::ui::components::IconButton;
use crate::ui::tokens::Size;
use crate::widgets::icon::lucide;

/// The row that shows and hides the list.
pub(crate) const ACKNOWLEDGEMENTS: &str = "Acknowledgements";

/// Every crate inside Koi: name, version, licence, link; one a line.
const CRATES: &str = include_str!("../../../assets/third-party.tsv");

/// What isn't a crate: (name, licence, link).
const OTHERS: &[(&str, &str, &str)] = &[
    ("libmpv", "GPL-2.0-or-later, parts LGPL", "https://mpv.io/"),
    (
        "Inter",
        "SIL Open Font License 1.1",
        "https://rsms.me/inter/",
    ),
    (
        "Nunito",
        "SIL Open Font License 1.1",
        "https://github.com/googlefonts/nunito",
    ),
    (
        "JetBrains Mono",
        "SIL Open Font License 1.1",
        "https://www.jetbrains.com/lp/mono/",
    ),
    ("Lucide icons", "ISC", "https://lucide.dev/"),
    (
        "Twemoji",
        "CC-BY 4.0, © Twitter, Inc. and other contributors",
        "https://github.com/jdecked/twemoji",
    ),
];

/// The row, and the list under it while it is open. A link that was
/// pressed goes to `link`.
pub(super) fn show(ui: &mut egui::Ui, link: &mut Option<String>) {
    let id = ui.scope_id().with("acknowledgements-open");
    let mut open: bool = ui.data(|d| d.get_temp(id)).unwrap_or(false);
    group(ui, None, |ui| {
        if button(
            ui,
            ACKNOWLEDGEMENTS,
            "The open-source software Koi is built with",
            lucide::HEART_HANDSHAKE,
            if open { "Hide" } else { "Show" },
        ) {
            open = !open;
        }
    });
    ui.data_mut(|d| d.insert_temp(id, open));
    if !open {
        return;
    }
    group(ui, Some("Media, fonts and icons"), |ui| {
        for (index, &(name, license, url)) in OTHERS.iter().enumerate() {
            if index > 0 {
                separator(ui);
            }
            entry(ui, name, license, url, link);
        }
    });
    group(ui, Some("Rust crates"), |ui| {
        for (index, line) in CRATES.lines().enumerate() {
            let mut fields = line.split('\t');
            let (Some(name), Some(version), Some(license)) =
                (fields.next(), fields.next(), fields.next())
            else {
                continue;
            };
            if index > 0 {
                separator(ui);
            }
            let about = format!("{version} · {license}");
            entry(ui, name, &about, fields.next().unwrap_or_default(), link);
        }
    });
}

/// One piece of software: its name, its licence, and a link to it.
fn entry(ui: &mut egui::Ui, name: &str, about: &str, url: &str, link: &mut Option<String>) {
    let _ = super::row(name).subtitle(about).show_with(ui, |ui| {
        if !url.is_empty()
            && ui
                .add(
                    IconButton::plain(lucide::EXTERNAL_LINK, &format!("Open {name}"))
                        .size(Size::Small),
                )
                .clicked()
        {
            *link = Some(url.to_owned());
        }
    });
}
