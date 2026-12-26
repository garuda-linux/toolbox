//! One edit of a config file, as plain state.
//!
//! Read the text, run the editor on a private copy, show what changed,
//! write it back. The app does the work each step asks for, so the order
//! is tested here without a window, files or a helper.

mod file;
mod news;
#[cfg(test)]
mod tests;

pub use file::{EditWrite, EditedFile};
pub use news::{Changes, Compared, Fetched, Problem, ProblemCode, Work};
use toolbox_plan::{ConfigText, EditCopy, Editor};

use super::Refusal;
use crate::features::PlanEnd;

/// Each phase holds what is known in it. [`Phase`] is its name alone.
#[derive(Clone, Debug, Default, PartialEq, Eq, strum::EnumDiscriminants)]
#[strum_discriminants(name(Phase))]
pub enum Session {
    #[default]
    Idle,
    /// The text is being read, maybe behind a password dialog.
    Reading(EditedFile),
    Editing(Editing, Run),
    Comparing(Edit, EditorEnd),
    /// The file is read again under an edit that waits for review.
    Rereading(Edited),
    /// The changes wait for the user, with the problem of the last try to
    /// write them or to read the file again.
    Review(Edited, Option<Problem>),
    Writing(Edited, Run),
    Saved {
        path: EditedFile,
        /// Of the file that was written.
        backup: String,
    },
    Unchanged(EditedFile),
    Failed(EditedFile, Problem),
}

/// What every step after the read knows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub path: EditedFile,
    /// The file the write goes to, where the symlinks of `path` lead.
    pub target: EditedFile,
    pub editor: Editor,
    pub copy: EditCopy,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Editing {
    pub edit: Edit,
    pub before: Before,
    /// The user gave the edit up.
    pub cancelled: bool,
}

/// What the copy held before the editor opened it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Before {
    Original(ConfigText),
    /// The edit that waited for review.
    Changed(Changes),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edited {
    pub edit: Edit,
    pub changes: Changes,
}

/// Where the plan of a step stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Run {
    Starting,
    Running,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorEnd {
    Failed,
    Ended,
}

impl Edited {
    fn review(self, problem: ProblemCode) -> Session {
        Session::Review(self, Some(Problem::of(problem)))
    }
}

impl Session {
    pub fn phase(&self) -> Phase {
        self.into()
    }

    /// Whether no edit is open, so the next one may start.
    pub const fn is_free(&self) -> bool {
        matches!(
            self,
            Self::Idle
                | Self::Saved { path: _, backup: _ }
                | Self::Unchanged(_)
                | Self::Failed(_, _)
        )
    }

    /// The file whose edit waits for review opens in the editor again,
    /// with the edit in it.
    ///
    /// # Errors
    ///
    /// [`Refusal::Busy`] while an edit runs, or one of another file waits
    /// for review.
    pub fn start(&mut self, path: impl Into<EditedFile>) -> Result<Work, Refusal> {
        let path = path.into();
        self.step(|session| match session {
            Self::Review(Edited { edit, changes }, _) if edit.path == path => {
                let (next, work) = open_editor(edit, Before::Changed(changes));
                (next, Ok(work))
            }
            Self::Idle
            | Self::Saved { path: _, backup: _ }
            | Self::Unchanged(_)
            | Self::Failed(_, _) => (Self::Reading(path.clone()), Ok(Work::Fetch(path))),
            busy @ (Self::Reading(_)
            | Self::Editing(_, _)
            | Self::Comparing(_, _)
            | Self::Rereading(_)
            | Self::Review(_, _)
            | Self::Writing(_, _)) => (busy, Err(Refusal::Busy)),
        })
    }

