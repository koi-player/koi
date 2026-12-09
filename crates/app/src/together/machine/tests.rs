//! Timelines: what the server and the player say, when, and what the group
//! machine orders in reply. Each test is one way a real group goes wrong.

use api::syncplay::{
    Command, CommandKind, GroupInfo, GroupState, GroupUpdate, Queue, QueueItem, Report,
};

use super::*;

const GROUP: &str = "g1";
const ENTRY: &str = "p1";

fn joined() -> Input {
    Input::Update(GroupUpdate::Joined(GroupInfo {
        id: GROUP.to_owned(),
        name: "Sam's group".to_owned(),
        state: GroupState::Idle,
        members: vec!["Sam".to_owned()],
    }))
}

fn queue(start_ms: i64, is_playing: bool) -> Input {
    Input::Update(GroupUpdate::Queue(Queue {
        items: vec![QueueItem {
            item_id: "film".to_owned(),
            playlist_item_id: ENTRY.to_owned(),
        }],
        playing: Some(0),
        start_ms,
        is_playing,
    }))
}

fn state(state: GroupState) -> Input {
    Input::Update(GroupUpdate::State {
        state,
        reason: String::new(),
    })
}

fn command(kind: CommandKind, when: i64, position_ms: i64) -> Input {
    Input::Command(Command {
        group_id: GROUP.to_owned(),
        playlist_item_id: ENTRY.to_owned(),
        kind,
        when,
        position_ms: Some(position_ms),
        emitted_at: when - 500,
    })
}

fn ready(when: i64, position_ms: i64, is_playing: bool) -> Output {
    Output::Server(Request::Ready(Report {
        when,
        position_ms,
        is_playing,
        playlist_item_id: ENTRY.to_owned(),
    }))
}

fn seeks(out: &[Output]) -> Vec<(i64, u64)> {
    out.iter()
        .filter_map(|output| match output {
            Output::Player(Player::Seek { to, seek }) => Some((*to, *seek)),
            _ => None,
        })
        .collect()
}

fn has_ready(out: &[Output]) -> bool {
    out.iter()
        .any(|output| matches!(output, Output::Server(Request::Ready(_))))
}

/// A group playing the film from `at` ms in at server time 10 000, with the
/// player keeping up.
fn playing_group(at: i64) -> Machine {
    let mut machine = Machine::default();
    machine.step(0, joined());
    let out = machine.step(100, queue(0, false));
    let Some(Output::Player(Player::Load { load, .. })) = out.first() else {
        panic!("no load: {out:?}");
    };
    let load = *load;
    machine.step(500, Input::Loaded { load, position: at });
    machine.step(9_500, command(CommandKind::Unpause, 10_000, at));
    machine.step(10_000, Input::Tick);
    machine.step(10_000, state(GroupState::Playing));
    machine.step(
        10_000,
        Input::Position {
            position: at,
            playing: true,
        },
    );
    machine
}

/// A bug seen in other clients: a jump while playing. Ready goes out
/// only once the player says the seek finished — with where it landed —
/// not when the play state changes, and not before.
#[test]
fn a_jump_while_playing_reports_ready_only_when_the_seek_has_landed() {
    let mut machine = playing_group(0);
    let out = machine.step(20_000, command(CommandKind::Seek, 20_000, 600_000));
    assert!(out.contains(&Output::Player(Player::Pause)));
    let [(600_000, seek)] = seeks(&out)[..] else {
        panic!("expected one seek to 600 000: {out:?}");
    };
    assert!(!has_ready(&out));

    // The player reports positions while seeking: still no Ready.
    let out = machine.step(
        20_200,
        Input::Position {
            position: 600_000,
            playing: false,
        },
    );
    assert!(!has_ready(&out));

    // It lands a little off the target: Ready says where.
    let out = machine.step(
        20_700,
        Input::SeekDone {
            seek,
            position: 599_960,
        },
    );
    assert_eq!(out, [ready(20_700, 599_960, false)]);
}

