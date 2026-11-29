#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use crate::LoaderEntryId;

/// Only the fields the default needs. The other fields of the answer are
/// the loader's and change between bootctl versions.
#[derive(Deserialize, Serialize)]
struct Listed {
    id: String,
    #[serde(rename = "isDefault", default)]
    is_default: bool,
}

/// The list `json` cut down to its default entry's id, which is all the
/// root helper answers of it: an entry's other fields hold the kernel
/// command line. An empty list for an answer that marks no default.
pub fn default_only(json: &str) -> String {
    let marked: Vec<Listed> = bootctl_default(json)
        .map(|id| Listed {
            id: id.as_str().to_owned(),
            is_default: true,
        })
        .into_iter()
        .collect();

    serde_json::to_string(&marked).unwrap_or_default()
}

/// The entry `bootctl list --json=short` marks as the default. `None` for
/// an answer that is no list or marks none, so a failed bootctl leaves the
/// default unknown.
pub fn bootctl_default(json: &str) -> Option<LoaderEntryId> {
    let listed: Vec<Listed> = serde_json::from_str(json).ok()?;

    let entry = listed.into_iter().find(|entry| entry.is_default)?;

    LoaderEntryId::new(entry.id).ok()
}
