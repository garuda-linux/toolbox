//! Where the app keeps its files, after the XDG base directory spec.

#[cfg(test)]
mod tests;

use std::ffi::OsString;
use std::path::{Path, PathBuf};

const APP_DIR: &str = "garuda-toolbox";

/// The name of [`Paths::run_lock_file`], beside the queue's file.
pub const RUN_LOCK: &str = "run.lock";

const CONFIG_DIRS: [&str; 1] = ["/etc/xdg"];
const DATA_DIRS: [&str; 2] = ["/usr/local/share", "/usr/share"];

/// The app's folders. Built from an environment lookup, so tests never
/// depend on the real one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paths {
    home: Place,
    config: PathBuf,
    data: PathBuf,
    /// The most important first.
    config_dirs: Vec<PathBuf>,
    /// The most important first.
    data_dirs: Vec<PathBuf>,
    state: Place,
    cache: Place,
}

/// A folder the environment named, or one below the `/root` fallback,
/// which is no place for a user's files.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Place {
    Named(PathBuf),
    Fallback(PathBuf),
}

impl Place {
    fn path(&self) -> &Path {
        match self {
            Self::Named(path) | Self::Fallback(path) => path,
        }
    }

    fn named(&self) -> Option<&Path> {
        match self {
            Self::Named(path) => Some(path),
            Self::Fallback(_) => None,
        }
    }

    fn join(&self, below: &str) -> Self {
        match self {
            Self::Named(path) => Self::Named(path.join(below)),
            Self::Fallback(path) => Self::Fallback(path.join(below)),
        }
    }
}

impl Paths {
    #[must_use = "the paths are only computed, nothing is created"]
    pub fn from_process() -> Self {
        Self::from_env(|key| std::env::var_os(key))
    }

    /// `lookup` answers environment variables. Without an absolute `HOME`
    /// the folders fall back to `/root`. Relative entries are ignored, as
    /// the spec says.
    #[must_use = "the paths are only computed, nothing is created"]
    pub fn from_env<F>(lookup: F) -> Self
    where
        F: Fn(&str) -> Option<OsString>,
    {
        let named = |variable: &str| {
            lookup(variable)
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
        };

        let dirs = |variable: &str, defaults: &[&str]| -> Vec<PathBuf> {
            lookup(variable)
                .map(|dirs| {
                    std::env::split_paths(&dirs)
                        .filter(|dir| dir.is_absolute())
                        .collect::<Vec<_>>()
                })
                .filter(|dirs| !dirs.is_empty())
                .unwrap_or_else(|| defaults.iter().map(PathBuf::from).collect())
        };

        let home =
            named("HOME").map_or_else(|| Place::Fallback(PathBuf::from("/root")), Place::Named);

        let base = |variable: &str, fallback: &str| {
            named(variable).unwrap_or_else(|| home.path().join(fallback))
        };

        let own = |variable: &str, fallback: &str| {
            named(variable).map_or_else(|| home.join(fallback), Place::Named)
        };

        Self {
            config: base("XDG_CONFIG_HOME", ".config"),
            data: base("XDG_DATA_HOME", ".local/share"),
            config_dirs: dirs("XDG_CONFIG_DIRS", &CONFIG_DIRS),
            data_dirs: dirs("XDG_DATA_DIRS", &DATA_DIRS),
            state: own("XDG_STATE_HOME", ".local/state"),
            cache: own("XDG_CACHE_HOME", ".cache"),
            home,
        }
    }

    #[must_use = "the path is only computed, nothing is read"]
    pub fn home(&self) -> &Path {
        self.home.path()
    }

    /// The home when the environment names an absolute one. `None` where
    /// [`Self::home`] would only be the `/root` fallback.
    #[must_use = "the path is only computed, nothing is read"]
    pub fn own_home(&self) -> Option<&Path> {
        self.home.named()
    }

    /// `XDG_CONFIG_HOME`, `~/.config` without it.
    #[must_use = "the path is only computed, nothing is read"]
    pub fn config_home(&self) -> &Path {
        &self.config
    }

    /// `XDG_DATA_HOME`, `~/.local/share` without it.
    #[must_use = "the path is only computed, nothing is read"]
    pub fn data_home(&self) -> &Path {
        &self.data
    }

    /// `XDG_CONFIG_DIRS`, the most important first.
    #[must_use = "the paths are only computed, nothing is read"]
    pub fn config_dirs(&self) -> &[PathBuf] {
        &self.config_dirs
    }

    /// `XDG_DATA_DIRS`, the most important first.
    #[must_use = "the paths are only computed, nothing is read"]
    pub fn data_dirs(&self) -> &[PathBuf] {
        &self.data_dirs
    }

    /// The app's state folder when the environment names a home or a state
    /// folder. `None` when it would only be the `/root` fallback, which is
    /// no place for a user's files.
    #[must_use = "the path is only computed, nothing is created"]
    pub fn own_state_dir(&self) -> Option<PathBuf> {
        self.state.named().map(|state| state.join(APP_DIR))
    }

    #[must_use = "the path is only computed, nothing is created"]
    pub fn settings_file(&self) -> PathBuf {
        self.config.join(APP_DIR).join("settings.toml")
    }

    fn state_dir(&self) -> PathBuf {
        self.state.path().join(APP_DIR)
    }

    /// In [`Self::own_state_dir`], `None` without it.
    #[must_use = "the path is only computed, nothing is created"]
    pub fn staged_changes_file(&self) -> Option<PathBuf> {
        self.own_state_dir().map(|dir| dir.join("changes.json"))
    }

    /// The lock of the one run that changes the system now. In
    /// [`Self::own_state_dir`], `None` without it.
    #[must_use = "the path is only computed, nothing is created"]
    pub fn run_lock_file(&self) -> Option<PathBuf> {
        self.own_state_dir().map(|dir| dir.join(RUN_LOCK))
    }

    /// The window's own state: page, sidebar, Console, theme, motion and
    /// zoom. In [`Self::own_state_dir`], `None` without it.
    #[must_use = "the path is only computed, nothing is created"]
    pub fn window_state_file(&self) -> Option<PathBuf> {
        self.own_state_dir().map(|dir| dir.join("state.json"))
    }

    #[must_use = "the path is only computed, nothing is created"]
    pub fn crash_file(&self) -> PathBuf {
        self.state_dir().join("crash.log")
    }

    fn cache_folder(&self) -> PathBuf {
        self.cache.path().join(APP_DIR)
    }

    /// The app's cache folder when the environment names a home or a cache
    /// folder. `None` when it would only be the `/root` fallback.
    #[must_use = "the path is only computed, nothing is created"]
    pub fn cache_dir(&self) -> Option<PathBuf> {
        self.cache.named().map(|cache| cache.join(APP_DIR))
    }

    #[must_use = "the path is only computed, nothing is created"]
    pub fn aur_dir(&self) -> PathBuf {
        self.cache_folder().join("aur")
    }

    #[must_use = "the path is only computed, nothing is created"]
    pub fn news_dir(&self) -> PathBuf {
        self.cache_folder().join("news")
    }

    #[must_use = "the path is only computed, nothing is created"]
    pub fn autostart_dir(&self) -> PathBuf {
        self.config.join("autostart")
    }
}
