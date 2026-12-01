//! Runs the group machine for the app (features/0010, phase 3).
//!
//! The machine is pure and quick, and the player is driven from the UI
//! thread already without waiting (ADR-0006), so it runs there: the app
//! hands it what the server says, asks it each frame what the player did
//! ([`Together::watch_player`]), and carries out the [`Output`]s it gives
//! back — player commands at once, server requests on the runtime.
//! (Decided while building, 2026-11-28: the design's separate owner task
//! would have added channels and nothing else.)

use std::time::Duration;

use api::syncplay::ServerTime;

use super::clock::{Clock, now_ms};
use super::machine::{Input, Machine, Output, Player, Status};

#[derive(Debug, Default)]
pub(crate) struct Together {
    machine: Machine,
    clock: Clock,
    /// The machine's load waiting for its first frame.
    loading: Option<u64>,
    /// The machine's seeks waiting to land: its number, and the player's.
    seeks: Vec<(u64, u64)>,
    stalled: bool,
    /// Stalled on purpose by the dev menu (`dev_net`), as last seen.
    dev_stalled: bool,
}

impl Together {
    /// The server's time now, as well as this side knows it.
    pub(crate) fn server_now(&self) -> i64 {
        self.clock.to_server(now_ms())
    }

    pub(crate) fn in_group(&self) -> bool {
        self.machine.in_group()
    }

    pub(crate) fn status(&self) -> Option<Status> {
        self.machine.status(self.server_now())
    }

    /// One clock sample; the ping to report to the group, if in one.
    pub(crate) fn clock_sample(
        &mut self,
        sent: i64,
        received: i64,
        server: ServerTime,
    ) -> Option<i64> {
        self.clock.add(sent, received, server);
        self.in_group().then(|| self.clock.ping()).flatten()
    }

    /// Something happened; what to do about it.
    pub(crate) fn step(&mut self, input: Input) -> Vec<Output> {
        let out = self.machine.step(self.server_now(), input);
        for output in &out {
            if let Output::Player(Player::Load { load, .. }) = output {
                self.loading = Some(*load);
                self.seeks.clear();
            }
        }
        out
    }

    /// The film the machine asked to load is the one playing here, and is
    /// kept playing (`Input::Kept`).
    pub(crate) fn kept(&mut self) -> Vec<Output> {
        let Some(load) = self.loading.take() else {
            return Vec::new();
        };
        let position = crate::player::playback().map_or(0, |(playback, _)| ms(playback.position));
        self.step(Input::Kept { load, position })
    }

    /// How far ahead of the film a group started over it should be set:
    /// the server starts it twice our ping from now (at least half a
    /// second), and the queue and our Ready take a moment to go round.
    pub(crate) fn start_lead(&self) -> i64 {
        (2 * self.clock.ping().unwrap_or(250)).max(500) + 150
    }

    /// The user chose other tracks, which the player reports done as its
    /// seek `number`.
    pub(crate) fn tracks_changed(&mut self, number: u64) -> Vec<Output> {
        if !self.in_group() || number == 0 {
            return Vec::new();
        }
        let seek = self.machine.reserve();
        self.seek_started(seek, number);
        self.step(Input::Tracks { seek })
    }

    /// The machine's seek `seek` was handed to the player as its seek
    /// `number`.
    pub(crate) fn seek_started(&mut self, seek: u64, number: u64) {
        if seek != 0 && number != 0 {
            self.seeks.push((seek, number));
        }
    }

    /// What the player did since the last frame, for the machine: its
    /// first frame of a load, seeks that landed, a stall, where it is — and
    /// time passing.
    pub(crate) fn watch_player(&mut self) -> Vec<Output> {
        if !self.in_group() {
            return Vec::new();
        }
        let mut out = Vec::new();
        let playback = crate::player::playback();
        let position = playback.map_or(0, |(playback, _)| ms(playback.position));

        if let Some(load) = self.loading
            && crate::player::video_ready()
        {
            self.loading = None;
            out.extend(self.step(Input::Loaded { load, position }));
        }
        let landed = crate::player::seek_landed();
        let (done, waiting): (Vec<_>, Vec<_>) = self
            .seeks
            .drain(..)
            .partition(|(_, number)| *number <= landed);
        self.seeks = waiting;
        for (seek, _) in done {
            out.extend(self.step(Input::SeekDone { seek, position }));
        }
        // A stall on purpose (dev menu): the player stops as if it had run
        // out of data; the group's start brings it back.
        let dev_stalled = crate::dev_net::stalled();
        if dev_stalled && !self.dev_stalled {
            crate::player::set_paused(true);
        }
        self.dev_stalled = dev_stalled;
        if let Some((playback, paused)) = playback {
            let waiting = playback.waiting || dev_stalled;
            if waiting != self.stalled {
                self.stalled = waiting;
                out.extend(self.step(Input::Stalled(waiting)));
            }
            // A film played to its end is not playing, though it is not
            // paused: its position stands still while the group's goes on,
            // and "catching up" past the end only starts it over.
            out.extend(self.step(Input::Position {
                position,
                playing: !paused && !waiting && !playback.ended,
            }));
        } else {
            out.extend(self.step(Input::Tick));
        }
        out
    }

    /// How long until the machine next needs to be looked at, if nothing
    /// else happens.
    pub(crate) fn wake_in(&self) -> Option<Duration> {
        let deadline = self.machine.next_deadline()?;
        let wait = (deadline - self.server_now()).max(0);
        Some(Duration::from_millis(u64::try_from(wait).unwrap_or(0)))
    }
}

/// Seconds as whole milliseconds.
#[allow(
    clippy::cast_possible_truncation,
    reason = "a film's position in ms fits an i64 many times over"
)]
fn ms(seconds: f64) -> i64 {
    (seconds * 1_000.0).round() as i64
}
