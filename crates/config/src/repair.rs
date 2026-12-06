//! Reading a file in which some values aren't valid (a typo made by hand,
//! a value a newer Koi knows and this one doesn't): each value that
//! doesn't fit goes back to its default, and the rest are kept.

use serde::Serialize;
use serde::de::DeserializeOwned;
use toml::{Table, Value};

fn fits<T: DeserializeOwned>(table: &Table) -> Result<T, String> {
    Value::Table(table.clone())
        .try_into()
        .map_err(|e: toml::de::Error| e.to_string())
}

/// `table` read as a `T`. Values are tried one at a time, on top of the
/// defaults, at any depth: a setting in a section or in a section within
/// it, an entry in a map (an account's choices), an item in a list (an
/// account).
///
/// # Errors
/// Only if not even the defaults fit, which is a bug in `T`.
pub(crate) fn read<T: DeserializeOwned + Serialize + Default>(table: Table) -> Result<T, String> {
    if let Ok(value) = fits(&table) {
        return Ok(value);
    }
    let Value::Table(mut good) = Value::try_from(T::default()).map_err(|e| e.to_string())? else {
        return Err("the defaults aren't a table".to_owned());
    };
    walk::<T>(&mut good, &mut Vec::new(), table);
    fits(&good)
}

/// Tries each value of `table`, which is at `path` in the file, on `good`.
fn walk<T: DeserializeOwned>(good: &mut Table, path: &mut Vec<String>, table: Table) {
    for (key, value) in table {
        path.push(key);
        match value {
            Value::Table(inner) => {
                // The table first, so an entry with nothing in it is kept.
                try_at::<T>(good, path, |at, key| {
                    at.entry(key).or_insert_with(|| Value::Table(Table::new()));
                });
                walk::<T>(good, path, inner);
            }
            Value::Array(items) => {
                try_at::<T>(good, path, |at, key| {
                    at.insert(key.to_owned(), Value::Array(Vec::new()));
                });
                for item in items {
                    try_at::<T>(good, path, |at, key| {
                        if let Some(Value::Array(list)) = at.get_mut(key) {
                            list.push(item);
                        }
                    });
                }
            }
            value => try_at::<T>(good, path, |at, key| {
                at.insert(key.to_owned(), value);
            }),
        }
        path.pop();
    }
}

/// `change` made to the table holding `path`'s last key (made on the way
/// if missing), kept if the whole still reads as a `T`.
fn try_at<T: DeserializeOwned>(
    good: &mut Table,
    path: &[String],
    change: impl FnOnce(&mut Table, &str),
) {
    let Some((key, tables)) = path.split_last() else {
        return;
    };
    let mut candidate = good.clone();
    let mut at = &mut candidate;
    for name in tables {
        match at
            .entry(name.as_str())
            .or_insert_with(|| Value::Table(Table::new()))
            .as_table_mut()
        {
            Some(inner) => at = inner,
            None => return,
        }
    }
    change(at, key);
    if fits::<T>(&candidate).is_ok() {
        *good = candidate;
    } else {
        tracing::warn!(
            setting = path.join("."),
            "a setting wasn't valid; it is back at its default"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Config, SubtitleSize, Theme};

    /// A value that isn't one goes back to its default; the others in its
    /// section and elsewhere are kept.
    #[test]
    fn an_invalid_value_is_its_default_and_the_rest_stay() {
        let text = r#"
            [appearance]
            theme = "purple"
            text_size = "larger"
            [appearance.glass]
            intensity = "lots"
            ignores_system = true
            [subtitles]
            size = "large"
            bold = "very"
            [playback]
            volume = 40.0
        "#;
        let config: Config = read(toml::from_str(text).unwrap()).unwrap();
        assert_eq!(config.appearance.theme, Theme::Dark);
        assert_eq!(config.appearance.text_size, crate::TextSize::Larger);
        assert!(config.appearance.glass.ignores_system, "a level deeper too");
        assert!(config.appearance.glass.intensity.abs() < f32::EPSILON);
        assert_eq!(config.subtitles.size, SubtitleSize::Large);
        assert!(!config.subtitles.bold);
        assert!((config.playback.volume - 40.0).abs() < f64::EPSILON);
        assert_eq!(
            config.playback.autoplay.start,
            crate::NextEpisode::End,
            "missing: the default"
        );
    }

    /// One broken account doesn't take the others with it.
    #[test]
    fn a_broken_account_is_dropped_alone() {
        #[derive(Default, Serialize, serde::Deserialize)]
        struct File {
            accounts: Vec<crate::Account>,
        }
        let text = r#"
            [[accounts]]
            id = "a"
            server_url = "https://s"
            user_id = "u"
            user_name = "Alex"
            [[accounts]]
            id = "b"
        "#;
        let file: File = read(toml::from_str(text).unwrap()).unwrap();
        assert_eq!(file.accounts.len(), 1);
        assert_eq!(file.accounts[0].user_name, "Alex");
    }
}
