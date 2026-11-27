//! The server's clock, as seen from here (features/0010): every group
//! command says *when* (server time) it is to happen, so each member must
//! know how far its own clock is from the server's.
//!
//! NTP-style, like the web client, from `GET /GetUtcTime`:
//! - `offset = ((server received − we sent) + (server sent − we received)) / 2`
//! - `delay = (we received − we sent) − (server sent − server received)`
//!
//! A sample taken over a slow round trip is less exact, so the offset comes
//! from the lowest-delay sample of the last [`KEEP`]. Pure: the caller
//! takes the samples and passes the times in.

use std::collections::VecDeque;
use std::time::Duration;

use api::syncplay::ServerTime;
use api::time::UnixMs;

/// How many recent samples are kept.
const KEEP: usize = 8;
/// Samples taken quickly at the start, before settling.
const STARTUP_SAMPLES: usize = 5;
const STARTUP_INTERVAL: Duration = Duration::from_secs(1);
const SETTLED_INTERVAL: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Sample {
    /// Server time minus local time, ms.
    offset: i64,
    /// The round trip, less the server's own time on it, ms.
    delay: i64,
}

#[derive(Debug, Default)]
pub(crate) struct Clock {
    samples: VecDeque<Sample>,
    taken: usize,
}

impl Clock {
    /// One round trip: `sent` and `received` are local times (ms).
    pub(crate) fn add(&mut self, sent: UnixMs, received: UnixMs, server: ServerTime) {
        let offset = i64::midpoint(server.received - sent, server.sent - received);
        let delay = ((received - sent) - (server.sent - server.received)).max(0);
        if self.samples.len() == KEEP {
            self.samples.pop_front();
        }
        self.samples.push_back(Sample { offset, delay });
        self.taken += 1;
    }

    fn best(&self) -> Option<Sample> {
        self.samples
            .iter()
            .copied()
            .min_by_key(|sample| sample.delay)
    }

    /// Server time minus local time (ms), once a sample is in.
    pub(crate) fn offset(&self) -> Option<i64> {
        self.best().map(|sample| sample.offset)
    }

    /// The one-way trip to the server (ms): what `POST /SyncPlay/Ping`
    /// reports.
    pub(crate) fn ping(&self) -> Option<i64> {
        self.best().map(|sample| sample.delay / 2)
    }

    /// The server's time at local time `local`.
    pub(crate) fn to_server(&self, local: UnixMs) -> UnixMs {
        local + self.offset().unwrap_or(0)
    }

    /// The local time at server time `server`.
    pub(crate) fn to_local(&self, server: UnixMs) -> UnixMs {
        server - self.offset().unwrap_or(0)
    }

    /// How long until the next sample should be taken.
    pub(crate) fn next_sample_in(&self) -> Duration {
        if self.taken < STARTUP_SAMPLES {
            STARTUP_INTERVAL
        } else {
            SETTLED_INTERVAL
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_offset_comes_from_the_quickest_round_trip() {
        let mut clock = Clock::default();
        // The server's clock is 1 000 ms ahead of ours.
        // A slow trip: 400 ms out, 0 ms back, so the offset reads 200 ms off.
        clock.add(
            0,
            400,
            ServerTime {
                received: 1_400,
                sent: 1_400,
            },
        );
        // A quick one: 20 ms each way, 2 ms at the server.
        clock.add(
            10_000,
            10_042,
            ServerTime {
                received: 11_020,
                sent: 11_022,
            },
        );
        assert_eq!(clock.offset(), Some(1_000));
        assert_eq!(clock.ping(), Some(20));
        assert_eq!(clock.to_server(5), 1_005);
        assert_eq!(clock.to_local(1_005), 5);
    }

    #[test]
    fn samples_come_quickly_at_first_then_settle() {
        let mut clock = Clock::default();
        let trip = ServerTime {
            received: 0,
            sent: 0,
        };
        for _ in 0..STARTUP_SAMPLES {
            assert_eq!(clock.next_sample_in(), STARTUP_INTERVAL);
            clock.add(0, 0, trip);
        }
        assert_eq!(clock.next_sample_in(), SETTLED_INTERVAL);
    }
}
