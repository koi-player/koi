//! The watch-together group, as a pure state machine (features/0010).
//!
//! [`Machine::step`] takes one [`Input`] — something the server said,
//! something the player saw, something the user wants, or just time passing
//! — with the current **server** time, and returns what to do: player
//! commands and server requests. No I/O, no clock reads, no threads: the
//! owner task (phase 3) feeds it and carries its orders out. That is what
//! lets every timing case be a test (`machine/tests.rs`).
//!
//! The rules it keeps (features/0010 "The rules"):
//! 1. **Ready only when it's true** — after the player's own "seek N
//!    finished at X", with X; never because play/pause changed.
//! 2. **Every wait recovers**: a seek that hasn't finished in
//!    [`SEEK_TIMEOUT`] reports Ready anyway, with where we are.
//! 3. **Commands run at server time**; a late Unpause plays at once and
//!    jumps to where the group is by now.
//! 4. **Drift is corrected** by playback speed within ±5 %, by a jump only
//!    when more than [`DRIFT_JUMP`] off.
//! 5. **One request per action**: jumps closer together than [`SEEK_FOLD`]
//!    are one request.
//! 6. **Stale and repeated commands are dropped.**
//! 7. **Local first**: pause and jump show here at once.

use api::syncplay::{Command, CommandKind, GroupState, GroupUpdate, Queue, QueueItem, Report};
use api::time::UnixMs;

use timing::set_speed;

/// A seek that hasn't finished by then is reported as done, from where we
/// are; the server corrects us if that's too far off.
pub(crate) const SEEK_TIMEOUT: i64 = 10_000;
/// Jumps (arrow keys) closer together than this make one request.
pub(crate) const SEEK_FOLD: i64 = 400;
/// A stall shorter than this is not reported (it would pause everyone).
pub(crate) const STALL_GRACE: i64 = 1_000;
/// Waiting longer than this offers "continue without them".
pub(crate) const WAIT_LONG: i64 = 10_000;
/// Drift under this is left alone…
const DRIFT_IGNORE: i64 = 50;
/// …a speed correction stops once within this…
const DRIFT_DONE: i64 = 20;
/// …and above this we jump instead.
pub(crate) const DRIFT_JUMP: i64 = 2_000;
/// A jump to catch up with the group is not made again sooner than this: a
/// jump that does not bring us to it (the film's end is before where the
/// group is) was made over and over, every few frames.
const DRIFT_SEEK_EVERY: i64 = 4_000;
/// The speed is not changed again sooner than this (it was, every frame,
/// between two values a hair apart, for minutes: one change a half second
/// is as good a correction and does not chop the sound).
const SPEED_EVERY: i64 = 500;
/// The furthest speed moves from 1.0.
const MAX_SPEED_CHANGE: f64 = 0.05;
/// Drift is not judged this soon after starting: the player settles first.
const SETTLE: i64 = 1_000;
/// How close counts as "already there" for a seek.
const NEAR: i64 = 500;
/// Pausing this far behind the group takes the group back to us.
const BEHIND: i64 = 1_000;
/// Off by less than this when the group pauses or starts: no jump, the
/// speed correction takes it up (everyone jumped a
/// little when someone rejoined).
const SMALL_JUMP: i64 = 300;

/// Something that happened.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Input {
    /// A `SyncPlayGroupUpdate` from the server.
    Update(GroupUpdate),
    /// A `SyncPlayCommand` from the server.
    Command(Command),
    /// The player showed the first frame of load `load`, `position` ms in.
    Loaded { load: u64, position: i64 },
    /// Load `load` was the film already playing here, kept playing (a group
    /// started over it), `position` ms in: ready, and it plays on into the
    /// group's start rather than stopping for it.
    Kept { load: u64, position: i64 },
    /// The player finished seek `seek`, at `position` ms.
    SeekDone { seek: u64, position: i64 },
    /// Where the player is now, and whether it is playing.
    Position { position: i64, playing: bool },
    /// The player ran out of data (`true`) or has it again (`false`).
    Stalled(bool),
    /// The user wants to pause.
    Pause,
    /// The user wants to play.
    Play,
    /// The user jumped to `ms`.
    Seek(i64),
    /// The user chose other subtitles or audio, which the player reports
    /// done as seek `seek`: the group waits meanwhile (it usually
    /// lags the player a bit).
    Tracks { seek: u64 },
    /// The user leaves the group.
    Leave,
    /// The user closed the film: the group goes on without us, and does
    /// not wait for us, until we go back to it or it plays something else
    /// (closing no longer stops it for everyone).
    Away,
    /// Back to the group's film, where the group is now.
    Back,
    /// The server connection is back (after a drop that, on v12, took us
    /// out of the group).
    Reconnected,
    /// Nothing new: time passed.
    Tick,
}

