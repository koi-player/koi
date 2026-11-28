//! Watch together on screen (features/0010): the group's popover — opened
//! from the bar's button beside search and from the player's — and the row
//! of members' pictures at the player's bottom left, each with its state.
//!
//! The app builds a [`GroupView`] each frame from the group machine and
//! hands it to the shell and the player; what the user asks for comes back
//! as an [`Ask`].

use eframe::egui::{self, Rect, Response, TextureId, Vec2};

use crate::ui::components::{AvatarButton, Button, ButtonKind, IconButton, Popover, Tooltip};
use crate::ui::label;
use crate::ui::tokens::{Size, color, space, text};
use crate::widgets::icon::{self, lucide};

/// The button's name, in the bar and in the player.
pub(crate) const LABEL: &str = "Watch together";
/// The plus that starts a group.
pub(crate) const START_LABEL: &str = "Start a group";

/// Where the popovers' buttons are, to close their popovers.
fn anchors_id() -> egui::Id {
    egui::Id::unique("together-popover-anchors")
}

/// Closes the watch-together popovers — when the player closes, so one
/// isn't found still open next time (owner, 2026-11-28).
pub(crate) fn close_popovers(ctx: &egui::Context) {
    let anchors: Vec<egui::Id> = ctx.data(|d| d.get_temp(anchors_id())).unwrap_or_default();
    for anchor in anchors {
        crate::ui::components::popover::set_open(ctx, anchor, false);
    }
}

/// What the user asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Ask {
    /// Start a group, and join it.
    Start,
    Join(String),
    Leave,
    /// The server's groups, again: the popover was opened.
    List,
}

/// How a member is doing, as far as is known. SyncPlay says how the
/// *group* is — waiting, playing, paused — not each member; only our own
/// state is known exactly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum State {
    Loading,
    Ready,
    Playing,
    Paused,
    /// The group is waiting for someone (it doesn't say who).
    Waiting,
}

#[derive(Debug, Clone)]
pub(crate) struct Member {
    pub(crate) name: String,
    pub(crate) picture: Option<(TextureId, Vec2)>,
    pub(crate) state: State,
}

/// A group on the server, for joining.
#[derive(Debug, Clone)]
pub(crate) struct Joinable {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) members: Vec<Member>,
}

/// The group as the screen shows it.
#[derive(Debug, Clone, Default)]
pub(crate) struct GroupView {
    /// The group we are in: its name and members.
    pub(crate) group: Option<(String, Vec<Member>)>,
    /// The server's groups, when not in one.
    pub(crate) joinable: Vec<Joinable>,
}

const WIDTH: f32 = 300.0;
const AVATAR: f32 = 36.0;

