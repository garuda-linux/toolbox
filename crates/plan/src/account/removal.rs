//! What a removal means: the folder it may take along, and the account
//! that had the name when the removal was asked for.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use super::{HomeDirectory, UserId};

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "kebab-case")]
pub enum HomeFolder {
    #[default]
    Keep,
    Delete,
}

/// The account a removal was asked for. A name alone can belong to a newer
/// account by the time the removal runs.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccountMark {
    pub uid: UserId,
    /// `None` when `/etc/passwd` named a folder no [`HomeDirectory`] fits.
    pub home: Option<HomeDirectory>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UserRemoval {
    pub home: HomeFolder,
    /// `None` for an account whose id is no [`UserId`]: only the name
    /// identifies it then. A removal without the field is refused while
    /// decoding.
    #[serde(deserialize_with = "Option::deserialize")]
    pub account: Option<AccountMark>,
}

/// The group a removal was asked for, by its id. A name alone can belong to
/// a newer group by the time the removal runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct GroupMark {
    /// `None` for a group whose id was not known.
    pub gid: Option<u32>,
}
