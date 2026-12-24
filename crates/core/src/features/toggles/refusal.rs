//! Why a switch queued nothing.

use toolbox_plan::{EntryId, Protection};

use super::Subject;
use crate::features::{RefusalText as _, Refused, kernels, packages, users};

/// What the refusal names is its [`Subject`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Unknown,
    Unmet,
    /// The Users page would refuse the same change of the membership.
    Account(users::Refusal),
    /// The Kernels page would keep the kernel.
    Kernel(kernels::Refusal),
    /// `toolbox_plan::protection` keeps the package.
    Protected(Protection),
    /// Removing the entry's packages would take this protected dependency
    /// along.
    TakesAlong(Protection),
    /// The packages cannot go together with another change or an installed
    /// package.
    Package(packages::queue::Refusal),
}

/// An entry a click should have turned off, as both must not be on, and
/// what keeps it on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StaysOn {
    pub rival: EntryId,
    pub why: Refused<Refusal, Subject>,
}

/// An account, kernel or package refusal keeps the other page's code, so
/// both pages share one text.
impl From<Refusal> for &'static str {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::Unknown => "unknown",
            Refusal::Unmet => "unmet",
            Refusal::Account(refusal) => refusal.code(),
            Refusal::Kernel(refusal) => refusal.code(),
            Refusal::Package(refusal) => refusal.code(),
            Refusal::Protected(why) | Refusal::TakesAlong(why) => why.into_str(),
        }
    }
}
