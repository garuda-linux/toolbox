//! Queued changes outlive the app: they are saved as plain JSON after every
//! change and restored on the next start. Restoring needs the domain type
//! behind each saved id, which [`Domains`] provides: one line per domain in the
//! `domains!` list.

#[cfg(test)]
mod tests;

use core::fmt;
use std::collections::HashMap;
use std::io;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::domain::Domain;
use crate::{ChangeSet, Outcome, Snapshot};

/// Bumped when the file's shape changes, a new optional field included.
///
/// Files before [`OLDEST_VERSION`] are dropped instead of misread. An older
/// build refuses a field it does not know, so without the bump it reports
/// an unreadable file in place of a newer version.
pub const SAVED_VERSION: u32 = 10;

/// The first version whose every file this one reads as it is.
const OLDEST_VERSION: u32 = 9;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedChanges {
    pub version: u32,
    pub changes: Vec<SavedChange>,
}

#[derive(Deserialize)]
struct Head {
    version: u32,
}

impl SavedChanges {
    /// # Errors
    ///
    /// [`RestoreError::Version`] for a file of another version, checked
    /// before the shape, which another version may have changed.
    /// [`RestoreError::Unreadable`] for text that is no saved queue.
    pub fn parse(text: &str) -> Result<Self, RestoreError> {
        let unreadable = |error: serde_json::Error| RestoreError::Unreadable(Arc::new(error));
        let Head { version } = serde_json::from_str(text).map_err(unreadable)?;
        if !(OLDEST_VERSION..=SAVED_VERSION).contains(&version) {
            return Err(RestoreError::Version(version));
        }

        let saved: Self = serde_json::from_str(text).map_err(unreadable)?;
        Ok(Self {
            version: SAVED_VERSION,
            ..saved
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedChange {
    pub domain: String,
    pub item: Value,
    pub wish: Value,
    /// Left out while there is none to keep. A file without it reads as
    /// untried.
    #[serde(default, skip_serializing_if = "Outcome::is_unsaved")]
    pub outcome: Outcome,
}

#[derive(Clone, Debug, thiserror::Error)]
pub enum RestoreError {
    #[error("the saved changes have version {0}, this app reads version {SAVED_VERSION}")]
    Version(u32),
    /// The text is no saved queue. Shared so the problem stays `Clone`.
    #[error("the saved changes cannot be read: {0}")]
    Unreadable(Arc<serde_json::Error>),
    /// The file cannot be read. Shared so the problem stays `Clone`.
    #[error("the saved changes cannot be read: {0}")]
    NotRead(Arc<io::Error>),
    #[error("no domain `{0}` exists anymore")]
    UnknownDomain(String),
    #[error("a saved `{domain}` change is invalid: the wish names another target than the item")]
    WishMismatch { domain: String },
    /// The item or wish does not decode. Shared so the problem stays
    /// `Clone`.
    #[error("a saved `{domain}` change is invalid: {error}")]
    Malformed {
        domain: String,
        error: Arc<serde_json::Error>,
    },
}

type Restore = fn(&mut ChangeSet, &SavedChange, &Snapshot) -> Result<(), RestoreError>;

#[derive(Default)]
pub struct Domains {
    restores: HashMap<&'static str, Restore>,
}

impl fmt::Debug for Domains {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Domains").finish_non_exhaustive()
    }
}

impl Domains {
    #[must_use = "returns the registry with the domain"]
    pub(crate) fn with<D>(mut self) -> Self
    where
        D: Domain,
    {
        self.restores.insert(D::ID, restore::<D>);
        self
    }

    /// The ids of the domains, sorted, so a list can be checked against
    /// them, such as the command line's.
    #[cfg(any(test, feature = "testing"))]
    pub fn ids(&self) -> Vec<&'static str> {
        let mut ids: Vec<&'static str> = self.restores.keys().copied().collect();
        ids.sort_unstable();
        ids
    }

    pub fn knows(&self, id: &str) -> bool {
        self.restores.contains_key(id)
    }

    /// Queues every saved change again, apart from those `snapshot` shows. One
    /// that failed or was cut off comes back all the same, unless its domain
    /// says [`Domain::SHOWN_IS_DONE`]. Problems skip the change and are
    /// returned, never fatal.
    pub fn restore(
        &self,
        changes: &mut ChangeSet,
        saved: &SavedChanges,
        snapshot: &Snapshot,
    ) -> Vec<RestoreError> {
        if saved.version != SAVED_VERSION {
            return vec![RestoreError::Version(saved.version)];
        }

        saved
            .changes
            .iter()
            .filter_map(|change| {
                self.restores.get(change.domain.as_str()).map_or_else(
                    || Some(RestoreError::UnknownDomain(change.domain.clone())),
                    |restore| restore(changes, change, snapshot).err(),
                )
            })
            .collect()
    }
}

fn restore<D>(
    changes: &mut ChangeSet,
    saved: &SavedChange,
    snapshot: &Snapshot,
) -> Result<(), RestoreError>
where
    D: Domain,
{
    let invalid = |error: serde_json::Error| RestoreError::Malformed {
        domain: saved.domain.clone(),
        error: Arc::new(error),
    };

    let item = D::Item::deserialize(&saved.item).map_err(invalid)?;
    let wish = D::Wish::deserialize(&saved.wish).map_err(invalid)?;

    if !D::fits(&item, &wish) {
        return Err(RestoreError::WishMismatch {
            domain: saved.domain.clone(),
        });
    }

    changes.restore::<D>(item, wish, saved.outcome, snapshot);
    Ok(())
}
