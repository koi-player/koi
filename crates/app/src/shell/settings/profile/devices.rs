//! Profile's devices: signing another device in with the
//! code its Quick Connect shows, the devices signed in as the person, and
//! the accounts that can be linked (a placeholder until Koi Enhanced has
//! them).

use eframe::egui::{self, Align, Layout, Rect, Sense, UiBuilder, Vec2};

use super::{Ask, Facts};
use crate::shell::settings::{Shown, group, note, separator};
use crate::ui::components::list_row::Mark;
use crate::ui::components::{Button, ButtonKind, CodeField, Dialog, Progress, Segmented, Tooltip};
use crate::ui::tokens::{Size, code_field, settings as tokens, space};
use crate::widgets::icon::lucide;

/// The Quick Connect row's button, the dialog it opens, and the code's
/// boxes, by name.
pub(crate) const SIGN_IN_OPEN: &str = "Sign in a device…";
const SIGN_IN_TITLE: &str = "Sign in a device";
pub(crate) const CODE: &str = "Quick Connect code";

/// What the server said, once it has.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Known {
    /// They administer the server: they may sign devices out.
    pub(crate) admin: bool,
    /// When they last signed in, Unix milliseconds.
    pub(crate) last_sign_in: Option<i64>,
    /// Whether the server has Quick Connect switched on.
    pub(crate) quick_connect: bool,
    /// The devices signed in as them, this one first.
    pub(crate) devices: Vec<Device>,
    /// Which answer from the server this is, counted by the shell.
    pub(crate) answer: u64,
    /// A sign-out of devices was still going on when this answer came, so
    /// it may still list the devices on their way out (set by the shell).
    pub(crate) signing_out: bool,
}

/// A device signed in as the person.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Device {
    /// Jellyfin's device id: what signing it out names.
    pub(crate) id: String,
    pub(crate) name: String,
    /// The app on it: "Jellyfin Web", "Koi", …
    pub(crate) client: String,
    /// When it was last used, Unix milliseconds: known to administrators
    /// only.
    pub(crate) last_active: Option<i64>,
    /// An app on it is connected to the server now.
    pub(crate) online: bool,
    /// This window's own device.
    pub(crate) this: bool,
}

/// The Quick Connect dialog: whether it is open, and the code so far.
#[derive(Clone, Default)]
struct Quick {
    open: bool,
    code: String,
}

/// Quick Connect from this side: a row whose button opens a dialog of six
/// boxes for the code the other device shows. The last digit typed sends
/// it — nothing to press, as with a sign-in code on Apple's devices.
pub(super) fn sign_in_a_device(ui: &mut egui::Ui, known: Option<&Known>, shown: &mut Shown) {
    let off = known.is_some_and(|k| !k.quick_connect);
    let id = ui.scope_id().with("profile-quick-connect");
    let mut quick: Quick = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    group(ui, None, |ui| {
        let _ = super::super::row("Sign in a device")
            .subtitle(if off {
                "Quick Connect is off on this server"
            } else {
                "Enter its Quick Connect code"
            })
            .icon(lucide::MONITOR_SMARTPHONE)
            .show_with(ui, |ui| {
                if ui
                    .add_enabled(!off, Button::glass(SIGN_IN_OPEN).size(Size::Small))
                    .clicked()
                {
                    quick.open = true;
                }
            });
    });
    let buttons = [("Cancel", ButtonKind::Glass)];
    let Quick { open, code } = &mut quick;
    let _ = Dialog::new(SIGN_IN_TITLE)
        .message("Enter the code shown on the other device.")
        .buttons(&buttons)
        .centred(true)
        .show_with(ui, open, code_field::BOX.y, |ui| {
            ui.vertical_centered(|ui| {
                ui.add(CodeField::new(code, tokens::QUICK_CODE, CODE).focus(true));
            });
        });
    if quick.code.len() == tokens::QUICK_CODE {
        shown.profile = Some(Ask::Authorize(std::mem::take(&mut quick.code)));
        quick.open = false;
    }
    if !quick.open {
        quick.code.clear();
    }
    ui.data_mut(|d| d.insert_temp(id, quick));
}