/// What the player should do.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Player {
    /// Load `item_id`, `start` ms in, paused; report as [`Input::Loaded`].
    Load {
        item_id: String,
        start: i64,
        load: u64,
    },
    Pause,
    Play,
    /// Jump to `to` ms; report as [`Input::SeekDone`]. Seek `0` is a
    /// catch-up nobody waits for.
    Seek {
        to: i64,
        seek: u64,
    },
    Speed(f64),
    /// The group stopped: unload.
    Stop,
}

/// What to ask the server.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Request {
    Pause,
    Unpause,
    Seek(i64),
    Ready(Report),
    Buffering(Report),
    Join(String),
    Leave,
    /// Whether the group goes on without waiting for us (away from the
    /// film).
    IgnoreWait(bool),
    /// Stop the group's film: the last one in the group closed it.
    Stop,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Output {
    Player(Player),
    Server(Request),
}

/// Something worth telling the user, briefly ("Paused", "Sam joined").
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Event {
    Paused,
    Resumed,
    Jumped(i64),
    Joined(String),
    Left(String),
}

/// The group, as the UI shows it.
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent facts the UI shows"
)]
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Status {
    pub(crate) name: String,
    pub(crate) members: Vec<String>,
    pub(crate) state: GroupState,
    /// We are loading or seeking, so the group may be waiting for us.
    pub(crate) getting_ready: bool,
    /// Our player ran out of data (the group may be waiting for us).
    pub(crate) stalled: bool,
    /// We closed the group's film; it goes on without us.
    pub(crate) away: bool,
    /// Where the group is in its film now, in ms.
    pub(crate) position: i64,
    /// The group's film.
    pub(crate) item_id: Option<String>,
    /// The group has been waiting (for someone) longer than [`WAIT_LONG`].
    pub(crate) waiting_long: bool,
    /// A start is scheduled at this server time.
    pub(crate) starting_at: Option<UnixMs>,
    /// The latest thing that happened, and when.
    pub(crate) last_event: Option<(Event, UnixMs)>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    /// Nothing to get ready for.
    Ready,
    /// Loading the group's item, which starts `start` ms in.
    Loading { load: u64, start: i64 },
    /// Seeking; `report`: send Ready when done (the group asked for the
    /// seek, so it is waiting for us).
    Seeking {
        seek: u64,
        target: i64,
        since: UnixMs,
        report: bool,
    },
}

/// A command waiting for its time.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pending {
    at: UnixMs,
    kind: CommandKind,
    position: Option<i64>,
    /// An Unpause that came before the Pause it follows was due, from the
    /// same place (the server's way of letting someone join): we never
    /// stopped, so we are a little ahead, and the speed correction takes
    /// it up rather than a jump back (it still blipped).
    smooth: bool,
}

/// The group's position: `position` ms in at server time `at`, playing.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Anchor {
    position: i64,
    at: UnixMs,
}

/// The player, as last seen.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Local {
    position: i64,
    at: UnixMs,
    playing: bool,
}

impl Local {
    /// Where the player is at `now`, carried on from the last sample.
    fn at(self, now: UnixMs) -> i64 {
        if self.playing {
            self.position + (now - self.at).max(0)
        } else {
            self.position
        }
    }
}

#[derive(Debug)]
struct Group {
    id: String,
    name: String,
    members: Vec<String>,
    state: GroupState,
    state_since: UnixMs,
    /// The queue entry the group plays.
    current: Option<QueueItem>,
    /// The queue entry the player has loaded.
    loaded: Option<String>,
    phase: Phase,
    pending: Option<Pending>,
    /// A switch of tracks the group is waiting for: its seek number.
    tracks: Option<u64>,
    /// We closed the film; the group goes on without us.
    away: bool,
    /// Going back to the film: once loaded, join the group where it is.
    rejoining: bool,
    /// Where the group stopped, while it is not playing.
    paused_at: i64,
    /// The last command acted on: repeats are dropped.
    last_command: Option<(UnixMs, CommandKind, Option<i64>, String)>,
    anchor: Option<Anchor>,
    speed: f64,
    stalled_since: Option<UnixMs>,
    buffering_sent: bool,
    /// A jump of the user's not yet sent: its target and when it was made.
    user_seek: Option<(i64, UnixMs)>,
    /// We paused while behind the group and asked it back to where we are:
    /// the group's Pause stops us here, not where it had got to.
    rewind: Option<i64>,
    last_event: Option<(Event, UnixMs)>,
    /// When the last jump to catch up with the group was made.
    drift_seek_at: Option<UnixMs>,
    /// When the speed was last changed to correct drift.
    speed_at: Option<UnixMs>,
}