#[test]
fn an_unpause_waits_for_its_time_and_a_late_one_catches_up() {
    // On time: nothing until `when`, then play.
    let mut machine = playing_group(0);
    machine.step(15_000, command(CommandKind::Pause, 15_000, 5_000));
    let early = machine.step(29_600, command(CommandKind::Unpause, 30_000, 5_000));
    assert!(early.is_empty(), "{early:?}");
    assert_eq!(machine.next_deadline(), Some(30_000));
    let out = machine.step(30_000, Input::Tick);
    assert!(out.contains(&Output::Player(Player::Play)));
    assert!(seeks(&out).is_empty(), "already in place: {out:?}");

    // Late by 800 ms: play at once, and jump to where the group is now.
    // (Less than SMALL_JUMP late is taken up by speed, not a jump.)
    let mut machine = playing_group(0);
    machine.step(15_000, command(CommandKind::Pause, 15_000, 5_000));
    let out = machine.step(30_800, command(CommandKind::Unpause, 30_000, 5_000));
    assert!(out.contains(&Output::Player(Player::Play)));
    assert_eq!(seeks(&out), [(5_800, 0)]);
}

/// Closing the film no longer stops it for
/// everyone. The group goes on without waiting for us; going back loads it
/// where the group is by then, playing.
#[test]
fn closing_the_film_leaves_it_to_the_group_and_going_back_rejoins_it() {
    let mut machine = playing_group(0);
    machine.step(
        19_000,
        Input::Update(GroupUpdate::UserJoined("Alex".to_owned())),
    );
    let out = machine.step(20_000, Input::Away);
    assert_eq!(out, [Output::Server(Request::IgnoreWait(true))]);
    assert!(machine.status(20_000).is_some_and(|s| s.away));
    // The group pauses at 15 000 and starts again at 30 000: followed,
    // not played.
    let out = machine.step(25_000, command(CommandKind::Pause, 25_000, 15_000));
    let out = [
        out,
        machine.step(30_000, command(CommandKind::Unpause, 30_000, 15_000)),
    ]
    .concat();
    assert!(out.is_empty(), "{out:?}");
    // Back at 34 000: the group is 19 000 in.
    let out = machine.step(34_000, Input::Back);
    assert!(out.contains(&Output::Server(Request::IgnoreWait(false))));
    let Some(Output::Player(Player::Load {
        start: 19_000,
        load,
        ..
    })) = out.last().cloned()
    else {
        panic!("no load at 19 000: {out:?}");
    };
    // Loaded two seconds on: playing at once, from where the group is.
    let out = machine.step(
        36_000,
        Input::Loaded {
            load,
            position: 19_000,
        },
    );
    assert!(out.contains(&Output::Player(Player::Play)), "{out:?}");
    assert_eq!(seeks(&out), [(21_000, 0)]);
    assert!(out.contains(&ready(36_000, 21_000, true)));
    assert!(machine.status(36_000).is_some_and(|s| !s.away));
}

/// The last one in the group closing the film stops it: nobody to keep it
/// going for.
#[test]
fn the_last_one_closing_the_film_stops_it() {
    let mut machine = playing_group(0);
    let out = machine.step(20_000, Input::Away);
    assert_eq!(out, [Output::Server(Request::Stop)]);
    assert!(machine.status(20_000).is_some_and(|s| !s.away));
}

/// Someone joining blipped everyone. The server
/// pauses the group and starts it again from the same place before the
/// pause is even due: we play on, and the speed takes up the difference.
#[test]
fn a_pause_cancelled_before_it_is_due_is_not_a_jump() {
    let mut machine = playing_group(0);
    machine.step(
        19_900,
        Input::Position {
            position: 9_900,
            playing: true,
        },
    );
    machine.step(19_950, command(CommandKind::Pause, 20_000, 10_000));
    machine.step(19_960, command(CommandKind::Unpause, 20_560, 10_000));
    machine.step(
        20_500,
        Input::Position {
            position: 10_500,
            playing: true,
        },
    );
    let out = machine.step(20_560, Input::Tick);
    assert!(out.contains(&Output::Player(Player::Play)));
    assert!(seeks(&out).is_empty(), "jumped back: {out:?}");
}

