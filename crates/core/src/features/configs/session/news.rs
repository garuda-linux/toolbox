//! What goes into an edit and comes out of it: the work a step asks
//! for and the results the worker threads bring back.

use core::error::Error;
use std::borrow::Cow;
use std::sync::Arc;

use toolbox_plan::{ConfigText, EditCopy, Editor, FetchRefusal};
use toolbox_text::OutsideText;

use super::super::diff::{Diff, Row};
use super::file::{EditWrite, EditedFile};

/// What a step needs done outside the state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Work {
    /// Read the file, pick the editor and write the private copy.
    Fetch(EditedFile),
    RunEditor(Editor, EditCopy),
    /// Read the copy back and compare it with the original.
    Compare(EditCopy, ConfigText),
    Write(EditWrite),
    /// Read the file again and compare the edited text with it.
    Reread(EditedFile, ConfigText),
    RemoveCopy(EditCopy),
    /// Stop the running editor.
    Cancel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fetched {
    pub editor: Editor,
    pub copy: EditCopy,
    pub original: ConfigText,
    /// The file the write goes to: for a root-owned file the real path
    /// a link leads to, which the helper checks again. A file of the user
    /// keeps its path, and the write follows the link itself.
    pub target: EditedFile,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Compared {
    Unchanged,
    Changed(Changes),
}

impl Compared {
    pub fn between(original: ConfigText, edited: ConfigText) -> Self {
        if original == edited {
            return Self::Unchanged;
        }

        let diff = Diff::new(original.as_str(), edited.as_str());
        Self::Changed(Changes {
            rows: diff.rows(),
            added: diff.added(),
            removed: diff.removed(),
            original,
            edited,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Changes {
    /// The file as it is now, which the write must still find.
    pub original: ConfigText,
    pub edited: ConfigText,
    /// The lines of the diff, `+` and `-` in front, as `diff -u` prints them.
    pub rows: Vec<Row>,
    pub added: usize,
    pub removed: usize,
}

/// Why a step failed: a code the pages have words for, and the system's own
/// words or the error behind it when it has some.
#[derive(Clone, Debug)]
pub struct Problem {
    pub code: ProblemCode,
    /// What a program printed, such as the helper.
    pub words: OutsideText,
    pub source: Option<Arc<dyn Error + Send + Sync>>,
}

/// An error has no equality of its own, so the text it shows stands in.
impl PartialEq for Problem {
    fn eq(&self, other: &Self) -> bool {
        self.code == other.code && self.detail() == other.detail()
    }
}

impl Eq for Problem {}

/// The password dialog's answers mirror `pkexec::Refusal` and the helper's
/// refusals mirror [`FetchRefusal`], since each has a sentence of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::IntoStaticStr, strum::EnumIter)]
#[strum(serialize_all = "kebab-case")]
pub enum ProblemCode {
    Dismissed,
    Denied,
    NoAgent,
    HelperMissing,
    /// pkexec cannot work on this system.
    Broken,
    Missing,
    Link,
    Dangling,
    Outside,
    NotRegular,
    TooLarge,
    NotText,
    /// The file the links lead to is never written, so the helper would
    /// refuse the edit.
    NotWritable,
    NoEditor,
    /// Another task holds the Console.
    Busy,
    EditorFailed,
    WriteFailed,
    CopyFailed,
    /// The editor left bytes that are no text. The copy is kept, its path
    /// follows.
    EditNotText,
    /// The editor left more than can be written back. The copy is kept, its
    /// path follows.
    EditTooLarge,
    /// The edit could not be read back. The copy is kept, its path follows.
    EditUnread,
    ReadFailed,
    /// A file of the user, on a system that names no home folder.
    NoHome,
    /// The app closed while the read waited, maybe on a password dialog.
    Cancelled,
    /// The worker thread of a step stopped without an answer.
    Failed,
    /// The helper could not be started, its system words follow.
    HelperStart,
    /// The helper's answer is longer than the window reads.
    HelperTooLong,
    /// pkexec cannot run here, its own words follow.
    HelperPkexec,
    /// The helper failed, the start of what it printed follows.
    HelperEnded,
    /// The helper's answer is not what the read asked for.
    HelperUnreadable,
    /// The read stopped before the helper answered.
    HelperStopped,
}

impl From<FetchRefusal> for ProblemCode {
    fn from(reason: FetchRefusal) -> Self {
        match reason {
            FetchRefusal::Missing => Self::Missing,
            FetchRefusal::Link => Self::Link,
            FetchRefusal::Dangling => Self::Dangling,
            FetchRefusal::Outside => Self::Outside,
            FetchRefusal::NotRegular => Self::NotRegular,
            FetchRefusal::TooLarge => Self::TooLarge,
            FetchRefusal::NotText => Self::NotText,
        }
    }
}

impl ProblemCode {
    /// The copy holds an edit that was not saved and that no review can
    /// show, so it outlives the edit.
    pub(super) const fn keeps_copy(self) -> bool {
        matches!(
            self,
            Self::EditNotText | Self::EditTooLarge | Self::EditUnread
        )
    }
}

impl Problem {
    /// A problem without the system's own words.
    pub fn of(code: ProblemCode) -> Self {
        Self::new(code, "")
    }

    pub fn new(code: ProblemCode, words: impl AsRef<str>) -> Self {
        Self {
            code,
            words: OutsideText::keep_lines(words.as_ref()),
            source: None,
        }
    }

    pub fn caused_by(code: ProblemCode, source: Arc<dyn Error + Send + Sync>) -> Self {
        Self {
            code,
            words: OutsideText::keep_lines(""),
            source: Some(source),
        }
    }

    /// The system's own words, else the text of the error behind it.
    pub fn detail(&self) -> Cow<'_, str> {
        match &self.source {
            Some(source) if self.words.is_empty() => {
                Cow::Owned(OutsideText::keep_lines(&source.to_string()).into_string())
            }
            Some(_) | None => Cow::Borrowed(self.words.as_str()),
        }
    }
}
