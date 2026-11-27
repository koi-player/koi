//! Saving things — the config file, tokens in the OS credential store —
//! without making the UI wait for the disk or the OS (ADR-0006).
//!
//! One thread does all of it, in the order asked. That order matters (log
//! out, then log in again: the second save must land last), which is why
//! this is a queue with a single worker rather than a blocking task per
//! save. Dropping the [`Persist`] waits for the queue to empty, so nothing
//! asked for before the app closes is lost.
//!
//! Failures are logged, as they were when these calls were made inline: a
//! save that fails must not take the session down with it.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread::JoinHandle;

use api::AccessToken;

use crate::config::Config;
use crate::secrets;

enum Job {
    SaveConfig {
        config: Box<Config>,
        path: PathBuf,
    },
    StoreToken {
        account_id: String,
        token: AccessToken,
    },
    DeleteToken {
        account_id: String,
    },
    /// A change to the accounts all windows share (features/0021).
    Account {
        path: PathBuf,
        change: crate::accounts::Change,
    },
    /// Any small file, written whole (the dev tools' settings).
    #[cfg_attr(not(debug_assertions), allow(dead_code, reason = "dev tools only"))]
    WriteFile {
        path: PathBuf,
        contents: String,
    },
}

impl Job {
    fn run(self) {
        match self {
            Self::SaveConfig { config, path } => {
                if let Err(error) = config.save(&path) {
                    tracing::error!(%error, "failed to save config");
                }
            }
            Self::StoreToken { account_id, token } => {
                if let Err(error) = secrets::store_token(&account_id, &token) {
                    tracing::error!(%error, "failed to store the access token");
                }
            }
            Self::DeleteToken { account_id } => {
                if let Err(error) = secrets::delete_token(&account_id) {
                    tracing::warn!(%error, "couldn't clear the stored token");
                }
            }
            Self::WriteFile { path, contents } => write_file(&path, &contents),
            Self::Account { path, change } => {
                if let Err(error) = crate::accounts::apply(&path, &change) {
                    tracing::error!(%error, "failed to save the accounts");
                }
            }
        }
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "runs on the persist thread, whose whole job is to wait on the disk"
)]
fn write_file(path: &Path, contents: &str) {
    if let Some(dir) = path.parent()
        && let Err(error) = std::fs::create_dir_all(dir)
    {
        tracing::warn!(%error, path = %path.display(), "couldn't make the folder for a file");
        return;
    }
    if let Err(error) = std::fs::write(path, contents) {
        tracing::warn!(%error, path = %path.display(), "couldn't write a file");
    }
}

/// The UI's handle on the saving thread.
pub(crate) struct Persist {
    /// `None` only if the thread could not be started, in which case jobs
    /// run where they are submitted — late is better than lost.
    tx: Option<mpsc::Sender<Job>>,
    worker: Option<JoinHandle<()>>,
}

impl Persist {
    pub(crate) fn start() -> Self {
        let (tx, rx) = mpsc::channel::<Job>();
        let spawned = std::thread::Builder::new()
            .name("persist".to_owned())
            .spawn(move || {
                for job in rx {
                    job.run();
                }
            });
        match spawned {
            Ok(worker) => Self {
                tx: Some(tx),
                worker: Some(worker),
            },
            Err(error) => {
                tracing::error!(%error, "couldn't start the persist thread; saving inline");
                Self {
                    tx: None,
                    worker: None,
                }
            }
        }
    }

    fn submit(&self, job: Job) {
        match &self.tx {
            Some(tx) => {
                if let Err(mpsc::SendError(job)) = tx.send(job) {
                    job.run();
                }
            }
            None => job.run(),
        }
    }

    /// Write `config` (as it is right now) to `path`.
    pub(crate) fn save_config(&self, config: &Config, path: &Path) {
        self.submit(Job::SaveConfig {
            config: Box::new(config.clone()),
            path: path.to_owned(),
        });
    }

    pub(crate) fn store_token(&self, account_id: &str, token: &AccessToken) {
        self.submit(Job::StoreToken {
            account_id: account_id.to_owned(),
            token: token.clone(),
        });
    }

    /// Write `contents` to `path`, whole.
    #[cfg(debug_assertions)]
    pub(crate) fn write_file(&self, path: &Path, contents: String) {
        self.submit(Job::WriteFile {
            path: path.to_owned(),
            contents,
        });
    }

    /// Changes the accounts every window shares, as they are on disk.
    pub(crate) fn account(&self, path: &Path, change: crate::accounts::Change) {
        self.submit(Job::Account {
            path: path.to_path_buf(),
            change,
        });
    }

    pub(crate) fn delete_token(&self, account_id: &str) {
        self.submit(Job::DeleteToken {
            account_id: account_id.to_owned(),
        });
    }
}

impl Drop for Persist {
    fn drop(&mut self) {
        // Closing the channel lets the worker finish what is queued and stop.
        drop(self.tx.take());
        if let Some(worker) = self.worker.take() {
            #[expect(
                clippy::disallowed_methods,
                reason = "deliberate: the app is closing, and waiting here is what keeps queued saves from being lost"
            )]
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_land_in_the_order_asked_and_none_are_lost_on_drop() {
        let dir = std::env::temp_dir().join(format!("koi-persist-{}", uuid::Uuid::new_v4()));
        let path = dir.join("config.toml");
        let mut config = Config::default();

        let persist = Persist::start();
        for device_id in ["first", "second", "last"] {
            config.device_id = device_id.to_owned();
            persist.save_config(&config, &path);
        }
        drop(persist);

        let saved = std::fs::read_to_string(&path).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(saved.contains("\"last\""), "{saved}");
    }
}
