use super::*;
use crate::testing::scratch;

fn account(id: &str, user: &str) -> Account {
    Account {
        id: id.to_owned(),
        server_url: "https://jelly.example.com".to_owned(),
        server_name: Some("My Jellyfin".to_owned()),
        user_id: format!("{user}-id"),
        user_name: user.to_owned(),
        avatar_tag: None,
        last_used: None,
    }
}

fn upsert(config: &mut Config, user_id: &str, name: &str, server_name: Option<&str>) -> String {
    config.upsert_account(
        "https://s".to_owned(),
        user_id.to_owned(),
        name.to_owned(),
        server_name.map(str::to_owned),
        None,
    )
}

/// Every name in `table`, the tables within it too.
fn names(table: &toml::Table, out: &mut Vec<String>) {
    for (key, value) in table {
        out.push(key.clone());
        if let Some(inner) = value.as_table() {
            names(inner, out);
        }
    }
}

/// A new config is written whole, every setting at its default and in a
/// section, so a default changed later doesn't change it.
#[test]
fn a_new_config_is_written_with_every_default() {
    let dir = scratch("new");
    let path = dir.join("config.toml");
    let config = Config::load_or_init(&path, &dir.join(accounts::FILE)).unwrap();
    let written: toml::Table = toml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let defaults = toml::Value::try_from(Config::default()).unwrap();
    // One convention for every name in the file.
    let mut all = Vec::new();
    names(defaults.as_table().unwrap(), &mut all);
    for name in all {
        assert!(
            name.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
            "`{name}` isn't snake_case"
        );
    }
    for (section, value) in defaults.as_table().unwrap() {
        assert!(value.is_table(), "`{section}` is outside a section");
        for key in value.as_table().unwrap().keys() {
            assert!(
                written[section].get(key).is_some(),
                "{section}.{key} not written"
            );
        }
    }
    assert_eq!(
        written["playback"]["autoplay"]["countdown"].as_integer(),
        Some(10)
    );
    assert_eq!(
        written["device"]["id"].as_str(),
        Some(config.device.id.as_str())
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn config_round_trips_without_the_accounts_and_says_its_version() {
    let dir = scratch("round-trip");
    let path = dir.join("config.toml");
    let mut config = Config {
        device: crate::Device {
            id: "11111111-2222-3333-4444-555555555555".to_owned(),
            active_account: Some("a1".to_owned()),
        },
        accounts: vec![account("a1", "alice"), account("a2", "bob")],
        ..Config::default()
    };
    config.playback.autoplay.countdown = 0;
    config.save(&path).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        text.contains(&format!("\nversion = {}\n", crate::migrations::CURRENT)),
        "{text}"
    );
    // The accounts live in the shared `accounts.toml` (features/0021).
    assert!(!text.contains("[[accounts]]"), "{text}");
    let parsed = Config::load_or_init(&path, &dir.join(accounts::FILE)).unwrap();
    assert_eq!(parsed.device.id, config.device.id);
    assert_eq!(parsed.active(), Some("a1"));
    assert_eq!(parsed.accounts.len(), 0);
    assert_eq!(
        parsed.autoplay_secs(),
        0,
        "0 is \"at once\", not \"not set\""
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// What an account chose is its own, even beside another account on the
/// same server, and goes when it signs out.
#[test]
fn choices_are_each_accounts_own() {
    let mut config = Config::default();
    let alice = upsert(&mut config, "u1", "Alice", None);
    config.set_account_prefs(|prefs| prefs.libraries.hidden = vec!["films".to_owned()]);
    let bob = upsert(&mut config, "u2", "Bob", None);
    assert_eq!(*config.account_prefs(), crate::AccountPrefs::default());
    config.set_account_prefs(|prefs| prefs.discord.posters = true);
    config.set_active(&alice);
    assert_eq!(config.account_prefs().libraries.hidden, ["films"]);
    assert!(!config.account_prefs().discord.posters);

    let text = toml::to_string_pretty(&config).unwrap();
    assert!(
        text.contains(&format!("[account.{bob}.discord]\nposters = true")),
        "{text}"
    );
    let parsed: Config = toml::from_str(&text).unwrap();
    assert_eq!(parsed.account, config.account);
    config.remove_account(&bob);
    assert!(!config.account.contains_key(&bob));
}

/// Restoring a session doesn't know the server's name; the saved one
/// stays. Upserting the same user updates in place; removing the active
/// one moves to another.
#[test]
fn accounts_update_in_place_and_removing_the_active_one_moves_on() {
    let mut config = Config::default();
    let id1 = upsert(&mut config, "u1", "Alice", Some("Living Room"));
    assert_eq!(upsert(&mut config, "u1", "Alice Renamed", None), id1);
    assert_eq!(config.accounts.len(), 1);
    assert_eq!(config.accounts[0].user_name, "Alice Renamed");
    assert_eq!(
        config.accounts[0].server_name.as_deref(),
        Some("Living Room")
    );

    let id2 = upsert(&mut config, "u2", "Bob", None);
    assert_eq!(config.active(), Some(id2.as_str()));
    config.remove_account(&id2);
    assert_eq!(config.active(), Some(id1.as_str()));
}

/// A window (features/0021) signs in as the account it was opened for,
/// and keeps its own choice when opened with none; a config from before
/// the shared accounts file moves its accounts there once.
#[test]
fn a_window_signs_in_as_asked_and_old_accounts_move_to_the_shared_file() {
    let mut config = Config::default();
    let alice = upsert(&mut config, "u1", "Alice", None);
    let bob = upsert(&mut config, "u2", "Bob", None);
    assert!(config.accounts.iter().all(|a| a.last_used.is_some()));

    let config = config.for_window(Some(&alice));
    assert_eq!(config.active(), Some(alice.as_str()));
    let config = config.for_window(Some("")).for_window(None);
    assert_eq!(config.active(), Some(alice.as_str()));

    let dir = scratch("shared");
    let path = dir.join(accounts::FILE);
    let mut older = config;
    older.take_shared_accounts(Vec::new(), &path);
    assert_eq!(accounts::load(&path).unwrap().len(), 2);
    let mut fresh = Config::default();
    fresh.take_shared_accounts(accounts::load(&path).unwrap(), &path);
    assert!(fresh.accounts.iter().any(|a| a.id == bob));
    // Another window's older config with an account the file lacks:
    // added to it, not lost.
    let mut window = Config::default();
    upsert(&mut window, "u3", "TestUser", None);
    window.take_shared_accounts(accounts::load(&path).unwrap(), &path);
    assert_eq!(window.accounts.len(), 3);
    assert_eq!(accounts::load(&path).unwrap().len(), 3);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(crate::next_window(None), 2);
    assert_eq!(crate::next_window(Some(2)), 3);
}
