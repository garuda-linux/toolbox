//! Why a file was not read, with the program's own words apart.

use core::fmt::Display;
use std::fs::File;
use std::io::Read as _;
use std::path::Path;

use rustix::fs::{Access, AtFlags, CWD, accessat};
use toolbox_cli::Exit;
use toolbox_plan::{ConfigFilePath, FetchRefusal, MAX_CONFIG_BYTES};
use toolbox_system::ConfigReadError;

use crate::out::{self, Out};

/// A file that was not read. `detail` holds the program's own words for
/// `--verbose`. `show` and `edit` both end with `exit`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unread {
    pub what: String,
    pub detail: Option<String>,
    pub exit: Exit,
}

impl Unread {
    pub fn new(what: impl Into<String>, detail: Option<String>) -> Self {
        Self {
            what: what.into(),
            detail,
            exit: Exit::Failure,
        }
    }

    #[must_use = "the exit is part of the answer"]
    pub const fn exit(mut self, exit: Exit) -> Self {
        self.exit = exit;
        self
    }

    pub fn say(&self, out: &mut Out<'_>) {
        out::failure(out, &self.what, self.detail.as_deref());
    }
}

/// Why the root-owned file at `path` was not read. A file over the limit
/// is measured here, as the helper only says that it is.
pub fn root_problem(problem: &ConfigReadError, path: &ConfigFilePath) -> Unread {
    if matches!(problem, ConfigReadError::Refused(FetchRefusal::TooLarge)) {
        let size = std::fs::metadata(path.as_str()).ok().map(|meta| meta.len());
        return too_large(Path::new(path.as_str()), size);
    }

    read_problem(problem)
}

/// Why a root-owned file was not read.
pub fn read_problem(problem: &ConfigReadError) -> Unread {
    let (why, exit) = match problem {
        ConfigReadError::Refused(reason) => (refused(*reason).to_owned(), refusal_exit(*reason)),
        ConfigReadError::NotRun(refusal) => (refusal.to_string(), Exit::Refused),
        ConfigReadError::Cancelled => ("the read was cancelled".to_owned(), Exit::Failure),
        ConfigReadError::Failed(error) => return not_read(error),
        ConfigReadError::Unreadable(error) => return not_read(error),
    };

    Unread::new(format!("the file was not read: {why}"), None).exit(exit)
}

fn not_read(error: &dyn Display) -> Unread {
    Unread::new("the file was not read", Some(error.to_string()))
}

/// The save writes where the file's links lead, through a new file beside
/// it, as the user. A folder the user cannot write is refused before the
/// editor opens, as a root-owned file the helper never writes is.
pub fn writable_home(file: &Path) -> Result<(), Unread> {
    let target = std::fs::canonicalize(file).map_err(|error| not_read(&error))?;
    let folder = target.parent().unwrap_or(&target);

    if accessat(CWD, folder, Access::WRITE_OK, AtFlags::EACCESS).is_ok() {
        return Ok(());
    }

    let what = format!(
        "you cannot write {}, where {} lies, so an edit could not be saved",
        folder.display(),
        target.display()
    );

    Err(Unread::new(what, None).exit(Exit::PageRule))
}

/// The text of a file in the home folder, refused over the limit as a
/// root-owned file is.
pub fn read_home(file: &Path) -> Result<String, Unread> {
    let mut opened = File::open(file).map_err(|error| not_read(&error))?;
    let size = opened.metadata().map_err(|error| not_read(&error))?.len();
    let limit = u64::try_from(MAX_CONFIG_BYTES).unwrap_or(u64::MAX);

    if size > limit {
        return Err(too_large(file, Some(size)));
    }

    let mut text = String::new();
    opened
        .by_ref()
        .take(limit.saturating_add(1))
        .read_to_string(&mut text)
        .map_err(|error| not_read(&error))?;

    if text.len() > MAX_CONFIG_BYTES {
        return Err(too_large(file, None));
    }

    Ok(text)
}

/// `size` in bytes where the user may look it up.
pub fn too_large(path: &Path, size: Option<u64>) -> Unread {
    let limit = toolbox_text::size(u64::try_from(MAX_CONFIG_BYTES).unwrap_or(u64::MAX));
    let what = size.map_or_else(
        || format!("it is larger than the limit of {limit}"),
        |size| {
            format!(
                "it is {}, larger than the limit of {limit}",
                toolbox_text::size(size)
            )
        },
    );

    Unread::new(
        format!(
            "the file was not read: {what}\nview it with a pager, such as `less {}`",
            path.display()
        ),
        None,
    )
    .exit(Exit::PageRule)
}

/// A missing file is not on this system, and a link that took the file's
/// place while it was read is a failure. The other refusals are the
/// page's rules, which refuse the same file in the window.
const fn refusal_exit(reason: FetchRefusal) -> Exit {
    match reason {
        FetchRefusal::Missing => Exit::Unavailable,
        FetchRefusal::Link => Exit::Failure,
        FetchRefusal::Dangling
        | FetchRefusal::Outside
        | FetchRefusal::NotRegular
        | FetchRefusal::TooLarge
        | FetchRefusal::NotText => Exit::PageRule,
    }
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