#[derive(Debug, Default)]
pub(crate) struct Machine {
    group: Option<Group>,
    /// Numbers for loads and seeks.
    next_id: u64,
    local: Option<Local>,
}

impl Machine {
    pub(crate) fn in_group(&self) -> bool {
        self.group.is_some()
    }

    /// The group for the UI; `None` when not in one.
    pub(crate) fn status(&self, now: UnixMs) -> Option<Status> {
        let group = self.group.as_ref()?;
        Some(Status {
            name: group.name.clone(),
            members: group.members.clone(),
            state: group.state,
            getting_ready: group.phase != Phase::Ready,
            stalled: group.stalled_since.is_some(),
            away: group.away,
            position: group_position(group, now),
            item_id: group
                .current
                .as_ref()
                .map(|current| current.item_id.clone()),
            waiting_long: group.state == GroupState::Waiting && now - group.state_since > WAIT_LONG,
            starting_at: group
                .pending
                .filter(|pending| pending.kind == CommandKind::Unpause)
                .map(|pending| pending.at),
            last_event: group.last_event.clone(),
        })
    }

    /// When the machine next needs a [`Input::Tick`] if nothing else
    /// happens, as a server time.
    pub(crate) fn next_deadline(&self) -> Option<UnixMs> {
        let group = self.group.as_ref()?;
        let mut deadlines = Vec::new();
        if let Some(pending) = group.pending {
            deadlines.push(pending.at);
        }
        if let Phase::Seeking {
            since,
            report: true,
            ..
        } = group.phase
        {
            deadlines.push(since + SEEK_TIMEOUT);
        }
        if let Some((_, at)) = group.user_seek {
            deadlines.push(at + SEEK_FOLD);
        }
        if let Some(since) = group.stalled_since
            && !group.buffering_sent
        {
            deadlines.push(since + STALL_GRACE);
        }
        if group.state == GroupState::Waiting {
            deadlines.push(group.state_since + WAIT_LONG + 1);
        }
        deadlines.into_iter().min()
    }

    /// A number for a seek the app starts itself ([`Input::Tracks`]).
    pub(crate) fn reserve(&mut self) -> u64 {
        self.id()
    }

    fn id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    /// One thing happened at server time `now`; what to do about it.
    pub(crate) fn step(&mut self, now: UnixMs, input: Input) -> Vec<Output> {
        let mut out = Vec::new();
        match input {
            Input::Update(update) => self.on_update(now, update, &mut out),
            Input::Command(command) => self.on_command(now, &command, &mut out),
            Input::Loaded { load, position } => self.on_loaded(now, load, position, &mut out),
            Input::Kept { load, position } => self.on_kept(now, load, position, &mut out),
            Input::SeekDone { seek, position } => self.on_seek_done(now, seek, position, &mut out),
            Input::Position { position, playing } => {
                self.local = Some(Local {
                    position,
                    at: now,
                    playing,
                });
                self.correct_drift(now, &mut out);
            }
            Input::Stalled(stalled) => self.on_stalled(now, stalled, &mut out),
            Input::Pause => {
                if self.group.is_some() {
                    if let Some(local) = &mut self.local {
                        *local = Local {
                            position: local.at(now),
                            at: now,
                            playing: false,
                        };
                    }
                    out.push(Output::Player(Player::Pause));
                    out.push(Output::Server(Request::Pause));
                    // Behind the group when pausing: the group comes back
                    // to us rather than us jumping on past what we haven't
                    // seen.
                    let here = self.local.map(|local| local.position);
                    if let Some(group) = &mut self.group {
                        let behind = group.anchor.zip(here).filter(|(anchor, here)| {
                            anchor.position + (now - anchor.at).max(0) - here > BEHIND
                        });
                        group.anchor = None;
                        if let Some((_, here)) = behind {
                            group.rewind = Some(here);
                            out.push(Output::Server(Request::Seek(here)));
                        }
                    }
                }
            }
            Input::Play => {
                if self.group.is_some() {
                    out.push(Output::Server(Request::Unpause));
                }
            }
            Input::Seek(to) => self.on_user_seek(now, to, &mut out),
            Input::Tracks { seek } => self.on_tracks(now, seek, &mut out),
            Input::Leave => {
                if self.group.take().is_some() {
                    out.push(Output::Player(Player::Speed(1.0)));
                    out.push(Output::Server(Request::Leave));
                }
            }
            Input::Away => self.on_away(now, &mut out),
            Input::Back => self.on_back(now, &mut out),
            Input::Reconnected => {
                if let Some(group) = &self.group {
                    out.push(Output::Server(Request::Join(group.id.clone())));
                }
            }
            Input::Tick => self.correct_drift(now, &mut out),
        }
        self.run_timers(now, &mut out);
        out
    }

