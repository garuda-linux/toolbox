//! What names a row of the Config Files page: a catalog entry, or a file
//! in the folder of one.

#[cfg(test)]
mod tests;

use core::str::FromStr;
use std::fmt;

use toolbox_plan::{ConfigFileName, EntryId, InvalidConfigFileNameError, InvalidEntryIdError};

/// Between an entry's id and the file name in the key's text. Neither
/// holds one.
const SEPARATOR: char = '/';

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ConfigKeyError {
    #[error("the config file key has no usable id")]
    Entry(#[from] InvalidEntryIdError),
    #[error("the config file key has no usable file name")]
    File(#[from] InvalidConfigFileNameError),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ConfigKey {
    pub entry: EntryId,
    /// A file of the entry's folder. `None` for the entry itself.
    pub file: Option<ConfigFileName>,
}

impl ConfigKey {
    pub const fn entry(entry: EntryId) -> Self {
        Self { entry, file: None }
    }

    pub const fn file(entry: EntryId, file: ConfigFileName) -> Self {
        Self {
            entry,
            file: Some(file),
        }
    }
}

/// The text the command line takes and `configs list` prints.
impl fmt::Display for ConfigKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.file {
            Some(file) => write!(f, "{}{SEPARATOR}{file}", self.entry),
            None => write!(f, "{}", self.entry),
        }
    }
}

impl FromStr for ConfigKey {
    type Err = ConfigKeyError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text.split_once(SEPARATOR) {
            Some((entry, file)) => Ok(Self::file(EntryId::new(entry)?, ConfigFileName::new(file)?)),
            None => Ok(Self::entry(EntryId::new(text)?)),
        }
    }
}
