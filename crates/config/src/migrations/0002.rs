//! 0002: `[playback] show_rating` goes. The ratings left the player's
//! controls for its pause screen, and which ones show anywhere is one list
//! in `[browsing.ratings]`, so the switch has nothing left to switch. Its
//! value isn't moved anywhere: turned off, it hid the scores on the
//! controls, and those are gone for everyone.

use super::Operation;
use crate::Kind;

pub(super) struct Migration;

impl super::Migration for Migration {
    fn operations(&self) -> Vec<Operation> {
        vec![Operation::Remove {
            file: Kind::Config,
            key: "playback.show_rating",
        }]
    }
}

#[cfg(test)]
mod tests {
    use toml::Table;

    use super::super::{CURRENT, Others, migrate};
    use crate::{Config, Kind};

    /// A version 1 file loses the switch, whichever way it was set, and
    /// keeps the rest of `[playback]`.
    #[test]
    fn the_player_s_ratings_switch_goes() {
        for on in [true, false] {
            let mut table: Table = toml::from_str(&format!(
                "version = 1\n[playback]\nshow_ends_at = false\nshow_rating = {on}\nvolume = 40.0"
            ))
            .unwrap();
            assert_eq!(migrate(&mut table, Kind::Config, &Others::default), 1);
            assert_eq!(
                table,
                toml::from_str("[playback]\nshow_ends_at = false\nvolume = 40.0").unwrap()
            );
            let config: Config = toml::Value::Table(table).try_into().unwrap();
            assert!(!config.playback.show_ends_at);
        }
        assert_eq!(CURRENT, 2);
    }
}