    fn on_update(&mut self, now: UnixMs, update: GroupUpdate, out: &mut Vec<Output>) {
        match update {
            GroupUpdate::Joined(info) => {
                let same = self.group.as_ref().is_some_and(|group| group.id == info.id);
                if same {
                    // Back after a reconnect: same group, fresh member list.
                    if let Some(group) = &mut self.group {
                        group.members = info.members;
                        group.state = info.state;
                        group.state_since = now;
                    }
                } else {
                    self.group = Some(Group {
                        id: info.id,
                        name: info.name,
                        members: info.members,
                        state: info.state,
                        state_since: now,
                        current: None,
                        loaded: None,
                        phase: Phase::Ready,
                        pending: None,
                        tracks: None,
                        away: false,
                        rejoining: false,
                        paused_at: 0,
                        last_command: None,
                        anchor: None,
                        speed: 1.0,
                        stalled_since: None,
                        buffering_sent: false,
                        user_seek: None,
                        rewind: None,
                        last_event: None,
                        drift_seek_at: None,
                        speed_at: None,
                    });
                }
            }
            GroupUpdate::Left
            | GroupUpdate::NotInGroup
            | GroupUpdate::GroupDoesNotExist
            | GroupUpdate::LibraryAccessDenied => {
                if self.group.take().is_some() {
                    out.push(Output::Player(Player::Speed(1.0)));
                }
            }
            GroupUpdate::UserJoined(name) => {
                if let Some(group) = &mut self.group {
                    if !group.members.contains(&name) {
                        group.members.push(name.clone());
                    }
                    group.last_event = Some((Event::Joined(name), now));
                }
            }
            GroupUpdate::UserLeft(name) => {
                if let Some(group) = &mut self.group {
                    group.members.retain(|member| *member != name);
                    group.last_event = Some((Event::Left(name), now));
                }
            }
            GroupUpdate::State { state, .. } => {
                if let Some(group) = &mut self.group
                    && group.state != state
                {
                    group.state = state;
                    group.state_since = now;
                }
                // Playing again with no command for us (the server's way
                // after someone's stall, seen 2026-11-28): go with it.
                self.play_with_group(now, out);
            }
            GroupUpdate::Queue(queue) => self.on_queue(now, &queue, out),
            _ => {}
        }
    }

    fn on_queue(&mut self, now: UnixMs, queue: &Queue, out: &mut Vec<Output>) {
        let load = self.next_id + 1;
        let local = self.local;
        let Some(group) = &mut self.group else {
            return;
        };
        let Some(current) = queue.playing.and_then(|i| queue.items.get(i)).cloned() else {
            group.current = None;
            return;
        };
        group.current = Some(current.clone());
        if group.away && group.loaded.as_deref() == Some(current.playlist_item_id.as_str()) {
            return; // the film we closed: not ours until we go back
        }
        if group.away {
            // Something else is played: we are in it again.
            group.away = false;
            out.push(Output::Server(Request::IgnoreWait(false)));
        }
        if group.loaded.as_deref() == Some(current.playlist_item_id.as_str()) {
            // Ours already (the server resends it to a member that reported
            // the wrong item, or after a reconnect): say where we are.
            if group.phase == Phase::Ready {
                let position = local.map_or(queue.start_ms, |local| local.at(now));
                out.push(Output::Server(Request::Ready(report(
                    now, position, false, &current,
                ))));
            }
            return;
        }
        self.next_id = load;
        group.loaded = Some(current.playlist_item_id.clone());
        group.phase = Phase::Loading {
            load,
            start: queue.start_ms,
        };
        group.pending = None;
        group.anchor = None;
        out.push(Output::Player(Player::Load {
            item_id: current.item_id.clone(),
            start: queue.start_ms,
            load,
        }));
    }