/// A jump of one's own in a group played on at once, then stopped for the
/// group's jump, then played again. It holds where it lands until the
/// group's start: pause, then play, and no jump when the start comes.
#[test]
fn ones_own_jump_holds_until_the_group_starts() {
    let mut machine = playing_group(0);
    let out = machine.step(20_000, Input::Seek(600_000));
    assert!(out.contains(&Output::Player(Player::Pause)), "{out:?}");
    let [(600_000, seek)] = seeks(&out)[..] else {
        panic!("expected one seek to 600 000: {out:?}");
    };
    machine.step(
        20_300,
        Input::SeekDone {
            seek,
            position: 600_000,
        },
    );
    let out = machine.step(20_400, Input::Tick);
    assert!(
        out.contains(&Output::Server(Request::Seek(600_000))),
        "{out:?}"
    );
    // The group's jump: already there, so only Ready, and still paused.
    let out = machine.step(20_900, command(CommandKind::Seek, 20_900, 600_000));
    assert!(seeks(&out).is_empty(), "{out:?}");
    assert!(!out.contains(&Output::Player(Player::Play)), "{out:?}");
    assert!(has_ready(&out), "{out:?}");
    machine.step(21_000, command(CommandKind::Unpause, 22_000, 600_000));
    let out = machine.step(22_000, Input::Tick);
    assert!(out.contains(&Output::Player(Player::Play)), "{out:?}");
    assert!(seeks(&out).is_empty(), "jumped: {out:?}");
}

#[test]
fn drift_is_corrected_by_speed_and_a_big_one_by_a_jump() {
    let mut machine = playing_group(0);
    // 300 ms ahead of the group, 20 s in: slow down.
    let out = machine.step(
        30_000,
        Input::Position {
            position: 20_300,
            playing: true,
        },
    );
    let speed = out.iter().find_map(|output| match output {
        Output::Player(Player::Speed(speed)) => Some(*speed),
        _ => None,
    });
    assert!(speed.is_some_and(|s| (0.95..1.0).contains(&s)), "{out:?}");

    // Back in step: normal speed again.
    let out = machine.step(
        31_000,
        Input::Position {
            position: 21_005,
            playing: true,
        },
    );
    assert!(out.contains(&Output::Player(Player::Speed(1.0))), "{out:?}");

    // Three seconds behind: a jump to where the group is.
    let out = machine.step(
        40_000,
        Input::Position {
            position: 27_000,
            playing: true,
        },
    );
    assert_eq!(seeks(&out).first().map(|(to, _)| *to), Some(30_000));
}

/// A film that ends before the group's position (a jump to a few seconds
/// from its end): the jump to catch up does not bring us there, and was made
/// again every frame. Once, then not for a while.
#[test]
fn a_jump_to_catch_up_is_not_repeated_every_frame() {
    let mut machine = playing_group(0);
    let behind = |now: i64| Input::Position {
        position: 10_000 + now / 100,
        playing: true,
    };
    let out = machine.step(40_000, behind(40_000));
    assert_eq!(seeks(&out).len(), 1, "{out:?}");
    // The seek lands, and we are still far from the group.
    let (_, number) = seeks(&out)[0];
    machine.step(
        40_050,
        Input::SeekDone {
            seek: number,
            position: 10_400,
        },
    );
    for now in [40_100, 40_200, 41_000, 43_000] {
        let out = machine.step(now, behind(now));
        assert!(seeks(&out).is_empty(), "at {now}: {out:?}");
    }
    // Later, if it is still not there, one more.
    let out = machine.step(45_000, behind(45_000));
    assert_eq!(seeks(&out).len(), 1, "{out:?}");
}

#[test]
fn a_real_stall_is_reported_and_a_blip_is_not() {
    let mut machine = playing_group(0);
    machine.step(20_000, Input::Stalled(true));
    let out = machine.step(20_500, Input::Stalled(false));
    assert!(out.is_empty(), "a half-second blip: {out:?}");

    machine.step(30_000, Input::Stalled(true));
    let out = machine.step(30_000 + STALL_GRACE, Input::Tick);
    assert!(out.iter().any(|output| matches!(
        output,
        Output::Server(Request::Buffering(Report {
            is_playing: true,
            ..
        }))
    )));
    let out = machine.step(33_000, Input::Stalled(false));
    assert!(out.iter().any(|output| matches!(
        output,
        Output::Server(Request::Ready(Report {
            is_playing: true,
            ..
        }))
    )));
}