    pub fn fetched(&mut self, result: Result<Fetched, Problem>) -> Option<Work> {
        self.step(|session| match (session, result) {
            (Self::Reading(path), Ok(fetched)) => {
                let edit = Edit {
                    path,
                    target: fetched.target,
                    editor: fetched.editor,
                    copy: fetched.copy,
                };

                let (next, work) = open_editor(edit, Before::Original(fetched.original));
                (next, Some(work))
            }
            (Self::Reading(path), Err(problem)) => (Self::Failed(path, problem), None),
            (other, result) => (
                other,
                result.ok().map(|fetched| Work::RemoveCopy(fetched.copy)),
            ),
        })
    }

    /// The apply service began a plan. Only the one this edit sent last
    /// can be meant: a plan of another page would have been refused. An
    /// edit given up before its editor started stops it now, when the
    /// cancel is sure to reach this plan and no other.
    pub fn plan_started(&mut self) -> Option<Work> {
        let (run, cancelled) = match self {
            Self::Editing(editing, run @ Run::Starting) => (run, editing.cancelled),
            Self::Writing(_, run @ Run::Starting) => (run, false),
            Self::Idle
            | Self::Reading(_)
            | Self::Editing(_, Run::Running)
            | Self::Comparing(_, _)
            | Self::Rereading(_)
            | Self::Review(_, _)
            | Self::Writing(_, Run::Running)
            | Self::Saved { path: _, backup: _ }
            | Self::Unchanged(_)
            | Self::Failed(_, _) => return None,
        };

        *run = Run::Running;

        cancelled.then_some(Work::Cancel)
    }

    pub fn plan_refused(&mut self) -> Option<Work> {
        self.step(|session| match session {
            Self::Editing(editing, Run::Starting) if editing.cancelled => {
                (Self::Idle, Some(Work::RemoveCopy(editing.edit.copy)))
            }
            Self::Editing(
                Editing {
                    edit,
                    before,
                    cancelled: _,
                },
                Run::Starting,
            ) => match before {
                Before::Changed(changes) => {
                    (Edited { edit, changes }.review(ProblemCode::Busy), None)
                }
                Before::Original(_) => (
                    Self::Failed(edit.path, Problem::of(ProblemCode::Busy)),
                    Some(Work::RemoveCopy(edit.copy)),
                ),
            },
            Self::Writing(edited, Run::Starting) => (edited.review(ProblemCode::Busy), None),
            other @ (Self::Idle
            | Self::Reading(_)
            | Self::Editing(_, Run::Running)
            | Self::Comparing(_, _)
            | Self::Rereading(_)
            | Self::Review(_, _)
            | Self::Writing(_, Run::Running)
            | Self::Saved { path: _, backup: _ }
            | Self::Unchanged(_)
            | Self::Failed(_, _)) => (other, None),
        })
    }

    pub fn plan_finished(&mut self, end: PlanEnd) -> Option<Work> {
        self.step(|session| match session {
            Self::Editing(editing, Run::Running) if editing.cancelled => {
                (Self::Idle, Some(Work::RemoveCopy(editing.edit.copy)))
            }
            Self::Editing(
                Editing {
                    edit,
                    before,
                    cancelled: _,
                },
                Run::Running,
            ) => {
                let original = match before {
                    Before::Original(original) => original,
                    Before::Changed(changes) => changes.original,
                };

                let work = Work::Compare(edit.copy.clone(), original);
                let editor = if end == PlanEnd::Failed {
                    EditorEnd::Failed
                } else {
                    EditorEnd::Ended
                };

                (Self::Comparing(edit, editor), Some(work))
            }
            Self::Writing(Edited { edit, changes: _ }, Run::Running)
                if end == PlanEnd::Succeeded =>
            {
                let saved = Self::Saved {
                    path: edit.path,
                    backup: edit.target.backup(),
                };

                (saved, Some(Work::RemoveCopy(edit.copy)))
            }
            Self::Writing(edited, Run::Running) => (edited.review(ProblemCode::WriteFailed), None),
            other @ (Self::Idle
            | Self::Reading(_)
            | Self::Editing(_, Run::Starting)
            | Self::Comparing(_, _)
            | Self::Rereading(_)
            | Self::Review(_, _)
            | Self::Writing(_, Run::Starting)
            | Self::Saved { path: _, backup: _ }
            | Self::Unchanged(_)
            | Self::Failed(_, _)) => (other, None),
        })
    }

