//! 0001: from Koi 0.0.2's files (no `version`, every setting at the top)
//! to the first versioned format, with every setting in a section.

use toml::{Table, Value};

use super::{Operation, Others};
use crate::Kind;

pub(super) struct Migration;

/// Where each of 0.0.2's settings goes. `appearance` and `subtitles` were
/// settings and are now sections, so they move first, out of the way.
const MOVES: &[(&str, &str)] = &[
    ("appearance", "appearance.theme"),
    ("subtitles", "subtitles.mode"),
    ("device_id", "device.id"),
    ("active", "device.active_account"),
    ("text_size", "appearance.text_size"),
    ("poster_size", "appearance.poster_size"),
    ("glass_intensity", "appearance.glass.intensity"),
    ("glass_ignores_system", "appearance.glass.ignores_system"),
    ("motion", "appearance.motion"),
    ("search_button", "browsing.search_button"),
    ("item_view", "browsing.item_view"),
    ("quality", "playback.quality"),
    ("skip", "playback.skip"),
    ("autoplay_next", "playback.autoplay.enabled"),
    ("autoplay_countdown", "playback.autoplay.countdown"),
    ("credits_view", "playback.credits_view"),
    ("show_ends_at", "playback.show_ends_at"),
    ("show_rating", "playback.show_rating"),
    ("volume", "playback.volume"),
    ("subtitle_language", "subtitles.language"),
    ("subtitle_size", "subtitles.size"),
    ("subtitle_sdh", "subtitles.sdh"),
    ("subtitle_colour", "subtitles.colour"),
    ("subtitle_background", "subtitles.edge.style"),
    ("subtitle_edge_colour", "subtitles.edge.colour"),
    ("subtitle_bold", "subtitles.bold"),
    ("update_channel", "updates.channel"),
    ("check_updates", "updates.check"),
    ("bitrate_bps", "connection.bitrate"),
    ("bitrate_at", "connection.measured_at"),
    ("setup_seen", "seen.setup"),
    ("welcome_seen", "seen.welcome"),
    ("whats_new_seen", "seen.whats_new"),
];

impl super::Migration for Migration {
    fn operations(&self) -> Vec<Operation> {
        let mut operations = vec![
            Operation::Run {
                file: Kind::Config,
                change: autoplay_countdown,
            },
            Operation::Run {
                file: Kind::Config,
                change: per_account,
            },
            Operation::Run {
                file: Kind::Config,
                change: snake_case_keys,
            },
        ];
        operations.extend(MOVES.iter().map(|&(from, to)| Operation::Rename {
            file: Kind::Config,
            from,
            to,
        }));
        operations
    }
}

/// The next episode's countdown was `autoplay_seconds`, where 0 meant "not
/// set"; it is `autoplay_countdown`, where 0 starts it at once.
fn autoplay_countdown(table: &mut Table, _: &Others) {
    if let Some(old) = table.remove("autoplay_seconds")
        && !table.contains_key("autoplay_countdown")
        && let Some(seconds) = old.as_integer().filter(|seconds| *seconds > 0)
    {
        table.insert("autoplay_countdown".to_owned(), Value::Integer(seconds));
    }
}

