//! Why the Users page refuses a change, in the words of the command line.

use toolbox_core::features::users::Refusal;
use toolbox_plan::{GroupName, UserName};
use toolbox_state::Snapshot;

use crate::change::{Refused, why};
use crate::names;

pub(super) fn rule(refusal: Refusal) -> Refused {
    Refused::page_rule(why::account(refusal))
}

/// A name that is no account gets the closest known one as a hint.
pub(super) fn known_user(refusal: Refusal, user: &UserName, snapshot: &Snapshot) -> Refused {
    if !matches!(refusal, Refusal::UnknownUser) {
        return rule(refusal);
    }

    let known = names::user_names(snapshot);
    Refused::Unknown(format!("no user is called `{user}`, see `users list`"))
        .hinted(user.as_str(), known.iter().map(String::as_str))
}

/// A name that is no group gets the closest known one as a hint.
pub(super) fn known_group(refusal: Refusal, group: &GroupName, snapshot: &Snapshot) -> Refused {
    if !matches!(refusal, Refusal::UnknownGroup) {
        return rule(refusal);
    }

    let known = names::group_names(snapshot);
    Refused::Unknown(format!("no group is called `{group}`, see `groups list`"))
        .hinted(group.as_str(), known.iter().map(String::as_str))
}