/// The popover of the Watch together button `anchor`: in a group, who is
/// in it and Leave; otherwise Start a group and the server's groups to
/// join.
pub(crate) fn popover(ui: &egui::Ui, anchor: &Response, view: &GroupView) -> Option<Ask> {
    let mut ask = None;
    ui.ctx().data_mut(|d| {
        let anchors: &mut Vec<egui::Id> = d.get_temp_mut_or_default(anchors_id());
        if !anchors.contains(&anchor.id) {
            anchors.push(anchor.id);
        }
    });
    if anchor.clicked() && !crate::ui::components::popover::is_open(ui.ctx(), anchor.id) {
        ask = Some(Ask::List);
    }
    // The heading, then the members and Leave; or Start and a row per
    // group to join.
    let heading_height = text::line_height(text::subheading().size);
    #[allow(clippy::cast_precision_loss, reason = "a handful of groups")]
    let body = match &view.group {
        Some(_) => AVATAR + space::S + Size::Medium.height(),
        None => view.joinable.len() as f32 * (AVATAR + space::S),
    };
    let heading_height = match &view.group {
        Some(_) => heading_height,
        None => heading_height.max(Size::Medium.height()),
    };
    let height = 2.0 * space::M + heading_height + space::S + body;
    let _ = Popover::new(Vec2::new(WIDTH, height)).show(ui, anchor, |ui| {
        ui.spacing_mut().item_spacing = Vec2::new(space::S, space::S);
        if let Some((name, members)) = &view.group {
            heading(ui, name);
            avatar_row(ui, members, false);
            if ui
                .add(Button::new("Leave the group").icon(lucide::LOG_OUT).size(Size::Medium))
                .clicked()
            {
                ask = Some(Ask::Leave);
            }
        } else {
            // The title, and a glass plus at its end to start a group
            // (owner, 2026-11-28).
            ui.horizontal(|ui| {
                // As tall as the plus, so the two share a centre line.
                heading_in(
                    ui,
                    "Watch together",
                    ui.available_width() - Size::Medium.height(),
                    Size::Medium.height(),
                );
                let start = ui.add(
                    IconButton::new(lucide::PLUS, START_LABEL)
                        .glass(crate::ui::material::Glass::Standard)
                        .size(Size::Medium),
                );
                Tooltip::new(START_LABEL).show(ui, &start);
                if start.clicked() {
                    ask = Some(Ask::Start);
                }
            });
            for group in &view.joinable {
                ui.horizontal(|ui| {
                    avatar_row(ui, &group.members, false);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let join = ui.add(Button::new("Join").kind(ButtonKind::Plain).size(Size::Small));
                        Tooltip::new(&group.name).show(ui, &join);
                        if join.clicked() {
                            ask = Some(Ask::Join(group.id.clone()));
                        }
                    });
                });
            }
        }
    });
    ask
}

fn heading(ui: &mut egui::Ui, words: &str) {
    heading_in(
        ui,
        words,
        ui.available_width(),
        text::line_height(text::subheading().size),
    );
}

/// A heading `width` wide and `height` tall, its words centred on that
/// height.
fn heading_in(ui: &mut egui::Ui, words: &str, width: f32, height: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width.max(0.0), height), egui::Sense::hover());
    let _ = label::draw(
        ui.painter(),
        rect.left_center(),
        egui::Align2::LEFT_CENTER,
        words,
        text::subheading(),
        color::TEXT,
    );
}

/// The members' pictures in a row, each named on hover; with `states`, each
/// with a badge saying how it is doing.
pub(crate) fn avatar_row(ui: &mut egui::Ui, members: &[Member], states: bool) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = -6.0;
        for member in members {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(AVATAR), egui::Sense::hover());
            let mut place = ui.new_child(egui::UiBuilder::new().max_rect(rect));
            let _ = place.add(
                AvatarButton::new(&member.name, &member.name)
                    .picture(member.picture)
                    .size(Size::Medium),
            );
            Tooltip::new(&member.name).show(ui, &response);
            if states {
                badge(ui, rect, member.state);
            }
        }
    });
}

/// A small round badge at a picture's foot, saying how that member is
/// doing.
fn badge(ui: &egui::Ui, avatar: Rect, state: State) {
    let side = 16.0;
    let centre = avatar.right_bottom() - Vec2::splat(side * 0.35);
    let painter = ui.painter();
    let fill = match state {
        State::Ready | State::Playing => egui::Color32::from_rgb(52, 199, 89),
        State::Paused => egui::Color32::from_gray(120),
        State::Loading | State::Waiting => egui::Color32::from_rgb(255, 159, 10),
    };
    painter.circle_filled(centre, side * 0.5, fill);
    painter.circle_stroke(centre, side * 0.5, egui::Stroke::new(1.5, egui::Color32::BLACK));
    match state {
        State::Loading => {
            // A turning arc.
            let t = ui.ctx().input(|i| i.time) as f32;
            let start = t * 6.0;
            let points: Vec<egui::Pos2> = (0..=12)
                .map(|n| {
                    let a = start + n as f32 / 12.0 * 4.2;
                    centre + Vec2::new(a.cos(), a.sin()) * (side * 0.28)
                })
                .collect();
            painter.add(egui::Shape::line(points, egui::Stroke::new(1.6, egui::Color32::WHITE)));
            ui.ctx().request_repaint();
        }
        state => {
            let glyph = match state {
                State::Ready => lucide::CHECK,
                State::Playing => lucide::PLAY,
                State::Paused => lucide::PAUSE,
                _ => lucide::ELLIPSIS,
            };
            label::draw_centred_ink(
                painter,
                centre,
                &glyph.to_string(),
                icon::font(side * 0.62),
                egui::Color32::WHITE,
            );
        }
    }
}