/// The server answers a stall with state
/// changes only — Waiting, then Playing — and no Unpause for the one who
/// stalled. Its player must start again, where the group is by now.
#[test]
fn after_a_stall_the_player_plays_on_from_where_it_stopped() {
    let mut machine = playing_group(0);
    machine.step(20_000, Input::Stalled(true));
    machine.step(
        20_000,
        Input::Position {
            position: 10_000,
            playing: false,
        },
    );
    machine.step(21_000, Input::Tick);
    machine.step(21_100, state(GroupState::Waiting));
    // Ready and playing, from where it stalled — and it plays on from
    // there at once: the server starts the others to match.
    let out = machine.step(23_000, Input::Stalled(false));
    assert!(out.contains(&ready(23_000, 10_000, true)), "{out:?}");
    assert!(out.contains(&Output::Player(Player::Play)), "{out:?}");
    assert!(seeks(&out).is_empty(), "jumped: {out:?}");
    // The group playing again, with no command for us: nothing more —
    // in particular no jump to where it would have been had it not paused.
    let out = machine.step(23_200, state(GroupState::Playing));
    assert!(seeks(&out).is_empty(), "jumped: {out:?}");
    assert!(machine.status(23_200).is_some_and(|s| !s.stalled));
}

/// Pausing while behind jumped the pauser on past
/// what they hadn't seen. The group comes back to them instead.
#[test]
fn pausing_behind_the_group_takes_the_group_back() {
    let mut machine = playing_group(0);
    // The group is 20 s in; we are 15 s in.
    machine.step(
        30_000,
        Input::Position {
            position: 15_000,
            playing: true,
        },
    );
    let out = machine.step(30_000, Input::Pause);
    assert!(out.contains(&Output::Server(Request::Pause)));
    assert!(
        out.contains(&Output::Server(Request::Seek(15_000))),
        "{out:?}"
    );
    // The group's Pause, at its own position: we stay where we are.
    let out = machine.step(30_400, command(CommandKind::Pause, 30_400, 20_400));
    let out = [out, machine.step(30_400, Input::Tick)].concat();
    assert!(seeks(&out).is_empty(), "jumped: {out:?}");

    // Level with the group: no seek asked.
    let mut machine = playing_group(0);
    machine.step(
        30_000,
        Input::Position {
            position: 19_800,
            playing: true,
        },
    );
    let out = machine.step(30_000, Input::Pause);
    assert!(
        !out.iter()
            .any(|o| matches!(o, Output::Server(Request::Seek(_))))
    );
}

/// Choosing subtitles lags the player a moment.
/// The group waits for it — Buffering at once, paused here — and goes on
/// when the player has them, from where we stopped.
#[test]
fn choosing_subtitles_holds_the_group_until_the_player_has_them() {
    let mut machine = playing_group(0);
    machine.step(
        20_000,
        Input::Position {
            position: 10_000,
            playing: true,
        },
    );
    let seek = machine.reserve();
    let out = machine.step(20_000, Input::Tracks { seek });
    assert!(out.contains(&Output::Player(Player::Pause)), "{out:?}");
    assert!(out.contains(&Output::Server(Request::Buffering(Report {
        when: 20_000,
        position_ms: 10_000,
        is_playing: true,
        playlist_item_id: ENTRY.to_owned(),
    }))));
    assert!(machine.status(20_100).is_some_and(|s| s.stalled));
    let out = machine.step(
        20_800,
        Input::SeekDone {
            seek,
            position: 10_000,
        },
    );
    assert!(out.contains(&ready(20_800, 10_000, true)), "{out:?}");
    assert!(out.contains(&Output::Player(Player::Play)), "{out:?}");
    assert!(machine.status(20_900).is_some_and(|s| !s.stalled));

    // Paused: nothing to hold up.
    let mut machine = playing_group(0);
    machine.step(20_000, command(CommandKind::Pause, 20_000, 10_000));
    machine.step(20_000, Input::Tick);
    machine.step(20_000, state(GroupState::Paused));
    let seek = machine.reserve();
    assert_eq!(
        machine.step(20_100, Input::Tracks { seek }),
        Vec::<Output>::new()
    );
}

/// A new group's first word is Stop: it must not close a film the group
/// didn't start (starting a group stopped your film).
#[test]
fn a_new_groups_stop_leaves_a_film_it_did_not_start() {
    let mut machine = Machine::default();
    machine.step(0, joined());
    assert_eq!(machine.step(10, command(CommandKind::Stop, 10, 0)), []);
    // Once the group has a film of its own, Stop stops it.
    let mut machine = playing_group(0);
    let out = machine.step(20_000, command(CommandKind::Stop, 20_000, 5_000));
    assert!(out.contains(&Output::Player(Player::Stop)));
}
