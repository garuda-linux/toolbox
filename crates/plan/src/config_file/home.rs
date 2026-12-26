//! A write of a config file in the user's home. It runs as the user in
//! the app, never through the helper, which has no home.

#[cfg(test)]
mod tests;

use std::fmt;

use serde::{Deserialize, Serialize};

use super::{ConfigText, Fingerprint, UNCHANGED_WHY};
use crate::HomePath;
use crate::procedure::{Invocation, UserBuiltin};

/// One replacement of a file in the home: which, the new text, and the
/// mark of the version the user started from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HomeWrite {
    pub path: HomePath,
    pub content: ConfigText,
    pub original: Fingerprint,
}

impl HomeWrite {
    pub fn invocation(&self) -> Invocation<UserBuiltin> {
        Invocation::Builtin(UserBuiltin::WriteHomeFile(self.clone()))
    }

    /// Where the previous version goes, below the home.
    pub fn backup(&self) -> String {
        home_backup(&self.path)
    }

    /// The write as the Console shows it, without its note.
    pub fn command(&self) -> String {
        format!(
            "write ~/{} ({} bytes), the old one kept as ~/{}",
            self.path.as_str(),
            self.content.as_str().len(),
            self.backup()
        )
    }
}

/// What `queue show` prints for the write.
impl fmt::Display for HomeWrite {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}  # {UNCHANGED_WHY}", self.command())
    }
}

/// Where a home write keeps the previous version of `path`, below the
/// home, in `$XDG_STATE_HOME` where it has its default place.
pub fn home_backup(path: &HomePath) -> String {
    format!(".local/state/garuda-toolbox/backups/{}", path.as_str())
}