/// The top bar's libraries and Discord's posters are each account's own
/// now, `[account."<id>"]`: two people on one server see different
/// libraries. Before, the libraries were each server's
/// (`[libraries."<address>"]`) and, before that, one list for all
/// (`hidden_libraries`, `nav_order`); the posters one switch
/// (`[discord] posters`), in betas each server's (`[servers."<address>"]`).
/// Every account saved, in `accounts.toml` or still in this file, gets
/// what its server had, the most specific there is. A choice already made
/// for an account stays.
fn per_account(table: &mut Table, others: &Others) {
    let mut take = |path: &[&str]| -> Option<Value> {
        let (last, tables) = path.split_last()?;
        let mut at = &mut *table;
        for key in tables {
            at = at.get_mut(*key)?.as_table_mut()?;
        }
        at.remove(*last)
    };
    let hidden = take(&["hidden_libraries"]);
    let order = take(&["nav_order"]);
    let libraries = take(&["libraries"]);
    let servers = take(&["servers"]);
    let posters = take(&["discord", "posters"]);
    let mut everyone = Table::new();
    if let Some(hidden) = hidden {
        everyone.insert("hidden".to_owned(), hidden);
    }
    if let Some(order) = order {
        everyone.insert("order".to_owned(), order);
    }
    let of = |map: &Option<Value>, address: &str, key: Option<&str>| -> Option<Value> {
        let value = map.as_ref()?.get(address)?;
        match key {
            Some(key) => value.get(key).cloned(),
            None => Some(value.clone()),
        }
    };

    let mut accounts: Vec<(String, String)> = Vec::new();
    for file in [Some(&*table), others.accounts.as_ref()]
        .into_iter()
        .flatten()
    {
        let list = file.get("accounts").and_then(Value::as_array);
        for account in list.into_iter().flatten() {
            if let (Some(id), Some(address)) = (
                account.get("id").and_then(Value::as_str),
                account.get("server_url").and_then(Value::as_str),
            ) && !accounts.iter().any(|(known, _)| known == id)
            {
                accounts.push((id.to_owned(), address.to_owned()));
            }
        }
    }

    let mut chosen = Table::new();
    for (id, address) in accounts {
        let mut prefs = Table::new();
        let shelf = of(&libraries, &address, None)
            .or_else(|| (!everyone.is_empty()).then(|| Value::Table(everyone.clone())));
        if let Some(shelf) = shelf {
            prefs.insert("libraries".to_owned(), shelf);
        }
        if let Some(on) =
            of(&servers, &address, Some("discord_posters")).or_else(|| posters.clone())
        {
            let mut discord = Table::new();
            discord.insert("posters".to_owned(), on);
            prefs.insert("discord".to_owned(), Value::Table(discord));
        }
        if !prefs.is_empty() {
            chosen.insert(id, Value::Table(prefs));
        }
    }
    if chosen.is_empty() {
        return;
    }
    if let Some(account) = table
        .entry("account")
        .or_insert_with(|| Value::Table(Table::new()))
        .as_table_mut()
    {
        for (id, prefs) in chosen {
            account.entry(id).or_insert(prefs);
        }
    }
}

/// The keyboard shortcuts were kept under `kebab-case` names
/// (`next-chapter`); every name in the file is `snake_case` now.
fn snake_case_keys(table: &mut Table, _: &Others) {
    let Some(keys) = table.get_mut("keys").and_then(Value::as_table_mut) else {
        return;
    };
    let old: Vec<String> = keys.keys().filter(|k| k.contains('-')).cloned().collect();
    for name in old {
        if let Some(value) = keys.remove(&name) {
            keys.entry(name.replace('-', "_")).or_insert(value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(text: &str) -> Table {
        let mut table = toml::from_str(text).unwrap();
        autoplay_countdown(&mut table, &Others::default());
        table
    }

    /// Each account gets its server's libraries, else the one list for all,
    /// and its server's posters choice, else the one switch, from the
    /// accounts in `accounts.toml` and those still in the config. Nothing
    /// is left behind, and a choice an account already has stays.
    #[test]
    fn each_account_gets_what_its_server_had() {
        let others = Others {
            accounts: Some(
                toml::from_str(
                    "[[accounts]]\nid = \"a1\"\nserver_url = \"https://a\"\n\
                     [[accounts]]\nid = \"a2\"\nserver_url = \"https://a\"\n\
                     [[accounts]]\nid = \"c\"\nserver_url = \"https://c\"",
                )
                .unwrap(),
            ),
            config: None,
        };
        let mut table: Table = toml::from_str(
            r#"
            hidden_libraries = ["old"]
            [[accounts]]
            id = "b"
            server_url = "https://b"
            [discord]
            posters = true
            [libraries."https://a"]
            hidden = ["films"]
            [servers."https://a"]
            discord_posters = false
            [account.a2.discord]
            posters = true
            "#,
        )
        .unwrap();
        per_account(&mut table, &others);
        let account = &table["account"];
        let posters = |id: &str| account[id]["discord"]["posters"].as_bool();
        assert_eq!(
            account["a1"]["libraries"]["hidden"][0].as_str(),
            Some("films")
        );
        assert_eq!(posters("a1"), Some(false));
        assert_eq!(account["a2"].as_table().unwrap().len(), 1, "already chosen");
        assert_eq!(account["b"]["libraries"]["hidden"][0].as_str(), Some("old"));
        assert_eq!(posters("b"), Some(true));
        assert_eq!(posters("c"), Some(true));
        for gone in ["hidden_libraries", "libraries", "servers"] {
            assert!(!table.contains_key(gone), "{gone}");
        }
        assert!(!table["discord"].as_table().unwrap().contains_key("posters"));
    }

    /// 0 was "not set", so it becomes the default; a length chosen then is
    /// kept; one chosen since wins.
    #[test]
    fn the_old_countdown_moves() {
        assert_eq!(after("autoplay_seconds = 0"), Table::new());
        assert_eq!(
            after("autoplay_seconds = 15"),
            after("autoplay_countdown = 15")
        );
        assert_eq!(
            after("autoplay_seconds = 15\nautoplay_countdown = 0"),
            after("autoplay_countdown = 0")
        );
    }
}
