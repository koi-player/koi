//! Commands from the group: jump, play, pause, stop.

use super::timing::set_speed;
use super::{
    Anchor, Command, CommandKind, Event, Group, Local, Machine, NEAR, Output, Pending, Phase,
    Player, Request, UnixMs, report,
};

impl Machine {
    #[allow(clippy::too_many_lines, reason = "one arm per command, kept together")]
    pub(super) fn on_command(&mut self, now: UnixMs, command: &Command, out: &mut Vec<Output>) {
        let local = self.local;
        let seek_id = self.next_id + 1;
        let Some(group) = &mut self.group else {
            return;
        };
        if command.group_id != group.id {
            return;
        }
        if let Some(current) = &group.current
            && current.playlist_item_id != command.playlist_item_id
        {
            return; // for another item: stale
        }
        let key = (
            command.when,
            command.kind,
            command.position_ms,
            command.playlist_item_id.clone(),
        );
        if group.last_command.as_ref() == Some(&key) {
            return; // a repeat
        }
        group.last_command = Some(key);

        // Away from the film: only follow where the group is, for going
        // back to it.
        if group.away {
            let at = command
                .position_ms
                .unwrap_or_else(|| super::group_position(group, now));
            match command.kind {
                CommandKind::Unpause => {
                    group.anchor = Some(Anchor {
                        position: at,
                        at: command.when,
                    });
                }
                CommandKind::Pause | CommandKind::Seek => {
                    group.anchor = None;
                    group.paused_at = at;
                }
                CommandKind::Stop => {
                    group.anchor = None;
                    group.loaded = None;
                    group.away = false;
                    out.push(Output::Server(Request::IgnoreWait(false)));
                }
            }
            return;
        }

        match command.kind {
            CommandKind::Seek => {
                let target = command
                    .position_ms
                    .unwrap_or_else(|| local.map_or(0, |local| local.at(now)));
                if seek_command(group, local, now, target, seek_id, out) {
                    self.next_id = seek_id;
                }
            }
            CommandKind::Unpause => {
                let smooth = group.pending.is_some_and(|pending| {
                    pending.kind == CommandKind::Pause
                        && pending.at > now
                        && pending.position == command.position_ms
                });
                group.pending = Some(Pending {
                    at: command.when,
                    kind: CommandKind::Unpause,
                    position: command.position_ms,
                    smooth,
                });
                // Not where the group starts from: get there now, while
                // paused, so the start is clean.
                // (Not while playing into it: a kept film runs on into
                // the start.)
                if let (Some(position), Some(local), Phase::Ready) =
                    (command.position_ms, local, group.phase)
                    && !local.playing
                    && command.when > now
                    && (local.at(now) - position).abs() > NEAR
                {
                    self.next_id = seek_id;
                    group.phase = Phase::Seeking {
                        seek: seek_id,
                        target: position,
                        since: now,
                        report: false,
                    };
                    out.push(Output::Player(Player::Seek {
                        to: position,
                        seek: seek_id,
                    }));
                }
            }
            CommandKind::Pause => {
                group.pending = Some(Pending {
                    at: command.when,
                    kind: CommandKind::Pause,
                    position: command.position_ms,
                    smooth: false,
                });
            }
            // Not a film the group started (a new group's first word is
            // Stop): left playing (owner, 2026-11-28).
            CommandKind::Stop if group.loaded.is_none() => {}
            CommandKind::Stop => {
                group.pending = None;
                group.anchor = None;
                group.loaded = None;
                group.phase = Phase::Ready;
                set_speed(group, 1.0, out);
                out.push(Output::Player(Player::Stop));
            }
        }
    }
}

/// Carries out a scheduled command that has come due (rule 3).
/// The group jumps to `target`: get there, then report Ready. Returns
/// whether seek number `seek_id` was used.
fn seek_command(
    group: &mut Group,
    local: Option<Local>,
    now: UnixMs,
    target: i64,
    seek_id: u64,
    out: &mut Vec<Output>,
) -> bool {
    group.pending = None;
    group.anchor = None;
    group.last_event = Some((Event::Jumped(target), now));
    set_speed(group, 1.0, out);
    match group.phase {
        // Our own jump to (about) the same place, still going: report it
        // when it lands.
        Phase::Seeking {
            seek,
            target: ours,
            since,
            ..
        } if (ours - target).abs() < NEAR => {
            group.phase = Phase::Seeking {
                seek,
                target: ours,
                since,
                report: true,
            };
            out.push(Output::Player(Player::Pause));
            false
        }
        // Already there: pause and say so.
        Phase::Ready if local.is_some_and(|local| (local.at(now) - target).abs() < NEAR) => {
            let position = local.map_or(target, |local| local.at(now));
            out.push(Output::Player(Player::Pause));
            if let Some(current) = &group.current {
                out.push(Output::Server(Request::Ready(report(
                    now, position, false, current,
                ))));
            }
            false
        }
        _ => {
            group.phase = Phase::Seeking {
                seek: seek_id,
                target,
                since: now,
                report: true,
            };
            out.push(Output::Player(Player::Pause));
            out.push(Output::Player(Player::Seek {
                to: target,
                seek: seek_id,
            }));
            true
        }
    }
}
