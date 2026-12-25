//! A copy compared with the file in use, which is the old side.

mod comparison;
#[cfg(test)]
mod tests;

use std::path::Path;

pub use comparison::{CachedComparison, Comparison, Part, Row};
use toolbox_plan::{
    ConfigText, CopyKind, Fingerprint, InvalidConfigTextError, MergeChoice, MergeCopy, Resolution,
};

use crate::domains::ConfigMerges;
use crate::{ChangeSet, Snapshot};

/// What a change between the two files keeps. Every change starts with
/// the current file's lines, so nothing changes without a pick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pick {
    #[default]
    Keep,
    Take,
}

/// How a copy stands against the file it belongs to, for its row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    Differs {
        changes: usize,
    },
    /// The copy holds the same text: only removing it makes sense.
    Same,
    /// The file in use is gone: the copy can take its place or go.
    CurrentGone,
    /// An older `.pacsave.N`, which only goes.
    OlderSave,
}

/// How a copy stands before its lines are compared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Settled<'a> {
    /// Its lines differ from those of `current`, which needs a comparison.
    Differs {
        current: &'a str,
    },
    Same,
    CurrentGone,
    OlderSave,
}

pub fn standing(copy: &MergeCopy, current: Option<&str>, copied: &str) -> Standing {
    match settled(copy, current, copied) {
        Settled::Differs { current } => Standing::Differs {
            changes: comparison::changes(&comparison::stretches(current, copied)),
        },
        Settled::Same => Standing::Same,
        Settled::CurrentGone => Standing::CurrentGone,
        Settled::OlderSave => Standing::OlderSave,
    }
}

pub fn settled<'a>(copy: &MergeCopy, current: Option<&'a str>, copied: &str) -> Settled<'a> {
    match (copy.kind(), current) {
        (CopyKind::OlderSave, _) => Settled::OlderSave,
        (CopyKind::New | CopyKind::Saved | CopyKind::Orig, None) => Settled::CurrentGone,
        (CopyKind::New | CopyKind::Saved | CopyKind::Orig, Some(current)) if current == copied => {
            Settled::Same
        }
        (CopyKind::New | CopyKind::Saved | CopyKind::Orig, Some(current)) => {
            Settled::Differs { current }
        }
    }
}

/// A text the user edited by hand, as the resolution it amounts to.
///
/// # Errors
///
/// [`InvalidConfigTextError`] for a text that is too large or holds a NUL.
pub fn edited(
    text: &str,
    current: &str,
    copied: &str,
) -> Result<Resolution, InvalidConfigTextError> {
    let seen = mark(current);

    if text == current {
        return Ok(Resolution::KeepCurrent {
            current: Some(seen),
        });
    }

    if text == copied {
        return Ok(Resolution::TakeCopy {
            current: Some(seen),
        });
    }

    ConfigText::new(text).map(|text| Resolution::Merged {
        text,
        current: seen,
    })
}

/// The text the editor starts from. `merged` is `None` when the picks make no
/// [`ConfigText`], and the file in use takes its place.
pub fn edit_start(merged: Option<&Resolution>, current: Option<&str>, copied: &str) -> String {
    match merged {
        Some(Resolution::Merged { text, current: _ }) => text.as_str().to_owned(),
        Some(Resolution::TakeCopy { current: _ }) => copied.to_owned(),
        Some(Resolution::KeepCurrent { current: _ }) | None => {
            current.unwrap_or_default().to_owned()
        }
    }
}

pub fn choice(resolution: Resolution, copied: &str) -> MergeChoice {
    MergeChoice {
        resolution,
        copy: mark(copied),
    }
}

pub fn mark(text: &str) -> Fingerprint {
    Fingerprint::of(text.as_bytes())
}

/// The one way the window and the command line queue a merge.
pub fn queue(changes: &mut ChangeSet, copy: MergeCopy, choice: MergeChoice, snapshot: &Snapshot) {
    changes.want::<ConfigMerges>(copy, choice, snapshot);
}

pub fn queued<'changes>(
    changes: &'changes ChangeSet,
    copy: &MergeCopy,
) -> Option<&'changes MergeChoice> {
    changes.wish::<ConfigMerges>(copy)
}

/// Whether a merge of the copy at `path` waits.
pub fn is_queued(changes: &ChangeSet, path: &Path) -> bool {
    changes
        .queued_iter::<ConfigMerges>()
        .any(|(copy, _)| Path::new(copy.path().as_str()) == path)
}

pub fn any_queued(changes: &ChangeSet) -> bool {
    changes.queued_iter::<ConfigMerges>().next().is_some()
}

pub fn take_back(changes: &mut ChangeSet, copy: &MergeCopy) {
    changes.remove::<ConfigMerges>(copy);
}
