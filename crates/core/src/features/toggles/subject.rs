//! What a switch's refusal names as `$name`.

use toolbox_plan::{EntryId, GroupName, PackageName, UserName};

use super::Refusal;
use crate::domains::Membership;
use crate::features::{Refused, users};

/// The kernel or protected package a rule keeps, the group or user of a
/// membership the Users page would refuse, or the entry that is unknown
/// or whose requirements are off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Subject {
    Package(PackageName),
    Group(GroupName),
    User(UserName),
    Entry(EntryId),
}

impl Subject {
    pub fn as_str(&self) -> &str {
        match self {
            Self::Package(name) => name.as_str(),
            Self::Group(name) => name.as_str(),
            Self::User(name) => name.as_str(),
            Self::Entry(id) => id.as_str(),
        }
    }
}

impl Refusal {
    /// The Users page's text for a membership names the group it is the
    /// primary group of, else the user.
    pub(super) fn of_membership(
        refusal: users::Refusal,
        membership: &Membership,
    ) -> Refused<Self, Subject> {
        let subject = if refusal == users::Refusal::PrimaryGroup {
            Subject::Group(membership.group.clone())
        } else {
            Subject::User(membership.user.clone())
        };

        Refused::new(Self::Account(refusal), subject)
    }

    pub(super) fn of_package(self, package: &PackageName) -> Refused<Self, Subject> {
        Refused::new(self, Subject::Package(package.clone()))
    }

    pub(in crate::features) fn of_entry(self, id: &EntryId) -> Refused<Self, Subject> {
        Refused::new(self, Subject::Entry(id.clone()))
    }
}
