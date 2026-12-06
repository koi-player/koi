//! How a file an older Koi wrote is brought up to date.
//!
//! Every file Koi writes starts with `version = N`: the number of
//! migrations that have run on it. A file without one is version 0, the
//! format of Koi 0.0.2 and before. Migration `NNNN.rs` turns version
//! `NNNN - 1` into `NNNN`; a file runs every one it hasn't had, in order.
//! They work on the file as it is, a TOML table, never on the structs:
//! those only know the newest format.
//!
//! **The rules** (also in AGENTS.md):
//!
//! - A change to a file's format (a field renamed, removed, or its values
//!   meaning something else) is a new migration: the next `NNNN.rs`, a type
//!   whose [`Migration::operations`] lists what changes, added to [`ALL`].
//!   One migration may change many things. Adding a field with a default
//!   needs none.
//! - A migration is frozen once it is on `main`: betas ship `main` every
//!   night, so files on people's disks already say its number. A later
//!   change is a later migration. Two branches that both add `0005.rs`
//!   collide; the one merged second renumbers its own.
//! - Each release's files are in `fixtures/<release>/`, added when it is
//!   tagged; a test runs them through every migration.
//! - Both files migrate: each operation names the file it changes, and runs
//!   when that file is read, so each file's `version` counts its own. A
//!   step may read the other file ([`Others`]: a config setting that is now
//!   each server's needs the servers in `accounts.toml`), as it is on disk,
//!   at whatever version it is. A step never writes the other file: a
//!   second window's older config would run it again on an `accounts.toml`
//!   that already had it. What belongs in the other file is a step of that
//!   file's, reading this one.

use toml::{Table, Value};

use crate::Kind;

#[path = "migrations/0001.rs"]
mod m0001;
#[path = "migrations/0002.rs"]
mod m0002;
#[path = "migrations/0003.rs"]
mod m0003;

