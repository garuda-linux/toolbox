use crate::{ConfigFilePath, HomePath};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfigEntryLocation {
    /// Below the user's home: edited as a copy and written back as the user.
    Home(HomePath),
    /// Root-owned: edited as a copy and written back by the helper.
    Root(ConfigFilePath),
}

impl ConfigEntryLocation {
    /// The path as the user knows it: `~/.bashrc` or `/etc/fstab`.
    pub fn shown(&self) -> String {
        match self {
            Self::Home(path) => path.to_string(),
            Self::Root(path) => path.to_string(),
        }
    }
}
