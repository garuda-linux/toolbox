//! Whether the user config edits of the catalogs are on, read from the
//! files in the user's home. Only the files the catalogs name are read, so
//! the probe stays as cheap as a few small reads.

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

use toolbox_config::Paths;
use toolbox_plan::{MAX_CONFIG_BYTES, Toggle, UserConfigEdit};
use toolbox_state::parts::UserConfigStates;

use crate::error::ProbeError;

/// Answers which config edits are on.
pub trait UserConfigSource: Send + Sync {
    /// The state of each edit in `edits`. An edit whose file cannot be read
    /// is left out, so its entry shows as not known.
    ///
    /// # Errors
    ///
    /// [`ProbeError::Unavailable`] without a home, when there are edits to
    /// read.
    fn states(&self, edits: &[UserConfigEdit]) -> Result<UserConfigStates, ProbeError>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HomeConfigs {
    home: Option<PathBuf>,
}

impl HomeConfigs {
    /// The home of the user running the app, from `HOME`.
    #[must_use = "the adapter does nothing until asked"]
    pub fn from_env() -> Self {
        Self { home: env_home() }
    }

    #[must_use = "the adapter does nothing until asked"]
    #[cfg(test)]
    pub(crate) fn new(home: impl Into<PathBuf>) -> Self {
        Self {
            home: Some(home.into()),
        }
    }
}

impl UserConfigSource for HomeConfigs {
    fn states(&self, edits: &[UserConfigEdit]) -> Result<UserConfigStates, ProbeError> {
        if edits.is_empty() {
            return Ok(UserConfigStates::default());
        }

        let home = self.home.as_ref().ok_or(ProbeError::Unavailable)?;
        let mut states = BTreeMap::new();

        for edit in edits {
            let path = home.join(edit.path().as_str());

            match File::open(&path)
                .and_then(|file| toolbox_fs::read_capped::<Vec<u8>>(file, MAX_CONFIG_BYTES))
            {
                Ok(Some(bytes)) => {
                    states.insert(edit.clone(), Toggle::from_on(edit.is_on(Some(&bytes))));
                }
                Ok(None) => {
                    tracing::debug!("{} is larger than {MAX_CONFIG_BYTES} bytes", path.display());
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    states.insert(edit.clone(), Toggle::from_on(edit.is_on(None)));
                }
                Err(error) => tracing::debug!("{} is not readable: {error}", path.display()),
            }
        }

        Ok(UserConfigStates(states))
    }
}

/// The home `HOME` names, `None` without an absolute one.
pub fn env_home() -> Option<PathBuf> {
    Paths::from_process().own_home().map(Path::to_path_buf)
}
