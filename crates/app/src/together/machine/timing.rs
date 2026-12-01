//! Time passing: scheduled commands, timeouts, stalls, and drift.

use super::{
    Anchor, CommandKind, DRIFT_DONE, DRIFT_IGNORE, DRIFT_JUMP, DRIFT_SEEK_EVERY, Event, Group,
    GroupState, Local, MAX_SPEED_CHANGE, Machine, Output, Pending, Phase, Player, Request,
    SEEK_FOLD, SEEK_TIMEOUT, SETTLE, SMALL_JUMP, SPEED_EVERY, STALL_GRACE, UnixMs, report,
    report_at,
};

impl Machine {
    pub(super) fn run_timers(&mut self, now: UnixMs, out: &mut Vec<Output>) {
        let Some(group) = &mut self.group else {
            return;
        };

        // A user's jump, once no other follows it.
        if let Some((to, at)) = group.user_seek
            && now - at >= SEEK_FOLD
        {
            group.user_seek = None;
            out.push(Output::Server(Request::Seek(to)));
        }

        // A scheduled command, once due.
        if let Some(pending) = group.pending
            && pending.at <= now
        {
            group.pending = None;
            fire(group, &mut self.local, now, pending, out);
        }
        let local = self.local;

        // A seek the group waits for that never finished.
        if let Phase::Seeking {
            since,
            report: true,
            ..
        } = group.phase
            && now - since >= SEEK_TIMEOUT
        {
            group.phase = Phase::Ready;
            if let Some(current) = &group.current {
                let position = local.map_or(0, |local| local.at(now));
                out.push(Output::Server(Request::Ready(report_at(
                    now, position, current,
                ))));
            }
        }

        // A stall long enough to matter.
        if let Some(since) = group.stalled_since
            && !group.buffering_sent
            && now - since >= STALL_GRACE
            && group.state == GroupState::Playing
            && group.phase == Phase::Ready
            && let Some(current) = &group.current
        {
            group.buffering_sent = true;
            let position = local.map_or(0, |local| local.at(now));
            out.push(Output::Server(Request::Buffering(report(
                now, position, true, current,
            ))));
        }
    }

    /// Keeps us on the group's position while it plays (rule 4).
    pub(super) fn correct_drift(&mut self, now: UnixMs, out: &mut Vec<Output>) {
        let Some(local) = self.local else {
            return;
        };
        let seek = self.next_id + 1;
        let Some(group) = &mut self.group else {
            return;
        };
        let Some(anchor) = group.anchor else {
            return;
        };
        let steady = group.state == GroupState::Playing
            && group.phase == Phase::Ready
            && group.pending.is_none()
            && group.stalled_since.is_none()
            && local.playing
            && now - anchor.at >= SETTLE;
        if !steady {
            return;
        }
        let expected = anchor.position + (now - anchor.at);
        // Positive: we are ahead.
        let drift = local.at(now) - expected;
        if drift.abs() > DRIFT_JUMP {
            // Not again so soon: a jump that did not bring us there will
            // not on the next frame either.
            if group
                .drift_seek_at
                .is_some_and(|at| now - at < DRIFT_SEEK_EVERY)
            {
                return;
            }
            group.drift_seek_at = Some(now);
            self.next_id = seek;
            group.phase = Phase::Seeking {
                seek,
                target: expected,
                since: now,
                report: false,
            };
            set_speed(group, 1.0, out);
            out.push(Output::Player(Player::Seek { to: expected, seek }));
        } else if drift.abs() >= DRIFT_IGNORE
            || (adjusting(group.speed) && drift.abs() > DRIFT_DONE)
        {
            // Catch up over about two seconds, within ±5 %.
            #[allow(clippy::cast_precision_loss, reason = "drift is at most DRIFT_JUMP ms")]
            let speed = (1.0 - drift as f64 / 2_000.0)
                .clamp(1.0 - MAX_SPEED_CHANGE, 1.0 + MAX_SPEED_CHANGE);
            let recently = group.speed_at.is_some_and(|at| now - at < SPEED_EVERY);
            if (speed - group.speed).abs() > 0.005 && !recently {
                group.speed_at = Some(now);
                set_speed(group, speed, out);
            }
        } else if adjusting(group.speed) {
            set_speed(group, 1.0, out);
        }
    }
}

/// Records what it ordered in `local`: the player's own report only comes
/// a moment later, and in between the machine must not mistake its own
/// pause for drift.
fn fire(
    group: &mut Group,
    local: &mut Option<Local>,
    now: UnixMs,
    pending: Pending,
    out: &mut Vec<Output>,
) {
    let late = (now - pending.at).max(0);
    match pending.kind {
        CommandKind::Unpause => {
            let start = pending
                .position
                .unwrap_or_else(|| local.map_or(0, |local| local.at(pending.at)));
            let seen = *local;
            out.push(Output::Player(Player::Play));
            // Late: where the group is by now, not where it started.
            let target = start + late;
            let jump = if pending.smooth {
                DRIFT_JUMP
            } else {
                SMALL_JUMP
            };
            if seen.is_some_and(|local| (local.at(now) - target).abs() > jump) {
                out.push(Output::Player(Player::Seek {
                    to: target,
                    seek: 0,
                }));
            }
            *local = Some(Local {
                position: target,
                at: now,
                playing: true,
            });
            group.anchor = Some(Anchor {
                position: start,
                at: pending.at,
            });
            set_speed(group, 1.0, out);
            group.last_event = Some((Event::Resumed, now));
        }
        CommandKind::Pause => {
            out.push(Output::Player(Player::Pause));
            let here = local.map_or(0, |local| local.at(now));
            let stop_at = group.rewind.take().or(pending.position).unwrap_or(here);
            group.paused_at = stop_at;
            if local.is_some() && (here - stop_at).abs() > SMALL_JUMP {
                out.push(Output::Player(Player::Seek {
                    to: stop_at,
                    seek: 0,
                }));
            }
            *local = Some(Local {
                position: stop_at,
                at: now,
                playing: false,
            });
            group.anchor = None;
            set_speed(group, 1.0, out);
            group.last_event = Some((Event::Paused, now));
        }
        CommandKind::Seek | CommandKind::Stop => {}
    }
}

/// Whether playback runs at another speed than normal.
pub(super) fn adjusting(speed: f64) -> bool {
    (speed - 1.0).abs() > f64::EPSILON
}

pub(super) fn set_speed(group: &mut Group, speed: f64, out: &mut Vec<Output>) {
    if (group.speed - speed).abs() > f64::EPSILON {
        group.speed = speed;
        out.push(Output::Player(Player::Speed(speed)));
    }
}