/// One change to a file. A key is a path: `"subtitles.size"` is `size` in
/// the `[subtitles]` table.
#[derive(Clone, Copy)]
pub(crate) enum Operation {
    /// The value at `from` moves to `to`, making the tables on the way
    /// (unless `to` is already there; the old key goes either way).
    Rename {
        file: Kind,
        from: &'static str,
        to: &'static str,
    },
    /// The key goes.
    Remove { file: Kind, key: &'static str },
    /// Anything else, in code, which may read the other files.
    Run {
        file: Kind,
        change: fn(&mut Table, &Others),
    },
}

/// The other file, beside the one being migrated, as it is on disk: read
/// only, at whatever version it is. `None` when there is none, it isn't
/// TOML, or it is the file being migrated.
#[derive(Default)]
pub(crate) struct Others {
    /// The shared `accounts.toml`, for a config's migration.
    pub accounts: Option<Table>,
    /// The `config.toml` beside `accounts.toml` (the first window's), for
    /// the accounts' migration.
    #[expect(dead_code, reason = "ready for the accounts' next migration")]
    pub config: Option<Table>,
}

/// A migration: what it changes, in order.
pub(crate) trait Migration: Sync {
    fn operations(&self) -> Vec<Operation>;
}

/// Every migration, in order: `ALL[0]` is `0001.rs`.
const ALL: &[&dyn Migration] = &[&m0001::Migration, &m0002::Migration, &m0003::Migration];

/// The format this build writes: the number of migrations there are.
#[expect(clippy::cast_possible_truncation, reason = "a handful of migrations")]
pub const CURRENT: u32 = ALL.len() as u32;

/// The version `table` says it is: 0 without one (or with one that isn't
/// a version).
fn version_of(table: &Table) -> u32 {
    table
        .get("version")
        .and_then(Value::as_integer)
        .and_then(|n| u32::try_from(n).ok())
        .unwrap_or(0)
}

/// Takes the value at `path` out of `table`.
fn take(table: &mut Table, path: &str) -> Option<Value> {
    match path.split_once('.') {
        None => table.remove(path),
        Some((head, rest)) => take(table.get_mut(head)?.as_table_mut()?, rest),
    }
}

/// Puts `value` at `path`, unless something is there already. A table on
/// the way that is missing is made; a value in its place is left alone.
fn put(table: &mut Table, path: &str, value: Value) {
    match path.split_once('.') {
        None => {
            table.entry(path).or_insert(value);
        }
        Some((head, rest)) => {
            if let Some(inner) = table
                .entry(head)
                .or_insert_with(|| Value::Table(Table::new()))
                .as_table_mut()
            {
                put(inner, rest, value);
            }
        }
    }
}

fn apply(table: &mut Table, kind: Kind, operation: Operation, others: &Others) {
    match operation {
        Operation::Rename { file, from, to } if file == kind => {
            if let Some(value) = take(table, from) {
                put(table, to, value);
            }
        }
        Operation::Remove { file, key } if file == kind => {
            take(table, key);
        }
        Operation::Run { file, change } if file == kind => change(table, others),
        _ => {}
    }
}

/// Brings `table` to [`CURRENT`] and takes its `version` out; returns the
/// version it was. A file newer than this build is left as it is: what of
/// it this build understands is read, the rest is ignored. `others` is
/// called (and the other files read) only if a migration runs.
pub(crate) fn migrate(table: &mut Table, kind: Kind, others: &dyn Fn() -> Others) -> u32 {
    let version = version_of(table);
    table.remove("version");
    if version < CURRENT {
        let others = others();
        for migration in ALL.iter().skip(version as usize) {
            for operation in migration.operations() {
                apply(table, kind, operation, &others);
            }
        }
    }
    version
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Config;
    use crate::accounts::Account;

    fn table(path: &std::path::Path) -> Table {
        toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    /// The file at `path`, migrated, seeing the other file beside it.
    fn read<T: serde::de::DeserializeOwned>(path: &std::path::Path, kind: Kind) -> T {
        let mut table = table(path);
        let beside = |name| Some(self::table(&path.with_file_name(name)));
        migrate(&mut table, kind, &|| match kind {
            Kind::Config => Others {
                accounts: beside("accounts.toml"),
                config: None,
            },
            Kind::Accounts => Others {
                accounts: None,
                config: beside("config.toml"),
            },
        });
        Value::Table(table)
            .try_into()
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }

    /// Every release's files still read, through every migration.
    #[test]
    fn every_release_reads() {
        #[derive(serde::Deserialize)]
        struct File {
            accounts: Vec<Account>,
        }
        let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures");
        let releases: Vec<_> = std::fs::read_dir(&fixtures)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        assert_ne!(releases, Vec::<std::path::PathBuf>::new());
        for release in releases {
            let path = release.join("config.toml");
            let mut table = table(&path);
            migrate(&mut table, Kind::Config, &Others::default);
            // Every setting is in a section; only the old accounts, read
            // once and never written, stay at the top.
            for (key, value) in &table {
                assert!(
                    value.is_table() || key == "accounts",
                    "{}: `{key}` was left outside a section",
                    release.display()
                );
            }
            let config: Config = read(&path, Kind::Config);
            assert!(!config.device.id.is_empty(), "{}", release.display());
            let accounts: File = read(&release.join("accounts.toml"), Kind::Accounts);
            assert!(!accounts.accounts.is_empty(), "{}", release.display());
        }
        // What 0.0.2's file says, after the migrations.
        let old: Config = read(&fixtures.join("0.0.2/config.toml"), Kind::Config);
        assert_eq!(old.autoplay_secs(), 15);
        assert_eq!(old.playback.autoplay.start, crate::NextEpisode::Off);
        assert!((old.appearance.glass.intensity - 0.35).abs() < f32::EPSILON);
        assert!((old.playback.volume - 80.0).abs() < f64::EPSILON);
        assert_eq!(old.subtitles.language, "dut");
        assert_eq!(old.subtitles.mode, crate::SubtitleMode::Language);
        assert_eq!(old.appearance.motion, crate::Motion::Reduced);
        assert_eq!(old.appearance.poster_size, crate::PosterSize::Large);
        assert_eq!(old.browsing.search_button, crate::SearchButton::Page);
        assert_eq!(old.updates.channel, crate::UpdateChannel::Beta);
        assert_eq!(old.connection.bitrate, 48_000_000);
        assert!(old.seen.setup && old.seen.welcome);
        assert!(old.device.active_account.is_some());
        assert!(!old.discord.shows);
        // Its server's libraries and its one posters switch are now each
        // saved account's.
        let alex = &old.account["5d1e2f30-8a4b-4c6d-9e7f-102132435465"];
        assert_eq!(alex.libraries.order, ["d4e5f6", "a1b2c3"]);
        let other = &old.account["6e2f3041-9b5c-4d7e-8f80-213243546576"];
        assert_eq!(
            other.libraries,
            crate::Libraries::default(),
            "another server"
        );
        assert!(alex.discord.posters && other.discord.posters);
    }

    /// Every `NNNN.rs` is in [`ALL`], numbered without a gap.
    #[test]
    fn every_migration_file_is_listed() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/migrations");
        let mut numbers: Vec<usize> = std::fs::read_dir(dir)
            .unwrap()
            .filter_map(|entry| {
                entry
                    .ok()?
                    .file_name()
                    .to_str()?
                    .strip_suffix(".rs")?
                    .parse()
                    .ok()
            })
            .collect();
        numbers.sort_unstable();
        assert_eq!(numbers, (1..=ALL.len()).collect::<Vec<_>>());
    }

    /// Only the migrations a file hasn't had run on it, and each operation
    /// only on its own kind of file.
    #[test]
    fn a_file_runs_only_what_it_has_not_had() {
        let mut table: Table = toml::from_str("a = 1\nb = 2\nkeep = 3").unwrap();
        for operation in [
            Operation::Rename {
                file: Kind::Config,
                from: "a",
                to: "c",
            },
            Operation::Rename {
                file: Kind::Config,
                from: "b",
                to: "keep",
            },
            Operation::Remove {
                file: Kind::Accounts,
                key: "c",
            },
            // Into a table, made on the way, and out of one.
            Operation::Rename {
                file: Kind::Config,
                from: "c",
                to: "section.c",
            },
            Operation::Rename {
                file: Kind::Config,
                from: "section.c",
                to: "other.deeper.c",
            },
        ] {
            apply(&mut table, Kind::Config, operation, &Others::default());
        }
        assert_eq!(
            table,
            toml::from_str("keep = 3\n[section]\n[other.deeper]\nc = 1").unwrap()
        );

        let mut current: Table =
            toml::from_str(&format!("version = {CURRENT}\nautoplay_seconds = 15")).unwrap();
        let others = || -> Others { panic!("nothing to migrate: the other files aren't read") };
        assert_eq!(migrate(&mut current, Kind::Config, &others), CURRENT);
        assert!(
            current.contains_key("autoplay_seconds"),
            "already migrated: left alone"
        );
        for text in ["", "version = -3", "version = \"2\""] {
            assert_eq!(version_of(&toml::from_str(text).unwrap()), 0, "{text}");
        }
    }
}
