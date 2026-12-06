//! 0003: `[playback.autoplay] enabled` becomes `start`, one of three: the
//! next episode starts when the credits begin (`credits`), when the episode
//! has ended (`end`, the new default), or not at all (`off`). A file keeps
//! what it did: on was the countdown over the credits, off stopped.

use toml::{Table, Value};

use super::{Operation, Others};
use crate::Kind;

pub(super) struct Migration;

impl super::Migration for Migration {
    fn operations(&self) -> Vec<Operation> {
        vec![Operation::Run {
            file: Kind::Config,
            change: start,
        }]
    }
}

fn start(table: &mut Table, _: &Others) {
    let Some(autoplay) = table
        .get_mut("playback")
        .and_then(Value::as_table_mut)
        .and_then(|playback| playback.get_mut("autoplay"))
        .and_then(Value::as_table_mut)
    else {
        return;
    };
    if let Some(enabled) = autoplay.remove("enabled").and_then(|v| v.as_bool()) {
        let start = if enabled { "credits" } else { "off" };
        autoplay
            .entry("start")
            .or_insert_with(|| Value::String(start.to_owned()));
    }
}

#[cfg(test)]
mod tests {
    use toml::Table;

    use super::super::{CURRENT, Others, migrate};
    use crate::{Config, Kind, NextEpisode};

    fn after(text: &str) -> Config {
        let mut table: Table = toml::from_str(&format!("version = 2\n{text}")).unwrap();
        assert_eq!(migrate(&mut table, Kind::Config, &Others::default), 2);
        toml::Value::Table(table).try_into().unwrap()
    }

    /// On keeps its countdown over the credits, off keeps stopping, and a
    /// file that never said gets the new default.
    #[test]
    fn the_switch_becomes_a_choice() {
        let on = after("[playback.autoplay]\nenabled = true\ncountdown = 5");
        assert_eq!(on.playback.autoplay.start, NextEpisode::Credits);
        assert_eq!(on.playback.autoplay.countdown, 5);
        let off = after("[playback.autoplay]\nenabled = false");
        assert_eq!(off.playback.autoplay.start, NextEpisode::Off);
        assert_eq!(after("").playback.autoplay.start, NextEpisode::End);
        assert_eq!(CURRENT, 3);
    }
}
