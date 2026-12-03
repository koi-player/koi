//! Settings → Shortcuts (features/0038): every command with its shortcut
//! as key caps. Pressing the caps waits for a new shortcut; + adds a second
//! one. While one is awaited, × removes it, Escape or a click elsewhere
//! gives up, and Backspace or Delete removes it too. A shortcut two
//! commands share is kept on both and shown in red on each, for the user
//! to settle.

use eframe::egui::{self, Event};

use super::{group, separator};
use crate::keys::{self, Command, Group, Keymap, Shortcut};
use crate::ui::components::{Button, IconButton, KeyCombo};
use crate::ui::tokens::{Size, space};
use crate::widgets::icon::lucide;

/// The name of the button that puts every shortcut back.
pub(crate) const RESTORE: &str = "Restore defaults";

/// The command and slot a new shortcut is awaited for.
type Awaited = Option<(Command, usize)>;

pub(super) fn show(ui: &mut egui::Ui, keymap: &mut Keymap) {
    let id = ui.scope_id().with("shortcuts-awaited");
    let mut awaited: Awaited = ui.data(|d| d.get_temp(id)).flatten();
    if let Some((command, slot)) = awaited {
        keys::capture(ui.ctx());
        match typed(ui) {
            Typed::Waiting => {}
            Typed::GaveUp => awaited = None,
            Typed::Set(shortcut) => {
                keymap.bind(command, slot, shortcut);
                awaited = None;
            }
        }
    }
    let before = awaited;
    for heading in Group::ALL {
        group(ui, Some(heading.name()), |ui| {
            let commands = Command::ALL.into_iter().filter(|c| c.group() == heading);
            for (index, command) in commands.enumerate() {
                if index > 0 {
                    separator(ui);
                }
                row(ui, command, keymap, &mut awaited);
            }
        });
    }
    group(ui, None, |ui| {
        let _ = super::row(RESTORE)
            .subtitle("Escape, Tab and Enter can't be changed")
            .icon(lucide::ROTATE_CCW)
            .show_with(ui, |ui| {
                let changed = *keymap != Keymap::default();
                if ui
                    .add_enabled(changed, Button::glass("Restore").size(Size::Small))
                    .clicked()
                {
                    *keymap = Keymap::default();
                    awaited = None;
                }
            });
    });
    // A click that started or ended nothing gives up the wait. Checked
    // after the rows, so a click on × or on other caps is theirs.
    if before.is_some() && awaited == before && ui.input(|i| i.pointer.any_click()) {
        awaited = None;
    }
    ui.data_mut(|d| d.insert_temp(id, awaited));
}

/// One command: its name, the commands that share its shortcuts, then its
/// shortcuts as caps, and + while it has room for another.
fn row(ui: &mut egui::Ui, command: Command, keymap: &mut Keymap, awaited: &mut Awaited) {
    let name = command.name();
    let slots = keymap.of(command);
    let recording = awaited.filter(|(c, _)| *c == command).map(|(_, slot)| slot);
    let mut sharing: Vec<&str> = slots
        .iter()
        .flatten()
        .flat_map(|s| keymap.sharing(command, *s))
        .map(Command::name)
        .collect();
    sharing.dedup();
    let subtitle = if recording.is_some() {
        "Type a shortcut, or Esc to cancel".to_owned()
    } else if sharing.is_empty() {
        String::new()
    } else {
        format!("Also used by {}", sharing.join(", "))
    };
    let mut line = super::row(name).icon(command.icon());
    if !subtitle.is_empty() {
        line = line.subtitle(&subtitle);
    }
    // + shows under the pointer (or on a row with no shortcut), so the
    // page is caps rather than a column of buttons; its room is kept, so
    // the caps don't move when it shows.
    let hover_id = ui.scope_id().with(("shortcut-row", command));
    let hovered = ui.data(|d| d.get_temp(hover_id)).unwrap_or(false);
    let response = line.show_with(ui, |ui| {
        ui.spacing_mut().item_spacing.x = space::S;
        // Right to left: + first, so the caps read left to right.
        let free = slots.iter().position(Option::is_none);
        if let Some(slot) = free {
            if recording == Some(slot) {
                let _ = ui.add(KeyCombo::new(&[], name).recording(true));
            } else if ui
                .add_visible(
                    hovered || free == Some(0),
                    IconButton::glass(lucide::PLUS, &format!("Add a shortcut for {name}"))
                        .size(Size::Small),
                )
                .clicked()
            {
                *awaited = Some((command, slot));
            }
        }
        for (slot, shortcut) in slots.iter().enumerate().rev() {
            let Some(shortcut) = *shortcut else { continue };
            if recording == Some(slot) {
                if ui
                    .add(
                        IconButton::glass(
                            lucide::X,
                            &format!("Remove {name}: {}", shortcut.label()),
                        )
                        .size(Size::Small),
                    )
                    .clicked()
                {
                    keymap.bind(command, slot, None);
                    *awaited = None;
                }
                let _ = ui.add(KeyCombo::new(&[], name).recording(true));
                continue;
            }
            let caps = shortcut.caps();
            let named = format!("{name}: {}", shortcut.label());
            let clash = !keymap.sharing(command, shortcut).is_empty();
            if ui.add(KeyCombo::new(&caps, &named).clash(clash)).clicked() {
                *awaited = Some((command, slot));
            }
        }
    });
    let now = response.contains_pointer();
    ui.data_mut(|d| d.insert_temp(hover_id, now));
}

/// What was typed on this frame while a shortcut was awaited.
enum Typed {
    /// Nothing yet, or only a key no one can bind.
    Waiting,
    /// Escape: nothing changes.
    GaveUp,
    /// A new shortcut, or none (Backspace or Delete).
    Set(Option<Shortcut>),
}

/// What was typed. The key is taken, so nothing else acts on it.
fn typed(ui: &egui::Ui) -> Typed {
    ui.input_mut(|i| {
        let mut done = Typed::Waiting;
        i.events.retain(|event| {
            let Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = event
            else {
                return true;
            };
            if !matches!(done, Typed::Waiting) {
                return true;
            }
            done = match key {
                egui::Key::Escape => Typed::GaveUp,
                egui::Key::Backspace | egui::Key::Delete => Typed::Set(None),
                key if keys::reserved(*key) => Typed::Waiting,
                key => Typed::Set(Some(Shortcut::of(*key, *modifiers))),
            };
            false
        });
        done
    })
}
