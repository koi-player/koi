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
//! takes the samples (`server_events.rs`, a few a second apart at first,
//! then every 30 s) and passes the times in.

use std::collections::VecDeque;

use api::syncplay::ServerTime;
use api::time::UnixMs;

/// How many recent samples are kept.
const KEEP: usize = 8;

/// The local time, in Unix milliseconds.
pub(crate) fn now_ms() -> UnixMs {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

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
    }
}