/// The members' pictures, with their states, over the player at the
/// right — in its place in the player's column (`player_screen/column.rs`),
/// so it never overlaps Skip intro or anything else; `seen` is how far the
/// player's controls are shown (the row stays while the group waits).
pub(crate) fn player_row(
    ui: &mut egui::Ui,
    column: &mut crate::player_screen::column::Column,
    view: &GroupView,
    seen: f32,
) {
    let Some((_, members)) = &view.group else {
        return;
    };
    let waiting = members.iter().any(|m| matches!(m.state, State::Loading | State::Waiting));
    let shown = if waiting { 1.0 } else { seen };
    if shown <= 0.01 {
        return;
    }
    #[allow(clippy::cast_precision_loss, reason = "a handful of members")]
    let width = members.len() as f32 * (AVATAR - 6.0) + 6.0;
    let Some(rect) = column.place(Vec2::new(width + 8.0, AVATAR)) else {
        return;
    };
    let mut row = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    row.set_opacity(shown);
    avatar_row(&mut row, members, true);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::components::IconButton;

    fn member(name: &str, state: State) -> Member {
        Member {
            name: name.to_owned(),
            picture: None,
            state,
        }
    }

    /// The group's popover open over the bar's button, and the members'
    /// row with each state — how they look.
    #[test]
    fn the_popover_and_the_members_row_look_right() {
        let view = GroupView {
            group: Some((
                "Martijn's group".to_owned(),
                vec![
                    member("Martijn", State::Ready),
                    member("TestUser", State::Loading),
                    member("Sam", State::Waiting),
                ],
            )),
            joinable: Vec::new(),
        };
        let mut harness = crate::ui_test::harness([700.0, 420.0], (), move |ui, ()| {
            let rect = Rect::from_min_size(egui::pos2(600.0, 20.0), Vec2::splat(44.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
            let anchor = child.add(IconButton::new(lucide::USERS, LABEL).selected(true));
            crate::ui::components::popover::set_open(ui.ctx(), anchor.id, true);
            let _ = popover(&child, &anchor, &view);
            let mut column = crate::player_screen::column::Column::new(670.0, 390.0, 0.0);
            player_row(ui, &mut column, &view, 1.0);
        });
        crate::ui_test::settle(&mut harness, 0.6);
        crate::ui_test::snapshot(&mut harness, "together_popover");
    }

    /// Not in a group: the title with a glass plus to start one, and the
    /// server's groups to join.
    #[test]
    fn the_popover_offers_a_plus_and_the_servers_groups() {
        let view = GroupView {
            group: None,
            joinable: vec![Joinable {
                id: "g1".to_owned(),
                name: "Sam's group".to_owned(),
                members: vec![member("Sam", State::Playing), member("Alex", State::Playing)],
            }],
        };
        let mut harness = crate::ui_test::harness([700.0, 300.0], (), move |ui, ()| {
            let rect = Rect::from_min_size(egui::pos2(600.0, 20.0), Vec2::splat(44.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
            let anchor = child.add(IconButton::new(lucide::USERS, LABEL));
            crate::ui::components::popover::set_open(ui.ctx(), anchor.id, true);
            let _ = popover(&child, &anchor, &view);
        });
        crate::ui_test::settle(&mut harness, 0.6);
        crate::ui_test::snapshot(&mut harness, "together_popover_start");
    }
}
