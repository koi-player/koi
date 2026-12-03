//! What Koi keeps on the disk, and clearing it (Settings → Storage,
//! features/0027): the pictures it caches, its log files, its settings and
//! accounts, and downloads. Measured and cleared on the blocking pool; the
//! page only shows the numbers.

use std::path::{Path, PathBuf};

use crate::config::AppPaths;

/// One thing Koi keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// The posters and the avatar kept for the splash.
    Pictures,
    /// What Koi wrote to its log (the file in use stays).
    Logs,
    /// Downloaded media (Koi doesn't download any yet).
    Downloads,
    /// Settings and the saved accounts (tokens are in the system's
    /// credential store, not here). Not cleared from here.
    Settings,
}

impl Kind {
    pub(crate) const ALL: [Self; 4] = [Self::Pictures, Self::Logs, Self::Downloads, Self::Settings];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Pictures => "Pictures",
            Self::Logs => "Logs",
            Self::Downloads => "Downloads",
            Self::Settings => "Settings and accounts",
        }
    }

    pub(crate) fn line(self) -> &'static str {
        match self {
            Self::Pictures => "Posters and profile pictures",
            Self::Logs => "Koi's log files",
            Self::Downloads => "Downloaded from your servers",
            Self::Settings => "Your settings and accounts",
        }
    }

    pub(crate) fn icon(self) -> char {
        use crate::widgets::icon::lucide;
        match self {
            Self::Pictures => lucide::IMAGES,
            Self::Logs => lucide::FILE_TEXT,
            Self::Downloads => lucide::DOWNLOAD,
            Self::Settings => lucide::SETTINGS,
        }
    }

    /// Whether Settings can clear it.
    pub(crate) fn clearable(self) -> bool {
        self != Self::Settings
    }

    /// Whether Clear all takes it: only what Koi fetches or writes again by
    /// itself. Downloads were chosen one by one and are cleared from their
    /// own row.
    pub(crate) fn spare(self) -> bool {
        matches!(self, Self::Pictures | Self::Logs)
    }
}

/// How much each [`Kind`] takes, once measured.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Usage {
    #[default]
    Unknown,
    Measuring,
    Known(Vec<(Kind, u64)>),
}

impl Usage {
    /// What `kind` takes, if known.
    pub(crate) fn of(&self, kind: Kind) -> Option<u64> {
        match self {
            Self::Known(all) => all
                .iter()
                .find(|(k, _)| *k == kind)
                .map(|(_, bytes)| *bytes),
            _ => None,
        }
    }

    /// All of it, if known.
    pub(crate) fn total(&self) -> Option<u64> {
        match self {
            Self::Known(all) => Some(all.iter().map(|(_, bytes)| bytes).sum()),
            _ => None,
        }
    }
}

/// What the page asks the app to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ask {
    Measure,
    Clear(Kind),
    /// Every kind that can be cleared.
    ClearAll,
    /// Show where `kind` is kept, in the system's file manager.
    Open(Kind),
}

/// Where each kind is on the disk.
#[derive(Clone, Debug)]
pub(crate) struct Dirs {
    pictures: Vec<PathBuf>,
    logs: PathBuf,
    downloads: PathBuf,
    settings: Vec<PathBuf>,
}

impl Dirs {
    pub(crate) fn of(paths: &AppPaths) -> Self {
        Self {
            pictures: vec![
                paths.cache_dir.join("splash-posters"),
                paths.shared_cache_dir.join("splash-avatar"),
                // The art kept between runs (`images::disk`).
                paths.shared_cache_dir.join("images"),
            ],
            logs: paths.log_dir.clone(),
            downloads: paths.cache_dir.join("downloads"),
            settings: vec![paths.config_file.clone(), paths.accounts_file.clone()],
        }
    }

    /// The folder to show for `kind`: where most of it is.
    pub(crate) fn folder(&self, kind: Kind) -> Option<PathBuf> {
        match kind {
            // The art kept between runs, not the splash's few.
            Kind::Pictures => self.pictures.last().cloned(),
            Kind::Logs => Some(self.logs.clone()),
            Kind::Downloads => Some(self.downloads.clone()),
            Kind::Settings => self
                .settings
                .first()
                .and_then(|file| file.parent())
                .map(Path::to_path_buf),
        }
    }

    fn places(&self, kind: Kind) -> Vec<&Path> {
        match kind {
            Kind::Pictures => self.pictures.iter().map(PathBuf::as_path).collect(),
            Kind::Logs => vec![self.logs.as_path()],
            Kind::Downloads => vec![self.downloads.as_path()],
            Kind::Settings => self.settings.iter().map(PathBuf::as_path).collect(),
        }
    }

    /// Measures everything. Blocks: the blocking pool only.
    pub(crate) fn measure(&self) -> Usage {
        crate::ui_thread::must_not_block("measuring the disk use");
        Usage::Known(
            Kind::ALL
                .iter()
                .map(|kind| {
                    let bytes = self.places(*kind).into_iter().map(size_of).sum();
                    (*kind, bytes)
                })
                .collect(),
        )
    }

    /// Deletes what `kind` holds. Blocks: the blocking pool only.
    pub(crate) fn clear(&self, kind: Kind) {
        crate::ui_thread::must_not_block("clearing stored files");
        if !kind.clearable() {
            return;
        }
        for place in self.places(kind) {
            if kind == Kind::Logs {
                // The log in use can't go: whatever can, does.
                remove_files_in(place);
            } else if place.is_dir()
                && let Err(error) = std::fs::remove_dir_all(place)
            {
                tracing::warn!(%error, ?place, "couldn't clear stored files");
            }
        }
    }
}

/// The size of a file, or of everything under a folder.
fn size_of(place: &Path) -> u64 {
    let Ok(meta) = std::fs::metadata(place) else {
        return 0;
    };
    if meta.is_file() {
        return meta.len();
    }
    let Ok(entries) = std::fs::read_dir(place) else {
        return 0;
    };
    entries
        .filter_map(Result::ok)
        .map(|entry| size_of(&entry.path()))
        .sum()
}

fn remove_files_in(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        // In use, or not ours to remove: left.
        let _ = std::fs::remove_file(entry.path());
    }
}

/// "1.2 GB", "340 KB", "0 B".
pub(crate) fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    #[allow(clippy::cast_precision_loss, reason = "a size for people to read")]
    let mut value = bytes as f64 / 1024.0;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if value >= 100.0 {
        format!("{value:.0} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_like_a_file_manager() {
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(900), "900 B");
        assert_eq!(format_size(1536), "1.5 KB");
        assert_eq!(format_size(340 * 1024), "340 KB");
        assert_eq!(format_size(5 * 1024 * 1024 * 1024), "5.0 GB");
    }
}