    /// Our film, still playing: ready where the group will start it (its
    /// queue was set ahead, to where the film will have got to by then:
    /// `group_ask`), and left playing. The start then finds it there, so
    /// nobody sees it stop (it paused and played again
    /// with nobody else in the group yet).
    fn on_kept(&mut self, now: UnixMs, load: u64, position: i64, out: &mut Vec<Output>) {
        let Some(group) = &mut self.group else {
            return;
        };
        let Phase::Loading { load: ours, start } = group.phase else {
            return;
        };
        if ours != load {
            return;
        }
        group.phase = Phase::Ready;
        self.local = Some(Local {
            position,
            at: now,
            playing: true,
        });
        if let Some(current) = &group.current {
            out.push(Output::Server(Request::Ready(report(
                now, start, false, current,
            ))));
        }
    }

    fn on_loaded(&mut self, now: UnixMs, load: u64, position: i64, out: &mut Vec<Output>) {
        let Some(group) = &mut self.group else {
            return;
        };
        if !matches!(group.phase, Phase::Loading { load: ours, .. } if ours == load) {
            return; // an older load, overtaken
        }
        group.phase = Phase::Ready;
        // Back to a film the group is playing: in with it at once, where it
        // is by now, rather than holding it up.
        if std::mem::take(&mut group.rejoining)
            && group.state == GroupState::Playing
            && let Some(anchor) = group.anchor
        {
            let expected = anchor.position + (now - anchor.at).max(0);
            out.push(Output::Player(Player::Play));
            if (expected - position).abs() > SMALL_JUMP {
                out.push(Output::Player(Player::Seek {
                    to: expected,
                    seek: 0,
                }));
            }
            self.local = Some(Local {
                position: expected,
                at: now,
                playing: true,
            });
            if let Some(current) = &group.current {
                out.push(Output::Server(Request::Ready(report(
                    now, expected, true, current,
                ))));
            }
            return;
        }
        self.local = Some(Local {
            position,
            at: now,
            playing: false,
        });
        if let Some(current) = &group.current {
            out.push(Output::Server(Request::Ready(report(
                now, position, false, current,
            ))));
        }
    }

    /// The film closed here: the group goes on, and doesn't wait for us.
    fn on_away(&mut self, now: UnixMs, out: &mut Vec<Output>) {
        let local = self.local.take();
        let Some(group) = &mut self.group else {
            return;
        };
        if group.away || group.loaded.is_none() {
            return;
        }
        // Nobody else in the group: nobody to keep it going for (who else is
        // still watching can't be known without the server plugin, ADR-0011).
        if group.members.len() <= 1 {
            out.push(Output::Server(Request::Stop));
            return;
        }
        if group.anchor.is_none() {
            group.paused_at = local.map_or(group.paused_at, |local| local.at(now));
        }
        group.away = true;
        group.rejoining = false;
        group.phase = Phase::Ready;
        group.pending = None;
        group.user_seek = None;
        group.tracks = None;
        group.stalled_since = None;
        group.buffering_sent = false;
        group.rewind = None;
        group.speed = 1.0;
        out.push(Output::Server(Request::IgnoreWait(true)));
    }

    /// Back to the group's film, where the group is now.
    fn on_back(&mut self, now: UnixMs, out: &mut Vec<Output>) {
        let load = self.next_id + 1;
        let Some(group) = &mut self.group else {
            return;
        };
        if !group.away {
            return;
        }
        let Some(current) = group.current.clone() else {
            return;
        };
        self.next_id = load;
        let start = group_position(group, now);
        group.away = false;
        group.rejoining = true;
        group.phase = Phase::Loading { load, start };
        out.push(Output::Server(Request::IgnoreWait(false)));
        out.push(Output::Player(Player::Load {
            item_id: current.item_id,
            start,
            load,
        }));
    }

    /// Other tracks while the group plays: a stall of our own making —
    /// we stop, the group waits (Buffering at once, no grace), and when the
    /// player has them we go on together as after any stall.
    fn on_tracks(&mut self, now: UnixMs, seek: u64, out: &mut Vec<Output>) {
        let local = self.local;
        let Some(group) = &mut self.group else {
            return;
        };
        if group.state != GroupState::Playing || group.phase != Phase::Ready {
            return; // paused or getting ready: nothing to hold up
        }
        let position = local.map_or(0, |local| local.at(now));
        group.tracks = Some(seek);
        group.stalled_since.get_or_insert(now);
        out.push(Output::Player(Player::Pause));
        if !group.buffering_sent
            && let Some(current) = &group.current
        {
            group.buffering_sent = true;
            out.push(Output::Server(Request::Buffering(report(
                now, position, true, current,
            ))));
        }
        self.local = Some(Local {
            position,
            at: now,
            playing: false,
        });
    }

