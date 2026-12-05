//! Why a file was not read, with the program's own words apart.

use toolbox_plan::FetchRefusal;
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

/// Why a root-owned file was not read.
pub fn read_problem(problem: &ConfigReadError) -> Unread {
    let why = match problem {
        ConfigReadError::Refused(reason) => refused(*reason).to_owned(),
        ConfigReadError::NotRun(refusal) => refusal.to_string(),
        ConfigReadError::Cancelled => "the read was cancelled".to_owned(),
        ConfigReadError::Failed(error) => {
            return Unread::new("the file was not read", Some(error.to_string()));
        }
        ConfigReadError::Unreadable(error) => {
            return Unread::new("the file was not read", Some(error.to_string()));
        }
    };

    Unread::new(format!("the file was not read: {why}"), None)
}

const fn refused(reason: FetchRefusal) -> &'static str {
    match reason {
        FetchRefusal::Missing => "it does not exist",
        FetchRefusal::Link => "a link took its place while it was read",
        FetchRefusal::Dangling => "it is a link that leads to no file",
        FetchRefusal::Outside => "it is a link to a file the toolbox does not edit",
        FetchRefusal::NotRegular => "it is no regular file",
        FetchRefusal::TooLarge => "it is too large",
        FetchRefusal::NotText => "it is no text",
    }
}
