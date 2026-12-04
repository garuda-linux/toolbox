//! A queue change sent from a command to the window, over the session bus
//! or into `changes.json` when no window runs.
//!
//! The window reads it from another process, so [`QueueEdit::parse`]
//! checks every value before the queue sees it.

#[cfg(test)]
mod tests;

use core::mem::discriminant;
use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use toolbox_core::{ChangeSet, Domains, RestoreError, SAVED_VERSION, SavedChange, SavedChanges};
use toolbox_state::Snapshot;

/// More than any page queues at once.
pub const MAX_EDITS: usize = 512;

/// Bumped when the edit's own shape changes. The changes it carries are
/// saved changes, which [`SAVED_VERSION`] counts.
pub(crate) const QUEUE_EDIT_VERSION: u32 = 1;

/// Keys are names and paths, never longer than this.
const MAX_KEY_BYTES: usize = 512;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QueueEdit {
    pub version: u32,
    /// The [`SAVED_VERSION`] of `add`.
    pub saved_version: u32,
    pub remove: Vec<Removal>,
    pub add: Vec<SavedChange>,
}

/// A queued change to take back, as the Review page names it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Removal {
    pub domain: String,
    pub key: String,
}

/// Why a text is no edit the queue takes.
#[derive(Clone, Debug, thiserror::Error)]
pub enum QueueEditError {
    #[error("the text is no queue edit")]
    Shape(#[source] Arc<serde_json::Error>),
    #[error("the queue edit has another version")]
    Version,
    #[error("the queue edit has too many changes")]
    TooMany,
    #[error("the queue edit names an unknown kind of change")]
    Domain,
    #[error("the queue edit names a change with a control character or too long")]
    Key,
    #[error("the queue edit has a change this app does not take")]
    Change,
}

/// A decoder error has no equality of its own, so two count as equal
/// when they are of one kind.
impl PartialEq for QueueEditError {
    fn eq(&self, other: &Self) -> bool {
        discriminant(self) == discriminant(other)
    }
}

impl Eq for QueueEditError {}

impl QueueEdit {
    /// What turns `before` into `after`.
    pub fn between(before: &ChangeSet, after: &ChangeSet) -> Self {
        let kept: BTreeSet<Removal> = after.views().into_iter().map(Removal::from).collect();
        let old: HashSet<SavedChange> = before.to_saved().changes.into_iter().collect();

        Self {
            version: QUEUE_EDIT_VERSION,
            saved_version: SAVED_VERSION,
            remove: before
                .views()
                .into_iter()
                .map(Removal::from)
                .filter(|removal| !kept.contains(removal))
                .collect(),
            add: after
                .to_saved()
                .changes
                .into_iter()
                .filter(|change| !old.contains(change))
                .collect(),
        }
    }

    pub const fn removing(removals: Vec<Removal>) -> Self {
        Self {
            version: QUEUE_EDIT_VERSION,
            saved_version: SAVED_VERSION,
            remove: removals,
            add: Vec::new(),
        }
    }

    pub const fn is_empty(&self) -> bool {
        self.remove.is_empty() && self.add.is_empty()
    }

    /// # Errors
    ///
    /// [`QueueEditError`] for text from another process that is no edit of a
    /// queue `domains` restores.
    pub fn parse(text: &str, domains: &Domains) -> Result<Self, QueueEditError> {
        let edit: Self =
            serde_json::from_str(text).map_err(|error| QueueEditError::Shape(Arc::new(error)))?;

        if edit.version != QUEUE_EDIT_VERSION || edit.saved_version != SAVED_VERSION {
            return Err(QueueEditError::Version);
        }

        if edit.remove.len() + edit.add.len() > MAX_EDITS {
            return Err(QueueEditError::TooMany);
        }

        if !edit
            .remove
            .iter()
            .all(|removal| domains.knows(&removal.domain))
        {
            return Err(QueueEditError::Domain);
        }

        if !edit.remove.iter().all(|removal| plain_key(&removal.key)) {
            return Err(QueueEditError::Key);
        }

        // Decoding each wish into its domain checks its value objects.
        // An empty snapshot fulfils nothing, so every wish is decoded.
        let mut scratch = ChangeSet::default();
        if !edit
            .apply(&mut scratch, domains, &Snapshot::default())
            .is_empty()
        {
            return Err(QueueEditError::Change);
        }

        Ok(edit)
    }

    /// Takes back the removals and queues the wishes against `snapshot`,
    /// as a click would. Returns what could not be queued.
    pub fn apply(
        &self,
        changes: &mut ChangeSet,
        domains: &Domains,
        snapshot: &Snapshot,
    ) -> Vec<RestoreError> {
        for removal in &self.remove {
            changes.remove_key(&removal.domain, &removal.key);
        }

        let added = SavedChanges {
            version: self.saved_version,
            changes: self.add.clone(),
        };

        domains.restore(changes, &added, snapshot)
    }

    /// # Errors
    ///
    /// What `serde_json` refuses, which an edit of strings and JSON values
    /// never gives.
    pub fn to_text(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }
}

impl From<toolbox_core::ChangeView> for Removal {
    fn from(view: toolbox_core::ChangeView) -> Self {
        Self {
            domain: view.domain.to_owned(),
            key: view.key,
        }
    }
}

fn plain_key(key: &str) -> bool {
    (1..=MAX_KEY_BYTES).contains(&key.len()) && !key.chars().any(char::is_control)
}
