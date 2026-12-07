//! Where Koi keeps its files: the system's folders for an installed Koi,
//! the `data` folder beside a portable one, and a folder of
//! its own for each extra window, and a dev build's copy of
//! the installed Koi's settings (`live_copy.rs`) and log of its own.

mod live_copy;

use std::path::PathBuf;

use directories::ProjectDirs;

use crate::{Error, Result};

/// A window's settings file.
const CONFIG_FILE: &str = "config.toml";

/// Whether this is a build CI made for a release or a beta: `KOI_OFFICIAL`
/// is set when it is compiled (`.github/workflows/build-windows.yml`). Any
/// other build — `cargo run`, a local `--release` — is a dev build.
pub const OFFICIAL: bool = option_env!("KOI_OFFICIAL").is_some();

/// The name Koi keeps its things under: its folders and its saved sign-ins.
/// A dev build uses its own, so trying something out never touches the
/// settings, accounts or sign-ins of the Koi that is installed.
pub const APP_NAME: &str = if OFFICIAL { "Koi" } else { "Koi Dev" };

/// The file beside the program that makes it a portable build: everything
/// it keeps goes in a `data` folder beside it.
pub const PORTABLE_MARKER: &str = "portable";

/// The name the credential store keeps this build's sign-ins under: "Koi"
/// for an official build, and for a dev build "Koi Dev" and its build name
/// (`Koi Dev/glass hold`). Builds of different checkouts each keep their
/// own, so signing in, signing out or resetting one never touches another's.
#[must_use]
pub fn credential_service(build_name: &str) -> String {
    if OFFICIAL {
        APP_NAME.to_owned()
    } else {
        format!("{APP_NAME}/{}", live_copy::folder(build_name))
    }
}

/// Set by Koi on a window it opens: which window it is.
pub const WINDOW_VAR: &str = "KOI_WINDOW";
/// Set by Koi on a window it opens: the saved account it signs in as.
pub const ACCOUNT_VAR: &str = "KOI_ACCOUNT";

/// The number of the window to open from window `this` (`None`: the main
/// one, number 1).
pub fn next_window(this: Option<u32>) -> u32 {
    this.unwrap_or(1) + 1
}

/// Resolved per-OS file locations.
#[derive(Debug, Clone)]
pub struct AppPaths {
    /// Which Koi window this is, if not the main one: 2, 3, … Each has its
    /// own folder.
    pub window: Option<u32>,
    /// The saved accounts, shared by every window (`accounts.rs`).
    pub accounts_file: PathBuf,
    /// The main window's cache: what all windows share (the avatars).
    pub shared_cache_dir: PathBuf,
    pub config_file: PathBuf,
    pub log_dir: PathBuf,
    /// The cache dir itself (not a subfolder): where the splash keeps a few
    /// of the library's posters, and where the dev gallery looks for
    /// candidate fonts.
    pub cache_dir: PathBuf,
    /// The device id to sign in with in place of the config's: a dev build
    /// on a copy of the installed Koi's settings has its own
    /// ([`Self::discover_live_copy`]).
    pub device_id: Option<String>,
    /// Every folder this Koi keeps things in, every window's included: what
    /// Reset Koi erases.
    pub roots: Vec<PathBuf>,
}

impl AppPaths {
    /// Where Koi keeps its settings and cache: in `portable` (a portable
    /// build's `data` folder) if there is one, else the system's folders
    /// (`%APPDATA%`/`%LOCALAPPDATA%`, `~/Library/…`, `~/.config` and
    /// `~/.cache`). Sign-in tokens are in the system's credential store
    /// either way.
    ///
    /// # Errors
    /// If there is no portable folder and no home folder either.
    pub fn discover(portable: Option<PathBuf>) -> Result<Self> {
        let (config_root, cache_root) = if let Some(data) = portable {
            (data.join("config"), data.join("cache"))
        } else {
            let dirs = ProjectDirs::from("", "", APP_NAME).ok_or(Error::NoHome)?;
            (
                dirs.config_dir().to_path_buf(),
                dirs.cache_dir().to_path_buf(),
            )
        };
        Ok(Self::at(config_root, cache_root))
    }

    /// A dev build's paths on a copy of the installed Koi's settings
    /// (`live_copy.rs`): `Koi Dev\<name>\`, beside its own `config` folder,
    /// with its own device id and the shared cache. The copy is made at the first start
    /// of this build name and kept after that. `None` in an official build,
    /// or with no copy and no installed Koi's settings to make one from.
    ///
    /// # Errors
    /// If there is no home folder, or the copy can't be made.
    pub fn discover_live_copy(name: &str) -> Result<Option<Self>> {
        if OFFICIAL {
            return Ok(None);
        }
        let (Some(live), Some(dev)) = (
            ProjectDirs::from("", "", "Koi"),
            ProjectDirs::from("", "", APP_NAME),
        ) else {
            return Err(Error::NoHome);
        };
        let root = live_copy::home(dev.config_dir()).join(live_copy::folder(name));
        if !live_copy::seed(live.config_dir(), &root)? {
            return Ok(None);
        }
        let mut paths = Self::at(root.clone(), dev.cache_dir().to_path_buf());
        paths.device_id = Some(live_copy::device_id(&root)?);
        // Koi Dev's own settings too, which a reset build runs on (`main.rs`).
        paths.roots.push(dev.config_dir().to_path_buf());
        Ok(Some(paths))
    }

    /// These paths with the log in a folder of the dev build named `name`:
    /// `<cache>\builds\<name>\logs`, a window's under `windows\N\`. Builds
    /// of different checkouts share the cache, and each starts by setting
    /// the last run's log aside, so in one folder they buried each other's.
    /// An official build's paths are kept as they are.
    #[must_use]
    pub fn with_build_logs(mut self, name: &str) -> Self {
        if OFFICIAL {
            return self;
        }
        let mut dir = self
            .shared_cache_dir
            .join("builds")
            .join(live_copy::folder(name));
        if let Some(n) = self.window {
            dir = dir.join("windows").join(n.to_string());
        }
        self.log_dir = dir.join("logs");
        self
    }

    /// The paths for this window with its settings in `config_root` and its
    /// cache in `cache_root`.
    fn at(config_root: PathBuf, cache_root: PathBuf) -> Self {
        let window = window();
        let roots = vec![config_root.clone(), cache_root.clone()];
        let accounts_file = config_root.join(crate::accounts::FILE);
        let shared_cache_dir = cache_root.clone();
        let (config_dir, cache_dir) = match window {
            Some(n) => (
                config_root.join("windows").join(n.to_string()),
                cache_root.join("windows").join(n.to_string()),
            ),
            None => (config_root, cache_root),
        };
        Self {
            window,
            accounts_file,
            shared_cache_dir,
            config_file: config_dir.join(CONFIG_FILE),
            log_dir: cache_dir.join("logs"),
            cache_dir,
            device_id: None,
            roots,
        }
    }
}

/// Which window this is (`KOI_WINDOW`), if not the main one.
fn window() -> Option<u32> {
    std::env::var(WINDOW_VAR)
        .ok()
        .and_then(|n| n.trim().parse::<u32>().ok())
        .filter(|n| *n >= 2)
}
