//! What we show on Discord, and how it is written in Discord's terms. Pure:
//! no I/O, so every case can be tested.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

/// The app icon: the `koi` asset uploaded under the Discord application's
/// "Rich Presence → Art Assets", by its address on Discord's CDN rather
/// than by its name. Tried live on 2026-11-27 (features/0020): Discord
/// listed the asset (`/oauth2/applications/{id}/assets`) but dropped
/// `small_image: "koi"` from every update, even after reloading Discord;
/// an address is fetched like the poster is. Re-uploading the icon gives it
/// a new id — update it here.
const APP_ICON: &str =
    "https://cdn.discordapp.com/app-assets/1575144366723309588/1575965433612206213.png";

/// Discord's activity type for "Watching …".
const WATCHING: u8 = 3;

/// Which line of the activity Discord shows next to the user's name in the
/// member list: `2` is `details`, so it reads "Watching *Dune*" instead of
/// "Watching Koi".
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
    /// The poster's address, for Discord to fetch; `None` shows the app icon.
    pub(crate) poster: Option<String>,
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

/// How far the clock may move before Discord is told again: the position
/// is re-read every frame, and a film playing normally moves its "would
/// have started at" by a few milliseconds each time. A jump moves it more.
const CLOCK_SLACK: Duration = Duration::from_secs(2);

impl Clock {
    fn close_to(self, other: Self) -> bool {
        let near = |a: SystemTime, b: SystemTime| {
            a.duration_since(b)
                .or_else(|_| b.duration_since(a))
                .is_ok_and(|d| d < CLOCK_SLACK)
        };
        match (self, other) {
            (
                Self::Playing {
                    started: a,
                    ends: x,
                },
                Self::Playing {
                    started: b,
                    ends: y,
                },
            ) => {
                near(a, b)
                    && match (x, y) {
                        (Some(x), Some(y)) => near(x, y),
                        (None, None) => true,
                        _ => false,
                    }
            }
            (a, b) => a == b,
        }
    }
}

impl Watching {
    /// Whether Discord would show the same thing for both.
    pub(crate) fn same_as(&self, other: &Self) -> bool {
        self.title == other.title
            && self.subtitle == other.subtitle
            && self.clock.close_to(other.clock)
            && self.poster == other.poster
    }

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
            "assets": { "large_image": APP_ICON, "large_text": "Koi" },
        });
        if let Some(state) = Some(fit(&state)).filter(|s| !s.is_empty()) {
            activity["state"] = Value::String(state);
        }
        if let Some(poster) = &self.poster {
            activity["assets"] = json!({
                "large_image": poster,
                "large_text": fit(&self.title),
                "small_image": APP_ICON,
                "small_text": "Koi",
            });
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
            poster: None,
        };
        let activity = watching.to_activity();
        assert_eq!(activity["type"], 3);
        assert_eq!(activity["details"], "Dune");
        assert_eq!(activity["state"], "2021");
        assert_eq!(activity["timestamps"]["start"], 9_400_000);
        assert_eq!(activity["timestamps"]["end"], 18_400_000);
    }

    #[test]
    fn playing_on_is_not_a_change_but_a_jump_is() {
        let at_ten = |position| Watching {
            title: "Dune".to_owned(),
            subtitle: String::new(),
            clock: Clock::playing(at(10), position, Some(9_000.0)),
            poster: None,
        };
        assert!(at_ten(600.0).same_as(&at_ten(600.4)));
        assert!(!at_ten(600.0).same_as(&at_ten(1_200.0)));
    }

    #[test]
    fn the_poster_is_the_picture_and_the_app_icon_the_badge() {
        let watching = Watching {
            title: "Dune".to_owned(),
            subtitle: "2021".to_owned(),
            clock: Clock::Paused,
            poster: Some("https://jf.example.com/Items/abc/Images/Primary".to_owned()),
        };
        let activity = watching.to_activity();
        assert_eq!(
            activity["assets"]["large_image"],
            "https://jf.example.com/Items/abc/Images/Primary"
        );
        assert_eq!(activity["assets"]["small_image"], APP_ICON);
    }

    #[test]
    fn paused_says_so_and_stops_the_clock() {
        let watching = Watching {
            title: "Severance".to_owned(),
            subtitle: "S2 · E1".to_owned(),
            clock: Clock::Paused,
            poster: None,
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
            poster: None,
        };
        assert!(watching.to_activity().get("state").is_none());
    }
}
