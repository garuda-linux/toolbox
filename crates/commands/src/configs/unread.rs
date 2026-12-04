//! Why a file was not read, with the program's own words apart.

use toolbox_system::ConfigReadError;

use crate::out::{self, Out};

/// A file that was not read. `detail` holds the program's own words for
/// `--verbose`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unread {
    pub what: String,
    pub detail: Option<String>,
}

impl Unread {
    pub fn new(what: impl Into<String>, detail: Option<String>) -> Self {
        Self {
            what: what.into(),
            detail,
        }
    }

    pub fn say(&self, out: &mut Out<'_>) {
        out::failure(out, &self.what, self.detail.as_deref().unwrap_or_default());
    }
}

/// Why a root-owned file was not read, in the page's codes.
pub fn read_problem(problem: &ConfigReadError) -> Unread {
    let code = match problem {
        ConfigReadError::Refused(reason) => reason.into_str(),
        ConfigReadError::NotRun(refusal) => refusal.code(),
        ConfigReadError::Cancelled => "cancelled",
        ConfigReadError::Failed(error) => {
            return Unread::new("the file was not read", Some(error.to_string()));
        }
        ConfigReadError::Unreadable(error) => {
            return Unread::new("the file was not read", Some(error.to_string()));
        }
    };

    Unread::new(format!("the file was not read ({code})"), None)
}
