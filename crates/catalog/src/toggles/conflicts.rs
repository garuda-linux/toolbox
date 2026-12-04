//! The rules for `conflicts` across a whole toggle catalog file.
//!
//! Turning the entry on turns the named entries off. One direction is
//! enough for the catalog to load, an exclusive pair names each other.

use std::collections::BTreeSet;

use toolbox_plan::EntryId;

use super::{ToggleCatalog, ToggleEntry};
use crate::{EntryProblem, RuleError};

pub fn list(raw: Option<Vec<String>>) -> Result<Vec<EntryId>, RuleError> {
    let Some(ids) = raw else {
        return Ok(Vec::new());
    };

    if ids.is_empty() {
        return Err(RuleError::EmptyConflicts);
    }

    let mut seen = BTreeSet::new();

    if let Some(twice) = ids.iter().find(|id| !seen.insert(id.as_str())) {
        return Err(RuleError::ConflictRepeats(twice.clone()));
    }

    ids.into_iter()
        .map(|id| EntryId::new(id.as_str()).map_err(|_invalid| RuleError::UnknownConflict(id)))
        .collect()
}

/// The first entry, in file order, whose `conflicts` names itself, an id
/// that is no entry of the file, or an id it also requires.
pub fn check(catalog: &ToggleCatalog) -> Result<(), EntryProblem> {
    let known: BTreeSet<&EntryId> = catalog.entries().map(ToggleEntry::id).collect();

    for entry in catalog.entries() {
        for other in entry.conflicts() {
            let problem = if other == entry.id() {
                RuleError::ConflictsItself
            } else if entry.requires().ids().contains(other) {
                RuleError::ConflictsRequirement(other.to_string())
            } else if known.contains(other) {
                continue;
            } else {
                RuleError::UnknownConflict(other.to_string())
            };

            return Err(EntryProblem::new(entry.id().as_str(), problem));
        }
    }

    Ok(())
}