    /// The copy to remove once the edit is over.
    pub fn compared(&mut self, result: Result<Compared, Problem>) -> Option<Work> {
        self.step(|session| match (session, result) {
            (
                Self::Comparing(edit, _) | Self::Rereading(Edited { edit, changes: _ }),
                Ok(Compared::Changed(changes)),
            ) => (Self::Review(Edited { edit, changes }, None), None),
            // An editor that failed without a change did not do its work,
            // which is not the same as a user who changed nothing.
            (Self::Comparing(edit, EditorEnd::Failed), Ok(Compared::Unchanged)) => (
                Self::Failed(edit.path, Problem::of(ProblemCode::EditorFailed)),
                Some(Work::RemoveCopy(edit.copy)),
            ),
            (
                Self::Comparing(edit, EditorEnd::Ended)
                | Self::Rereading(Edited { edit, changes: _ }),
                Ok(Compared::Unchanged),
            ) => (
                Self::Unchanged(edit.path),
                Some(Work::RemoveCopy(edit.copy)),
            ),
            // The file could not be read again: the edit is still there.
            (Self::Rereading(edited), Err(problem)) => (Self::Review(edited, Some(problem)), None),
            (Self::Comparing(edit, _), Err(problem)) => {
                let kept = problem.code.keeps_copy();
                (
                    Self::Failed(edit.path, problem),
                    (!kept).then_some(Work::RemoveCopy(edit.copy)),
                )
            }
            (other, _) => (other, None),
        })
    }

    pub fn apply(&mut self) -> Option<Work> {
        self.step(|session| {
            let Self::Review(edited, _) = session else {
                return (session, None);
            };

            let changes = &edited.changes;
            let write = edited
                .edit
                .target
                .write(changes.edited.clone(), changes.original.fingerprint());

            (
                Self::Writing(edited, Run::Starting),
                Some(Work::Write(write)),
            )
        })
    }

    pub fn reread(&mut self) -> Option<Work> {
        self.step(|session| {
            let Self::Review(edited, _) = session else {
                return (session, None);
            };

            let work = Work::Reread(edited.edit.target.clone(), edited.changes.edited.clone());
            (Self::Rereading(edited), Some(work))
        })
    }

    /// The copy goes once the editor ended, as it may still write while stopped.
    pub fn discard(&mut self) -> Option<Work> {
        self.step(|session| match session {
            Self::Editing(editing, run) => {
                let cancelled = Editing {
                    cancelled: true,
                    ..editing
                };

                let stop = (run == Run::Running).then_some(Work::Cancel);
                (Self::Editing(cancelled, run), stop)
            }
            Self::Review(edited, _) => (Self::Idle, Some(Work::RemoveCopy(edited.edit.copy))),
            other @ (Self::Idle
            | Self::Reading(_)
            | Self::Comparing(_, _)
            | Self::Rereading(_)
            | Self::Writing(_, _)
            | Self::Saved { path: _, backup: _ }
            | Self::Unchanged(_)
            | Self::Failed(_, _)) => (other, None),
        })
    }

    pub fn dismiss(&mut self) {
        if self.is_free() {
            *self = Self::Idle;
        }
    }

    fn step<R>(&mut self, next: impl FnOnce(Self) -> (Self, R)) -> R {
        let (session, result) = next(core::mem::take(self));
        *self = session;

        result
    }
}

fn open_editor(edit: Edit, before: Before) -> (Session, Work) {
    let work = Work::RunEditor(edit.editor, edit.copy.clone());
    let editing = Editing {
        edit,
        before,
        cancelled: false,
    };

    (Session::Editing(editing, Run::Starting), work)
}
