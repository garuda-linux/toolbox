//! The words the command line names a catalog entry, a task or a queued
//! change by. They are only shaped here, the app looks them up in the
//! catalogs and the queue.

#[cfg(test)]
mod tests;

use crate::shown::Shown;

/// Longer ids name no entry of a catalog, unit or package.
pub const MAX_ENTRY_ID_BYTES: usize = 128;

/// Longer selectors name no queued change.
pub const MAX_QUEUE_SELECTOR_BYTES: usize = 512;

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error(
    "`{}` is no id: letters, digits and - _ . @ : +, at most {MAX_ENTRY_ID_BYTES}",
    Shown::new(.0)
)]
pub struct InvalidEntryIdError(String);

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error(
    "`{}` names no queued change: a number or a name, at most {MAX_QUEUE_SELECTOR_BYTES} bytes",
    Shown::new(.0)
)]
pub struct InvalidQueueSelectorError(String);

/// An id of a unit, a package, a catalog entry or a task: letters, digits
/// and the marks such names use, never a space or a shell character.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EntryId(String);

validated_string!(EntryId, InvalidEntryIdError);

/// A change's number in the queue, or its name there, such as a package
/// or a unit.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct QueueSelector(String);

validated_string!(QueueSelector, InvalidQueueSelectorError);

impl EntryId {
    /// # Errors
    ///
    /// [`InvalidEntryIdError`] for an empty or overlong text, or one with
    /// anything but ASCII letters, digits and `-_.@:+`.
    pub fn new(value: impl Into<String>) -> Result<Self, InvalidEntryIdError> {
        let value = value.into();
        let valid = (1..=MAX_ENTRY_ID_BYTES).contains(&value.len())
            && value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"-_.@:+".contains(&byte));

        if valid {
            Ok(Self(value))
        } else {
            Err(InvalidEntryIdError(value))
        }
    }
}

impl QueueSelector {
    /// # Errors
    ///
    /// [`InvalidQueueSelectorError`] for an empty or overlong text, or one with
    /// a control character.
    pub fn new(value: impl Into<String>) -> Result<Self, InvalidQueueSelectorError> {
        let value = value.into();
        let valid = (1..=MAX_QUEUE_SELECTOR_BYTES).contains(&value.len())
            && !value.chars().any(char::is_control);

        if valid {
            Ok(Self(value))
        } else {
            Err(InvalidQueueSelectorError(value))
        }
    }
}