    fn on_seek_done(&mut self, now: UnixMs, seek: u64, position: i64, out: &mut Vec<Output>) {
        self.local = Some(Local {
            position,
            at: now,
            playing: self.local.is_some_and(|local| local.playing),
        });
        if let Some(group) = &mut self.group
            && group.tracks == Some(seek)
        {
            group.tracks = None;
            self.on_stalled(now, false, out);
            return;
        }
        let Some(group) = &mut self.group else {
            return;
        };
        let Phase::Seeking {
            seek: ours, report, ..
        } = group.phase
        else {
            return;
        };
        if ours != seek {
            return; // an older seek, overtaken
        }
        group.phase = Phase::Ready;
        if report && let Some(current) = &group.current {
            out.push(Output::Server(Request::Ready(report_at(
                now, position, current,
            ))));
        }
    }

    fn on_stalled(&mut self, now: UnixMs, stalled: bool, out: &mut Vec<Output>) {
        let local = self.local;
        let Some(group) = &mut self.group else {
            return;
        };
        if stalled {
            group.stalled_since.get_or_insert(now);
            return;
        }
        group.stalled_since = None;
        if group.buffering_sent {
            group.buffering_sent = false;
            // Ready *and playing*, from here, now: v12 takes that at its
            // word — it starts the others to match us, and sends us no
            // Unpause unless we are ahead of them (then it sends one to
            // everyone, which puts us right). So we play on from here at
            // once, and this is the group's position from now on. (Seen
            // 2026-11-28: jumping to where the group would have been
            // without its pause left the one who stalled ~3 s ahead.)
            let position = local.map_or(0, |local| local.at(now));
            if let Some(current) = &group.current {
                out.push(Output::Server(Request::Ready(report(
                    now, position, true, current,
                ))));
            }
            group.anchor = Some(Anchor { position, at: now });
            out.push(Output::Player(Player::Play));
            self.local = Some(Local {
                position,
                at: now,
                playing: true,
            });
        }
    }

    /// The group plays on and we are standing still with nothing coming to
    /// start us — after our stall, which the server ends with no Unpause
    /// for us (it never resumed and it desynced): play,
    /// from where the group is by now.
    fn play_with_group(&mut self, now: UnixMs, out: &mut Vec<Output>) {
        let Some(group) = &mut self.group else {
            return;
        };
        let Some(anchor) = group.anchor else {
            return; // paused, or not started: a command will come
        };
        let still = self.local.is_some_and(|local| !local.playing);
        if group.state != GroupState::Playing
            || group.phase != Phase::Ready
            || group.pending.is_some()
            || group.stalled_since.is_some()
            || !still
        {
            return;
        }
        let expected = anchor.position + (now - anchor.at).max(0);
        out.push(Output::Player(Player::Play));
        out.push(Output::Player(Player::Seek {
            to: expected,
            seek: 0,
        }));
        self.local = Some(Local {
            position: expected,
            at: now,
            playing: true,
        });
    }

    fn on_user_seek(&mut self, now: UnixMs, to: i64, out: &mut Vec<Output>) {
        let seek = self.id();
        let Some(group) = &mut self.group else {
            return;
        };
        let to = to.max(0);
        group.phase = Phase::Seeking {
            seek,
            target: to,
            since: now,
            report: false,
        };
        group.anchor = None;
        group.user_seek = Some((to, now));
        set_speed(group, 1.0, out);
        out.push(Output::Player(Player::Seek { to, seek }));
    }
}

/// Where the group is at `now`: carried on while it plays, where it
/// stopped otherwise.
fn group_position(group: &Group, now: UnixMs) -> i64 {
    group.anchor.map_or(group.paused_at, |anchor| {
        anchor.position + (now - anchor.at).max(0)
    })
}

fn report(now: UnixMs, position: i64, is_playing: bool, current: &QueueItem) -> Report {
    Report {
        when: now,
        position_ms: position,
        is_playing,
        playlist_item_id: current.playlist_item_id.clone(),
    }
}

/// A Ready after a seek: paused, where the seek landed.
fn report_at(now: UnixMs, position: i64, current: &QueueItem) -> Report {
    report(now, position, false, current)
}

mod commands;
mod timing;

#[cfg(test)]
mod tests;
