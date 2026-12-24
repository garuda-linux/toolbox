//! The check before an account, a group or a membership is taken away.

use std::fmt;

use super::builtin::ordinary_user_check;
use crate::{GroupMark, GroupName, UserName, UserRemoval};

/// What a step takes away. Someone else may have done so since it was
/// queued: then the wish is met already and the step ends well.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccountRemoval {
    /// Fails when another account has the name by now, or when the folder
    /// to delete is another one. What was to happen to the home folder is
    /// told, not done, once the account is gone: nothing says whose folder
    /// it is by then.
    User {
        user: UserName,
        removal: UserRemoval,
    },
    /// Fails when another group has the name by now, and for an id outside
    /// [`super::FIRST_USER_ID`] to [`crate::LAST_USER_ID`]: packages own
    /// those and files on disk refer to them.
    Group {
        group: GroupName,
        mark: GroupMark,
    },
    Membership {
        user: UserName,
        group: GroupName,
    },
}

impl fmt::Display for AccountRemoval {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::User { user, removal: _ } => ordinary_user_check(f, user),
            Self::Group { group, mark: _ } => write!(f, "check that {group} is not a system group"),
            Self::Membership { user, group } => write!(f, "check that {user} is in {group}"),
        }
    }
}