/// The device list's own state, kept between frames: whether every device
/// shows, which of [`UNUSED_DAYS`] is chosen, whether the sign-out of the
/// unused ones is being confirmed, and the devices being signed out (they
/// shrink away at once, and come back if the server kept them).
#[derive(Clone)]
struct List {
    all: bool,
    days: usize,
    confirming: bool,
    leaving: Vec<String>,
    /// The server's answer `leaving` was set against: a newer one ends it.
    answer: u64,
}

impl Default for List {
    fn default() -> Self {
        // Two months: long enough that a device used now and then (a
        // holiday laptop, a TV in a spare room) is left alone.
        Self {
            all: false,
            days: 1,
            confirming: false,
            leaving: Vec::new(),
            answer: 0,
        }
    }
}

/// How long a device goes unused before it is offered for signing out.
const UNUSED_DAYS: [i64; 3] = [30, 60, 90];
const UNUSED_WORDS: [&str; 3] = ["30 days", "60 days", "90 days"];
/// The names of the list's controls.
pub(crate) const SIGN_OUT_UNUSED: &str = "Sign out inactive devices";
const UNUSED_FOR: &str = "Inactive for";

/// Draws `add` in a band that grows open (`open` 1) or closes (0) with
/// its height, fading as it goes: a row of a list arriving or leaving.
/// Its full height is what `add` drew last time; `guess` until then.
fn reveal(ui: &mut egui::Ui, id: egui::Id, open: f32, guess: f32, add: impl FnOnce(&mut egui::Ui)) {
    if open <= 0.0 {
        return;
    }
    let tall_id = id.with("tall");
    let tall: f32 = ui.data(|d| d.get_temp(tall_id)).unwrap_or(guess);
    let width = ui.available_width();
    let (band, _) = ui.allocate_exact_size(Vec2::new(width, tall * open), Sense::hover());
    let mut inside = ui.new_child(
        UiBuilder::new()
            .max_rect(Rect::from_min_size(band.min, Vec2::new(width, tall)))
            .layout(Layout::top_down(Align::Min)),
    );
    inside.set_clip_rect(band.intersect(ui.clip_rect()));
    inside.set_opacity(open);
    add(&mut inside);
    let drawn = inside.min_rect().height();
    if (drawn - tall).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(tall_id, drawn));
        ui.ctx().request_repaint();
    }
}

/// The devices not used for `days`: never this one or one connected now,
/// and only those whose last use is known.
fn unused(known: &Known, days: i64) -> Vec<&Device> {
    let before = (crate::config::now() - days * 86_400) * 1000;
    known
        .devices
        .iter()
        .filter(|d| !d.this && !d.online && d.last_active.is_some_and(|at| at < before))
        .collect()
}

/// The devices signed in as the person: each with its app and when it was
/// last used, the first [`tokens::DEVICES_SHOWN`] and then the rest on
/// request. An administrator can sign one out, or every one unused for a
/// while; Jellyfin lets no one else.
pub(super) fn signed_in(ui: &mut egui::Ui, facts: &Facts, shown: &mut Shown) {
    let known = facts.known();
    let id = ui.scope_id().with("profile-devices");
    let mut list: List = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    // A newer answer from the server, asked once every sign-out had ended:
    // what was being signed out is gone from it, or, if it failed, back in
    // it. One that came while a sign-out was still going on ends nothing.
    if let Some(known) = known
        && known.answer != list.answer
    {
        list.answer = known.answer;
        if !known.signing_out {
            list.leaving.clear();
        }
    }
    group(ui, Some("Devices"), |ui| {
        let Some(known) = known.filter(|k| !k.devices.is_empty()) else {
            let words = if known.is_some() {
                "No devices"
            } else {
                "Loading…"
            };
            let _ = super::super::row(words)
                .icon(lucide::MONITOR)
                .show_with(ui, |_| {});
            return;
        };
        let count = known.devices.len();
        let mut first = true;
        for (n, device) in known.devices.iter().enumerate() {
            let staying = !list.leaving.contains(&device.id);
            let wanted = staying && (list.all || n < tokens::DEVICES_SHOWN);
            let row_id = id.with(("device", &device.id));
            let open = ui.ctx().animate_bool_with_time_and_easing(
                row_id,
                wanted,
                tokens::LIST_REVEAL,
                egui::emath::easing::cubic_in_out,
            );
            let separate = !first;
            if open > 0.0 {
                first = false;
            }
            // A device's row has a line under its name: a tall row.
            reveal(ui, row_id, open, crate::ui::tokens::list::ROW_TALL, |ui| {
                if separate {
                    separator(ui);
                }
                device_row(ui, known.admin, device, &mut list.leaving, shown);
            });
        }
        if count > tokens::DEVICES_SHOWN {
            separator(ui);
            // Words alone, centred under the list, as Apple's "Show All".
            let words = if list.all {
                "Show fewer".to_owned()
            } else {
                format!("Show {} more", count - tokens::DEVICES_SHOWN)
            };
            ui.add_space(space::XS);
            ui.vertical_centered(|ui| {
                if ui.add(Button::plain(&words)).clicked() {
                    list.all = !list.all;
                }
            });
            ui.add_space(space::XS);
        }
    });
    match known {
        Some(known) if known.admin => unused_devices(ui, known, &mut list, shown),
        Some(_) => note(ui, "Only an administrator can sign devices out."),
        None => {}
    }
    ui.data_mut(|d| d.insert_temp(id, list));
}

