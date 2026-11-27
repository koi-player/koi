//! What we show on Discord, and how it is written in Discord's terms. Pure:
//! no I/O, so every case can be tested.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

/// The image key of the app icon uploaded under the Discord application's
/// "Rich Presence → Art Assets" (features/0015).
const APP_ICON: &str = "jellyrs";

/// Discord's activity type for "Watching …".
const WATCHING: u8 = 3;

/// Which line of the activity Discord shows next to the user's name in the
/// member list: `2` is `details`, so it reads "Watching *Dune*" instead of
/// "Watching JellyRS".
const SHOW_DETAILS: u8 = 2;

/// Discord cuts text fields at 128 characters and refuses ones under two.
const MAX_TEXT: usize = 128;

/// What the user is watching, as the app knows it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Watching {
    /// The film, or the series of an episode.
    pub(crate) title: String,
    /// The year, or `S2 · E1` for an episode; may be empty.
    pub(crate) subtitle: String,
    pub(crate) clock: Clock,
}

/// Where playback is, as wall-clock times Discord can count from by itself
/// (so the presence is sent once per play, pause or jump — not every second).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Clock {
    /// Not playing yet, or no position known.
    Unknown,
    Paused,
    Playing {
        /// When the film would have started, had it played straight through
        /// to where it is now.
        started: SystemTime,
        /// When it will end, if its length is known.
        ends: Option<SystemTime>,
    },
}

impl Clock {
    /// From a position sampled at `at`: `position` and `duration` in seconds.
    pub(crate) fn playing(at: SystemTime, position: f64, duration: Option<f64>) -> Self {
        let started = at
            .checked_sub(Duration::from_secs_f64(position.max(0.0)))
            .unwrap_or(at);
        let ends = duration
            .filter(|d| d.is_finite() && *d > 0.0)
            .and_then(|d| started.checked_add(Duration::from_secs_f64(d)));
        Self::Playing { started, ends }
    }
}

impl Watching {
    /// The `activity` object of a `SET_ACTIVITY` command.
    pub(crate) fn to_activity(&self) -> Value {
        let mut state = self.subtitle.clone();
        if self.clock == Clock::Paused {
            state = if state.is_empty() {
                "Paused".to_owned()
            } else {
                format!("{state} · Paused")
            };
        }
        let mut activity = json!({
            "type": WATCHING,
            "status_display_type": SHOW_DETAILS,
            "details": fit(&self.title),
            "assets": { "large_image": APP_ICON, "large_text": "JellyRS" },
        });
        if let Some(state) = Some(fit(&state)).filter(|s| !s.is_empty()) {
            activity["state"] = Value::String(state);
        }
        if let Clock::Playing { started, ends } = self.clock {
            let mut timestamps = json!({ "start": unix_ms(started) });
            if let Some(ends) = ends {
                timestamps["end"] = json!(unix_ms(ends));
            }
            activity["timestamps"] = timestamps;
        }
        activity
    }
}

/// Discord's rules for a text field: 2 to 128 characters. Shorter text is
/// padded (a lone "M" would be refused, and the whole activity with it).
fn fit(text: &str) -> String {
    let text = text.trim();
    match text.chars().count() {
        0 => String::new(),
        1 => format!("{text} "),
        n if n > MAX_TEXT => {
            let mut cut: String = text.chars().take(MAX_TEXT - 1).collect();
            cut.push('…');
            cut
        }
        _ => text.to_owned(),
    }
}

fn unix_ms(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(secs: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(secs)
    }

    #[test]
    fn playing_counts_from_where_the_film_would_have_started() {
        let watching = Watching {
            title: "Dune".to_owned(),
            subtitle: "2021".to_owned(),
            clock: Clock::playing(at(10_000), 600.0, Some(9_000.0)),
        };
        let activity = watching.to_activity();
        assert_eq!(activity["type"], 3);
        assert_eq!(activity["details"], "Dune");
        assert_eq!(activity["state"], "2021");
        assert_eq!(activity["timestamps"]["start"], 9_400_000);
        assert_eq!(activity["timestamps"]["end"], 18_400_000);
    }

    #[test]
    fn paused_says_so_and_stops_the_clock() {
        let watching = Watching {
            title: "Severance".to_owned(),
            subtitle: "S2 · E1".to_owned(),
            clock: Clock::Paused,
        };
        let activity = watching.to_activity();
        assert_eq!(activity["state"], "S2 · E1 · Paused");
        assert!(activity.get("timestamps").is_none());
    }

    #[test]
    fn text_discord_would_refuse_is_made_to_fit() {
        assert_eq!(fit("M"), "M ");
        assert_eq!(fit(&"x".repeat(300)).chars().count(), MAX_TEXT);
        let watching = Watching {
            title: "Up".to_owned(),
            subtitle: String::new(),
            clock: Clock::Unknown,
        };
        assert!(watching.to_activity().get("state").is_none());
    }
}