/// One device: its name, its app and when it was last used, and for an
/// administrator its Sign out.
fn device_row(
    ui: &mut egui::Ui,
    admin: bool,
    device: &Device,
    leaving: &mut Vec<String>,
    shown: &mut Shown,
) {
    let line = match (device.this, device.online, device.last_active) {
        (true, ..) => format!("{} · this window", device.client),
        (false, true, _) => format!("{} · connected now", device.client),
        (false, false, Some(at)) => format!("{} · {}", device.client, ago(at)),
        (false, false, None) => device.client.clone(),
    };
    // Each named for its device: a Sign out in every row.
    let name = format!("{SIGN_OUT_DEVICE} {}", device.name);
    let _ = super::super::row(&device.name)
        .subtitle(&line)
        .icon(icon_for(&device.client))
        .show_with(ui, |ui| {
            if !admin || device.this {
                return;
            }
            let response = ui.add(Button::plain(SIGN_OUT_DEVICE).named(&name));
            crate::ui::components::Tooltip::new("Signs out everyone on this device")
                .show(ui, &response);
            if response.clicked() {
                leaving.push(device.id.clone());
                shown.profile = Some(Ask::SignOutDevices(vec![device.id.clone()]));
            }
        });
}

/// Signing out every device unused for 30, 60 or 90 days, at once, after
/// a confirmation: a server used for years collects a device for every
/// browser and app ever signed in, and one at a time is a chore.
fn unused_devices(ui: &mut egui::Ui, known: &Known, list: &mut List, shown: &mut Shown) {
    let days = UNUSED_DAYS.get(list.days).copied().unwrap_or(60);
    let stale: Vec<&Device> = unused(known, days)
        .into_iter()
        .filter(|d| !list.leaving.contains(&d.id))
        .collect();
    let words = UNUSED_WORDS.get(list.days).copied().unwrap_or_default();
    let busy = !list.leaving.is_empty();
    group(ui, None, |ui| {
        // The row's line stays the same (every Settings row's does); how
        // many there are is on the button.
        let button = format!("Sign out ({})", stale.len());
        let _ = super::super::row(SIGN_OUT_UNUSED)
            .subtitle("Not used in the last")
            .icon(lucide::BRUSH_CLEANING)
            .show_with(ui, |ui| {
                if busy {
                    // Signing out, a request a device: until the server
                    // answers, a spinner where the button was.
                    let _ = ui.add(Progress::spinner("Signing out"));
                } else {
                    let response =
                        ui.add_enabled(!stale.is_empty(), Button::glass(&button).size(Size::Small));
                    if !response.enabled() {
                        Tooltip::new(&format!("No devices inactive for {words}"))
                            .show(ui, &response);
                    }
                    if response.clicked() {
                        list.confirming = true;
                    }
                }
                ui.add_space(space::S);
                crate::ui::state::enabled(ui, !busy, |ui| {
                    let _ =
                        ui.add(Segmented::new(&mut list.days, &UNUSED_WORDS, UNUSED_FOR).plain());
                });
            });
    });
    let title = match stale.len() {
        1 => "Sign out 1 device?".to_owned(),
        n => format!("Sign out {n} devices?"),
    };
    let buttons = [
        ("Cancel", ButtonKind::Glass),
        (SIGN_OUT_INACTIVE, ButtonKind::Prominent),
    ];
    // Jellyfin signs a device out for everyone on it, not only this user:
    // a shared TV's other people, and the other accounts saved in a Koi.
    let message = format!(
        "Not used in {words}. Everyone signed in on them is signed out, not only you, \
         and will need to sign in again."
    );
    let answer = Dialog::new(&title)
        .id_salt(SIGN_OUT_UNUSED)
        .message(&message)
        .buttons(&buttons)
        .show(ui, &mut list.confirming);
    if answer == Some(1) {
        let ids: Vec<String> = stale.iter().map(|d| d.id.clone()).collect();
        list.leaving.extend(ids.iter().cloned());
        shown.profile = Some(Ask::SignOutDevices(ids));
    }
}

/// The words on a device's sign-out button (each named for its device),
/// and on the confirmation's go-ahead for the inactive ones: words alone
/// in a dialog, where it is the only one.
const SIGN_OUT_DEVICE: &str = "Sign out";
const SIGN_OUT_INACTIVE: &str = "Sign out";

/// A device's symbol, by its app's name.
fn icon_for(client: &str) -> char {
    let client = client.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| client.contains(word));
    // TV first: "Android TV" is a television.
    if has(&["tv", "roku", "kodi"]) {
        lucide::TV
    } else if has(&["android", "ios", "mobile", "swiftfin", "findroid"]) {
        lucide::SMARTPHONE
    } else if client.contains("web") {
        lucide::MONITOR
    } else {
        lucide::LAPTOP
    }
}

/// Accounts elsewhere that Koi Enhanced will link: shown already, greyed,
/// with what they wait for on hover.
pub(super) fn linked_accounts(ui: &mut egui::Ui) {
    group(ui, Some(super::LINKED_ACCOUNTS), |ui| {
        let services: [(&str, &str, Mark); 2] = [
            ("Trakt", "Sync what you watch", super::logos::trakt),
            (
                "Letterboxd",
                "Log the films you watch",
                super::logos::letterboxd,
            ),
        ];
        for (n, (name, line, logo)) in services.into_iter().enumerate() {
            if n > 0 {
                separator(ui);
            }
            let _ = super::super::row(name)
                .subtitle(line)
                .mark(logo)
                .show_with(ui, |ui| {
                    let response = ui.add_enabled(false, Button::glass("Link").size(Size::Small));
                    Tooltip::new("Coming with Koi Enhanced").show(ui, &response);
                });
        }
    });
}

/// "just now", "12 min ago", "3 h ago", "yesterday", "5 days ago".
pub(super) fn ago(at_ms: i64) -> String {
    let seconds = (crate::config::now() - at_ms / 1000).max(0);
    match seconds {
        0..=59 => "just now".to_owned(),
        60..=3_599 => format!("{} min ago", seconds / 60),
        3_600..=86_399 => format!("{} h ago", seconds / 3_600),
        86_400..=172_799 => "yesterday".to_owned(),
        _ => format!("{} days ago", seconds / 86_400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only devices unused for long enough are signed out: never this one,
    /// one connected now, or one whose last use isn't known.
    #[test]
    fn only_long_unused_devices_are_offered_for_signing_out() {
        let now_ms = crate::config::now() * 1000;
        let day = 86_400_000;
        let device = |id: &str, days_ago: Option<i64>, this, online| Device {
            id: id.to_owned(),
            last_active: days_ago.map(|d| now_ms - d * day),
            this,
            online,
            ..Device::default()
        };
        let known = Known {
            admin: true,
            devices: vec![
                device("this", Some(100), true, false),
                device("connected", Some(100), false, true),
                device("old", Some(100), false, false),
                device("recent", Some(10), false, false),
                device("unknown", None, false, false),
            ],
            ..Known::default()
        };
        let ids = |days| {
            unused(&known, days)
                .iter()
                .map(|d| d.id.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(60), ["old"]);
        assert_eq!(ids(5), ["old", "recent"]);
    }
}
